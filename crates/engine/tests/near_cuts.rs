//! A smooth map's levels cut by discs round the point below (levels::cut_levels() with the chart's vertex_fix, as the
//! game has it: the surface's stretch where the drone is, not the least and the most of a whole face) against the cuts
//! without them: every tile the discs leave out is out of the level's window, all of it, by its points on the chart.
//! Over places picked at random, by edges, by corners of 3 to 14 faces, shallow and deep, on the smooth Darb torus
//! (Loop's chart, tiles cut to their faces) and the smooth monkey (Catmull-Clark's, its eyes shapes of their own). And
//! the cuts are the small ones they're for: a tenth of a face off a corner of three a level held 22,000 tiles for
//! the 35 in its window, and right at one the game froze (23 December 2026).

mod common;
#[path = "common/sub_map.rs"]
mod sub_map;

use dashu::integer::IBig;
use dashu::rational::RBig;
use eternal_return_engine::below::{Below, World, below, below_from, elsewhere};
use eternal_return_engine::chart::{Chart, V3};
use eternal_return_engine::keep::{Center, FLOAT_N, place_from_root};
use eternal_return_engine::kept::{In, Kept};
use eternal_return_engine::levels::{Here, Map, centers_for, cut_levels};
use eternal_return_engine::numbers::quotient;
use eternal_return_engine::sub_ground::Children;
use eternal_return_engine::tick::{Shrink, Under, surface_tile};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use sub_map::{SubMap, sub_map};

fn map_of<'a>(map: &'a SubMap, chart: &'a Chart<'a>) -> Map<'a> {
    Map {
        rule: map.rule,
        mesh: &map.mesh,
        chart,
        search: &map.search,
        faces: &map.faces,
        corner_edges: &map.corner_edges,
        overbuilt: 4.0,
    }
}

fn norm(a: V3) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn rolled(seed: &mut u64) -> f64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 11) as f64 / (1u64 << 53) as f64
}

/// How many faces are round each vertex
fn round(map: &SubMap) -> BTreeMap<usize, usize> {
    let mut found = BTreeMap::new();
    for f in 0..map.mesh.len() {
        for &corner in map.mesh.face_corners(f) {
            *found.entry(corner).or_insert(0) += 1;
        }
    }
    found
}

/// A place `off` of a face's side from its corner k, `t` of the way round from one of its sides to the other: u and
/// v, each with what's left of it to 1 (right by a corner the one or the other is all rounding)
fn by_corner(map: &SubMap, face: usize, k: usize, off: f64, t: f64) -> [[f64; 2]; 2] {
    let (p, q) = (off * (1.0 - t), off * t);
    let (from, to) = (|x: f64| [x, 1.0 - x], |x: f64| [1.0 - x, x]);
    match (map.mesh.sides(face), k) {
        (_, 0) => [from(p), from(q)],
        (3, 1) => [to(off), from(p)],
        (3, _) => [from(q), to(off)],
        (_, 1) => [to(p), from(q)],
        (_, 2) => [to(p), to(q)],
        _ => [from(p), to(q)],
    }
}

/// The corners of a map's faces with so many faces round them: the face, which of its corners, and the vertex
fn corners_of(map: &SubMap, round: &BTreeMap<usize, usize>, sides: usize) -> Vec<(usize, usize, usize)> {
    (0..map.mesh.len())
        .flat_map(|f| map.mesh.face_corners(f).iter().enumerate().map(move |(k, &c)| (f, k, c)))
        .filter(|&(_, _, c)| round[&c] == sides)
        .collect()
}

/// How far from `center` the nearest point of each of a level's tiles that's on its face is, by its points on the chart
fn nearest(map: &SubMap, level: &mut Kept, world: &World, levels: i64, center: V3) -> Vec<f64> {
    let (rule, chart) = (map.rule, map.chart());
    let world = eternal_return_engine::keep::World::of(world, &chart, levels).unwrap();
    let params = map.asked(|| level.face_params(rule, &chart, &map.faces, &world)).unwrap();
    let sides = map.faces.frames.clip.then(|| level.face_sides(rule, &map.faces).unwrap());
    let tiles = &level.tiles;
    let (mut of, mut faces, mut ur, mut vr, mut rest) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut du, mut dv) = (Vec::new(), Vec::new());
    for r in 0..tiles.len() {
        let (face, kind) = (tiles.face[r], tiles.kind[r] as usize);
        let turn = rule.orient[tiles.rot[r] as usize][tiles.mirror[r] as usize];
        let middle = rule.middles[kind];
        let middle = [0, 1].map(|a| level.rel[r][a] + turn[a][0] * middle[0] + turn[a][1] * middle[1]);
        for ring in 0..=4 {
            for k in 0..if ring == 0 { 1 } else { 12 } {
                let (sin, cos) = (std::f64::consts::TAU * k as f64 / 12.0).sin_cos();
                let out = rule.radii[kind] * ring as f64 / 4.0;
                let p = [middle[0] + out * cos, middle[1] + out * sin];
                let on = sides.as_ref().is_none_or(|(normals, offsets)| {
                    (0..4).all(|s| {
                        normals[8 * r + 2 * s] * p[0] + normals[8 * r + 2 * s + 1] * p[1] <= offsets[4 * r + s]
                    })
                });
                if on {
                    let (u, v) = map.faces.frames.uv_float(face as usize, p[0], p[1]);
                    du.push(u);
                    dv.push(v);
                    of.push(r);
                    faces.push(face);
                    ur.push(params.ur[r]);
                    vr.push(params.vr[r]);
                    rest.push(params.rest[r]);
                }
            }
        }
    }
    let small = rule.shrink_float(level.d, 0);
    let steps = map.asked(|| chart.steps(&faces, &ur, &vr, &rest, &du, &dv, 1, small, None)).unwrap();
    let mut nearest = vec![f64::INFINITY; tiles.len()];
    for (&r, step) in of.iter().zip(steps.chunks_exact(3)) {
        let place = [0, 1, 2].map(|k| params.place[3 * r + k] + level.scale * step[k] - center[k]);
        nearest[r] = nearest[r].min(norm(place));
    }
    nearest
}

/// What cuts at some places came to: tiles without the discs, tiles with them, and those left out held to the window
#[derive(Default, Debug)]
struct Counts {
    plain: usize,
    discs: usize,
    left_out: usize,
    most: usize,
}

/// A drone up to three units each way from a place on the map, `halvings` deep, and the levels' cuts it asks for
struct Over {
    world: World,
    levels: i64,
    under: Below,
    cuts: Vec<(i64, f64)>,
}

/// How far a drone sees, at most (map units; its height's about one)
const SIGHT: f64 = 1e6;

/// A world's whole number of steps nearest a parameter (of one near 1, told by what's left)
fn steps(way: f64, left: f64, halvings: usize) -> IBig {
    let n = IBig::ONE << halvings;
    // (53 bits of it, whatever its size)
    let fine = |x: f64| {
        let bits = if x > 0.0 { 52 - x.log2().floor() as i64 } else { 0 };
        let whole = IBig::from((x * (bits as f64).exp2()) as i64);
        let by = halvings as i64 - bits;
        if by >= 0 { whole << by as usize } else { (whole + (IBig::ONE << (-by - 1) as usize)) >> (-by) as usize }
    };
    if way < 0.5 { fine(way) } else { n - fine(left) }
}

/// ... over (u, v) of a face, each with what's left of it to 1, the tiles by a corner taken to shrink toward it as the
/// way to it to a power (`by`: how far off it the place is, and the power)
fn over(
    map: &mut SubMap,
    face: usize,
    [u, v]: [[f64; 2]; 2],
    halvings: usize,
    by: Option<(f64, f64)>,
    seed: &mut u64,
) -> Over {
    over_point(map, face, [u, v].map(|[way, left]| steps(way, left, halvings)), halvings, by, seed)
}

/// ... over a point of the world's level on a face
fn over_point(
    map: &mut SubMap,
    face: usize,
    [i, j]: [IBig; 2],
    halvings: usize,
    by: Option<(f64, f64)>,
    seed: &mut u64,
) -> Over {
    let world = World::new(IBig::ONE << halvings, map.rho, face, i, j);
    let levels = halvings as i64;
    let foot_near = [0, 1, 2].map(|_| 6.0 * rolled(seed) - 3.0);
    map.smooth.as_mut().unwrap().chart.vertex_fix = true;
    let under: Below = {
        let chart = map.chart();
        map.asked(|| below(&map.mesh, &chart, &map.search, &world, foot_near, None)).unwrap()
    };
    // (as big as the tiles are a window out, past the corner)
    let tile = |map: &SubMap, d: i64, window: f64| {
        let at = Under {
            face: under.face,
            base: (&under.base.0, &under.base.1),
            d: under.d,
            height: under.height,
            foot: under.foot,
        };
        let shrink = Shrink::Rule(map.rule);
        let size = surface_tile(&map.mesh, &map.corner_edges, &world.n, levels, map.rho, &at, &shrink, d);
        by.map_or(size, |(off, power)| {
            let out = window / (map.rho * (halvings as f64).exp2() * map.corner_edges[map.mesh.face_corners(face)[0]]);
            size * off.max(out.powf(1.0 / (1.0 + power))).min(1.0).powf(power)
        })
    };
    let finest = (0..).find(|&d| tile(map, d, 4.0) < 1.0).unwrap();
    // Each level's window as the game has them: six tiles or so, the giant levels' no wider than their children need
    let mut cuts: Vec<(i64, f64)> = Vec::new();
    for d in (0..=finest).rev() {
        let below = cuts.last().map_or(0.0, |&(_, window)| window);
        let own = (6.0 * tile(map, d, 4.0)).min(60.0);
        let wider = below.max(own) + 1.5 * map.rule.pad * tile(map, d, below.max(own));
        cuts.push((d, (below + 1.5 * map.rule.pad * tile(map, d, wider)).max(own)));
    }
    cuts.reverse();
    // (none further than a drone sees)
    cuts.iter_mut().for_each(|cut| cut.1 = cut.1.min(SIGHT));
    Over { world, levels, under, cuts }
}

/// Levels cut each from the one before it, as one cut of them all has them (a level at a time: each thing asked of the
/// chart has a cut made again from its start)
fn cut(map: &SubMap, of: &Map, here: &Here, under: &Below, cuts: &[(i64, f64)]) -> BTreeMap<i64, Arc<Kept>> {
    let mut kept = BTreeMap::new();
    for level in cuts {
        let level = map.asked(|| cut_levels(of, here, under, &kept, &[*level], under.foot, cuts[0].1)).unwrap();
        kept.extend(level);
    }
    kept
}

/// The levels from the faces to about where the drone is, `halvings` deep over a place, cut with the discs and without
/// (what the discs' cuts kept handed back)
fn cut_both(
    map: &mut SubMap,
    (face, u, v): (usize, f64, f64),
    halvings: usize,
    seed: &mut u64,
    counts: &mut Counts,
) -> BTreeMap<i64, Arc<Kept>> {
    let what = format!("face {face} at ({u:e}, {v:e}), {halvings} halvings");
    let Over { world, levels, under, cuts } = over(map, face, [[u, 1.0 - u], [v, 1.0 - v]], halvings, None, seed);
    let mut cut_with = |discs: bool| -> BTreeMap<i64, Arc<Kept>> {
        map.smooth.as_mut().unwrap().chart.vertex_fix = discs;
        let chart = map.chart();
        let here = Here { text: "here", world: &world, levels };
        let of = map_of(map, &chart);
        cut(map, &of, &here, &under, &cuts)
    };
    let (with, without) = (cut_with(true), cut_with(false));
    for &(d, window) in &cuts {
        let (new, plain) = (&with[&d], &without[&d]);
        assert!(
            new.window >= plain.window.min(window) * (1.0 - 1e-9),
            "{what}, level {d}: covers {} of the {} it did",
            new.window,
            plain.window
        );
        assert!(!new.tiles.is_empty(), "{what}, level {d}: no tile left");
        let kept: BTreeSet<_> = new.identity(map.rule).into_iter().collect();
        let mut left = Kept::clone(plain);
        let gone = |&r: &usize| !kept.contains(&plain.identity_of(map.rule, r).unwrap());
        left.take(&(0..plain.tiles.len()).filter(gone).collect::<Vec<_>>()).unwrap();
        for (r, off) in nearest(map, &mut left, &world, levels, under.foot).into_iter().enumerate() {
            assert!(
                off >= new.window * (1.0 - 1e-6),
                "{what}, level {d}: a tile of face {} left out comes to {off}, the window {}",
                left.tiles.face[r],
                new.window
            );
            counts.left_out += 1;
        }
        counts.plain += plain.tiles.len();
        counts.discs += new.tiles.len();
        counts.most = counts.most.max(new.tiles.len());
    }
    with
}

/// The cuts held to those without the discs all over a map: at random places, and by corners of each number of faces
/// (handed back: the counts at the random places, and by the corners of three)
fn everywhere(name: &str) -> [Counts; 2] {
    let mut map = sub_map(name);
    let round = round(&map);
    let mut seed = 0x9e37_79b9_7f4a_7c15;
    let (mut anywhere, mut threes) = (Counts::default(), Counts::default());
    // (past 55 halvings a window's share of the way to a corner is lost beside 1: by corners of three to five faces
    // levels came out with a few tiles, and said they covered their windows, or with none, 24 December 2026)
    for halvings in [14, 22, 26, 40, 60, 120] {
        for _ in 0..8 {
            let face = (rolled(&mut seed) * map.mesh.len() as f64) as usize;
            let (u, v) = (rolled(&mut seed), rolled(&mut seed));
            let (u, v) = if map.mesh.sides(face) == 3 && u + v > 1.0 { (1.0 - u, 1.0 - v) } else { (u, v) };
            cut_both(&mut map, (face, u, v), halvings, &mut seed, &mut anywhere);
        }
    }
    println!("{name}, anywhere: {anywhere:?}");
    for sides in 3..=14 {
        let corners = corners_of(&map, &round, sides);
        if corners.is_empty() {
            continue;
        }
        // (nearer a corner of three faces the cuts without the discs take seconds, and tens of them; by one of many
        // the surface is stretched past its face's most: a level had lost every tile it had past 38 halvings)
        let places: &[(usize, f64)] = match sides {
            3 => &[(16, 0.3), (16, 0.1), (30, 0.3), (30, 0.2)],
            4..=6 => &[(16, 0.1), (16, 0.01), (30, 0.1), (30, 0.01), (30, 1e-3)],
            _ => &[(16, 0.1), (16, 0.01), (30, 0.1), (30, 1e-3), (45, 1e-5)],
        };
        let mut counts = Counts::default();
        for &(halvings, off) in places {
            let (face, k, _) = corners[(rolled(&mut seed) * corners.len() as f64) as usize];
            let [[u, _], [v, _]] = by_corner(&map, face, k, off, rolled(&mut seed));
            cut_both(&mut map, (face, u, v), halvings, &mut seed, &mut counts);
        }
        println!("{name}, by a corner of {sides}: {counts:?}");
        if sides == 3 {
            threes = counts;
        }
    }
    [anywhere, threes]
}

#[test]
fn on_the_smooth_darb_torus_the_discs_leave_out_nothing_in_the_window() {
    for counts in everywhere("darb_torus_smooth") {
        assert!(3 * counts.discs < 2 * counts.plain, "{counts:?}: no fewer tiles with the discs");
    }
}

#[test]
fn on_the_smooth_monkey_the_discs_leave_out_nothing_in_the_window() {
    everywhere("monkey_penrose");
}

/// From 1,024 halvings down a face is more of the world's steps than a float holds: every tick of a smooth map failed
/// there ("a step along a side isn't a number: NaN"), nothing of the map was drawn, and the drone met nothing (24
/// December 2026). Every level is cut there: over a face, by a side of it (the face across within a coarse level's
/// reach, not a fine one's) and on one; on the monkey against the cuts without the discs too, which on the torus take
/// minutes that deep.
#[test]
fn past_a_floats_range_every_level_is_cut() {
    for (name, halvings, off) in [
        ("monkey_penrose", 1060, 0.3),
        ("monkey_penrose", 1100, 1e-3),
        ("monkey_penrose", 1500, 1e-300),
        ("darb_torus_smooth", 1060, 0.3),
        ("darb_torus_smooth", 1100, 1e-3),
        ("darb_torus_smooth", 1500, 0.0),
    ] {
        let mut map = sub_map(name);
        let mut seed = 0x6c62_272e_07bb_0142 ^ halvings as u64;
        let face = (rolled(&mut seed) * map.mesh.len() as f64) as usize;
        let place = (face, 0.1 + 0.4 * rolled(&mut seed), off);
        if name == "monkey_penrose" {
            cut_both(&mut map, place, halvings, &mut seed, &mut Counts::default());
            continue;
        }
        let ends = [[place.1, 1.0 - place.1], [off, 1.0 - off]];
        let Over { world, levels, under, cuts } = over(&mut map, face, ends, halvings, None, &mut seed);
        let chart = map.chart();
        let (here, of) = (Here { text: "here", world: &world, levels }, map_of(&map, &chart));
        let kept = cut(&map, &of, &here, &under, &cuts);
        for &(d, window) in &cuts {
            let level = &kept[&d];
            let faces: BTreeSet<i64> = level.tiles.face.iter().copied().collect();
            assert!(faces.contains(&(under.face as i64)), "{name}, {halvings} halvings, level {d}: {faces:?}");
            assert!(level.window >= 0.99 * window, "{name}, {halvings}, level {d}: {} of {window}", level.window);
            assert!(off > 0.0 || faces.len() > 1, "{name}, {halvings}, level {d}: one face at a side of it");
        }
    }
}

#[test]
fn right_by_a_corner_of_few_faces_no_level_has_a_hole() {
    right_by_corners("darb_torus_smooth", [3, 4, 5], 8, [3.0, 11.0], 400);
}

#[test]
fn right_by_a_corner_of_8_faces_no_level_has_a_hole() {
    right_by_corners("darb_torus_smooth", [8], 5, [3.0, 11.0], 400);
}

#[test]
fn right_by_a_corner_of_14_faces_no_level_has_a_hole() {
    right_by_corners("darb_torus_smooth", [14], 3, [3.0, 11.0], 400);
}

#[test]
fn right_by_the_smooth_monkeys_corners_no_level_has_a_hole() {
    right_by_corners("monkey_penrose", [3, 4, 5], 8, [3.0, 11.0], 400);
}

/// Closer by a corner than a float tells from it: a parameter that's 1 there is 1 up to 1e-16 off it, and the tiles of
/// the faces round it that have it so were stepped from the corner itself, wherever their root was. From some 45
/// halvings down with the drone held there they were drawn out of place, and by corners of five and more the levels past
/// that lost whole faces of them, and said they covered them (24 December 2026)
#[test]
fn closer_by_a_corner_than_floats_tell_no_level_has_a_hole() {
    right_by_corners("darb_torus_smooth", [3, 5, 9], 3, [16.0, 34.0], 60);
}

#[test]
fn closer_by_the_smooth_monkeys_corners_than_floats_tell_no_level_has_a_hole() {
    right_by_corners("monkey_penrose", [3, 5], 3, [16.0, 60.0], 60);
}

/// Which of a level's tiles a point of face g is on, by its ideal point there, and where it is in their coordinates
/// about the face's root
fn tile_at(map: &SubMap, level: &Kept, g: usize, at: &Center) -> Option<(usize, [f64; 2])> {
    let (rule, tiles) = (map.rule, &level.tiles);
    let p = place_from_root(rule, at, &level.roots.get(&(g as i64))?.tau, &rule.q_grow(level.d));
    let row = (0..tiles.len()).filter(|&r| tiles.face[r] == g as i64).find(|&r| {
        let kind = tiles.kind[r] as usize;
        let turn = rule.orient[tiles.rot[r] as usize][tiles.mirror[r] as usize];
        let [x, y] = rule.middles[kind];
        let middle = [0, 1].map(|a| level.rel[r][a] + turn[a][0] * x + turn[a][1] * y);
        (p[0] - middle[0]).hypot(p[1] - middle[1]) <= rule.radii[kind] * (1.0 + 1e-3)
    })?;
    Some((row, [p[0], p[1]]))
}

/// Right by a corner, where the cuts without the discs take minutes: every point of the surface in the window a level
/// says it covers is on a tile it kept, by points at random round the corner, exactly placed. There the chart's
/// derivatives are all rounding a hundred-millionth of a face off, a level said it covered faces it had never looked
/// at, by a corner of four or five the tiles left out by their face's least stretch were in the window, and by one of
/// many a tile reaches many times further than its face's most: 20 halvings down by one of 12 a level had none left.
/// And the levels' bars are where the surface is: each of those points is, stepped to from its face's root as a bar's
/// corner is. `digits`: the drone so many decimal digits of a face off the corner, from the first to the second;
/// `most_points`: how many are asked about at a place.
fn right_by_corners<const N: usize>(
    name: &str,
    numbers: [usize; N],
    places: usize,
    digits: [f64; 2],
    most_points: usize,
) {
    let mut map = sub_map(name);
    let round = round(&map);
    let mut seed = 0x1234_5678_9abc_def1;
    for sides in numbers {
        let corners = corners_of(&map, &round, sides);
        let (mut most, mut asked, mut strays) = (0, 0, 0.0f64);
        for place in 0..places {
            let (face, k, vertex) = corners[(rolled(&mut seed) * corners.len() as f64) as usize];
            let power = map.mesh.corner_power(face, k).unwrap();
            // (so deep that the corner is from a tenth of a unit to a thousand off, the surface there going as the
            // way to it to the power)
            let [least, last] = digits;
            let off = 10f64.powf(-least - (last - least) * (place as f64 + rolled(&mut seed)) / places as f64);
            let away = 10f64.powf(-1.0 + 4.0 * rolled(&mut seed));
            let halvings = (away / off.powf(1.0 + power)).log2().round() as usize;
            let ends = by_corner(&map, face, k, off, rolled(&mut seed));
            let Over { world, levels, under, cuts } =
                over(&mut map, face, ends, halvings, Some((off, power)), &mut seed);
            let map = &map;
            let chart = map.chart();
            let (here, of) = (Here { text: "here", world: &world, levels }, map_of(map, &chart));
            let kept = cut(map, &of, &here, &under, &cuts);
            let what = format!("{name}, {off:e} off a corner of {sides} of face {face}, {halvings} halvings");
            let about = corners_of(map, &round, sides).into_iter().filter(|c| c.2 == vertex).collect::<Vec<_>>();
            let mut points = Vec::new();
            for _ in 0..most_points {
                let (g, k, _) = about[(rolled(&mut seed) * about.len() as f64) as usize];
                let few = (4.0 / (halvings as f64).exp2()).powf(1.0 / (1.0 + power));
                let out = off.max(few) * 10f64.powf(2.0 * rolled(&mut seed) - 1.0);
                let at = by_corner(map, g, k, out.min(0.5), rolled(&mut seed));
                let [i, j] = at.map(|[way, left]| steps(way, left, halvings));
                let place = map.asked(|| world.offset(&chart, g, &i, &j)).unwrap();
                let apart = norm([0, 1, 2].map(|k| map.rho * place[k] - under.foot[k]));
                let [u, v] = [i, j].map(|x| RBig::from(x) / RBig::from(world.n.clone()));
                let (x, y) = map.faces.ideal_exact(g, &u, &v).unwrap();
                points.push((g, Center { x, y, extra: 0.0 }, place.map(|x| map.rho * x), apart));
            }
            let exact = eternal_return_engine::keep::World::of(&world, &chart, levels).unwrap();
            // ... and near the map's top, as the near ground's rungs are cut: each by the children of the one above,
            // their parents' rings carried down from it
            let mut levels_cut: Vec<(i64, &str, Kept)> =
                kept.iter().map(|(&d, level)| (d, "", Kept::clone(level))).collect();
            let mut above: Option<Children> = None;
            let mut parent = Kept::clone(&kept[&0]);
            for &(d, window) in cuts.iter().filter(|&&(d, _)| d > 0 && levels < FLOAT_N) {
                let carried = above.as_ref().map(|above| (above, [0.0; 3], 1.0));
                let mut children = map.asked(|| Children::of(&of, &here, &parent, carried, &[])).unwrap();
                let rung = map.asked(|| children.cut(&of, &here, &parent, window, under.foot)).unwrap();
                levels_cut.push((d, " by its parents' children", Kept::clone(&rung.level)));
                (above, parent) = (Some(children), Arc::unwrap_or_clone(rung.level));
            }
            for (d, how, mut level) in levels_cut {
                let params = map.asked(|| level.face_params(map.rule, &chart, &map.faces, &exact)).unwrap();
                let (frames, tiles) = (&map.faces.frames, &level.tiles);
                let small = map.rule.shrink_float(d, 0);
                most = most.max(tiles.len());
                let mut held = Vec::new();
                for (g, at, place, apart) in points.iter().filter(|point| point.3 < level.window * (1.0 - 1e-6)) {
                    asked += 1;
                    let Some((r, p)) = tile_at(map, &level, *g, at) else {
                        panic!("{what}, level {d}{how}: a hole {apart} off, the window {}", level.window);
                    };
                    held.push((r, frames.uv_float(*g, p[0], p[1]), place, apart));
                }
                let of = |values: &[f64]| -> Vec<f64> { held.iter().map(|held| values[held.0]).collect() };
                let face: Vec<i64> = held.iter().map(|held| tiles.face[held.0]).collect();
                let rest: Vec<[f64; 2]> = held.iter().map(|held| params.rest[held.0]).collect();
                let (du, dv): (Vec<f64>, Vec<f64>) = held.iter().map(|held| held.1).unzip();
                let unit = Some(quotient(&IBig::ONE, &world.n));
                let steps =
                    map.asked(|| chart.steps(&face, &of(&params.ur), &of(&params.vr), &rest, &du, &dv, 1, small, unit));
                for ((r, _, place, apart), step) in held.iter().zip(steps.unwrap().chunks_exact(3)) {
                    let stepped = [0, 1, 2].map(|k| params.place[3 * r + k] + level.scale * step[k]);
                    // (a coarse level's root is the further off: its place is good to a float's digits, no more)
                    let root = 1e-12 * norm([0, 1, 2].map(|k| params.place[3 * r + k]));
                    let stray = (norm([0, 1, 2].map(|k| stepped[k] - place[k])) - root).max(0.0) / *apart;
                    strays = strays.max(stray);
                    assert!(
                        stray < 1e-3,
                        "{what}, level {d}{how}: a point {apart} off stepped to {stray} of that off it"
                    );
                }
            }
        }
        println!(
            "{name}, right by a corner of {sides}: {asked} points in windows, {most} tiles at most, {strays:e} off"
        );
    }
}

/// Level 0 kept from a flight's start holds a tile of every face of the mesh, and a build deep down trims it to the few
/// round the drone: only those faces are placed. Each is a walk of the face's own exact tree: on a climb by the smooth
/// Darb torus's corners, 30 levels deep, all 1,980 of them were eight minutes in one tick, and tiles across the torus
/// stayed (24 December 2026).
#[test]
fn a_level_of_every_face_is_trimmed_by_the_faces_near_alone() {
    let mut map = sub_map("darb_torus_smooth");
    let round = round(&map);
    let mut seed = 0x51ed_270b_9f3c_a6e1;
    let every: Vec<i64> = (0..map.mesh.len() as i64).collect();
    let mut most = 0;
    for halvings in [24, 30, 45, 200] {
        for sides in [3, 5, 6, 8, 14] {
            let corners = corners_of(&map, &round, sides);
            let (face, k, _) = corners[(rolled(&mut seed) * corners.len() as f64) as usize];
            let off = 10f64.powf(-1.0 - 5.0 * rolled(&mut seed));
            let ends = by_corner(&map, face, k, off, rolled(&mut seed));
            let Over { world, levels, under, .. } = over(&mut map, face, ends, halvings, None, &mut seed);
            let (map, chart) = (&map, map.chart());
            let of = map_of(map, &chart);
            let within = In { text: "here", levels, rho: map.rho };
            let here = Here { text: "here", world: &world, levels };
            let place = map.asked(|| eternal_return_engine::keep::World::of(&world, &chart, levels)).unwrap();
            let side = map.rho * (halvings as f64).exp2() * map.corner_edges[map.mesh.face_corners(face)[0]];
            for window in [30.0, 0.1 * side] {
                let what = format!("{off:e} off a corner of {sides} of face {face}, {halvings} halvings, {window}");
                let trimmed = |faces: &[i64], asks: &mut usize| {
                    let level = Kept::zero(map.rule, &within, under.foot, &map.faces.tiles, faces, true);
                    let mut level = level.unwrap();
                    let seen = map.asked(|| centers_for(&of, &here, &place, &under, under.foot, window)).unwrap().seen;
                    map.asked(|| {
                        *asks += 1;
                        assert!(*asks < 200, "{what}: the chart was asked for {asks} things");
                        let (rule, mesh) = (map.rule, Some(&map.mesh));
                        level.keep_near(rule, &chart, mesh, &map.faces, &place, &seen, window, under.foot)
                    })
                    .unwrap();
                    (level, seen)
                };
                let mut asks = 0;
                let (level, seen) = trimmed(&every, &mut asks);
                most = most.max(asks);
                assert!(level.tiles.face.contains(&(under.face as i64)), "{what}: no tile below the drone");
                let near: Vec<i64> = seen.keys().copied().collect();
                assert_eq!(level.identity(map.rule), trimmed(&near, &mut 0).0.identity(map.rule), "{what}");
                println!("{what}: {} tiles of {} faces seen, {asks} asks", level.tiles.len(), seen.len());
            }
        }
    }
    println!("asked at most {most} times");
}

/// A window of tens of thousands of a level's tiles, as a floor asks for where its map's tiles are small, is covered
/// whole, and the level holds little else: held to 15,000, a level by a smooth cone's tip of seven faces was always short
/// of the floor's 35,000, and its builds made again at every small move; and near a window's rim a tile was taken to
/// reach as far as its face's greatest stretch has it, for up to twice the tiles in the window (24 December 2026).
#[test]
fn a_window_of_tens_of_thousands_of_tiles_is_covered_and_little_else() {
    let mut map = sub_map("darb_torus_smooth");
    let round = round(&map);
    let mut seed = 0x2545_f491_4f6c_dd1d;
    for halvings in [30, 60] {
        for sides in [4, 5, 6, 7, 8] {
            let corners = corners_of(&map, &round, sides);
            let (face, k, _) = corners[(rolled(&mut seed) * corners.len() as f64) as usize];
            let ends = by_corner(&map, face, k, 0.05, rolled(&mut seed));
            let Over { world, levels, under, cuts } = over(&mut map, face, ends, halvings, None, &mut seed);
            let (map, chart) = (&map, map.chart());
            let (here, of) = (Here { text: "here", world: &world, levels }, map_of(map, &chart));
            let first = cut(map, &of, &here, &under, &cuts[..1]);
            let mut wide = 1.0;
            loop {
                wide *= 1.25;
                // (each level a little wider than the next, as its children need)
                let last = cuts.len() - 1;
                let wider = |d: usize| cuts[d].1.max(wide * cuts[last].1) * (1.0 + 0.1 * (last - d) as f64);
                let asked: Vec<(i64, f64)> = (1..=last).map(|d| (d as i64, wider(d))).collect();
                let window = asked[last - 1].1;
                let mut kept = first.clone();
                for level in &asked {
                    kept.extend(
                        map.asked(|| cut_levels(&of, &here, &under, &kept, &[*level], under.foot, level.1)).unwrap(),
                    );
                }
                let mut level = Kept::clone(&kept[&(last as i64)]);
                let held = level.tiles.len();
                let near = nearest(map, &mut level, &world, levels, under.foot);
                let inside = near.iter().filter(|&&off| off <= window).count();
                let what = format!("a corner of {sides} of face {face}, {halvings} halvings, {window}");
                println!("{what}: {held} tiles, {inside} in the window");
                assert!(level.window >= window, "{what}: {held} tiles cover {} of it", level.window);
                assert!(inside < 5000 || held as f64 <= 1.15 * inside as f64, "{what}: {held} tiles, {inside} in it");
                if held > 25000 {
                    break;
                }
            }
        }
    }
}

/// Which of the mesh's shapes each face is of: the least face reached from it over the sides
fn shapes(map: &SubMap) -> Vec<usize> {
    let mut of = vec![usize::MAX; map.mesh.len()];
    for first in 0..of.len() {
        let mut next = vec![first];
        while let Some(f) = next.pop() {
            if of[f] == usize::MAX {
                of[f] = first;
                next.extend((0..map.mesh.sides(f)).filter_map(|s| map.mesh.side_across(f, s)).map(|(g, ..)| g));
            }
        }
    }
    of
}

/// A place on each of the mesh's shapes but the first where it crosses another: a point of each of the two (its face,
/// u, v), the same place to a float's digits
fn crossings(map: &SubMap, shapes: &[usize]) -> Vec<[(usize, f64, f64); 2]> {
    // The nearest two points of the two shapes on a grid over each face, then the two moved together
    let grid: Vec<(usize, f64, f64)> = (0..map.mesh.len())
        .flat_map(|f| (0..16).map(move |k| (f, 0.125 + 0.25 * (k % 4) as f64, 0.125 + 0.25 * (k / 4) as f64)))
        .collect();
    let at = |places: &[(usize, f64, f64)]| -> Vec<V3> {
        let faces: Vec<i64> = places.iter().map(|p| p.0 as i64).collect();
        let (u, v): (Vec<f64>, Vec<f64>) = places.iter().map(|p| (p.1, p.2)).unzip();
        map.asked(|| map.chart().points_deep(&faces, &u, &v)).unwrap()
    };
    let points = at(&grid);
    let apart = |a: V3, b: V3| norm([0, 1, 2].map(|k| a[k] - b[k]));
    let mut found = Vec::new();
    for shape in (0..shapes.len()).filter(|&f| f > 0 && shapes[f] == f) {
        let (own, others): (Vec<usize>, Vec<usize>) = (0..grid.len()).partition(|&k| shapes[grid[k].0] == shape);
        let (_, a, b) = own
            .iter()
            .flat_map(|&a| others.iter().map(move |&b| (a, b)))
            .map(|(a, b)| (apart(points[a], points[b]), a, b))
            .min_by(|x, y| x.0.total_cmp(&y.0))
            .unwrap();
        let (mut a, mut b) = (grid[a], grid[b]);
        for _ in 0..20 {
            // (Newton's way: the least step of the four parameters that closes the gap by the two planes)
            let points = at(&[a, b]);
            let gap: V3 = std::array::from_fn(|k| points[1][k] - points[0][k]);
            let (faces, us, vs) = ([a.0 as i64, b.0 as i64], [a.1, b.1], [a.2, b.2]);
            let d = map.asked(|| map.chart().derivatives(&faces, &us, &vs)).unwrap();
            let ways: [V3; 4] =
                std::array::from_fn(|c| std::array::from_fn(|k| if c < 2 { d[c][k] } else { -d[c - 2][3 + k] }));
            let rows: [V3; 3] =
                std::array::from_fn(|i| std::array::from_fn(|j| ways.iter().map(|w| w[i] * w[j]).sum()));
            let all = dot(rows[0], cross(rows[1], rows[2]));
            let pull: V3 = std::array::from_fn(|i| dot(gap, cross(rows[(i + 1) % 3], rows[(i + 2) % 3])) / all);
            let step = ways.map(|way| dot(way, pull));
            a = (a.0, (a.1 + step[0]).clamp(0.0, 1.0), (a.2 + step[1]).clamp(0.0, 1.0));
            b = (b.0, (b.1 + step[2]).clamp(0.0, 1.0), (b.2 + step[3]).clamp(0.0, 1.0));
        }
        let gap = apart(at(&[a])[0], at(&[b])[0]);
        assert!(gap < 1e-9, "shape {shape}: {a:?} and {b:?} are {gap} apart");
        found.push([a, b]);
    }
    found
}

/// Where the smooth monkey's eye comes through its head the levels have both shapes' tiles, shallow: the discs go over
/// the faces from side to side, and never get from one to the other
#[test]
fn where_two_shapes_cross_both_stay() {
    let mut map = sub_map("monkey_penrose");
    let shapes = shapes(&map);
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut counts = Counts::default();
    let mut crossed = 0;
    for [a, _] in crossings(&map, &shapes) {
        let shape = shapes[a.0];
        for halvings in [12, 17, 22] {
            for level in cut_both(&mut map, a, halvings, &mut seed, &mut counts).values() {
                let own = level.tiles.face.iter().filter(|&&f| shapes[f as usize] == shape).count();
                assert!(
                    own > 0 && own < level.tiles.len(),
                    "{halvings} halvings, level {}: one shape's tiles",
                    level.d
                );
                crossed += 1;
            }
        }
    }
    println!("where two shapes cross: {counts:?}, {crossed} levels");
}

/// Such a place told to a world's own step (the world `halvings` deep, the vertex fix on): on from the last place to
/// where the two shapes' planes there cross, in worlds each some way finer than the one before
fn crossing(map: &SubMap, [a, b]: [(usize, f64, f64); 2], halvings: usize) -> (usize, [IBig; 2]) {
    let chart = map.chart();
    let mut depth = halvings.min(26);
    let mut face = a.0;
    let mut point = [a.1, a.2].map(|x| steps(x, 1.0 - x, depth));
    loop {
        for _ in 0..8 {
            let [i, j] = point.clone();
            let world = World::new(IBig::ONE << depth, map.rho, face, i, j);
            let own = map.asked(|| below(&map.mesh, &chart, &map.search, &world, [0.0; 3], None)).unwrap();
            let all = map.asked(|| elsewhere(&map.mesh, &chart, &map.search, &world, [0.0; 3], 1e300, face));
            let other = all.unwrap().into_iter().find(|there| map.mesh.part_of(there.at.face) == map.mesh.part_of(b.0));
            let other = other.expect("the other shape").at;
            let (n, m) = (own.normal.unwrap(), other.normal.unwrap());
            let along = dot(n, m);
            let far = dot(m, other.foot.map(|x| map.rho * x)) / (1.0 - along * along);
            let to = [0, 1, 2].map(|k| far * (m[k] - along * n[k]));
            // (on along its own shape: the other one is as near there)
            let from = (own.face, own.base.0.clone(), own.base.1.clone());
            let next = map.asked(|| below_from(&map.mesh, &chart, &map.search, &world, to, from.clone())).unwrap();
            let whole = |x: f64| IBig::try_from(x.round()).unwrap();
            face = next.face;
            point = [next.base.0 + whole(next.d[0]), next.base.1 + whole(next.d[1])];
            if norm(to) < map.rho {
                break;
            }
        }
        if depth == halvings {
            return (face, point);
        }
        let finer = (depth + 40).min(halvings);
        point = point.map(|x| x << (finer - depth));
        depth = finer;
    }
}

/// ... and however deep, where a place is told exactly: each level has tiles of both, and holds every point of the other
/// shape's surface in the window it says it covers. From 24 halvings down a level's faces were those the point below
/// leads to over the sides, never the other shape's: where an eye meets the head one of the two was bare (25 December
/// 2026)
#[test]
fn where_two_shapes_cross_both_stay_however_deep() {
    let mut map = sub_map("monkey_penrose");
    let shapes = shapes(&map);
    let mut seed = 0x9216_d5d9_8979_fb1bu64;
    let mut asked = 0;
    let places = crossings(&map, &shapes);
    assert_eq!(places.len(), 2, "the two eyes");
    // (a level's cut from the one above, all the way down: the deepest at one of the eyes)
    let deep = [26, 40, 60, 120].into_iter().flat_map(|halvings| places.iter().map(move |place| (place, halvings)));
    for (place, halvings) in deep.chain([(&places[0], 300), (&places[1], 1060)]) {
        map.smooth.as_mut().unwrap().chart.vertex_fix = true;
        let (face, point) = crossing(&map, *place, halvings);
        let Over { world, levels, under, cuts } = over_point(&mut map, face, point, halvings, None, &mut seed);
        let map = &map;
        let chart = map.chart();
        let other =
            map.asked(|| elsewhere(&map.mesh, &chart, &map.search, &world, under.foot, 60.0, under.face)).unwrap();
        assert_eq!(other.len(), 1, "face {face}, {halvings} halvings: the other shape comes by");
        let (off, other) = (other[0].off, &other[0].at);
        let parts = [under.face, other.face].map(|f| map.mesh.part_of(f));
        assert!(off < 20.0 && parts[0] != parts[1], "{off} off");
        let (here, of) = (Here { text: "here", world: &world, levels }, map_of(map, &chart));
        // Points of the other shape round the one nearest the drone, near and far
        let points: Vec<(usize, Center, f64)> = (0..50)
            .filter_map(|_| {
                let out = 10f64.powf(6.0 * rolled(&mut seed));
                let [i, j] = [&other.base.0, &other.base.1]
                    .map(|x| x + IBig::try_from((out * (2.0 * rolled(&mut seed) - 1.0)).round()).unwrap());
                let inside = |x: &IBig| *x >= IBig::ZERO && *x <= world.n;
                (inside(&i) && inside(&j)).then_some(())?;
                let place = map.asked(|| world.offset(&chart, other.face, &i, &j)).unwrap();
                let apart = norm([0, 1, 2].map(|k| map.rho * place[k] - under.foot[k]));
                let [u, v] = [i, j].map(|x| RBig::from(x) / RBig::from(world.n.clone()));
                let (x, y) = map.faces.ideal_exact(other.face, &u, &v).unwrap();
                Some((other.face, Center { x, y, extra: 0.0 }, apart))
            })
            .collect();
        for (d, level) in cut(map, &of, &here, &under, &cuts) {
            let what = format!("face {face}, {halvings} halvings, level {d}");
            let on = |part: usize| level.tiles.face.iter().any(|&f| map.mesh.part_of(f as usize) == part);
            assert!(on(parts[0]) && on(parts[1]), "{what}: one shape's tiles");
            for (g, at, apart) in points.iter().filter(|point| point.2 < level.window * (1.0 - 1e-6)) {
                asked += 1;
                assert!(
                    tile_at(map, &level, *g, at).is_some(),
                    "{what}: a hole {apart} off, the window {}",
                    level.window
                );
            }
        }
    }
    println!("where two shapes cross, deep: {asked} points in windows");
    assert!(asked > 1000);
}
