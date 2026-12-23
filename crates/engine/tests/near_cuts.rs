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
use eternal_return_engine::below::{Below, World, below};
use eternal_return_engine::chart::{Chart, V3};
use eternal_return_engine::kept::Kept;
use eternal_return_engine::levels::{Here, Map, cut_levels};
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

/// A place `off` of a face's side from its corner k, `t` of the way round from one of its sides to the other
fn by_corner(map: &SubMap, face: usize, k: usize, off: f64, t: f64) -> (usize, f64, f64) {
    let (p, q) = (off * (1.0 - t), off * t);
    let (u, v) = match (map.mesh.sides(face), k) {
        (_, 0) => (p, q),
        (3, 1) => (1.0 - off, p),
        (3, _) => (q, 1.0 - off),
        (_, 1) => (1.0 - p, q),
        (_, 2) => (1.0 - p, 1.0 - q),
        _ => (p, 1.0 - q),
    };
    (face, u, v)
}

/// How far from `center` the nearest point of each of a level's tiles that's on its face is, by its points on the chart
fn nearest(map: &SubMap, level: &mut Kept, world: &World, levels: i64, center: V3) -> Vec<f64> {
    let (rule, chart) = (map.rule, map.chart());
    let world = eternal_return_engine::keep::World::of(world, &chart, levels).unwrap();
    let params = map.asked(|| level.face_params(rule, &chart, &map.faces, &world)).unwrap();
    let sides = map.faces.frames.clip.then(|| level.face_sides(rule, &map.faces).unwrap());
    let tiles = &level.tiles;
    let (mut of, mut faces, mut ur, mut vr) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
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
                }
            }
        }
    }
    let small = rule.shrink_float(level.d, 0);
    let steps = map.asked(|| chart.steps(&faces, &ur, &vr, &du, &dv, 1, small, None)).unwrap();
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
    let fine = |x: f64| ((IBig::from((x * 2f64.powi(60)) as i64) << halvings) + (IBig::ONE << 59usize)) >> 60usize;
    let world = World::new(IBig::ONE << halvings, map.rho, face, fine(u), fine(v));
    let levels = halvings as i64;
    let foot_near = [0, 1, 2].map(|_| 6.0 * rolled(seed) - 3.0);
    map.smooth.as_mut().unwrap().chart.vertex_fix = true;
    let under: Below = {
        let chart = map.chart();
        map.asked(|| below(&map.mesh, &chart, &map.search, &world, foot_near, None)).unwrap()
    };
    let tile = |map: &SubMap, d: i64| {
        let at = Under {
            face: under.face,
            base: (&under.base.0, &under.base.1),
            d: under.d,
            height: under.height,
            foot: under.foot,
        };
        surface_tile(&map.mesh, &map.corner_edges, &world.n, levels, map.rho, &at, &Shrink::Rule(map.rule), d)
    };
    let finest = (0..).find(|&d| tile(map, d) < 1.0).unwrap();
    // Each level's window as the game has them: six tiles or so, the giant levels' no wider than their children need
    let mut cuts: Vec<(i64, f64)> = Vec::new();
    for d in (0..=finest).rev() {
        let below = cuts.last().map_or(0.0, |&(_, window)| window);
        let tile = tile(map, d);
        cuts.push((d, (below + 1.5 * map.rule.pad * tile).max((6.0 * tile).min(60.0))));
    }
    cuts.reverse();
    let mut cut = |discs: bool| -> BTreeMap<i64, Arc<Kept>> {
        map.smooth.as_mut().unwrap().chart.vertex_fix = discs;
        let chart = map.chart();
        let here = Here { text: "here", world: &world, levels };
        let of = map_of(map, &chart);
        map.asked(|| cut_levels(&of, &here, &under, &BTreeMap::new(), &cuts, under.foot, cuts[0].1)).unwrap()
    };
    let (with, without) = (cut(true), cut(false));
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
    for halvings in [14, 22, 26, 40] {
        for _ in 0..8 {
            let face = (rolled(&mut seed) * map.mesh.len() as f64) as usize;
            let (u, v) = (rolled(&mut seed), rolled(&mut seed));
            let (u, v) = if map.mesh.sides(face) == 3 && u + v > 1.0 { (1.0 - u, 1.0 - v) } else { (u, v) };
            cut_both(&mut map, (face, u, v), halvings, &mut seed, &mut anywhere);
        }
    }
    println!("{name}, anywhere: {anywhere:?}");
    for sides in 3..=14 {
        let corners: Vec<(usize, usize)> = (0..map.mesh.len())
            .flat_map(|f| map.mesh.face_corners(f).iter().enumerate().map(move |(k, &c)| (f, k, c)))
            .filter(|&(_, _, c)| round[&c] == sides)
            .map(|(f, k, _)| (f, k))
            .collect();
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
            let (face, k) = corners[(rolled(&mut seed) * corners.len() as f64) as usize];
            let place = by_corner(&map, face, k, off, rolled(&mut seed));
            cut_both(&mut map, place, halvings, &mut seed, &mut counts);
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
        assert!(2 * counts.discs < counts.plain, "{counts:?}: no fewer tiles with the discs");
    }
}

#[test]
fn on_the_smooth_monkey_the_discs_leave_out_nothing_in_the_window() {
    everywhere("monkey_penrose");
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

/// Where the smooth monkey's eye comes through its head the levels have both shapes' tiles, shallow: the discs go over
/// the faces from side to side, and never get from one to the other
#[test]
fn where_two_shapes_cross_both_stay() {
    let mut map = sub_map("monkey_penrose");
    let shapes = shapes(&map);
    // The nearest two points of the two shapes on a grid over each face, then the two moved together
    let grid: Vec<(usize, f64, f64)> = (0..map.mesh.len())
        .flat_map(|f| (0..16).map(move |k| (f, 0.125 + 0.25 * (k % 4) as f64, 0.125 + 0.25 * (k / 4) as f64)))
        .collect();
    let at = |map: &SubMap, places: &[(usize, f64, f64)]| -> Vec<V3> {
        let faces: Vec<i64> = places.iter().map(|p| p.0 as i64).collect();
        let (u, v): (Vec<f64>, Vec<f64>) = places.iter().map(|p| (p.1, p.2)).unzip();
        map.asked(|| map.chart().points_deep(&faces, &u, &v)).unwrap()
    };
    let points = at(&map, &grid);
    let apart = |a: V3, b: V3| norm([0, 1, 2].map(|k| a[k] - b[k]));
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut counts = Counts::default();
    let mut crossed = 0;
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
            let points = at(&map, &[a, b]);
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
        let gap = apart(at(&map, &[a])[0], at(&map, &[b])[0]);
        assert!(gap < 1e-9, "shape {shape}: {a:?} and {b:?} are {gap} apart");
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
