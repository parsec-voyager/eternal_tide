//! A planet under a sphere map's motif, the CPU side: the add-on's planet.py, a whole planet's image (a tile pyramid
//! made by its tools/make_planet.py: NASA's Blue Marble for Earth) drawn as the sphere's surface where it has detail,
//! the motif taking over below that. What a host needs of it that isn't the GPU's or the disk's: the pyramid's
//! geometry ([`Grid`]), the motif's level the plans start at over it ([`handoff_level`]: the plans take a [`Handoff`]),
//! the tiles a view needs ([`view_tiles`], the shader's math for a grid of rays), which tile is in which of the atlas's
//! slots, least recently used, and the page table the shader finds them by ([`Slots`]), and the shader's two rows
//! ([`planet_rows`]). Reading the pyramid's files and decoding its JPEGs is the host's.
//!
//! Where it is: the map's axes are the planet's, as Earth's are in ECEF coordinates: +z the north pole, +x longitude 0
//! on the equator, +y 90 degrees east; a point's latitude and longitude are its sphere normal's. Level 0's texel
//! coordinates run east from longitude -180 and north from the south pole, a tile's rows from the south too (row 0 the
//! south pole's), as the pyramid's index has them.

use crate::numbers::ldexp;
use crate::sphere_chart::V3;
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;

/// The page table's entries per level each way: a level's tiles in view aren't PAGE rows apart, nor columns (a view spans
/// a few), but beside a pole, where it has every longitude in it.
pub const PAGE: usize = 64;
/// How many rows of the page table on a tile PAGE columns further is named: beside a pole a view has every column of a few
/// rows, and each has an entry of its own so (a level of up to 384 columns, 10 rows of it).
pub const PAGE_APART: usize = 10;
/// Below this share of a pixel's footprint the poles' longitudes are measured as if this far from the pole (cos(lat)),
/// so the poles' crowded texels don't pull the level to the coarsest.
pub const POLE_GUARD: f64 = 0.05;
/// The latitudes aren't crowded there: they're measured as they are, up to the pole itself (some 60 m of the Earth's).
/// By POLE_GUARD as well, till 25 December 2026, the finest level was drawn there however far away it was seen from, and
/// shimmered.
pub const LAT_GUARD: f64 = 1e-5;
/// The grid of rays [`view_tiles`] casts across the view, each way: a tile in view is a few of them across at the
/// least (texels are about a pixel), but one of the next finer level, blended in, near the horizon may be fewer.
pub const GRID: (usize, usize) = (65, 37);

/// A tile of the pyramid: its level, row (from the south pole) and column (east from longitude -180).
pub type Key = (i64, i64, i64);

/// A pyramid's geometry (its planet.json): each tile's size T in texels (it's stored T + 2 a side, a texel of its
/// neighbors' all round), level 0's columns and rows of tiles (2:1, the whole planet), and how many levels; level k
/// has 2^k times as many tiles each way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    pub tile: i64,
    pub columns: i64,
    pub rows: i64,
    pub levels: i64,
}

impl Grid {
    /// The finest level.
    pub fn finest(&self) -> i64 {
        self.levels - 1
    }

    /// Level 0's texels per radian.
    pub fn tau(&self) -> f64 {
        (self.columns * self.tile) as f64 / (2.0 * PI)
    }

    /// The finest level's texel, in radians.
    pub fn finest_texel(&self) -> f64 {
        1.0 / (self.tau() * ldexp(1.0, self.finest()))
    }

    /// Level k's tiles across and down.
    pub fn tiles(&self, level: i64) -> (i64, i64) {
        (self.columns << level, self.rows << level)
    }

    /// Whether a key is one of the pyramid's tiles.
    pub fn has(&self, key: Key) -> bool {
        let (k, r, c) = key;
        if !(0..self.levels).contains(&k) {
            return false;
        }
        let (columns, rows) = self.tiles(k);
        (0..rows).contains(&r) && (0..columns).contains(&c)
    }
}

/// A planet under a plan's motif, as the plan needs it: its finest level's texel (radians: [`Grid::finest_texel`]) and
/// the handoff, how many of those texels the coarsest motif level drawn over it has a cell across (the add-on's
/// "planet_handoff" setting).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handoff {
    pub finest_texel: f64,
    pub handoff: f64,
}

/// The coarsest motif level drawn over a planet: the first whose cells are at most handoff of the finest level's texels
/// across. A level's cells are 2^(level_shift - level) of N units, unit_angle radians N units where a cell is biggest
/// (the middle of the layout's face: the cube's 1 and pi / 4, the icosahedron's 0 and atan 2); never N itself, which
/// has no float past 2^1023. At least the motif's first level. None where the add-on raises: a handoff or texel that is
/// no positive number.
pub fn handoff_level(first_level: i64, level_shift: i64, unit_angle: f64, planet: &Handoff) -> Option<i64> {
    let limit = planet.handoff * planet.finest_texel;
    let ratio = unit_angle / limit;
    if !(ratio > 0.0) || limit == 0.0 {
        return None;
    }
    let level = (level_shift as f64 + ratio.log2()).ceil();
    level.is_finite().then(|| first_level.max(level as i64))
}

/// The shader's two planet rows: uPlanet, 1 where the sphere's surface is the planet (the plan's on_planet), n, log2 of
/// level 0's texels per radian plus the level bias, and the finest level; uPlanetGrid, level 0's tile columns and rows,
/// the tile size T, and the atlas's slots (the add-on's slots each way of its 2D atlas; a host with an atlas of layers,
/// one tile a layer, gives how many layers).
pub fn planet_rows(grid: &Grid, on_planet: bool, n: i64, bias: f64, slots: usize) -> [[f64; 4]; 2] {
    [
        [if on_planet { 1.0 } else { 0.0 }, n as f64, grid.tau().log2() + bias, grid.finest() as f64],
        [grid.columns as f64, grid.rows as f64, grid.tile as f64, slots as f64],
    ]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// numpy's linspace(-1, 1, count): each value its index times the step, plus -1, the last 1 itself.
fn linspace(count: usize) -> Vec<f64> {
    let step = 2.0 / (count.max(2) - 1) as f64;
    (0..count).map(|i| if i + 1 == count && count > 1 { 1.0 } else { i as f64 * step - 1.0 }).collect()
}

/// The tiles a view needs, coarse levels first, each level's from the view's middle out: the shader's rayHit(),
/// surfaceOffset() and planetLevelAt() for a grid of `grid` rays across the view (clip coordinates -1 to 1, rows from
/// the bottom), each sampling the level whose texels are about a pixel (planetColor()'s) and the next finer one where
/// it blends them. The view: the camera (map coordinates, from the anchor's point), its rays by columns (a pixel at
/// clip coordinates (x, y) looks along x rays[0] + y rays[1] + rays[2]) and a pixel's size in clip coordinates; the
/// sphere: the anchor's normal, kappa = 1 / R (map units), rho (map units a unit) and n (N = 2^n units), the ray's hit
/// worked out as the world's ray_hit() does it. bias: the levels coarser than a texel a pixel the planet is drawn at
/// (the add-on's "planet_level_bias").
#[allow(clippy::too_many_arguments)]
pub fn view_tiles(
    pyramid: &Grid,
    camera: V3,
    normal: V3,
    kappa: f64,
    rho: f64,
    n: i64,
    rays: &[[f64; 3]; 3],
    pixel_size: [f64; 2],
    bias: f64,
    grid: (usize, usize),
) -> Vec<Key> {
    let (xs, ys) = (linspace(grid.0), linspace(grid.1));
    let (k, c, na) = (kappa, camera, normal);
    let q = k * dot(c, c) + 2.0 * dot(c, na);
    let tau = pyramid.tau();
    let finest = pyramid.finest();
    let shift = tau.log2() + bias;
    // (level, row, column, its ray's distance from the view's middle, the ray's order)
    let mut found: Vec<(i64, i64, i64, f64, usize)> = Vec::new();
    for (j, y) in ys.iter().enumerate() {
        for (i, x) in xs.iter().enumerate() {
            let dir = [0, 1, 2].map(|r| x * rays[0][r] + y * rays[1][r] + rays[2][r]);
            let a = k * dot(dir, dir);
            let b = k * dot(dir, c) + dot(dir, na);
            let disc = b * b - a * q;
            if !(disc >= 0.0 && b < 0.0 && q > 0.0) {
                continue;
            }
            let t = q / (-b + disc.sqrt());
            let p = [0, 1, 2].map(|r| c[r] + t * dir[r]);
            let pn = dot(p, na);
            let inside = 1.0 + k * (2.0 * pn + k * dot(p, p));
            let l = (if inside > 0.0 { inside } else { 0.0 }).sqrt();
            let nu = [0, 1, 2].map(|r| k * p[r] + na[r]);
            let length = dot(nu, nu).sqrt();
            let nn = nu.map(|v| v / length);
            let rxy = (nn[0] * nn[0] + nn[1] * nn[1]).sqrt();
            let guarded = rxy.max(POLE_GUARD);
            // A pixel's steps across and down, along the surface (units, so radians times N): their longitude and
            // latitude, the bigger
            let mut footprint = 0.0f64;
            for (column, size) in [(0, pixel_size[0]), (1, pixel_size[1])] {
                let dr = rays[column].map(|v| v * size);
                let along = dot(nu, dr) / dot(nu, dir);
                let dp = [0, 1, 2].map(|r| t * (dr[r] - dir[r] * along));
                let across = dot(nn, dp);
                let dm = [0, 1, 2].map(|r| (dp[r] - nn[r] * across) / (rho * l));
                let lon = (nn[0] * dm[1] - nn[1] * dm[0]) / (guarded * guarded);
                let lat = (dm[2] - nn[2] * dot(nn, dm)) / rxy.max(LAT_GUARD);
                footprint = footprint.max(lon.abs().max(lat.abs()));
            }
            let level = (n as f64 - footprint.max(1e-300).log2() - shift).clamp(0.0, finest as f64);
            if level.is_nan() {
                continue;
            }
            let lon = nn[1].atan2(nn[0]);
            let lat = nn[2].atan2(rxy);
            let (u, v) = ((lon + PI) * tau, (lat + PI / 2.0) * tau);
            let k0 = level.floor() as i64;
            let middle = x.hypot(*y);
            let order = j * xs.len() + i;
            let finer = level > k0 as f64 && k0 < finest;
            for kk in [Some(k0), finer.then_some(k0 + 1)].into_iter().flatten() {
                let s = ldexp(1.0, kk) / pyramid.tile as f64;
                let (columns, rows) = pyramid.tiles(kk);
                let r = ((v * s).floor() as i64).clamp(0, rows - 1);
                let column = ((u * s).floor() as i64).rem_euclid(columns);
                found.push((kk, r, column, middle, order));
            }
        }
    }
    // Each tile once, nearest the middle first within its level, coarse levels first (numpy's stable lexsorts: the
    // finer level's samples come after every ray's own, as the add-on lists them)
    found.sort_by(|a, b| (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2)).then(a.3.total_cmp(&b.3)).then(a.4.cmp(&b.4)));
    found.dedup_by(|later, first| (later.0, later.1, later.2) == (first.0, first.1, first.2));
    found.sort_by(|a, b| a.0.cmp(&b.0).then(a.3.total_cmp(&b.3)));
    found.into_iter().map(|(k, r, c, _, _)| (k, r, c)).collect()
}

/// The tiles of a view's (coarse levels first, each level's from the view's middle out) that `slots` slots can hold
/// beside level 0's: all of them, or where they're too many, as low over a pole, the finest level's furthest from the
/// middle each give way to the tile of the level before that it's a part of, till they fit. So the ground there is a level
/// coarser at the view's edge, and every tile asked for has a slot.
pub fn fitting(grid: &Grid, tiles: Vec<Key>, slots: usize) -> Vec<Key> {
    let most = slots.saturating_sub((grid.columns * grid.rows) as usize);
    let mut left = tiles.iter().filter(|key| key.0 > 0).count();
    if left <= most {
        return tiles;
    }
    let mut levels: Vec<Vec<Key>> = vec![Vec::new(); grid.levels.max(1) as usize];
    for key in tiles {
        levels[key.0 as usize].push(key);
    }
    for k in (1..levels.len()).rev() {
        let mut within: HashSet<Key> = levels[k - 1].iter().copied().collect();
        let mut coarser = Vec::new();
        while left > most
            && let Some((_, r, c)) = levels[k].pop()
        {
            left -= 1;
            let key = (k as i64 - 1, r / 2, c / 2);
            if within.insert(key) {
                coarser.push(key);
                left += usize::from(k > 1);
            }
        }
        // (before that level's own, which are given up first in their turn: no place gets much coarser than another)
        levels[k - 1].splice(0..0, coarser.into_iter().rev());
    }
    levels.concat()
}

/// Which tile is in which of the atlas's slots and the page table the shader finds them by (the add-on's Planet,
/// without its GPU): level 0's tiles pinned, always in (the shader falls back to them), the rest least recently used,
/// a tile in view never given up for another. The page table: PAGE x PAGE entries a level, a tile's at (column, row)
/// mod PAGE in its level's square (the level's squares one above the other), PAGE_APART rows on for each PAGE columns,
/// each (slot, column, row, 1), or zeros; the shader checks the column and row against the tile it wants.
#[derive(Clone, Debug)]
pub struct Slots {
    pub grid: Grid,
    slot_of: HashMap<Key, usize>,
    key_of: Vec<Option<Key>>,
    last_used: Vec<u64>,
    frame: u64,
    page: Vec<[f32; 4]>,
    /// Whether the page table changed since [`Slots::pages`] was last taken.
    pub changed: bool,
    /// How many tiles have been placed.
    pub loads: u64,
}

impl Slots {
    /// An empty atlas of `slots` slots; None if it can't hold level 0 and a tile more.
    pub fn new(grid: Grid, slots: usize) -> Option<Slots> {
        let pinned = usize::try_from(grid.columns * grid.rows).ok()?;
        (grid.levels > 0 && pinned < slots).then(|| Slots {
            grid,
            slot_of: HashMap::new(),
            key_of: vec![None; slots],
            last_used: vec![0; slots],
            frame: 0,
            page: vec![[0.0; 4]; PAGE * PAGE * grid.levels as usize],
            changed: true,
            loads: 0,
        })
    }

    /// Level 0's tiles, which are always in.
    pub fn pinned(&self) -> Vec<Key> {
        (0..self.grid.rows).flat_map(|r| (0..self.grid.columns).map(move |c| (0, r, c))).collect()
    }

    /// How many slots there are.
    pub fn slots(&self) -> usize {
        self.key_of.len()
    }

    /// Whether a tile is in.
    pub fn has(&self, key: &Key) -> bool {
        self.slot_of.contains_key(key)
    }

    /// How many tiles are in.
    pub fn count(&self) -> usize {
        self.slot_of.len()
    }

    /// A new frame, whose view needs these tiles: those in are marked used now, and the page table names them. (One whose
    /// entry a tile PAGE columns on has taken over since is in all the same, so it's never asked for again: flown 60 degrees
    /// round the planet and back, the ground stayed blurred. The code review of 25 December 2026)
    pub fn touch(&mut self, needed: &[Key]) {
        self.frame += 1;
        let within: Vec<(Key, usize)> = needed.iter().filter_map(|key| Some((*key, *self.slot_of.get(key)?))).collect();
        for (_, slot) in &within {
            self.last_used[*slot] = self.frame;
        }
        for (key, slot) in within {
            let [named, .., taken] = self.page[self.entry(key)];
            // (not from one this view needs as well)
            if taken < 0.5 || self.last_used[named as usize] != self.frame {
                self.name(key, slot);
            }
        }
    }

    /// The page table's entry of a tile (its index in [`Slots::pages`]).
    fn entry(&self, key: Key) -> usize {
        let (k, r, c) = key;
        let page = PAGE as i64;
        let row = (r + PAGE_APART as i64 * c.div_euclid(page)).rem_euclid(page);
        (row as usize + PAGE * k as usize) * PAGE + c.rem_euclid(page) as usize
    }

    /// The page table's entry of a tile made its own.
    fn name(&mut self, key: Key, slot: usize) {
        let at = self.entry(key);
        self.page[at] = [slot as f32, key.2 as f32, key.1 as f32, 1.0];
        self.changed = true;
    }

    /// A slot for a new tile: an empty one, else the least recently used tile's (the lowest slot of those used as long
    /// ago) that isn't level 0's or needed, given up. None if every slot is needed.
    fn free_slot(&mut self, needed: &HashSet<Key>) -> Option<usize> {
        if let Some(slot) = self.key_of.iter().position(Option::is_none) {
            return Some(slot);
        }
        let slot = (0..self.key_of.len())
            .filter(|s| self.key_of[*s].is_some_and(|key| key.0 != 0 && !needed.contains(&key)))
            .min_by_key(|s| (self.last_used[*s], *s))?;
        self.evict(slot);
        Some(slot)
    }

    /// A slot given up: its tile out, its page entry cleared if it's still the tile's.
    fn evict(&mut self, slot: usize) {
        let Some(key) = self.key_of[slot].take() else { return };
        let at = self.entry(key);
        let entry = self.page[at];
        if entry[3] > 0.5 && entry[1] as i64 == key.2 && entry[2] as i64 == key.1 {
            self.page[at] = [0.0; 4];
        }
        self.slot_of.remove(&key);
        self.changed = true;
    }

    /// A tile placed in a slot (one freed for it, needed: the tiles the view needs, which aren't given up), its page
    /// entry written: the slot its pixels go to, or None if there's none to spare (or it's in already, or no tile of
    /// the pyramid's). A tile that shares its page entry with another (PAGE apart) takes it over.
    pub fn place(&mut self, key: Key, needed: &HashSet<Key>) -> Option<usize> {
        if self.slot_of.contains_key(&key) || !self.grid.has(key) {
            return None;
        }
        let slot = self.free_slot(needed)?;
        self.name(key, slot);
        self.slot_of.insert(key, slot);
        self.key_of[slot] = Some(key);
        self.last_used[slot] = self.frame;
        self.loads += 1;
        Some(slot)
    }

    /// The page table, PAGE entries a row, PAGE rows a level (level 0's first), and marked taken.
    pub fn pages(&mut self) -> &[[f32; 4]] {
        self.changed = false;
        &self.page
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EARTH: Grid = Grid { tile: 225, columns: 6, rows: 3, levels: 7 };

    #[test]
    fn slots_keep_level_0_and_the_view() {
        let mut slots = Slots::new(EARTH, 20).unwrap();
        let none = HashSet::new();
        for key in slots.pinned() {
            assert!(slots.place(key, &none).is_some());
        }
        let view: Vec<Key> = vec![(3, 10, 20), (3, 10, 21)];
        let needed: HashSet<Key> = view.iter().copied().collect();
        slots.touch(&view);
        assert_eq!(slots.place((3, 10, 20), &needed), Some(18));
        assert_eq!(slots.place((3, 10, 21), &needed), Some(19));
        // Full: a third tile in view finds no slot it may take
        assert_eq!(slots.place((3, 10, 22), &needed), None);
        // Once the view has moved on, the least recently used goes first
        slots.touch(&[(3, 10, 21)]);
        let moved: HashSet<Key> = [(3, 10, 21), (3, 10, 22)].into_iter().collect();
        assert_eq!(slots.place((3, 10, 22), &moved), Some(18));
        assert!(!slots.has(&(3, 10, 20)) && slots.has(&(0, 0, 0)));
        // The page entry is the tile's, at (column, row) mod PAGE in its level's square
        let at = ((10 + PAGE * 3) * PAGE) + 22;
        assert_eq!(slots.pages()[at], [18.0, 22.0, 10.0, 1.0]);
        assert!(!slots.changed);
    }

    #[test]
    fn a_tile_come_back_to_is_found() {
        let (here, there) = ((6, 90, 10), (6, 90 - PAGE_APART as i64, 10 + PAGE as i64));
        // A view of these tiles: the column the entry they share names then, and whether the table changed
        let view = |slots: &mut Slots, keys: &[Key]| {
            slots.touch(keys);
            let needed = keys.iter().copied().collect();
            for key in keys {
                slots.place(*key, &needed);
            }
            let (changed, at) = (slots.changed, slots.entry(here));
            let [_, column, _, taken] = slots.pages()[at];
            ((taken > 0.5).then_some(column as i64), changed)
        };
        let mut slots = Slots::new(EARTH, 20).unwrap();
        assert_eq!(view(&mut slots, &[here]), (Some(here.2), true));
        assert_eq!(view(&mut slots, &[there]), (Some(there.2), true));
        // Both are in: the entry is that of the one in view, with nothing placed again, and stays as it is with the view
        assert_eq!(view(&mut slots, &[here]), (Some(here.2), true));
        assert_eq!(view(&mut slots, &[here]), (Some(here.2), false));
        // Beside a pole both may be in view: it doesn't go to and fro
        assert_eq!(view(&mut slots, &[there, here]), (Some(here.2), false));
        assert_eq!(view(&mut slots, &[there]), (Some(there.2), true));
        assert_eq!(slots.loads, 2);
        // The other one given up meanwhile
        for column in 100..120 {
            view(&mut slots, &[(5, 40, column), there]);
        }
        assert!(!slots.has(&here));
        assert_eq!(view(&mut slots, &[there]), (Some(there.2), false));
    }

    /// A view of 1280 x 720 pixels from so many km over a latitude, looking so many degrees under the horizon to the
    /// north: the tiles it needs
    fn seen_from(latitude: f64, km: f64, look: f64) -> Vec<Key> {
        let ((s, c), (down, ahead)) = (latitude.to_radians().sin_cos(), look.to_radians().sin_cos());
        let (up, north, east) = ([c, 0.0, s], [-s, 0.0, c], [0.0, 1.0, 0.0]);
        let tall = 30.0f64.to_radians().tan();
        let rays = [
            east.map(|x| x * tall * 1280.0 / 720.0),
            [0, 1, 2].map(|i| (north[i] * down + up[i] * ahead) * tall),
            [0, 1, 2].map(|i| north[i] * ahead - up[i] * down),
        ];
        let camera = up.map(|x| x * km / 6371.0);
        view_tiles(&EARTH, camera, up, 1.0, 1.0, 0, &rays, [2.0 / 1280.0, 2.0 / 720.0], 0.5, GRID)
    }

    #[test]
    fn a_pole_is_seen_as_the_rest() {
        const SLOTS: usize = 324;
        let mut most = 0;
        for look in [89.9, 50.0, 25.0] {
            for km in [3000.0, 1000.0, 600.0, 300.0, 150.0, 100.0, 60.0, 30.0, 15.0, 10.0, 5.0, 3.0, 1.0] {
                let finest = |tiles: &[Key]| tiles.last().unwrap().0;
                let elsewhere = finest(&seen_from(0.0, km, look));
                for latitude in [90.0, 89.5, 88.0, 86.0] {
                    let at = format!("{km} km over latitude {latitude}, {look} degrees down");
                    let needed = seen_from(latitude, km, look);
                    // No finer tiles than over the equator from as high up
                    assert!(finest(&needed) <= elsewhere, "{at}: level {}, not {elsewhere}", finest(&needed));
                    most = most.max(needed.len());
                    let tiles = fitting(&EARTH, needed.clone(), SLOTS);
                    if needed.len() <= SLOTS - 18 {
                        assert_eq!(tiles, needed, "{at}");
                    }
                    assert!(tiles.windows(2).all(|w| w[0].0 <= w[1].0), "{at}: coarse levels first");
                    // Every tile goes in and is found in the page table
                    let mut slots = Slots::new(EARTH, SLOTS).unwrap();
                    for key in slots.pinned() {
                        slots.place(key, &HashSet::new());
                    }
                    let wanted: HashSet<Key> = tiles.iter().copied().collect();
                    for key in &tiles {
                        assert!(slots.has(key) || slots.place(*key, &wanted).is_some(), "{at}: no slot for {key:?}");
                    }
                    for key in &tiles {
                        let [_, column, row, taken] = slots.page[slots.entry(*key)];
                        let named = (taken > 0.5).then_some((column as i64, row as i64));
                        assert_eq!(named, Some((key.2, key.1)), "{at}: {key:?} isn't found");
                    }
                    // What had no room is there a level coarser, two at the most
                    let there = |(k, r, c): Key| (0..3).any(|n| wanted.contains(&(k - n, r >> n, c >> n)));
                    assert!(needed.into_iter().all(there), "{at}: ground without its tiles");
                }
            }
        }
        // (the views do ask for more than there's room for)
        assert!(most > SLOTS, "{most}");
    }

    #[test]
    fn handoff_levels() {
        let planet = Handoff { finest_texel: EARTH.finest_texel(), handoff: 2.0 };
        // The cube's cells are 2N / 2^level units, a quarter turn 2N: 90 / 2^level degrees at a face's middle
        let level = handoff_level(1, 1, PI / 4.0, &planet).unwrap();
        let cell = PI / 2.0 / ldexp(1.0, level);
        assert!(cell <= 2.0 * EARTH.finest_texel() && 2.0 * cell > 2.0 * EARTH.finest_texel());
        assert_eq!(handoff_level(1, 1, PI / 4.0, &Handoff { handoff: 0.0, ..planet }), None);
        assert_eq!(handoff_level(1, 1, PI / 4.0, &Handoff { handoff: -1.0, ..planet }), None);
        assert_eq!(handoff_level(30, 1, PI / 4.0, &planet), Some(30));
    }
}
