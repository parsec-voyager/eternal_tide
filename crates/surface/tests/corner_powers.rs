//! How steps shrink or grow toward a smooth map's corners on an open edge, and where quads and triangles meet
//! (Mesh::corner_powers()), beside the surface's own there; and the floors chosen by it. Till 25 December 2026 nothing
//! was told there: 40 halvings down the corner of a sheet of quads a floor had 2.6 million points where it has 6,000.

mod common;

use common::{Mesh, V3, cells, fan, house, made, sheet};
use dashu::integer::IBig;
use eternal_return_engine::below::below;
use eternal_return_engine::cells as walk;
use eternal_return_engine::subdivide::shrinks_round;
use eternal_return_surface::floor::Look;
use eternal_return_surface::flown::{Ask, Flown};
use eternal_return_surface::{Surface, world_text};
use std::sync::Arc;
use std::time::Instant;

fn map(mesh: &Mesh, chart: &str) -> Surface {
    made(cells(mesh, chart, "0 0 0 0 0", 2))
}

/// A corner of a map's with so many faces round it
fn corner_of(map: &Surface, faces: usize) -> (usize, usize) {
    let mut corners = (0..map.mesh.len()).flat_map(|f| (0..map.mesh.sides(f)).map(move |k| (f, k)));
    corners.find(|&(f, k)| map.mesh.corner_faces(f, k) == faces).expect("a corner of so many faces")
}

/// How far a step of face f's parameters goes at most and at least, by which way it's taken, `off` from its corner k
fn steps(map: &Surface, f: usize, k: usize, off: f64) -> [f64; 2] {
    let (a, b) = (0.4 * off, 0.6 * off);
    let (u, v) = match (map.mesh.sides(f), k) {
        (_, 0) => (a, b),
        (3, 1) => (1.0 - off, a),
        (3, _) => (a, 1.0 - off),
        (_, 1) => (1.0 - a, b),
        (_, 2) => (1.0 - a, 1.0 - b),
        _ => (a, 1.0 - b),
    };
    let found = map.asked(|| map.chart().derivatives(&[f as i64], &[u], &[v])).unwrap();
    let [a, b]: [V3; 2] = [0, 1].map(|way| std::array::from_fn(|i| found[way][i]));
    let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (aa, bb, ab) = (dot(a, a), dot(b, b), dot(a, b));
    let most = ((aa + bb) / 2.0 + ((aa - bb) / 2.0).hypot(ab)).sqrt();
    let n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    [most, dot(n, n).sqrt() / most]
}

/// A thousandth of a side off every corner, the surface's steps shrink and grow as the corner's powers say: neither the
/// longest nor the shortest otherwise than between them, and by one of few faces as the greatest
#[test]
fn steps_by_every_corner_go_as_its_powers() {
    let mut kinds = 0;
    for (name, mesh, chart) in [
        ("two triangles", fan(2, true), "loop"),
        ("three", fan(3, true), "loop"),
        ("four", fan(4, true), "loop"),
        ("five", fan(5, true), "loop"),
        ("seven", fan(7, true), "loop"),
        ("seven all round", fan(7, false), "loop"),
        ("a sheet of quads", sheet(4), "catmull_clark"),
        ("quads and triangles", house(), "stam_loop"),
    ] {
        let map = map(&mesh, chart);
        for f in 0..map.mesh.len() {
            for k in 0..map.mesh.sides(f) {
                let [least, most] = map.mesh.corner_powers(f, k).unwrap_or_else(|| panic!("{name}, face {f}, {k}"));
                let (far, near) = (steps(&map, f, k, 1e-3), steps(&map, f, k, 1e-4));
                let seen = [0, 1].map(|way| (far[way] / near[way]).log10());
                assert!(
                    seen.iter().all(|&power| least - 0.01 < power && power < most + 0.01),
                    "{name}, face {f}, corner {k}: {seen:?} for {least} to {most}"
                );
                // (by the corner of one quad they shrink as the way there times its log)
                assert!(most <= 0.0 || seen[1] > most - 0.12, "{name}, face {f}, corner {k}: {seen:?} for {most}");
                kinds += usize::from(least != most);
            }
        }
    }
    assert!(kinds > 20, "{kinds} corners whose powers differ");
}

/// How big a floor takes tiles to be toward a corner (Mesh::pinched()) is how big they are there, across: a millionth of
/// a side off it as a third of one off
#[test]
fn tiles_by_every_corner_are_as_big_as_told() {
    for (name, mesh, chart) in [
        ("two triangles", fan(2, true), "loop"),
        ("four", fan(4, true), "loop"),
        ("seven all round", fan(7, false), "loop"),
        ("one quad", sheet(1), "catmull_clark"),
        ("a sheet of quads", sheet(4), "catmull_clark"),
        ("quads and triangles", house(), "stam_loop"),
    ] {
        let map = map(&mesh, chart);
        for f in 0..map.mesh.len() {
            for k in 0..map.mesh.sides(f) {
                let share = |off: f64| {
                    let told = map.mesh.pinched(f, -80.0, |c| if c == k { off.ln() } else { 0.0 });
                    steps(&map, f, k, off)[1] / told
                };
                for off in [1e-1, 1e-2, 1e-4, 1e-6] {
                    let beside = share(off) / share(0.35);
                    assert!((0.5..2.0).contains(&beside), "{name}, face {f}, corner {k}, {off} off: {beside}");
                }
            }
        }
    }
}

/// The powers written down for corners of one kind of face are those of the subdivision's own steps, and by quads and
/// triangles both they're those
#[test]
fn powers_are_the_subdivisions_own() {
    let power = |shrink: f64| -shrink.log2() - 1.0;
    let mut tried = 0;
    let mut same = |name: &str, map: &Surface, at: (usize, usize), sizes: &[usize], open: bool| {
        let [first, second] = shrinks_round(sizes, open).unwrap().map(power);
        let own = if open { [first.min(0.0), second.max(0.0)] } else { [first, second] };
        let told = map.mesh.corner_powers(at.0, at.1).unwrap();
        // (the corner of one quad has two that are the same: its steps come to them slowly)
        let near = if sizes == [4] { 0.01 } else { 1e-6 };
        assert!((0..2).all(|i| (own[i] - told[i]).abs() < near), "{name}, {sizes:?}, {open}: {told:?} for {own:?}");
        tried += 1;
    };
    for n in 3..=12 {
        same("a corner", &map(&fan(n, false), "loop"), (0, 0), &vec![3; n], false);
    }
    for n in 2..=9 {
        same("an open edge's", &map(&fan(n, true), "loop"), (0, 0), &vec![3; n], true);
    }
    // (the fan's own last corner: one triangle's)
    let half = map(&fan(5, true), "loop");
    same("the fan's end", &half, corner_of(&half, 1), &[3], true);
    let sheet = map(&sheet(4), "catmull_clark");
    same("the sheet's corner", &sheet, (0, 0), &[4], true);
    same("the sheet's edge", &sheet, (0, 1), &[4, 4], true);
    same("the sheet's inside", &sheet, (0, 2), &[4; 4], false);
    let house = map(&house(), "stam_loop");
    let eaves = (0..house.mesh.len()).filter(|&f| house.mesh.sides(f) == 4);
    let eaves = eaves.flat_map(|f| (0..4).map(move |k| (f, k))).filter(|&(f, k)| house.mesh.corner_faces(f, k) == 4);
    for at in eaves {
        same("the house's eaves", &house, at, &[3, 3, 4, 4], false);
    }
    assert!(tried > 25, "{tried} corners");
}

/// How many points a floor has straight over a map's corner of so many faces, the world 2^bits cells across a face, all
/// within `view` of the drone (3 up) seen
fn points_over(map: &Arc<Surface>, faces: usize, bits: usize, view: f64) -> usize {
    let look = Look { focal: 20.0, half_width: 0.05, outline: 0.2, radius: 4.0, min_bar_px: 6.0, fade: vec![1.5, 3.0] };
    let (f, k) = corner_of(map, faces);
    let n = IBig::ONE << bits;
    let [i, j] = map.mesh.corner_ends(f, k).map(|end| &n * IBig::from(end));
    let text = world_text(bits as i64, &map.mesh.key(f, &i, &j, &n));
    let middle = if map.mesh.sides(f) == 3 { 1.0 / 3.0 } else { 0.5 };
    let [u, v] = map.mesh.corner_ends(f, k).map(|end| end as f64).map(|end| end + 1e-6 * (middle - end));
    let normal = map.asked(|| map.chart().normals(&[f as i64], &[u], &[v])).unwrap()[0];
    let ask = Ask {
        text: &text,
        camera: normal.map(|x| 3.0 * x),
        view,
        window: 1.25,
        cells: 4.0,
        look: Some(&look),
        now: 0.0,
        first: true,
        workers: false,
        budget: 60.0,
    };
    let levels = Flown::new(map.clone()).tick(&ask).unwrap().levels.unwrap().written;
    levels.iter().filter_map(|l| l.2.as_ref()).map(|l| l.vertices.len() / 3).sum()
}

/// Straight over any corner a floor holds about as much as anywhere, however deep
#[test]
fn a_floor_over_any_corner_holds_no_more_than_elsewhere() {
    for (name, mesh, chart, faces) in [
        ("the corner of a sheet of quads", sheet(4), "catmull_clark", 1),
        ("an open edge's corner of one triangle", fan(5, true), "loop", 1),
        ("of two", fan(2, true), "loop", 2),
        ("of four", fan(4, true), "loop", 4),
    ] {
        let map = Arc::new(map(&mesh, chart));
        for bits in [20, 40, 80] {
            let points = points_over(&map, faces, bits, 12.0);
            assert!(points < 20_000, "{name}, 2^{bits} cells: a floor of {points} points");
        }
    }
}

/// Over a corner of many faces, away from which tiles get smaller, a floor holds as much deep down as near the surface,
/// neither less and less (nothing but far-off bars 40 halvings down, till 25 December 2026) nor more and more far out,
/// and takes no longer
#[test]
fn a_floor_over_a_corner_of_many_faces_holds_as_much_at_any_depth() {
    for (faces, most) in [(7, 200_000), (8, 400_000), (13, 800_000)] {
        let map = Arc::new(map(&fan(faces, false), "loop"));
        let floor = |bits: usize| {
            let began = Instant::now();
            (points_over(&map, faces, bits, 3000.0), began.elapsed().as_secs_f64())
        };
        let (near, took) = floor(8);
        for bits in [20, 40, 60] {
            let (points, seconds) = floor(bits);
            println!("{faces} faces, 2^{bits} cells: {points} points in {seconds:.2} s, near {near} in {took:.2}");
            assert!((0.8 * near as f64) < points as f64, "{faces} faces, 2^{bits} cells: {points} points for {near}");
            assert!(points < most, "{faces} faces, 2^{bits} cells: a floor of {points} points");
            // (21 levels' cells looked for 700 steps out for the 20 there are, more for each level further)
            assert!(seconds < 5.0 + 10.0 * took, "{faces} faces, 2^{bits} cells: {seconds:.1} s, {took:.1} near");
        }
    }
}

/// Right by an open edge's corner of many faces, where cells are thousands of times longer than wide, a level's cells are
/// the few that come near, found in no time (a hundredth of a second), and among them every one the surface round there
/// is in. (By seven triangles 60 halvings down they were 5,347 for 48, found in 0.7 s, and a floor took 16 s, till 26
/// December 2026)
#[test]
fn the_cells_by_an_open_edges_corner_of_many_faces_are_those_that_come_near() {
    for faces in [4, 7] {
        let map = Arc::new(map(&fan(faces, true), "loop"));
        let (f, k) = corner_of(&map, faces);
        assert_eq!(map.mesh.corner_ends(f, k), [0, 0], "its corner is where u and v are 0");
        for bits in [40usize, 60, 80] {
            // A cell off the corner, and the level of cells twice as big
            let n = IBig::ONE << bits;
            let text = world_text(bits as i64, &map.mesh.key(f, &IBig::ONE, &IBig::ONE, &n));
            let (_, world) = Flown::new(map.clone()).world(&text).unwrap();
            let (m, window) = (&n >> 1, 20.0);
            let ask = walk::Ask {
                m: &m,
                scale: 2.0 * world.rho,
                center: [0.0; 3],
                window,
                cap: 1024,
                start: (f, IBig::ZERO, IBig::ZERO),
                others: None,
                seen: None,
            };
            let find = || {
                let began = Instant::now();
                let found = map.asked(|| walk::cells(&map.mesh, &map.chart(), &world, &ask)).unwrap();
                (found, began.elapsed().as_secs_f64())
            };
            // (the least of three times: other tests run beside it)
            let (found, took) = find();
            let took = took.min(find().1).min(find().1);
            let name = format!("{faces} triangles, 2^{bits} cells");
            assert!(found.face.len() < 600, "{name}: {} cells", found.face.len());
            assert!(took < 0.3, "{name}: {took:.2} s");
            let root = found.roots.iter().find(|root| root.face == f).unwrap();
            // Points of the surface within the window, so many cells along the edge, and off it by what brings them
            // nearest the middle: each is in one of them
            let fine = |x: f64| IBig::from((x * 2f64.powi(50)) as i64);
            let place = |[a, b]: [f64; 2]| {
                let at = [a, b].map(|x| (IBig::ONE << 50) + fine(x));
                let units = map.asked(|| world.offset_at(&map.chart(), f, &at[0], &at[1], &(&n << 50)));
                units.unwrap().map(|x| world.rho * x)
            };
            let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            let mut inside = 0;
            for step in -40..=40 {
                let a = 0.23 * step as f64;
                let mut b = 0.0;
                for _ in 0..20 {
                    let (here, next) = (place([a, b]), place([a, b + 1e-6]));
                    let way: V3 = std::array::from_fn(|x| (next[x] - here[x]) / 1e-6);
                    b = (b - dot(here, way) / dot(way, way)).clamp(-0.99, 4.0);
                }
                let here = place([a, b]);
                if a < -0.99 || dot(here, here).sqrt() > 0.9 * window {
                    continue;
                }
                inside += 1;
                let [i, j] = [a, b].map(|x| (1.0 + x) / 2.0);
                let square = [i.floor(), j.floor()];
                let kind = if i - square[0] + j - square[1] < 1.0 { walk::UP } else { walk::DOWN };
                let its = |t: usize| {
                    let at =
                        [&root.i, &root.j].into_iter().zip(found.coef[t]).map(|(from, step)| from + IBig::from(step));
                    found.face[t] == f as i64 && found.kind[t] == kind && at.eq(square.map(|x| IBig::from(x as i64)))
                };
                assert!((0..found.face.len()).any(its), "{name}: no cell holds the point {here:?}, at {a}, {b}");
            }
            assert!(inside > 4, "{name}: {inside} points within the window");
        }
    }
}

/// Such a cell's bars are still cut into as many pieces as it takes, up to the view's edge: a cell off that corner of a
/// stretched mesh, the bar 14.7 units off is where it is. (With as many pieces a bar as elsewhere, of the few bars left
/// now, it was a tenth of a unit and more aside)
#[test]
fn the_bars_by_an_open_edges_corner_of_many_faces_are_where_the_surface_has_them() {
    let mut mesh = fan(7, true);
    mesh.0.iter_mut().for_each(|p| *p = [p[0], 2.0 * p[1], 4.0 * p[2]]);
    let map = Arc::new(map(&mesh, "loop"));
    let look =
        Look { focal: 1000.0, half_width: 0.011, outline: 0.0909, radius: 12.0, min_bar_px: 0.3, fade: vec![0.3, 1.5] };
    let (f, _) = corner_of(&map, 7);
    let text = world_text(60, &map.mesh.key(f, &IBig::ONE, &IBig::ONE, &(IBig::ONE << 60)));
    let normal = map.asked(|| map.chart().normals(&[f as i64], &[1e-6 / 3.0], &[1e-6 / 3.0])).unwrap()[0];
    let ask = Ask {
        text: &text,
        camera: normal.map(|x| 3.0 * x),
        view: 12.0,
        window: 1.25,
        cells: 4.0,
        look: Some(&look),
        now: 0.0,
        first: true,
        workers: false,
        budget: 60.0,
    };
    let floor = Flown::new(map.clone()).tick(&ask).unwrap().levels.unwrap().written;
    let laid = floor.iter().find(|level| level.0 == 61).unwrap().2.as_ref().unwrap();
    let mut ends: Vec<usize> = laid.face_starts.iter().map(|&start| start as usize).collect();
    ends.push(laid.corner_verts.len());
    // Whether a place is on one of the bars, seen from over them (the surface is flat there, and all but level)
    let on = |[x, y]: [f64; 2]| {
        ends.windows(2).any(|face| {
            let corners = &laid.corner_verts[face[0]..face[1]];
            let at = |k: usize| [0, 1].map(|c| laid.vertices[3 * corners[k % corners.len()] as usize + c] as f64);
            let crossed = (0..corners.len()).filter(|&k| {
                let (a, b) = (at(k), at(k + 1));
                (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0]
            });
            crossed.count() % 2 == 1
        })
    };
    let strip = (0..1000).map(|n| [-14.72 + 0.006 * (n % 10) as f64, -8.0 + 0.016 * n as f64]);
    let held = strip.filter(|&at| on(at)).count();
    assert!((180..240).contains(&held), "{held} of 1000 places are on a bar, for some 210");
}

/// The point below by such corners is the surface's own, and the nearest: over the corner of a flat sheet of one quad,
/// 51 halvings down, it was told 4.3 units off with the sheet 0.7 below, and by a house's corner, 25 down, 6e-4 of a
/// unit off the surface it's said to be on
#[test]
fn the_point_below_is_the_surfaces_own_by_a_corner() {
    for (name, mesh, chart, text, at, high) in [
        (
            "a flat sheet's corner",
            sheet(1),
            "catmull_clark",
            "51 1 1 400 0",
            [-6.58352372280844, -0.546947841890278, 0.7145105379715143],
            Some(0.7145105379715143),
        ),
        (
            "a house's eaves",
            house(),
            "stam_loop",
            "25 0 5 0 0",
            [-0.00024382338408079213, -0.208826026594646, 0.09375483763335468],
            None,
        ),
    ] {
        let map = Arc::new(map(&mesh, chart));
        let (_, world) = Flown::new(map.clone()).world(text).unwrap();
        let found = map.asked(|| below(&map.mesh, &map.chart(), &map.search, &world, at, None)).unwrap();
        // (its place told by whole numbers, 2^40 times finer: exactly)
        let fine = |base: &IBig, d: f64| (base << 40) + IBig::from((d * 2f64.powi(40)) as i128);
        let [i, j] = [fine(&found.base.0, found.d[0]), fine(&found.base.1, found.d[1])];
        let own = map.asked(|| world.offset_at(&map.chart(), found.face, &i, &j, &(&world.n << 40))).unwrap();
        let length = |a: V3, b: V3| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
        assert!(length(own, found.foot) < 1e-6, "{name}: the point below {:?}, and there it's {own:?}", found.foot);
        let height = length(at, found.foot);
        assert!(high.is_none_or(|high| (height - high).abs() < 1e-6), "{name}: {height} high for {high:?}");
    }
}

/// Nor is any point of the surface nearer by an open edge's corner of many faces, where it bends right by the corner as
/// it does further off, and two faces may each have a dip under the drone: none of those of a grid that's as much finer
/// as it's nearer the corner, on every face round it. (Of these 900 places 21 were up to 5% too far off, till 26
/// December 2026)
#[test]
fn nothing_is_nearer_than_the_point_below_by_an_open_edges_corner_of_many_faces() {
    let length = |a: V3| a.iter().map(|x| x * x).sum::<f64>().sqrt();
    let mut wrong = Vec::new();
    for faces in [4, 5, 7] {
        // (folded up and down round the corner)
        let mut mesh = fan(faces, true);
        mesh.0.iter_mut().for_each(|p| p[2] += 1.5 * p[0].hypot(p[1]) * (3.0 * p[1].atan2(p[0])).cos());
        let map = Arc::new(map(&mesh, "loop"));
        let (f, k) = corner_of(&map, faces);
        for bits in [36usize, 40, 60] {
            let n = IBig::ONE << bits;
            let ends = |g: usize, k: usize| map.mesh.corner_ends(g, k).map(|end| &n * IBig::from(end));
            let [i, j] = ends(f, k);
            let text = world_text(bits as i64, &map.mesh.key(f, &i, &j, &n));
            let (_, world) = Flown::new(map.clone()).world(&text).unwrap();
            // The grid: from a millionth of a cell off the corner to 8 of them, half as far again each time
            let steps: Vec<f64> = (-34..=5).map(|x| 1.5f64.powi(x)).chain([0.0]).collect();
            let vertex = map.mesh.face_corners(f)[k];
            let mut surface: Vec<V3> = Vec::new();
            for (g, k) in (0..map.mesh.len()).flat_map(|g| (0..3).map(move |k| (g, k))) {
                if map.mesh.face_corners(g)[k] != vertex {
                    continue;
                }
                // (a triangle's two ways from its corner k)
                let ways: [[i64; 2]; 2] = [[[1, 0], [0, 1]], [[-1, 0], [-1, 1]], [[0, -1], [1, -1]]][k];
                let fine = |x: f64| IBig::from((x * 2f64.powi(60)) as i128);
                for (a, b) in steps.iter().flat_map(|a| steps.iter().map(move |b| (*a, *b))) {
                    let at = [0, 1].map(|w| {
                        (&ends(g, k)[w] << 60) + fine(a) * IBig::from(ways[0][w]) + fine(b) * IBig::from(ways[1][w])
                    });
                    let place = map.asked(|| world.offset_at(&map.chart(), g, &at[0], &at[1], &(&n << 60)));
                    surface.push(place.unwrap().map(|x| world.rho * x));
                }
            }
            let mut dice = common::Dice::new(faces as u64);
            for _ in 0..100 {
                let way = [0; 3].map(|_| 2.0 * dice.roll() - 1.0);
                let far = 3f64.powf(2.0 * dice.roll() - 1.0) / length(way);
                let p = way.map(|x| far * x);
                let found = map.asked(|| below(&map.mesh, &map.chart(), &map.search, &world, p, None)).unwrap();
                let off = |at: &V3| length([0, 1, 2].map(|x| p[x] - at[x]));
                let nearest = surface.iter().map(off).fold(f64::INFINITY, f64::min);
                if off(&found.foot) > 1.003 * nearest {
                    wrong.push(format!("{faces} at 2^{bits}, {p:?}: {:.4} off for {nearest:.4}", off(&found.foot)));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} places: {:#?}", wrong.len(), &wrong[..wrong.len().min(8)]);
}
