//! A cells map's 3D frames where two parts of its mesh cross, with no side in common (as the monkey's eyes and its head):
//! on both, however deep, and the same whichever part's point is taken for the one below the drone. They stood on that
//! part alone, and stopped at the crease (25 December 2026).

mod common;

use common::{Dice, V3, cells, cube, length, less, made};
use dashu::integer::IBig;
use eternal_return_engine::below::{Below, World, below, below_from, elsewhere};
use eternal_return_engine::levels::Levels;
use eternal_return_engine::mesh::Key;
use eternal_return_engine::mesh_giants::GiantShape;
use eternal_return_engine::mesh_pieces::{self, Pieces};
use eternal_return_surface::frames::Ground;
use eternal_return_surface::frames_ground::{OnSurface, Wholes};
use eternal_return_surface::{Surface, Today, shape, world_text};
use serde_json::json;
use std::sync::Arc;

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

/// The ground under a camera, its point below on either part: the first one's and the other's
fn grounds(map: &Arc<Surface>, text: &str, world: &Arc<World>, levels: i64, camera: V3) -> [OnSurface; 2] {
    let chart = map.chart();
    let own = map.asked(|| below(&map.mesh, &chart, &map.search, world, camera, None)).unwrap();
    let all = map.asked(|| elsewhere(&map.mesh, &chart, &map.search, world, camera, 1e300, own.face)).unwrap();
    [own, all.into_iter().next().unwrap().at].map(|below: Below| {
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
                let sides = grounds(&map, &text, &world, levels, camera);
                // (a post is on the part it's nearest: by a walk on each, of some twenty)
                let parts = |pieces: &Pieces| -> [usize; 2] {
                    let mut counts = [0; 2];
                    let posts = standing(pieces, 0, camera, f64::INFINITY);
                    for &p in posts.iter().step_by(posts.len() / 20 + 1) {
                        let off = sides.each_ref().map(|side| {
                            let from = &side.today().below;
                            let start = (from.face, from.base.0.clone(), from.base.1.clone());
                            let walk = || below_from(&map.mesh, &map.chart(), &map.search, &world, p, start.clone());
                            map.asked(walk).unwrap().height.abs()
                        });
                        counts[usize::from(off[1] < off[0])] += 1;
                    }
                    counts
                };
                for level in [levels, levels - 2, levels - 5].into_iter().filter(|&level| level > 0) {
                    let size = sides[0].sizes(&[level])[0];
                    let built = sides.each_ref().map(|side| side.level(&shape, level, [0.0; 3], 12.0)().unwrap());
                    for pieces in &built {
                        let counts = parts(pieces);
                        println!("{what}, level {level}: {counts:?} of some twenty posts on the parts");
                        assert!(counts.iter().all(|&n| n >= 1), "{what}, level {level}");
                    }
                    // (as far as both reach on both parts, each round its own lattice point: out to the smaller cells')
                    let cells = built.each_ref().map(|p| p.center.2 * p.scale);
                    let off = built.each_ref().map(|p| {
                        let middle = [0, 1, 2].map(|k| p.origin[k] + p.scale * p.center.0[k]);
                        length(less(middle, camera))
                    });
                    let within = 0.8 * (12.0 * cells[0].min(cells[1]) - off[0].max(off[1]));
                    if within < size {
                        continue;
                    }
                    compared += 1;
                    for kind in [0, 1] {
                        let [a, b] = built.each_ref().map(|p| standing(p, kind, camera, within));
                        same(&format!("{what}, level {level}, kind {kind}"), &a, &b, 1e-6 * within);
                    }
                }
                giants(&what, &map, &sides, &shape, levels, camera);
            }
        }
    }
    assert!(compared > 60, "{compared} levels compared");
}

/// The giant levels round the camera: the same faces from either part's point below
fn giants(what: &str, map: &Surface, sides: &[OnSurface; 2], shape: &Arc<GiantShape>, levels: i64, camera: V3) {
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
}

/// A mesh all of one part has no other to begin on
#[test]
fn a_mesh_of_one_part_starts_nowhere_else() {
    let map = made(cells(&cube(), "catmull_clark", "8 0 0 0 0", 2));
    let (levels, world) = World::from_text(&map.text, map.rho, 2, &map.mesh).unwrap();
    let chart = map.chart();
    let m = IBig::ONE << 8;
    let (face, i, j) = map.mesh.params(&Key::Vertex(0), &m).remove(0);
    let center = (face, i, j, m);
    let starts =
        map.asked(|| mesh_pieces::starts(&map.mesh, &chart, &map.search, &world, levels, 2, levels, &center, 20.0));
    assert!(starts.unwrap().is_empty());
}
