//! A cells map's 3D frames on all of the mesh that comes near the drone, not that alone which its faces lead to over their
//! sides: where two parts of the mesh cross with no side in common (as the monkey's eyes and its head), on both walls of
//! a narrow gap, joined only by a way round thousands of cells long, and on both sides of a face bent back on itself.
//! The same frames whichever side's point is taken for the one below the drone. They stood on that side alone (the parts
//! till 25 December 2026, the gaps and the bent faces till 26 December: by the smooth monkey's ears a level lacked up to
//! three quarters of its posts and beams).

mod common;

use common::{Dice, Gap, Joined, V3, cells, cube, length, less, made};
use dashu::integer::IBig;
use eternal_return_engine::below::{Below, Others, World, below, below_from, elsewhere};
use eternal_return_engine::levels::Levels;
use eternal_return_engine::mesh::Key;
use eternal_return_engine::mesh_giants::GiantShape;
use eternal_return_engine::mesh_pieces::{Beyond, Pieces};
use eternal_return_engine::own_reach::Seen;
use eternal_return_surface::frames::Ground;
use eternal_return_surface::frames_ground::{OnSurface, Wholes};
use eternal_return_surface::{Surface, Today, shape, world_text};
use serde_json::json;
use std::sync::Arc;

type Sides = [OnSurface; 2];

/// Two boxes, the second set off from the first along all three axes, as big or smaller by `size`
fn crossed(chart: &str, size: f64) -> Surface {
    let (mut points, mut faces) = cube();
    points.extend(cube().0.iter().map(|p| [size * p[0] + 0.6, size * p[1] + 0.4, size * p[2] + 0.7]));
    faces.extend(cube().1.iter().map(|f| f.iter().map(|v| v + 8).collect::<Vec<_>>()));
    made(cells(&(points, faces), chart, "0 0 0 0 0", 2))
}

/// Posts and beams as the smooth monkey's: a post a third of a cell high, a beam at its top
fn pieces() -> Arc<GiantShape> {
    let square = |low: f64, high: f64| json!([[low, -0.03], [high, -0.03], [high, 0.03], [low, 0.03]]);
    let list = json!([
        {"on": "vertex", "axes": "xy", "polygon": square(-0.03, 0.03), "low": -0.025, "high": 0.38},
        {"on": "edge", "axes": "xy", "polygon": square(-0.02, 1.02), "low": 0.31, "high": 0.35},
    ]);
    Arc::new(GiantShape::of(&shape::pieces(&list).unwrap()))
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A world `halvings` deep with its anchor by where the two parts cross: walked there from one some 40 halvings coarser
/// at a time, along the first part's surface to where it meets the second one's plane
fn crossing(map: &Surface, halvings: i64) -> (String, World) {
    let chart = map.chart();
    let mut depth = halvings.min(20);
    let first = (0..6).find_map(|face| {
        let half = IBig::ONE << (depth as usize - 1);
        let world = World::new(IBig::ONE << depth as usize, map.rho, face, half.clone(), half);
        let near = map.asked(|| elsewhere(&map.mesh, &chart, &map.search, &world, [0.0; 3], 1e300, face)).unwrap();
        let over = map.asked(|| below(&map.mesh, &chart, &map.search, &world, [0.0; 3], None)).unwrap();
        let (n, other) = (over.normal.unwrap(), near.into_iter().next()?.at);
        (n[2] > 0.5 && dot(n, other.normal.unwrap()).abs() < 0.7).then_some((face, world))
    });
    let (_, mut world) = first.expect("a face the other part goes through");
    loop {
        for _ in 0..12 {
            let own = map.asked(|| below(&map.mesh, &chart, &map.search, &world, [0.0; 3], None)).unwrap();
            let all = map.asked(|| elsewhere(&map.mesh, &chart, &map.search, &world, [0.0; 3], 1e300, own.face));
            let other = all.unwrap().remove(0).at;
            let (n, m) = (own.normal.unwrap(), other.normal.unwrap());
            let along = dot(n, m);
            let far = dot(m, other.foot) / (1.0 - along * along);
            let to = [0, 1, 2].map(|k| far * (m[k] - along * n[k]));
            // (on along its own part: the other one is as near there)
            let from = (own.face, own.base.0.clone(), own.base.1.clone());
            let next = map.asked(|| below_from(&map.mesh, &chart, &map.search, &world, to, from.clone())).unwrap();
            let whole = |x: f64| IBig::try_from(x.round()).unwrap();
            let point = [&next.base.0 + whole(next.d[0]), &next.base.1 + whole(next.d[1])];
            world = World::new(world.n.clone(), map.rho, next.face, point[0].clone(), point[1].clone());
            if length(to) < 1.0 {
                break;
            }
        }
        if depth == halvings {
            let key = map.mesh.key(world.face, &world.u, &world.v, &world.n);
            return (world_text(halvings, &key), world);
        }
        let finer = (depth + 40).min(halvings);
        let by = (finer - depth) as usize;
        world = World::new(&world.n << by, map.rho, world.face, &world.u << by, &world.v << by);
        depth = finer;
    }
}

/// The ground under a camera, its point below on either side: the one it's over and the other
fn grounds(map: &Arc<Surface>, text: &str, world: &Arc<World>, levels: i64, camera: V3, feet: [Below; 2]) -> Sides {
    feet.map(|below| {
        let today = Today { text: text.to_owned(), world: world.clone(), levels, below };
        OnSurface::new(map, &Arc::new(Levels::default()), &Arc::new(Wholes::default()), &today, camera, 0.0).unwrap()
    })
}

/// Where each piece of a kind stands (map units), those within reach of the camera
fn standing(pieces: &Pieces, kind: u8, camera: V3, reach: f64) -> Vec<V3> {
    let at = |r: usize| [0, 1, 2].map(|k| pieces.origin[k] + pieces.scale * pieces.distance_points[r][k]);
    let of = (0..pieces.kinds.len()).filter(|&r| pieces.kinds[r] == kind).map(at);
    of.filter(|&p| length(less(p, camera)) <= reach).collect()
}

/// Two lists of points the same, each point's nearest within `rough`
fn same(what: &str, a: &[V3], b: &[V3], rough: f64) {
    assert_eq!(a.len(), b.len(), "{what}");
    for p in a {
        let off = b.iter().map(|q| length(less(*p, *q))).fold(f64::INFINITY, f64::min);
        assert!(off <= rough, "{what}: {p:?} is {off} from any of the other's");
    }
}

/// The levels near a camera built round either side's point: some of the posts of each on either side, and the same posts
/// and beams as far as both reach. How many levels were compared
fn both_have_all(what: &str, map: &Surface, sides: &Sides, shape: &Arc<GiantShape>, camera: V3) -> usize {
    let levels = sides[0].today().levels;
    // The camera from each side's point, and how far it's there
    let over = sides.each_ref().map(|side| less(camera, side.today().below.foot.map(|x| map.rho * x)));
    let far = length(over[0]).max(length(over[1]));
    // (a post is on the side whose plane at its point it's nearest)
    let on = |pieces: &Pieces| -> [usize; 2] {
        let mut counts = [0; 2];
        for p in standing(pieces, 0, camera, f64::INFINITY) {
            let off = over.map(|up| (dot(less(p, camera), up) / length(up) + length(up)).abs());
            counts[usize::from(off[1] < off[0])] += 1;
        }
        counts
    };
    let mut compared = 0;
    for level in [levels, levels - 2, levels - 5].into_iter().filter(|&level| level > 0) {
        let size = sides[0].sizes(&[level])[0];
        let built = sides.each_ref().map(|side| side.level(shape, level, [0.0; 3], 12.0, Seen::ALL)().unwrap());
        // (as far as both reach on both sides, each round its own lattice point: out to the smaller cells')
        let cells = built.each_ref().map(|p| p.center.2 * p.scale);
        let off = built.each_ref().map(|p| {
            let middle = [0, 1, 2].map(|k| p.origin[k] + p.scale * p.center.0[k]);
            length(less(middle, camera))
        });
        let within = 0.8 * (12.0 * cells[0].min(cells[1]) - off[0].max(off[1]));
        if within < far.max(size) {
            continue;
        }
        compared += 1;
        for pieces in &built {
            let counts = on(pieces);
            println!("{what}, level {level}: {counts:?} posts on the sides");
            assert!(counts.iter().all(|&n| n > 4), "{what}, level {level}: {counts:?} posts on the sides");
        }
        for kind in [0, 1] {
            let [a, b] = built.each_ref().map(|p| standing(p, kind, camera, within));
            same(&format!("{what}, level {level}, kind {kind}"), &a, &b, 1e-6 * within);
        }
    }
    compared
}

#[test]
fn both_parts_have_their_frames_at_the_crease() {
    let shape = pieces();
    let mut dice = Dice::new(7);
    let mut compared = 0;
    for (chart, size) in [("bilinear", 1.0), ("bilinear", 0.55), ("catmull_clark", 1.0), ("catmull_clark", 0.55)] {
        let map = Arc::new(crossed(chart, size));
        for halvings in [12, 40, 150, 1060] {
            let (text, world) = crossing(&map, halvings);
            let world = Arc::new(world);
            let (levels, read) = World::from_text(&text, map.rho, 2, &map.mesh).unwrap();
            assert_eq!((levels, &read.n), (halvings, &world.n));
            for cast in 0..2 {
                let what = format!("{chart} x {size}, {halvings} halvings, cast {cast}");
                let out = 20.0 * dice.roll();
                let camera = [0, 1, 2].map(|_| out * (dice.roll() - 0.5));
                let chart = map.chart();
                let own = map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, None)).unwrap();
                let other = map.asked(|| elsewhere(&map.mesh, &chart, &map.search, &world, camera, 1e300, own.face));
                let feet = [own, other.unwrap().remove(0).at];
                let sides = grounds(&map, &text, &world, levels, camera, feet);
                compared += both_have_all(&what, &map, &sides, &shape, camera);
                giants(&what, &map, &sides, &shape, levels, camera);
            }
        }
    }
    assert!(compared > 60, "{compared} levels compared");
}

/// A narrow gap's two walls, the camera between them
#[test]
fn both_walls_of_a_narrow_gap_have_their_frames() {
    let shape = pieces();
    let mut dice = Dice::new(11);
    let (mut compared, mut with) = (0, 0);
    for (joined, smooth, triangles) in [
        (Joined::Wedge, false, false),
        (Joined::Bottle, true, false),
        (Joined::Bottle, false, true),
        (Joined::Case, false, false),
        (Joined::Case, true, true),
    ] {
        // (a smooth gap is told by floats: no narrower)
        let deepest = if smooth { 24 } else { 150 };
        for (depth, wide) in [(9, 6.0), (14, 3.0), (deepest, 4.0)] {
            let gap = Gap { joined, smooth, triangles, rule: None, depth, wide };
            let (map, face, _) = gap.made(dice.roll() < 0.5, [0.35, 0.4]);
            let what = format!("{joined:?}, smooth {smooth}, triangles {triangles}, {depth} down, {wide} wide");
            let (levels, world) = World::from_text(&map.text, map.rho, 2, &map.mesh).unwrap();
            let (map, world) = (Arc::new(map), Arc::new(world));
            let chart = map.chart();
            // The point on the other wall than a face nearest a camera
            let other = |camera: V3, own: usize| {
                let look =
                    || Others::new(&map.mesh, &chart, &map.search, &world, camera, 1.5 * wide)?.next(&|f| f == own);
                map.asked(look).unwrap().unwrap_or_else(|| panic!("{what}: no far wall")).at
            };
            let between = 0.3 + 0.4 * dice.roll();
            let camera = other([0.0; 3], face).foot.map(|x| between * map.rho * x);
            let own = map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, None)).unwrap();
            let feet = [own.clone(), other(camera, own.face)];
            let sides = grounds(&map, &map.text, &world, levels, camera, feet);
            compared += both_have_all(&what, &map, &sides, &shape, camera);
            with += giants(&what, &map, &sides, &shape, levels, camera);
        }
    }
    assert!(compared > 40 && with > 40, "{compared} levels compared, {with} of beams bigger than the view");
}

/// A smooth face bent round the rim of a thin plate, the camera between its two sides
#[test]
fn both_sides_of_a_bent_face_have_their_frames() {
    let shape = pieces();
    let (points, faces) = cube();
    let thin = |by: f64| (points.iter().map(|[x, y, z]| [by * x, *y, *z]).collect::<Vec<V3>>(), faces.clone());
    let mut compared = 0;
    for (halvings, by) in [(6usize, 0.1), (7, 0.05), (9, 0.02)] {
        let mesh = thin(by);
        // A face of the rim, and whether its u runs from one side of the plate to the other, or its v
        let across = |a: usize, b: usize| mesh.0[a][0] != mesh.0[b][0];
        let rim = (0..6).find(|&f| across(mesh.1[f][0], mesh.1[f][1]) || across(mesh.1[f][1], mesh.1[f][2])).unwrap();
        let along_u = across(mesh.1[rim][0], mesh.1[rim][1]);
        let map = made(cells(&mesh, "catmull_clark", "0 0 0 0 0", 2));
        let n = IBig::ONE << halvings;
        for part in [16, 8] {
            let ends = [&n / IBig::from(part), &n - &n / IBig::from(part)].map(|x| {
                let half = &n / IBig::from(2);
                if along_u { (rim, x, half) } else { (rim, half, x) }
            });
            let text = world_text(halvings as i64, &map.mesh.key(rim, &ends[0].1, &ends[0].2, &n));
            let map = Arc::new(made(cells(&mesh, "catmull_clark", &text, 2)));
            let (levels, world) = World::from_text(&text, map.rho, 2, &map.mesh).unwrap();
            let (world, chart) = (Arc::new(world), map.chart());
            let there = map.asked(|| world.offset_at(&chart, rim, &ends[1].1, &ends[1].2, &world.n)).unwrap();
            let camera = there.map(|x| 0.5 * map.rho * x);
            let feet = ends.each_ref().map(|end| {
                map.asked(|| below_from(&map.mesh, &chart, &map.search, &world, camera, end.clone())).unwrap()
            });
            let what = format!("a face {halvings} halvings down, 1/{part} from its ends");
            let sides = grounds(&map, &text, &world, levels, camera, feet);
            compared += both_have_all(&what, &map, &sides, &shape, camera);
            giants(&what, &map, &sides, &shape, levels, camera);
        }
    }
    assert!(compared > 12, "{compared} levels compared");
}

/// The giant levels round the camera: the same faces from either side's point below. How many have any
fn giants(what: &str, map: &Surface, sides: &Sides, shape: &Arc<GiantShape>, levels: i64, camera: V3) -> usize {
    let window = 60.0;
    let asked: Vec<(i64, f64, f64)> =
        (0..=levels - 5).filter(|l| *l < 5 || *l > levels - 12).map(|l| (l, window, sides[0].sizes(&[l])[0])).collect();
    let built = sides.each_ref().map(|side| side.giants(shape, asked.clone(), 20.0)().unwrap());
    let mut with = 0;
    for (a, b) in built[0].iter().zip(&built[1]) {
        assert_eq!(a.level, b.level);
        let middles = |level: &eternal_return_engine::mesh_giants::Level| -> Vec<V3> {
            let Some((corners, sizes, _)) = &level.faces else { return Vec::new() };
            let mut at = 0;
            let mut out = Vec::new();
            for &n in sizes {
                let face = &corners[at..at + 3 * n as usize];
                let middle = [0, 1, 2].map(|k| face.iter().skip(k).step_by(3).sum::<f64>() / n as f64);
                // (from the camera. A piece that's in a corner of the window alone, further than its half side, may be left)
                out.extend((length(middle) < window).then_some(middle));
                at += 3 * n as usize;
            }
            out
        };
        let (a_faces, b_faces) = (middles(a), middles(b));
        with += usize::from(!a_faces.is_empty());
        same(&format!("{what}, giant level {}, camera {camera:?}", a.level), &a_faces, &b_faces, 1e-6 * window);
    }
    println!("{what}: {with} of {} giant levels with faces, over {} parts", asked.len(), map.mesh.part_count());
    with
}

/// A smooth box's walk comes to all there is by itself
#[test]
fn a_box_has_nothing_beyond_its_walk() {
    let map = made(cells(&cube(), "catmull_clark", "8 0 0 0 0", 2));
    let (levels, world) = World::from_text(&map.text, map.rho, 2, &map.mesh).unwrap();
    let chart = map.chart();
    let m = IBig::ONE << 8;
    let (face, i, j) = map.mesh.params(&Key::Vertex(0), &m).remove(0);
    let center = (face, i, j, m);
    let beyond = || {
        let mut beyond = Beyond::new(&map.mesh, &chart, &map.search, &world, levels, 2, levels, &center, 20.0, None)?;
        let mut found = 0;
        let key = map.mesh.key(face, &center.1, &center.2, &center.3);
        map.mesh.near_from(&chart, &center.3, &key, 20.0, false, None, &mut |walked| {
            let next = beyond.next(walked)?;
            found += usize::from(next.is_some());
            Ok(next)
        })?;
        Ok(found)
    };
    assert_eq!(map.asked(beyond).unwrap(), 0);
}
