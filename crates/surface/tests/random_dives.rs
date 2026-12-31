//! Random short dives over odd shapes (the whole code's review of 25 December 2026, change A): each seed makes a shape
//! (known ones, sheets, fans, prisms and lumps of boxes with faces missing, some of them stretched and shaken), a flat
//! or a smooth map on it (of cells; every tenth of a rule's tiles, Penrose's or Darb-i Imam's; every tenth of faces up to
//! 100 times as long as others), and a start over one of its corners, its sides or its faces' insides, up to 130 levels
//! down; then a drone goes 20 frames up, down and sideways over it as a host flies it, and after every frame:
//!
//! - the world's loops and recenters have kept the drone over the same point of the surface;
//! - the point below is on the surface where it's said to be, and no other point round there is nearer to the drone,
//!   by a search of its own ([`Plain`]) that knows nothing of the engine's;
//! - every level drawn holds the ground it's needed for, and random bars of it, their places worked out exactly, are in
//!   its mesh.
//!
//! `DIVES="600 on from 100"` makes 600 dives from seed 100 on (200 from 0 on without it), and a failed one says its
//! seed. What isn't looked at, for a fault known, says so and names it in TODO.md.

mod common;

use common::odd::{map, ruled, uneven, unlike_shape};
use common::plain::{FINE, Plain, Spot, add, dot, edged, exact, times, whole};
use common::{Dice, Gap, Joined, V3, cells, each_seed, length, less, made};
use dashu::integer::IBig;
use eternal_return_engine::below::below;
use eternal_return_engine::chart::Chart;
use eternal_return_engine::tick::OWN_TILES;
use eternal_return_surface::floor::Look;
use eternal_return_surface::flown::{Ask, Flown};
use eternal_return_surface::laid::Laid;
use eternal_return_surface::{Surface, world_text};
use std::collections::BTreeMap;
use std::sync::Arc;

/// No place of a rule's level is further than so many of its tiles' lengths from a bar
const A_BAR: f64 = 1.4;

/// 0..1, half the time a multiple of a quarter
fn part(dice: &mut Dice) -> f64 {
    if dice.roll() < 0.5 { dice.below(5) as f64 / 4.0 } else { dice.roll() }
}

/// A narrow gap's map, and a start inside it: over either wall, so many levels down, the walls so many cells apart there
fn gap(dice: &mut Dice) -> (String, Surface, Begin) {
    let joined = [Joined::Wedge, Joined::Bottle, Joined::Case][dice.below(3)];
    let (smooth, triangles) = (dice.roll() < 0.4, dice.roll() < 0.4);
    let depth = [2, 3, 5, 8, 14, 20, 27, 33, 60, 130][dice.below(if smooth { 7 } else { 10 })];
    let wide = [1.5, 3.0, 8.0, 20.0][dice.below(4)];
    let gap = Gap { joined, smooth, triangles, rule: None, depth, wide };
    let (right, uv) = (dice.below(2) == 1, [0.3 + 0.1 * dice.roll(), 0.25 + 0.35 * dice.roll()]);
    let (map, face, uv) = gap.made(right, uv);
    let text = map.text.clone();
    let (sides, chart) = (if triangles { 3 } else { 4 }, if smooth { "smooth" } else { "flat" });
    let name = format!("{joined:?} {wide} cells wide of {sides} sides, {chart}");
    (name, map, (text, face, uv, format!("inside, {depth} down")))
}

/// A rule's tiles (Penrose's, Darb-i Imam's) on a closed shape with uneven corners, thin walls and narrow gaps
fn tiled(dice: &mut Dice) -> (String, Surface) {
    let rule = if dice.roll() < 0.6 { "penrose" } else { "darb_imam" };
    let triangles = rule != "penrose" && dice.roll() < 0.7;
    let (name, mesh) = uneven(dice, triangles);
    let chart = match (dice.roll() < 0.3, triangles) {
        (true, _) => "bilinear",
        (_, true) => "loop",
        _ => "catmull_clark",
    };
    (format!("{name}, {chart} {rule}"), made(ruled(&mesh, chart, "0 0 0 0 0", rule)))
}

/// A map of faces up to 100 times as long as others, in one mesh
fn unlike(dice: &mut Dice) -> (String, Surface) {
    let ratio = 100f64.powf(dice.roll());
    let (_, name, mesh) = unlike_shape(dice, ratio);
    let chart = if dice.roll() < 0.6 { "bilinear" } else { "catmull_clark" };
    (format!("{name}, {ratio:.0} to 1, {chart}"), made(cells(&mesh, chart, "0 0 0 0 0", 2)))
}

/// Where a dive begins ([`start`])
type Begin = (String, usize, [f64; 2], String);

/// What of the floor is to be seen, few levels of it: they're all built at every frame
fn look(dice: &mut Dice) -> Look {
    Look {
        focal: 20.0,
        half_width: 0.05,
        outline: 0.2,
        radius: [2.0, 4.0, 8.0][dice.below(3)],
        min_bar_px: [2.0, 4.0, 8.0][dice.below(3)],
        fade: vec![1.5, 3.0],
    }
}

/// A drone over a map, and what a host keeps of it from frame to frame
struct Host {
    map: Arc<Surface>,
    flown: Flown,
    text: String,
    at: V3,
    look: Look,
    view: f64,
    now: f64,
    first: bool,
    levels: BTreeMap<i64, Laid>,
    places: Vec<(i64, V3, f64)>,
    /// Whether it's in a [`gap`]
    gap: bool,
}

impl Host {
    fn depth(&self) -> i64 {
        self.text.split(' ').next().unwrap().parse().unwrap()
    }

    fn height(&mut self) -> Result<f64, String> {
        Ok(length(self.flown.way_down(&self.text, self.at)?))
    }

    /// The world looped and recentered till the drone is 0.5 to 1 high, as a host does
    fn looped(&mut self) -> Result<(), String> {
        let k = self.map.k as f64;
        for _ in 0..2000 {
            let height = self.height()?;
            if !height.is_finite() {
                return Err(format!("a height of {height}"));
            }
            if height < 1.0 / k {
                let text = self.flown.dived(&self.text, 1)?;
                self.moved(text, [0.0; 3], k)?;
            } else if height >= 1.0 && self.depth() > 0 {
                let (text, step) = self.flown.climbed(&self.text, 1, self.at)?;
                self.moved(text, step, 1.0 / k)?;
            } else {
                break;
            }
        }
        if let Some((text, step)) = self.flown.recentered(&self.text, self.at)? {
            self.moved(text, step, 1.0)?;
        }
        Ok(())
    }

    /// Another world taken: the drone over the same point of the surface, as high
    fn moved(&mut self, text: String, step: V3, grow: f64) -> Result<(), String> {
        let (_, was) = self.flown.world(&self.text)?;
        let (_, world) = self.flown.world(&text)?;
        let height = grow * self.height()?;
        let at = times(less(self.at, step), grow);
        let chart = self.map.chart();
        let say = |e| format!("{e:?}");
        let foot =
            self.map.asked(|| below(&self.map.mesh, &chart, &self.map.search, &was, self.at, None)).map_err(say)?;
        // (as exactly as check() has it told, before and after)
        let (spot, m) = exact(&was, &foot, FINE);
        let room = 2.0 * grow * self.room(&Plain { map: &self.map, world: &was, m, edged: edged(&self.map) }, &spot);
        let ((f, i, j), m) = exact(&was, &foot, 60);
        let place = self.map.asked(|| world.offset_at(&chart, f, &i, &j, &m)).map_err(say)?;
        let want = times(less(foot.foot, step), grow);
        let (off, far) = (length(less(place, want)), length(want) + length(times(step, grow)) + length(less(at, want)));
        let from = std::mem::replace(&mut self.text, text);
        self.at = at;
        if !(off <= self.sure() * 10.0 * far + room) {
            return Err(format!("moved from {from}: the point below {off} off, {far} away"));
        }
        let now = self.height()?;
        // (lower is another fold as good as no nearer before, or what the last foot held it to)
        if now / height > 1.06 {
            return Err(format!("moved from {from}: {now} high for {height}"));
        }
        Ok(())
    }

    /// A frame: what's drawn of the floor brought up to where the drone is, all of it built at once
    fn tick(&mut self) -> Result<(), String> {
        self.now += 1.0 / 60.0;
        let ask = Ask {
            text: &self.text,
            camera: self.at,
            view: self.view,
            window: 1.25,
            cells: 4.0,
            look: Some(&self.look),
            now: self.now,
            first: self.first,
            workers: false,
            budget: 60.0,
        };
        self.first = false;
        let tick = self.flown.tick(&ask)?;
        let drawn = tick.levels.unwrap();
        for d in drawn.freed {
            self.levels.remove(&d);
        }
        for (d, _, laid) in drawn.written {
            match laid {
                Some(laid) => self.levels.insert(d, laid),
                None => self.levels.remove(&d),
            };
        }
        self.places = drawn.places;
        Ok(())
    }

    /// What has to hold after every frame (the file's head)
    fn check(&mut self, dice: &mut Dice) -> Result<(), String> {
        let map = self.map.clone();
        let (depth, world) = self.flown.world(&self.text)?;
        let chart = map.chart();
        let height = self.height()?;
        let found =
            map.asked(|| below(&map.mesh, &chart, &map.search, &world, self.at, None)).map_err(|e| format!("{e:?}"))?;
        // The point below is where it's said to be
        let (spot, m) = exact(&world, &found, FINE);
        let plain = Plain { map: &map, world: &world, m, edged: edged(&map) };
        let off = length(less(plain.place(&spot), found.foot));
        if !(off <= self.sure() * (height + length(found.foot)) + self.room(&plain, &spot)) {
            return Err(format!("OFF the point below is {off} off the surface, {height} down"));
        }
        let own = length(less(found.foot, self.at));
        // ... and the nearest there is, on any face where that's soon looked at, or it's a gap
        let bases = if depth <= 5 || self.gap { plain.all(&spot, self.at) } else { plain.round(&spot) };
        let (nearest, there) = plain.nearest(self.at, &spot, &bases);
        if own > nearest * 1.003 + 1e-9 {
            return Err(format!(
                "FAR {own} down (x{:.3}) on face {} at {:?}, {nearest} on {}",
                own / nearest,
                spot.0,
                found.d,
                there.0
            ));
        }
        if height > own.max(nearest) * 1.055 + 1e-9 || height < nearest * 0.99 - 1e-9 {
            return Err(format!("FLOWN {height} down, {own} come to fresh, {nearest} at the nearest"));
        }
        // The levels: what's to be seen of each is there
        let k = map.k as f64;
        let sight = 1.25 * self.view;
        // (they're round the frames' own foot, which between two walls as near as each other may be on the other one)
        let foot = add(self.at, self.flown.way_down(&self.text, self.at)?);
        let drawn: Vec<(i64, V3, f64)> = self.places.clone();
        let rule = map.rule_floor.as_ref().map(|floor| floor.rule);
        for (d, middle, scale) in drawn {
            let cells = rule.map_or(k.powf((depth - d) as f64), |rule| rule.shrink_float(d, depth));
            let tile = plain.tile(&spot, cells);
            let window = scale * self.flown.levels.window(d).ok_or("a level placed and not drawn")?;
            // (a level's tiles are measured by the whole map's: on a stretched face they may be a few times these; and by
            // a corner of many faces they get smaller on the way out, so that it goes less far: Measured::across())
            let reach = sight.min(self.look.radius * plain.across(&spot, cells).min(2.0 * map.rho * cells));
            let away = length(less(middle, foot));
            if away + 0.4 * reach.min(window) > window || window < 0.15 * reach {
                return Err(format!(
                    "SHORT level {d} (tiles {tile:.3}) holds {window:.3} of {reach:.3}, {away:.3} away"
                ));
            }
            let reach = 0.98 * window;
            let near: Vec<&Spot> = bases.iter().filter(|b| length(less(plain.place(b), middle)) <= reach).collect();
            for _ in 0..if near.is_empty() { 0 } else { 4 } {
                let base = near[dice.below(near.len())];
                let steps = plain.steps(base);
                let (r, turn) = (reach * dice.roll(), dice.roll() * std::f64::consts::TAU);
                let to = |x: f64, step: f64| whole(x * r / step * (FINE as f64).exp2());
                let spot =
                    plain.clipped((base.0, &base.1 + to(turn.cos(), steps[0]), &base.2 + to(turn.sin(), steps[1])));
                if rule.is_some() {
                    // (where a rule's tiles come is its own to say: no place of what's drawn is a tile's length from a
                    // bar of it)
                    let q = plain.place(&spot);
                    if !plain.inside(&spot) || length(less(q, middle)) > 0.9 * window {
                        continue;
                    }
                    let long = plain.long(&spot, cells);
                    // (one that near may be past the window all the same, and isn't drawn then: over a tile wider than
                    // that there may be none at all. 30 December 2026's seed 200036288)
                    if length(less(q, middle)) + A_BAR * long > window {
                        continue;
                    }
                    let near =
                        self.levels.get(&d).map_or(f64::INFINITY, |laid| nearest_polygon(laid, middle, scale, q));
                    if !(near <= A_BAR * long) {
                        return Err(format!(
                            "BARE level {d} (tiles {long:.3}, height {height:.3}, window {window:.3}): no bar nearer than {near:.3} to a point on face {}, {:.3} from the foot on {}",
                            spot.0,
                            length(less(q, found.foot)),
                            found.face
                        ));
                    }
                    continue;
                }
                let Some((q, bar)) = self.bar_at(&plain, &spot, d, dice) else { continue };
                // (a bar that comes into the window by no more than a 25th of it may be left out: bars.rs's IN_WINDOW)
                if length(less(q, middle)) > 0.95 * window {
                    continue;
                }
                let near = self.levels.get(&d).map_or(f64::INFINITY, |laid| nearest_polygon(laid, middle, scale, q));
                let away = length(less(q, self.at));
                // (where the cells are far smaller than under the drone, only as far off as theirs are seen)
                let long = plain.long(&spot, cells);
                let round = OWN_TILES * self.look.radius * long;
                let wide = self.look.focal * 2.0 * self.look.half_width / self.look.min_bar_px * long;
                if length(less(q, foot)) > 0.95 * round || away > 0.95 * wide.max(round) {
                    continue;
                }
                if !(near <= 0.04 * away + 0.01 * tile) {
                    return Err(format!(
                        "BAR level {d} (tiles {tile:.3}, height {height:.3}, reach {reach:.3}): a bar on face {} {:.3} from the foot on {}, {bar:?} isn't there: {near} off",
                        spot.0,
                        length(less(q, found.foot)),
                        found.face
                    ));
                }
            }
        }
        Ok(())
    }

    /// How exactly the point below is told, a share of how far things are
    fn sure(&self) -> f64 {
        match self.map.chart() {
            Chart::Smooth(_) => 1e-4,
            Chart::Flat(_) => 1e-6,
        }
    }

    /// ... and on a smooth map a share of a cell more: by a corner of many faces a cell is a great many units
    fn room(&self, plain: &Plain, spot: &Spot) -> f64 {
        if matches!(self.map.chart(), Chart::Smooth(_)) { plain.tile(spot, 1e-5) } else { 0.0 }
    }

    /// A point of one of the bars of level d's cell a point is in, anywhere along it, and which bar it is
    fn bar_at(&self, plain: &Plain, (f, i, j): &Spot, d: i64, dice: &mut Dice) -> Option<(V3, (i64, usize))> {
        let across = IBig::from(self.map.k).pow(usize::try_from(d).ok()?);
        let cell = |x: &IBig| ((x * &across) / &plain.m).min(&across - IBig::ONE);
        let (a, b) = (cell(i), cell(j));
        let rest = |x: &IBig, c: &IBig| x * &across - c * &plain.m;
        let kind = if self.map.mesh.sides(*f) == 4 {
            0
        } else if &a + &b >= across {
            return None;
        } else if rest(i, &a) + rest(j, &b) < plain.m {
            1
        } else {
            2
        };
        let bars = self.map.cores.as_ref().unwrap_or(&self.map.outlined).iter().find(|bars| bars.kind == kind)?;
        if bars.counts.is_empty() {
            return None;
        }
        let bar = dice.below(bars.counts.len());
        let count = bars.counts[bar] as usize;
        let corners: Vec<&[f64]> = bars.polygons[2 * bar * bars.width..][..2 * count].chunks(2).collect();
        let place = |at: [f64; 2]| {
            let [x, y] = [(&a, at[0]), (&b, at[1])].map(|(c, x)| (c << 30) + whole(x * (1u64 << 30) as f64));
            let found = self.map.asked(|| plain.world.offset_at(&self.map.chart(), *f, &x, &y, &(&across << 30)));
            found.unwrap()
        };
        // (from its middle toward a point of one of its sides: never right on its rim)
        let middle = [0, 1].map(|k| corners.iter().map(|c| c[k]).sum::<f64>() / count as f64);
        let (side, along, out) = (dice.below(count), dice.roll(), 0.98 * dice.roll().sqrt());
        let rim = [0, 1].map(|k| corners[side][k] + along * (corners[(side + 1) % count][k] - corners[side][k]));
        let q = place([0, 1].map(|k| middle[k] + out * (rim[k] - middle[k])));
        Some((q, (kind, bar)))
    }
}

/// How far a point is from a level's mesh, drawn at a place and a scale
fn nearest_polygon(laid: &Laid, middle: V3, scale: f64, q: V3) -> f64 {
    // (in the mesh's own units)
    let q = times(less(q, middle), 1.0 / scale);
    let point = |v: i32| [0, 1, 2].map(|k| laid.vertices[3 * v as usize + k] as f64);
    let mut best = f64::INFINITY;
    for (n, &start) in laid.face_starts.iter().enumerate() {
        let end = laid.face_starts.get(n + 1).map_or(laid.corner_verts.len(), |&end| end as usize);
        let corners: Vec<V3> = laid.corner_verts[start as usize..end].iter().map(|&v| point(v)).collect();
        for k in 2..corners.len() {
            best = best.min(off_triangle(q, corners[0], corners[k - 1], corners[k]));
        }
    }
    best * scale
}

/// How far a point is from a triangle
fn off_triangle(p: V3, a: V3, b: V3, c: V3) -> f64 {
    let (ab, ac, ap) = (less(b, a), less(c, a), less(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    let (aa, bb, cc) = (dot(ab, ab), dot(ac, ac), dot(ab, ac));
    let den = aa * bb - cc * cc;
    if den > 0.0 {
        let (v, w) = ((bb * d1 - cc * d2) / den, (aa * d2 - cc * d1) / den);
        if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
            return length(less(ap, add(times(ab, v), times(ac, w))));
        }
    }
    let segment = |a: V3, b: V3| {
        let (ab, ap) = (less(b, a), less(p, a));
        let t = if dot(ab, ab) > 0.0 { (dot(ab, ap) / dot(ab, ab)).clamp(0.0, 1.0) } else { 0.0 };
        length(less(ap, times(ab, t)))
    };
    segment(a, b).min(segment(b, c)).min(segment(c, a))
}

/// A place to begin: a text, the point's face and place in it, and what it is
fn start(map: &Surface, dice: &mut Dice) -> Begin {
    let mut depth = [0, 1, 2, 5, 10, 20, 27, 33, 40, 60, 130][dice.below(11)];
    let mut n = IBig::from(map.k).pow(depth);
    let f = dice.below(map.mesh.len());
    let sides = map.mesh.sides(f);
    // (Toward an open edge's corner of a single face the ways along the edge and off it come together to one, and past
    // some 100 halvings floats have no digits left to tell them apart. By one of four triangles or three quads and more
    // cells get longer than wide without end, and a floor takes up to half a minute there: TODO.md, both)
    let thin = |k: usize| {
        map.mesh.corner_powers(f, k).is_some_and(|[least, most]| least != most && (most > 0.99 || least < 0.0))
    };
    if depth > 60 && (0..sides).any(thin) {
        (depth, n) = (60, IBig::from(map.k).pow(60));
    }
    let share = |x: f64| (&n * whole(x * 1e15)) / whole(1e15);
    let near = |dice: &mut Dice| IBig::from(dice.below(4)).min(n.clone());
    let (mut i, mut j, what) = match dice.below(5) {
        0 => (IBig::ZERO, IBig::ZERO, "a corner"),
        1 => (near(dice), near(dice), "by a corner"),
        2 => (share(part(dice)), IBig::ZERO, "a side"),
        3 => (share(part(dice)), near(dice), "by a side"),
        _ => (share(part(dice)), share(part(dice)), "inside"),
    };
    if sides == 3 && &i + &j > n {
        (i, j) = (&n - i, &n - j);
    }
    // (any of its corners and sides)
    for _ in 0..dice.below(sides) {
        (i, j) = if sides == 4 { (&n - j, i) } else { (&n - &i - &j, i) };
    }
    let float = |x: &IBig| (x * whole(1e9) / &n).to_string().parse::<f64>().unwrap() / 1e9;
    let uv = [float(&i), float(&j)];
    (world_text(depth as i64, &map.mesh.key(f, &i, &j, &n)), f, uv, format!("{what}, {depth} down"))
}

/// One dive, all a seed's own: why it failed, if it did. Every tenth is in a gap, every tenth over a rule's tiles, every
/// tenth over faces of very unlike sizes
fn dive(seed: u64, ticks: usize) -> Result<(), String> {
    let mut dice = Dice::new(seed + 1);
    let dice = &mut dice;
    let (name, map, (text, f, uv, what)) = if seed % 10 == 9 {
        gap(dice)
    } else {
        let (name, map) = match seed % 10 {
            8 => tiled(dice),
            3 => unlike(dice),
            _ => map(dice, seed),
        };
        let begin = start(&map, dice);
        (name, map, begin)
    };
    let map = Arc::new(map);
    // (a little into the face)
    let middle = if map.mesh.sides(f) == 3 { 1.0 / 3.0 } else { 0.5 };
    let [u, v] = uv.map(|x| x + 1e-6 * (middle - x));
    let normal = map.asked(|| map.chart().normals(&[f as i64], &[u], &[v])).unwrap()[0];
    let any = |dice: &mut Dice| [0, 1, 2].map(|_| 2.0 * dice.roll() - 1.0);
    let way = match dice.below(4) {
        0 => normal,
        1 => add(normal, times(any(dice), 0.5)),
        2 => add(normal, any(dice)),
        _ => any(dice),
    };
    let at = times(way, 0.8 / length(way));
    let look = look(dice);
    let view = [3.0, 6.0, 12.0][dice.below(3)];
    let mut host = Host {
        flown: Flown::new(map.clone()),
        map,
        text,
        at,
        look,
        view,
        now: 0.0,
        first: true,
        levels: BTreeMap::new(),
        places: Vec::new(),
        gap: seed % 10 == 9,
    };
    let said = |host: &Host, tick: usize, why: String| {
        format!("tick {tick}: {name}, {what}; {} at {:?}: {why}", host.text, host.at)
    };
    // (over a fold it may begin on another face, or through it: a drone on the surface is another test's, in flown.rs)
    if !(host.height().map_err(|e| said(&host, 0, e))? > 1e-3) {
        return Ok(());
    }
    let sink = [0.0, 0.3, 1.0, 2.0][dice.below(4)];
    for tick in 0..ticks {
        host.looped().map_err(|e| said(&host, tick, e))?;
        host.tick().map_err(|e| said(&host, tick, e))?;
        host.check(dice).map_err(|e| said(&host, tick, e))?;
        // The next move
        let down = host.flown.way_down(&host.text, host.at).map_err(|e| said(&host, tick, e))?;
        let height = length(down);
        let foot = add(host.at, down);
        let (aim, sink) = match dice.below(6) {
            0 => ([0.0; 3], sink),
            1 => (add(foot, times(any(dice), 0.5 * height)), sink),
            2 => (foot, -dice.roll()),
            _ => (foot, sink * dice.roll()),
        };
        let mut next = add(aim, times(less(host.at, aim), (-sink).exp()));
        match dice.below(4) {
            0 => next = add(next, times(any(dice), height)),
            1 => next = add(next, times(any(dice), 0.1 * height)),
            _ => {}
        }
        let was = std::mem::replace(&mut host.at, next);
        let now = host.height().map_err(|e| said(&host, tick, e))?;
        if !(now > 1e-3 * height) {
            host.at = was;
        }
    }
    Ok(())
}

/// Four dives by faces of nearly one size that went wrong: over a bumpy patch the point below 0.3 and 0.9% further off
/// than a dip beside it; and by a patch folded over its own corner, the floor's bars missing on the upper sheet, and
/// where it crosses itself the lower sheet taken for the nearer, three times as far (31 December 2026)
#[test]
fn dives_over_bumps_and_folds() {
    for seed in [703, 1293, 1443, 500233] {
        dive(seed, 20).unwrap_or_else(|why| panic!("seed {seed}: {why}"));
    }
}

#[test]
fn dives() {
    each_seed("DIVES", 200, |seed| dive(seed, 20));
}
