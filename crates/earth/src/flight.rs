//! What the flight asks of the Earth's tiles (the add-on's sphere.py with 3D tiles): the ground under the drone, the
//! valley level auto scale measures its height over, and the floor that holds it off the ground.
//!
//! Auto scale measures the drone's height alone, over the valley it's in (base_height()): measured to the nearest
//! ground, the drone slowed down for every mountain it came near, and crawled over their tops, where it should skim
//! them fast, slow down only into the valleys, and launch off the slopes like ramps. It doesn't jump, either, as a
//! finer tile's ground comes in or a cliff's edge goes by.
//!
//! The floor (floor_move()) is a height over the ground, the same for a drone of any size: the drone is a point, kept that
//! far off the nearest ground whichever way it lies. It's also the least auto scale measures (least()), so the drone goes
//! on shrinking in step all the way down, till the floor stops it. (The user's, 25 December 2026. Until then the drone
//! stopped shrinking 10 m over the ground and fell the rest at one size, to a floor of its lens clip's reach, which
//! grew with it: a big one beside a wall was pushed off, grew for that, and was pushed further.) Flown into the floor at a
//! slant, what's left of the flight is its part along it, so the drone glides along the ground, up and down slopes and
//! along cliffs.

use crate::geo::{Globe, V3, across, add, dot, length, sub, times};
use crate::tileset::Tileset;
use std::time::Instant;

/// How near the ground the drone may come, meters (on a shape, times the ground's scale): Settings::floor's default, and
/// what least() is with no floor
pub const LEAST: f64 = 1.0;
/// follow_base(): the rings looked down from (shares of the reach), the rays on each and how many a tick, how long the
/// level takes to ease most of the way (seconds, the time constant), and a gap after which a flight starts over
const VALLEY_RINGS: [f64; 3] = [0.25, 0.5, 1.0];
const VALLEY_RAYS: usize = 8;
const VALLEY_PER_TICK: usize = 1;
const BASE_EASE: f64 = 1.0;
const BASE_STALE: f64 = 1.0;
/// floor_move()'s passes at most, and how far within the floor counts as on it (a share of it: float64's rounding)
const FLOOR_PASSES: usize = 4;
const FLOOR_TOLERANCE: f64 = 1e-6;
/// A pass's step at most, as many times as far as the ground it found is too near: out of a crease some 12 degrees wide.
/// Planes nearer to facing each other than that meet far off (off_planes())
const FLOOR_STEP: f64 = 10.0;
/// The share of the nearest ground's distance that finer tiles may have moved it by since it was measured
const FLOOR_SLACK: f64 = 0.1;
/// floor_move() looks for the nearest ground again only once the drone may be within this many floors of it
const FLOOR_CLEAR: f64 = 2.0;
/// surface_distance() searches again once the point has moved this share of the distance, or after this many seconds
const NEAREST_MOVE: f64 = 0.05;
const NEAREST_AGE: f64 = 0.1;
/// The flight's measure of the drone's distance to the ground is taken while it's no older than this (seconds)
pub const NEAREST_FRESH: f64 = 0.5;
/// How near the last search's point a point is the same place, as a share of its height over the ground
const GROUND_SAME: f64 = 1.0e-6;

/// The Earth's settings a map carries (the add-on's sphere settings): the lowest valley level, meters over the
/// ellipsoid (the Dead Sea's shore); how far around the drone the valley level is looked for, as a share of its height
/// over the lowest (0: the lowest everywhere); and the floor, how near the ground the drone may come, meters (on a shape,
/// times the ground's scale; 0: none)
#[derive(Debug, Clone, Copy)]
pub struct Settings {
    pub base: f64,
    pub valley: f64,
    pub floor: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { base: -430.0, valley: 2.0, floor: LEAST }
    }
}

/// surface_distance()'s last search: when, from where, how far, and the nearest point found
#[derive(Debug, Clone, Copy)]
struct Nearest {
    made: f64,
    point: V3,
    distance: f64,
    contact: Option<V3>,
}

/// follow_base()'s state: the valley level, the level it eases toward (meters over the ellipsoid), the lowest ground
/// of the round of points so far, the round's next point, and the tick's time
#[derive(Debug, Clone, Copy)]
struct Base {
    base: f64,
    target: f64,
    round_low: Option<f64>,
    index: usize,
    at: f64,
}

pub struct Ground {
    pub settings: Settings,
    /// The tileset's
    globe: Globe,
    started: Instant,
    nearest: Option<Nearest>,
    base: Option<Base>,
    /// ground_height()'s last search: the selection and the tiles' changes it was made in, the point, and the way down
    /// to the ground
    last: Option<((i64, u64), V3, Option<f64>)>,
}

/// The shortest move x with normals[i] . x >= bounds[i] for every i (normals unit): the nearest place off a few
/// planes at once. The constraints it rests on are a subset (at most 3 in 3D), where x is a combination of their
/// normals with no negative weight: tried in turn, the shortest that keeps every constraint.
pub fn off_planes(normals: &[V3], bounds: &[f64]) -> V3 {
    if bounds.iter().all(|b| *b <= 0.0) {
        return [0.0; 3];
    }
    let count = bounds.len();
    let most = bounds.iter().fold(0.0f64, |m, b| m.max(b.abs()));
    let keeps = |x: V3| (0..count).all(|i| dot(normals[i], x) >= bounds[i] - FLOOR_TOLERANCE * most);
    let mut subsets: Vec<Vec<usize>> = Vec::new();
    for a in 0..count {
        subsets.push(vec![a]);
    }
    for a in 0..count {
        for b in a + 1..count {
            subsets.push(vec![a, b]);
        }
    }
    for a in 0..count {
        for b in a + 1..count {
            for c in b + 1..count {
                subsets.push(vec![a, b, c]);
            }
        }
    }
    let mut best: Option<V3> = None;
    let mut size = 1;
    for subset in &subsets {
        if subset.len() > size {
            if best.is_some() {
                break;
            }
            size = subset.len();
        }
        let k = subset.len();
        // N N^T w = b, by elimination
        let mut m = [[0.0f64; 4]; 3];
        for i in 0..k {
            for j in 0..k {
                m[i][j] = dot(normals[subset[i]], normals[subset[j]]);
            }
            m[i][k] = bounds[subset[i]];
        }
        let mut singular = false;
        for col in 0..k {
            let pivot = (col..k).max_by(|a, b| m[*a][col].abs().total_cmp(&m[*b][col].abs())).unwrap_or(col);
            if m[pivot][col].abs() < 1e-12 {
                singular = true;
                break;
            }
            m.swap(col, pivot);
            for row in 0..k {
                if row != col {
                    let f = m[row][col] / m[col][col];
                    for j in col..=k {
                        m[row][j] -= f * m[col][j];
                    }
                }
            }
        }
        if singular {
            continue;
        }
        let weights: Vec<f64> = (0..k).map(|i| m[i][k] / m[i][i]).collect();
        if weights.iter().any(|w| *w < 0.0) {
            continue;
        }
        let mut x = [0.0; 3];
        for i in 0..k {
            x = add(x, times(normals[subset[i]], weights[i]));
        }
        if keeps(x) && best.is_none_or(|b| dot(x, x) < dot(b, b)) {
            best = Some(x);
        }
    }
    // No subset keeps them all (planes facing each other across a gap narrower than the floor): out of the last one
    best.unwrap_or_else(|| times(normals[count - 1], bounds[count - 1]))
}

/// A floor_move() pass's next move: off all the planes, the last of which the move `before` leaves `depth` to go, or off
/// that one alone from there if that's further than FLOOR_STEP. Between two walls nearer together than the floor, a hair
/// off facing each other, the place off both is where their planes meet: a drone put under a town was thrown 955 km
/// (24 December 2026).
fn next_move(normals: &[V3], bounds: &[f64], before: V3, depth: f64) -> V3 {
    let next = off_planes(normals, bounds);
    match normals.last() {
        Some(out) if length(sub(next, before)) > FLOOR_STEP * depth => add(before, times(*out, depth)),
        _ => next,
    }
}

impl Ground {
    pub fn new(settings: Settings, globe: Globe) -> Ground {
        Ground { settings, globe, started: Instant::now(), nearest: None, base: None, last: None }
    }

    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    /// How far a point (ECEF meters) is above the ground of the tiles selected last, straight down (meters; negative
    /// under it), or None where no tile is loaded under it
    pub fn ground_height(&mut self, tiles: &mut Tileset, point: V3) -> Option<f64> {
        let state = (tiles.latest()?.number, tiles.loaded);
        // The same place as last time, to a rounding: a step asks several times from the same place
        if let Some((kept, at, Some(t))) = self.last
            && kept == state
            && length(sub(point, at)) < GROUND_SAME * t.abs()
        {
            return Some(t);
        }
        let down = times(self.globe.up_and_height(point).0, -1.0);
        let within = self.globe.plumb(point);
        let t = tiles
            .ground(point, down, within)
            // In a hole (a tile not in yet): the ground of the tile standing in for it, which is what's drawn there
            .or_else(|| tiles.hole_ground(point, down, within))
            // Off the selection's ground (flown off it since): the finest tile loaded there. None, and auto scale
            // measured to sea level, kilometers below the Alps' ground.
            .or_else(|| tiles.loaded_ground(point, down, within, None));
        self.last = Some((state, point, t));
        t
    }

    /// How far a point is from the nearest point of the ground of the tiles selected last (meters): no further than
    /// the ground straight down (ground_height()), negative under it, None where no tile is under it. What the floor,
    /// the Altitude readout and the ground the tiles select around the drone measure: straight down, the ground jumps
    /// at every cliff's edge. The search is made again only once the point has moved NEAREST_MOVE of the distance or
    /// NEAREST_AGE seconds have passed; until then, the distance is to the nearest point found last (a second-order
    /// error: exact while it stays the nearest), never more than straight down.
    pub fn surface_distance(&mut self, tiles: &mut Tileset, point: V3) -> Option<f64> {
        let ground = self.ground_height(tiles, point)?;
        if ground <= 0.0 {
            return Some(ground);
        }
        let now = self.now();
        if let Some(last) = self.nearest
            && now - last.made < NEAREST_AGE
            && length(sub(point, last.point)) < NEAREST_MOVE * last.distance
        {
            return Some(last.contact.map_or(ground, |c| ground.min(length(sub(point, c)))));
        }
        // No further than the nearest point found last, if it's still there: beside a cliff, high over the valley
        // floor, the search within the distance straight down measured thousands of triangles
        let mut found = None;
        if let Some(contact) = self.nearest.and_then(|n| n.contact) {
            found = tiles.nearest_ground(point, length(sub(point, contact)) * (1.0 + 1e-9));
        }
        if found.is_none() {
            found = tiles.nearest_ground(point, ground);
        }
        let d = found.map_or(ground, |f| f.0.min(ground));
        self.nearest = Some(Nearest { made: now, point, distance: d, contact: found.map(|f| f.1) });
        Some(d)
    }

    /// How far a point the drone isn't at is from the ground (meters): from the nearest of it, or with by_surface off, or no
    /// tile under it, over the valley level; 0 under it. What's been measured where the drone is stays
    pub fn look(&mut self, tiles: &mut Tileset, point: V3, by_surface: bool) -> f64 {
        let kept = (self.nearest, self.last);
        let far = if by_surface { self.surface_distance(tiles, point) } else { None };
        (self.nearest, self.last) = kept;
        far.unwrap_or_else(|| self.over_base(point)).max(0.0)
    }

    /// How far the ground is from a point at least (meters), by the nearest ground measured last if it's fresh: its
    /// distance less how far the point is from where it was measured. None with no fresh measure. A step shorter than
    /// this can't reach the ground (what crossing()'s step along the tiles is spared).
    pub fn clear_of(&self, point: V3) -> Option<f64> {
        self.nearest.filter(|n| self.now() - n.made < NEAREST_FRESH).map(|n| n.distance - length(sub(point, n.point)))
    }

    /// The flight's last measure of the drone's distance to the ground (meters), if it's fresh
    pub fn measured(&self) -> Option<f64> {
        self.nearest.filter(|n| self.now() - n.made < NEAREST_FRESH).map(|n| n.distance)
    }

    /// The valley level auto scale measures the drone's height over, meters over the ellipsoid: the lowest until the
    /// drone has flown
    pub fn base(&self) -> f64 {
        self.base.map_or(self.settings.base, |b| b.base)
    }

    /// The lowest valley level there is where a point is, meters over sea level: the setting's, at the ground's scale there
    fn lowest(&self, point: V3) -> f64 {
        self.settings.base * self.globe.scale(point)
    }

    /// The least height auto scale measures where a point is, meters: the floor, so the drone's size is in step with its
    /// distance till it's there, and a dive ends as near the buildings wherever it's made. With no floor, LEAST's (the
    /// ground is reached there, and the drone would shrink to nothing).
    pub fn least(&self, point: V3) -> f64 {
        let floor = self.settings.floor;
        (if floor > 0.0 { floor } else { LEAST }) * self.globe.scale(point)
    }

    /// How far a point is over the valley level (meters; negative under it)
    fn over_base(&self, point: V3) -> f64 {
        self.globe.up_and_height(point).1 - self.base.map_or_else(|| self.lowest(point), |b| b.base)
    }

    /// How far a point is over the valley level, at least least(): the height auto scale measures
    pub fn base_height(&self, point: V3) -> f64 {
        self.over_base(point).max(self.least(point))
    }

    /// The lowest ground (meters over the ellipsoid) of the loaded tiles straight down from points around point, on
    /// rings out to reach meters across the planet's surface (samples: which of them, numbered ring by ring), or None
    /// where none's loaded. The finest tile loaded at each, in view or not: behind the drone, the valley it came from
    /// is still loaded.
    fn valley_ground(
        &self,
        tiles: &mut Tileset,
        point: V3,
        reach: f64,
        samples: std::ops::Range<usize>,
    ) -> Option<f64> {
        let up = self.globe.up_and_height(point).0;
        let (side, other) = across(up);
        let among = tiles.loaded_around(point, VALLEY_RINGS[VALLEY_RINGS.len() - 1] * reach);
        let mut lowest: Option<f64> = None;
        for sample in samples {
            let (ring, k) = (sample / VALLEY_RAYS, sample % VALLEY_RAYS);
            let angle = (k as f64 + 0.5 * (ring % 2) as f64) * std::f64::consts::TAU / VALLEY_RAYS as f64;
            let out = VALLEY_RINGS[ring] * reach;
            let q = add(point, add(times(side, out * angle.cos()), times(other, out * angle.sin())));
            let (up_q, h_q) = self.globe.up_and_height(q);
            if let Some(t) = tiles.loaded_ground(q, times(up_q, -1.0), self.globe.plumb(q), Some(&among)) {
                let h = h_q - t;
                lowest = Some(lowest.map_or(h, |l: f64| l.min(h)));
            }
        }
        lowest
    }

    /// Once a tick, the valley level under a drone camera at point: the lowest ground around it, within the valley
    /// setting's share of its height over the lowest level, never under that nor over the ground straight below the
    /// drone. On a ridge that takes in the valleys beside it, so the drone's height is over the valley, not the
    /// ridge, and over a city it's the streets' level. Looked for at a point a tick, a round of them giving the level
    /// to ease toward over BASE_EASE seconds, so a lower valley come into reach grows the drone smoothly; dropped to
    /// the ground straight below at once, though, so flown off an edge whose lower ground wasn't in reach yet, the
    /// drone isn't measured as under the valley level and shrunk to least().
    pub fn follow_base(&mut self, tiles: &mut Tileset, point: V3) {
        let lowest = self.lowest(point);
        let share = self.settings.valley;
        let now = self.now();
        if share <= 0.0 || !tiles.has_tiles() {
            self.base = Some(Base { base: lowest, target: lowest, round_low: None, index: 0, at: now });
            return;
        }
        let altitude = self.globe.up_and_height(point).1;
        let below = self.ground_height(tiles, point).map(|ground| altitude - ground);
        let reach = share * (altitude - lowest).max(self.least(point));
        let count = VALLEY_RINGS.len() * VALLEY_RAYS;
        let least = |a: Option<f64>, b: Option<f64>| match (a, b) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let Some(kept) = self.base.filter(|k| now - k.at <= BASE_STALE) else {
            // A flight starting, or one long after the last: the level where the drone is now, all at once, not eased
            // from where it was
            let found = self.valley_ground(tiles, point, reach, 0..count);
            let level = least(found, below).map_or(lowest, |low| lowest.max(low));
            self.base = Some(Base { base: level, target: level, round_low: None, index: 0, at: now });
            return;
        };
        let Base { mut base, mut target, mut round_low, mut index, at } = kept;
        let found = self.valley_ground(tiles, point, reach, index..(index + VALLEY_PER_TICK).min(count));
        round_low = least(round_low, found);
        index += VALLEY_PER_TICK;
        if index >= count {
            if let Some(low) = least(round_low, below) {
                target = lowest.max(low);
            }
            (round_low, index) = (None, 0);
        }
        base += (target - base) * (1.0 - (-(now - at) / BASE_EASE).exp());
        if let Some(below) = below {
            base = base.min(lowest.max(below));
        }
        self.base = Some(Base { base, target, round_low, index, at: now });
    }

    /// The floor over the tiles' ground for a drone at point, whatever its size (meters; 0: none)
    pub fn floor_of(&self, point: V3) -> f64 {
        if self.settings.floor > 0.0 { self.least(point) } else { 0.0 }
    }

    /// The move (meters) that takes a drone camera at point out of the floor over the tiles' ground, or None if it
    /// isn't in it. The least move out. Each pass finds the ground's nearest point and holds the drone a floor off the
    /// plane through it, square to the way out (from under the ground, the way out through that point; straight up
    /// where none is drawn near), and the move is to the nearest place off all the passes' planes at once
    /// (next_move()). In a crease, out of one slope is into the other: pushed out of one at a time, the drone shook.
    pub fn floor_move(&mut self, tiles: &mut Tileset, end: V3) -> Option<V3> {
        let floor = self.floor_of(end);
        if floor <= 0.0 || tiles.latest().is_none() {
            return None;
        }
        // The planes, as n.move >= b for the move from end (meters, small: no cancellation against the planet's
        // radius)
        let (mut normals, mut bounds): (Vec<V3>, Vec<f64>) = (Vec::new(), Vec::new());
        let mut movement = [0.0; 3];
        let mut contact = None;
        for _ in 0..FLOOR_PASSES {
            let point = add(end, movement);
            let Some(ground) = self.ground_height(tiles, point) else { break };
            let up = self.globe.up_and_height(point).0;
            let (out, depth, nearest);
            if ground >= 0.0 {
                // Far over it by the nearest ground measured last, it isn't searched for again until the drone may be
                // within FLOOR_CLEAR floors of it, or NEAREST_FRESH s on
                let now = self.now();
                let clear = |last: &Nearest, floors: f64| {
                    (1.0 - FLOOR_SLACK) * last.distance - length(sub(point, last.point)) > floors * floor
                };
                if ground > floor
                    && let Some(last) = &self.nearest
                    && now - last.made < NEAREST_FRESH
                    && clear(last, FLOOR_CLEAR)
                {
                    break;
                }
                // Nothing's within the floor if the nearest ground found last was further than the floor and the way
                // flown since, with FLOOR_SLACK of it for finer tiles come in since
                if ground > floor {
                    self.surface_distance(tiles, point);
                }
                if ground > floor
                    && let Some(last) = &self.nearest
                    && clear(last, 1.0)
                {
                    break;
                }
                // The nearest ground can be beside it (a slope, a cliff), no further than straight down
                let found = tiles.nearest_ground(point, ground.min(floor));
                let d = found.map_or(ground.min(floor), |f| f.0);
                if d >= floor * (1.0 - FLOOR_TOLERANCE) {
                    break;
                }
                nearest = found.map(|f| f.1);
                out = match nearest {
                    Some(q) if d > 0.0 => times(sub(point, q), 1.0 / d),
                    _ => up,
                };
                depth = floor - d;
            } else {
                let found = tiles.nearest_ground(point, -ground);
                let d = found.map_or(-ground, |f| f.0);
                nearest = found.map(|f| f.1);
                out = match nearest {
                    Some(q) if d > 0.0 => times(sub(q, point), 1.0 / d),
                    _ => up,
                };
                depth = floor + d;
            }
            // Off the plane by the floor: out . (end + move - point) >= depth
            normals.push(out);
            bounds.push(depth + dot(out, movement));
            movement = next_move(&normals, &bounds, movement, depth);
            contact = nearest;
        }
        // Still under the ground after all that (a finer tile come in over the drone, whose nearest way out was through its
        // edge's skirt or a wall, into the ground beside it): straight up. (Under a bridge there's ground below, so it
        // isn't under any: ground_height().) On a shape alone till 27 December 2026: on the globe it stayed there
        if !bounds.is_empty() {
            let mut under = |movement: V3| {
                let point = add(end, movement);
                let ground = self.ground_height(tiles, point).filter(|ground| *ground < 0.0)?;
                Some(times(self.globe.up_and_height(point).0, floor - ground))
            };
            if under(movement).is_some() {
                (movement, contact) = ([0.0; 3], None);
                for _ in 0..FLOOR_PASSES {
                    let Some(up) = under(movement) else { break };
                    movement = add(movement, up);
                }
            }
        }
        if movement == [0.0; 3] {
            return None;
        }
        if contact.is_some() {
            // The next measure of the ground from the point the floor holds the drone off, so the two agree
            self.nearest = Some(Nearest { made: self.now(), point: add(end, movement), distance: floor, contact });
        }
        Some(movement)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::{ecef, unit};

    /// Auto scale measures down to the floor and no lower: a drone went on at one size from 10 m over the ground down, with
    /// its floor nearer than that (the user, 25 December 2026: "i stop scaling for half a second before bumping into the
    /// ground as i approach"). Without a floor, down to a meter.
    #[test]
    fn in_step_down_to_the_floor() {
        for (floor, least) in [(LEAST, 1.0), (3.0, 3.0), (0.0, 1.0)] {
            let ground = Ground::new(Settings { floor, ..Settings::default() }, Globe::Ellipsoid);
            let over = |h: f64| ground.base_height(ecef(0.7, 0.2, -430.0 + h));
            for h in [500.0, 9.0, 4.0, 3.0, 2.0, 1.0, 0.4, -3.0f64] {
                assert!(
                    (over(h) - h.max(least)).abs() < 1e-6,
                    "{h} m over the lowest, a floor of {floor}: {}",
                    over(h)
                );
            }
            assert_eq!(ground.floor_of(ecef(0.7, 0.2, 9000.0)), floor);
        }
    }

    #[test]
    fn planes() {
        // Out of one plane: straight along its normal
        let x = off_planes(&[[0.0, 0.0, 1.0]], &[2.0]);
        assert!((x[2] - 2.0).abs() < 1e-12 && x[0] == 0.0);
        // A crease of two slopes at right angles: out of both at once
        let s = 0.5f64.sqrt();
        let x = off_planes(&[[s, 0.0, s], [-s, 0.0, s]], &[1.0, 1.0]);
        assert!(x[0].abs() < 1e-12 && (x[2] - 2.0f64.sqrt()).abs() < 1e-12);
        // One already kept: only the other counts
        let x = off_planes(&[[0.0, 0.0, 1.0], [1.0, 0.0, 0.0]], &[1.0, -5.0]);
        assert!((x[2] - 1.0).abs() < 1e-12 && x[0].abs() < 1e-12);
        assert_eq!(off_planes(&[[0.0, 0.0, 1.0]], &[-1.0]), [0.0; 3]);
    }

    /// Between two walls nearer together than the floor the drone stays there, wherever their planes meet
    #[test]
    fn between_two_walls() {
        // 5 m from one, moved off it by a floor of 29 into the other, whose plane leans up or down by a thousandth
        let floor = 29.0;
        for lean in [1e-3, -1e-3, 1e-6, 0.0] {
            let other = unit([-1.0, 0.0, lean]);
            let first = next_move(&[[1.0, 0.0, 0.0]], &[floor - 5.0], [0.0; 3], floor - 5.0);
            assert_eq!(first, [floor - 5.0, 0.0, 0.0]);
            let depth = floor + 10.0;
            let normals = [[1.0, 0.0, 0.0], other];
            let next = next_move(&normals, &[floor - 5.0, depth + dot(other, first)], first, depth);
            assert!(length(next) < 3.0 * floor, "{lean}: moved {next:?}");
        }
        // A crease's two slopes, 30 degrees between them: off both at once, still
        let (s, c) = 15f64.to_radians().sin_cos();
        let slopes = [[c, 0.0, s], [-c, 0.0, s]];
        let first = times(slopes[0], 1.0);
        let next = next_move(&slopes, &[1.0, 1.0], first, 1.0 - dot(slopes[1], first));
        assert!(length(sub(next, [0.0, 0.0, 1.0 / s])) < 1e-12, "{next:?}");
    }
}
