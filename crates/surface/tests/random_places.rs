//! Random places on odd shapes: with uneven corners (other than four quads or six triangles meeting), thin walls, narrow
//! gaps and open edges, as the smooth monkey has them all at once. Most are smooth, two in three carry a rule's tiles
//! (Penrose's, Darb-i Imam's). What a flight there has to have right is looked at without the flight, so that thousands
//! of places take minutes ([`random_dives.rs`](random_dives.rs) flies). By turns:
//!
//! - the point below: from drones all round the place no other point is nearer, come to fresh or from the last one;
//! - a rule's levels, as the game draws them: every tile is where the surface is, and nothing in sight is bare;
//! - a level's 3D frames: a post stands at every corner of its cells, or its tiles, as near as the level goes.
//!
//! How deep they are and what may be off go by what can be seen in flight (AIMED, FAR, STRAY). `PLACES="3000 on from
//! 1000"` looks at 3,000 from seed 1000 on (240 from 0 on without it), and a failed one says its seed. The hand-picked
//! places next door (tiles_by_corners.rs, whole_levels.rs, nearest_fold.rs and others) stay: each is a fault that was.

mod common;

use common::odd::{map, ruled, uneven};
use common::plain::{FINE, Plain, Spot, add, dot, exact, times};
use common::{Dice, Gap, Joined, V3, cells, each_seed, length, less, levels, made};
use dashu::integer::IBig;
use dashu::rational::RBig;
use eternal_tide_engine::below::{World, below};
use eternal_tide_engine::levels::{Here, Levels};
use eternal_tide_engine::mesh_giants::GiantShape;
use eternal_tide_engine::numbers::float_rational;
use eternal_tide_engine::own_reach::Seen;
use eternal_tide_engine::sub_ground;
use eternal_tide_surface::flown::Flown;
use eternal_tide_surface::frames::Ground;
use eternal_tide_surface::frames_ground::OnSurface;
use eternal_tide_surface::{Surface, Today, shape, world_text};
use serde_json::{Value, json};
use std::sync::Arc;

/// A place is no nearer a corner or a side than this many halvings of the side: who dives at one holds it for the first
/// dozen or so. Nearer, however deep, is only come to by a dive aimed at it all the way down.
const AIMED: f64 = 16.0;
/// ... but a floor's levels are looked at this near too, 40 levels down: who dives at one all the way
const AIMED_DEEP: f64 = 40.0;
/// How much further than the nearest point the point below may be: the drone's size, its height, jumps by as much
const FAR: f64 = 1.02;
/// How far along the surface a tile may be from its place, a share of its distance (off the surface: common/levels.rs):
/// by an uneven corner the pattern slides, by up to 6% (of some thousand places right by one)
const STRAY: f64 = 0.08;
/// How far out a level's 3D frames are built (its cells by the drone)
const RADIUS: f64 = 8.0;

/// A place on a map, by dice: at a corner, a side or inside a face, so many levels deep; its face and where on it
fn place(map: &Surface, dice: &mut Dice, depth: usize, aimed: f64) -> (String, usize, [f64; 2], String) {
    let f = dice.below(map.mesh.len());
    let sides = map.mesh.sides(f);
    let corners: &[[f64; 2]] = if sides == 3 {
        &[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]
    } else {
        &[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
    };
    let between = |a: [f64; 2], b: [f64; 2], t: f64| [0, 1].map(|k| a[k] + t * (b[k] - a[k]));
    let shares: Vec<f64> = (0..sides).map(|_| -(1.0 - dice.roll()).ln()).collect();
    let all: f64 = shares.iter().sum();
    let inside = [0, 1].map(|k| (0..sides).map(|c| shares[c] * corners[c][k]).sum::<f64>() / all);
    let near = (-aimed * dice.roll()).exp2();
    let k = dice.below(sides);
    let (what, uv) = match dice.below(5) {
        0 | 1 => ("a corner", between(corners[k], inside, near)),
        2 | 3 => ("a side", between(between(corners[k], corners[(k + 1) % sides], dice.roll()), inside, near)),
        _ => ("inside", inside),
    };
    let n = IBig::ONE << depth;
    let [i, j] = uv.map(|x| (RBig::from(n.clone()) * float_rational(x).unwrap()).round());
    let text = world_text(depth as i64, &map.mesh.key(f, &i, &j, &n));
    (text, f, uv, format!("{what} of face {f} at {uv:?}, {depth} down"))
}

fn any(dice: &mut Dice) -> V3 {
    [0; 3].map(|_| 2.0 * dice.roll() - 1.0)
}

/// The point below
fn point(seed: u64, dice: &mut Dice) -> Result<(), String> {
    let (name, map) = if dice.roll() < 0.5 {
        map(dice, seed)
    } else {
        let triangles = dice.roll() < 0.5;
        let (name, mesh) = uneven(dice, triangles);
        let chart = if triangles { "loop" } else { "catmull_clark" };
        (name, made(cells(&mesh, chart, "0 0 0 0 0", 2)))
    };
    let depth = [2, 5, 10, 20, 33, 60, 100][dice.below(7)];
    let (text, _, _, what) = place(&map, dice, depth, AIMED);
    let map = Arc::new(map);
    let mut flown = Flown::new(map.clone());
    let (_, world) = flown.world(&text)?;
    let chart = map.chart();
    for _ in 0..12 {
        let way = any(dice);
        let at = times(way, 10f64.powf(3.0 * dice.roll() - 1.0) / length(way));
        let said = |why: String| format!("{name}, {what}; {text} at {at:?}: {why}");
        let found = map
            .asked(|| below(&map.mesh, &chart, &map.search, &world, at, None))
            .map_err(|e| said(format!("{e:?}")))?;
        let (spot, m) = exact(&world, &found, FINE);
        let plain = Plain { m, ..Plain::of(&map, &world) };
        let own = length(less(found.foot, at));
        let off = length(less(plain.place(&spot), found.foot));
        if !(off <= (FAR - 1.0) * own) {
            return Err(said(format!("OFF the point below is {off} off the surface, {own} down")));
        }
        // (a fold or a wall further than so on is no nearer)
        let bases = if own * (-(depth as f64)).exp2() > 1e-3 { plain.all(&spot, at) } else { plain.round(&spot) };
        let (nearest, there) = plain.nearest(at, &spot, &bases);
        if own > FAR * nearest {
            return Err(said(format!("FAR {own} down on face {}, {nearest} on {}", spot.0, there.0)));
        }
        // (one as good as no nearer may be kept to: place.rs's STICK)
        let flown = length(flown.way_down(&text, at).map_err(said)?);
        if !(flown <= 1.05 * FAR * nearest && flown >= 0.98 * nearest) {
            return Err(said(format!("FLOWN {flown} down, {nearest} at the nearest")));
        }
    }
    Ok(())
}

/// A map by its world's text at a place by dice (how deep, and how near a corner it's aimed: [`AIMED`]), a drone some
/// way over it, and what they are
fn over(
    dice: &mut Dice,
    (depth, aimed): (usize, f64),
    on: impl Fn(&str) -> Surface,
    name: String,
) -> (Surface, V3, String) {
    let map = on("0 0 0 0 0");
    let (text, f, uv, what) = place(&map, dice, depth, aimed);
    // (a corner has no normal of its own in floats)
    let into = |x: f64| x.clamp(1e-9, 1.0 - 1e-9);
    let up = map.asked(|| map.chart().normals(&[f as i64], &[into(uv[0])], &[into(uv[1])])).unwrap()[0];
    let way = add(up, times(any(dice), 0.6));
    (on(&text), times(way, levels::HEIGHT / length(way)), format!("{name}, {what}; {text}"))
}

/// A narrow gap's map of cells, and a drone in it: by either wall, or halfway to the other
fn between(dice: &mut Dice, depth: usize) -> (Surface, V3, String) {
    let joined = [Joined::Wedge, Joined::Bottle, Joined::Case][dice.below(3)];
    let (smooth, triangles) = (depth < 30 && dice.roll() < 0.6, dice.roll() < 0.5);
    let wide = [1.5, 3.0, 5.0, 8.0][dice.below(4)];
    let gap = Gap { joined, smooth, triangles, rule: None, depth, wide };
    let uv = [0.3 + 0.1 * dice.roll(), 0.25 + 0.35 * dice.roll()];
    let (map, f, [u, v]) = gap.made(dice.roll() < 0.5, uv);
    let up = map.asked(|| map.chart().normals(&[f as i64], &[u], &[v])).unwrap()[0];
    let (sides, chart) = (if triangles { 3 } else { 4 }, if smooth { "smooth" } else { "flat" });
    let what = format!("{joined:?} {wide} cells wide of {sides} sides, {chart}, {depth} down; {}", map.text);
    (map, times(up, levels::HEIGHT.min(wide / 2.0)), what)
}

/// A rule's map on an odd shape, a place on it and a drone some way over it
fn on_a_rule(dice: &mut Dice, rule: &str, deep: (usize, f64), with: impl Fn(&mut Value)) -> (Surface, V3, String) {
    let triangles = rule != "penrose" && dice.roll() < 0.7;
    let (name, mesh) = uneven(dice, triangles);
    let chart = match (dice.roll() < 0.15, triangles) {
        (true, _) => "bilinear",
        (_, true) => "loop",
        _ => "catmull_clark",
    };
    let on = |text: &str| {
        let mut data = ruled(&mesh, chart, text, rule);
        with(&mut data);
        made(data)
    };
    over(dice, deep, on, format!("{name}, {chart} {rule}"))
}

/// A rule's levels
fn tiles(dice: &mut Dice) -> Result<(), String> {
    let depth = [6, 9, 12, 16, 20, 27, 40][dice.below(7)];
    let rule = if dice.roll() < 0.7 { "penrose" } else { "darb_imam" };
    let (map, p, what) = on_a_rule(dice, rule, (depth, if depth == 40 { AIMED_DEEP } else { AIMED }), |_| ());
    levels::look(&map, depth, p, STRAY, Some(dice)).map(|_| ()).map_err(|why| format!("{what} at {p:?}: {why}"))
}

/// Posts and beams as the smooth monkey's: a post a third of a cell high, a beam at its top
fn posts() -> Value {
    let square = |low: f64, high: f64| json!([[low, -0.03], [high, -0.03], [high, 0.03], [low, 0.03]]);
    json!([
        {"on": "vertex", "axes": "xy", "polygon": square(-0.03, 0.03), "low": -0.025, "high": 0.38},
        {"on": "edge", "axes": "xy", "polygon": square(-0.02, 1.02), "low": 0.31, "high": 0.35},
    ])
}

/// A corner a level's 3D frames stand on: where it is (map units from the world's anchor), its face and its (u, v)
/// there, and how big the cells it's to be counted in are (0: none has to stand there)
struct Corner {
    at: V3,
    face: usize,
    uv: [f64; 2],
    cell: f64,
}

/// Every corner of a cells map's level within so far of a point
fn cell_corners(map: &Surface, world: &World, level: i64, from: V3, far: f64) -> Vec<Corner> {
    let plain = Plain { m: IBig::ONE << level as usize, ..Plain::of(map, world) };
    let told = |(spot, at): (Spot, V3)| {
        // (on needles, some ten times as long as they're wide and more, a level ends sooner: mesh.rs's MOST_STEPS)
        let [mean, least] = plain.cell(&spot);
        let cell = if mean < 5.0 * least { mean } else { 0.0 };
        Corner { at, face: spot.0, uv: plain.share(&spot).map(|x| x.to_f64().value()), cell }
    };
    plain.within(from, far).into_iter().map(told).collect()
}

/// The corners of a rule's tiles of a level by the drone, cut from the level above and so on from the top, each so many
/// of its cells round the foot
fn tile_corners(map: &Surface, today: &Today, sizes: &[f64], cells: f64) -> Result<Vec<Corner>, String> {
    let chart = map.chart();
    let of = map.levels_map(&chart).unwrap();
    let here = Here { text: &map.text, world: &today.world, levels: today.levels };
    let (below, mut parent) = (&today.below, None);
    for (d, size) in sizes.iter().enumerate() {
        let cut = || sub_ground::cut_rung(&of, &here, below, parent.clone(), d as i64, cells * size, below.foot);
        let rung = map.asked(cut).map_err(|e| format!("level {d}: {e:?}"))?;
        parent = Some(rung.level);
    }
    let found = levels::corners(map, &today.world, &of, &parent.unwrap(), today.levels as usize);
    Ok(found.into_iter().map(|((at, face, uv), cell)| Corner { at, face, uv, cell }).collect())
}

/// A level's 3D frames, on cells or on a rule's tiles: a post on every corner within reach of the drone in a straight
/// line, on whatever side of a fold or a narrow gap, and none that isn't on one
fn frames(dice: &mut Dice, gap: bool) -> Result<(), String> {
    let depth = [6, 9, 12, 16, 20, 27, 40][dice.below(7)];
    let (map, p, what) = if gap {
        between(dice, depth)
    } else if dice.roll() < 0.7 {
        let triangles = dice.roll() < 0.5;
        let (name, mesh) = uneven(dice, triangles);
        let chart = match (dice.roll() < 0.15, triangles) {
            (true, _) => "bilinear",
            (_, true) => "loop",
            _ => "catmull_clark",
        };
        over(dice, (depth, AIMED), |text| made(cells(&mesh, chart, text, 2)), format!("{name}, {chart}"))
    } else {
        on_a_rule(dice, "penrose", (depth, AIMED), |data| data["frames"] = json!({"settings": {}, "pieces": posts()}))
    };
    let said = |why: String| format!("{what} at {p:?}: {why}");
    let (map, shape) = (Arc::new(map), Arc::new(GiantShape::of(&shape::pieces(&posts()).unwrap())));
    let (chart, sides) = (map.chart(), &map.mesh);
    let (levels, world) = World::from_text(&map.text, map.rho, 2, sides).unwrap();
    let below = map.asked(|| below(sides, &chart, &map.search, &world, p, None)).map_err(|e| said(format!("{e:?}")))?;
    let today = Today { text: map.text.clone(), world: Arc::new(world), levels, below };
    let of = map.levels_map(&chart);
    let kept = Arc::new(Levels::default());
    let ground = OnSurface::new(&map, &kept, &Arc::default(), &today, p, 0.0).map_err(said)?;
    // One of the three first levels whose cells are less than four times as big as the drone is high
    let all: Vec<i64> = (0..200).collect();
    let sizes = ground.sizes(&all);
    let fits = |&d: &usize| sizes[d] < 4.0 * levels::HEIGHT;
    let step = ground.step() as usize;
    let first = (0..all.len()).step_by(step).find(fits).ok_or_else(|| said("no such level".into()))?;
    let level = first + dice.below(3) * step;
    let pieces = ground.level(&shape, level as i64, [0.0; 3], RADIUS, Seen::ALL)().map_err(said)?;
    let at = |r: usize| [0, 1, 2].map(|k| pieces.origin[k] + pieces.scale * pieces.distance_points[r][k]);
    let stand: Vec<V3> = (0..pieces.kinds.len()).filter(|&r| pieces.kinds[r] == 0).map(at).collect();
    let (center, size) = (pieces.origin, pieces.scale * pieces.center.2);
    let said = |why: String| said(format!("level {level}, cells of {size:.3}: {why}"));
    // Every corner that near and nearer than needed, and the cells it's counted in
    let corners = match &of {
        None => cell_corners(&map, &today.world, level as i64, center, 1.2 * RADIUS * size),
        Some(_) => {
            let cells = 1.3 * RADIUS * (size / sizes[level]).max(1.0);
            let mut corners = tile_corners(&map, &today, &sizes[..=level], cells).map_err(said)?;
            // (no further than its cells are big where the drone is: they may be smaller there than round the corner
            // nearest it)
            let most = sizes[level];
            corners.iter_mut().for_each(|corner| corner.cell = corner.cell.min(most));
            corners
        }
    };
    let away = |p: V3| length(less(p, center));
    let middle =
        corners.iter().min_by(|a, b| away(a.at).total_cmp(&away(b.at))).ok_or_else(|| said("no corners".into()))?;
    let off = |p: V3, of: &mut dyn Iterator<Item = V3>| of.map(|q| length(less(p, q))).fold(f64::INFINITY, f64::min);
    for &p in stand.iter().filter(|&&p| away(p) < 0.9 * RADIUS * middle.cell) {
        let off = off(p, &mut corners.iter().map(|c| c.at));
        if off > 0.02 * size {
            return Err(said(format!("ASTRAY a post {:.2} away stands {off:.3} off any corner", away(p))));
        }
    }
    // (a level goes as far as the smaller of its cells by the drone and there, a rule's a fifth less where they're of
    // many sizes; a post turned away from the drone isn't seen)
    let share = if of.is_some() { 0.75 } else { 0.8 };
    let near: Vec<&Corner> = corners.iter().filter(|c| away(c.at) < share * RADIUS * c.cell.min(middle.cell)).collect();
    let seen = |c: &Corner| {
        let [u, v] = c.uv.map(|x| x.clamp(1e-9, 1.0 - 1e-9));
        let up = map.asked(|| chart.normals(&[c.face as i64], &[u], &[v])).unwrap()[0];
        dot(up, less(p, c.at)) > 0.1 * length(less(p, c.at))
    };
    let bare = near.iter().filter(|c| off(c.at, &mut stand.iter().copied()) > 0.02 * size && seen(c));
    let bare: Vec<f64> = bare.map(|c| away(c.at)).collect();
    if !bare.is_empty() {
        let first = bare.iter().fold(f64::INFINITY, |a, &b| a.min(b));
        return Err(said(format!(
            "SHORT no post at {} of {} corners, the first {first:.2} away",
            bare.len(),
            near.len()
        )));
    }
    Ok(())
}

/// Four places whose tiles were off: a level's cut near the foot, 40 levels down right by a corner, by a fifth of the
/// distance on the next face; and three times a face beside the drone's, in the first tick it was fitted, by 0.4 to 1.7
/// of it (31 December 2026)
#[test]
fn places_where_tiles_were_off() {
    for seed in [47587, 436, 1849, 1924] {
        tiles(&mut Dice::new(seed + 1)).unwrap_or_else(|why| panic!("seed {seed}: {why}"));
    }
}

/// Three places on folded shapes where a level's bars near the drone were cut 11 to 76 map units aside on a face beside
/// the drone's, which comes right by it: the face's model had the foot by another low of it, or past its side (the first
/// two found 31 December 2026)
#[test]
fn places_where_a_cut_was_aside_on_a_folded_face() {
    for seed in [1336, 3166, 3214] {
        tiles(&mut Dice::new(seed + 1)).unwrap_or_else(|why| panic!("seed {seed}: {why}"));
    }
}

#[test]
fn places() {
    each_seed("PLACES", 240, |seed| {
        let mut dice = Dice::new(seed + 1);
        match seed % 3 {
            0 => point(seed, &mut dice),
            1 => tiles(&mut dice),
            _ => frames(&mut dice, seed % 12 == 5),
        }
    });
}
