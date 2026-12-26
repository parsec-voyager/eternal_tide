//! A smooth map's level drawn from its faces' models (a rule's tiles: the fine ones as supertiles, a coarse one cut near
//! the foot) has its tiles where the surface is, by a corner of three faces or of five too, and on a narrow gap's far
//! wall. There a face's parameters have no second order and their first is 0 or without end, and a level whose tiles
//! start from that corner took its shape from there: at any depth its bars were off by nearly all their distance,
//! hanging in the sky beside a smooth Penrose cube or not there at all (26 December 2026).

mod common;

use common::{Dice, Gap, Joined, Mesh, V3, cells, cube, icosahedron, length, less, made};
use dashu::integer::IBig;
use dashu::rational::RBig;
use eternal_return_engine::below::{World, below};
use eternal_return_engine::levels::Here;
use eternal_return_engine::numbers::float_rational;
use eternal_return_engine::sub_ground::{self, RungFace};
use eternal_return_surface::{Surface, world_text};
use serde_json::json;

/// How far the drone sees and how high it is (map units); what a bar may stray of its distance, as the game has it
/// (sub_patches.rs)
const SIGHT: f64 = 12.0;
const HEIGHT: f64 = 1.5;
const FLAT: f64 = 0.25 * 0.002;

/// A smooth map of Penrose tiles
fn tiled(mesh: &Mesh, text: &str) -> Surface {
    let mut data = cells(mesh, "catmull_clark", text, 2);
    data["rule"] = json!({"name": "penrose"});
    data["motif"] = json!({"style": "hankin54", "half_width": 0.03, "outline": 0.2});
    data["faces"] = json!({"rhomb_kind": vec![1; mesh.1.len()]});
    made(data)
}

/// Thirty quads: twelve corners of five of them, twenty of three
fn thirty() -> Mesh {
    let (mut points, triangles) = icosahedron();
    let first = points.len();
    for t in &triangles {
        points.push([0, 1, 2].map(|k| 0.4 * t.iter().map(|&i| points[i][k]).sum::<f64>()));
    }
    let mut faces = Vec::new();
    for (g, t) in triangles.iter().enumerate() {
        for (a, b) in (0..3).map(|k| (t[k], t[(k + 1) % 3])).filter(|(a, b)| a < b) {
            let beyond = |o: &Vec<usize>| (0..3).any(|k| o[k] == b && o[(k + 1) % 3] == a);
            faces.push(vec![a, first + triangles.iter().position(beyond).unwrap(), b, first + g]);
        }
    }
    (points, faces)
}

/// The mesh's map `depth` levels down at (u, v) of face f, and the drone's place over it: HEIGHT up, a little aside
fn over(mesh: &Mesh, depth: usize, f: usize, [u, v]: [f64; 2]) -> (Surface, V3) {
    let map = tiled(mesh, "0 0 0 0 0");
    let n = IBig::ONE << depth;
    let [i, j] = [u, v].map(|x| (RBig::from(n.clone()) * float_rational(x).unwrap()).round());
    // (a corner has no normal of its own in floats)
    let up = map.asked(|| map.chart().normals(&[f as i64], &[u.max(1e-9)], &[v.max(1e-9)])).unwrap()[0];
    let aside = [0.13, -0.21, 0.17];
    let p = [0, 1, 2].map(|k| HEIGHT * (up[k] + aside[k]));
    (tiled(mesh, &world_text(depth as i64, &map.mesh.key(f, &i, &j, &n))), p)
}

/// The x whose point (x, x) of face f is `off` map units from its first corner, `depth` levels down
fn from_corner(mesh: &Mesh, depth: usize, f: usize, off: f64) -> f64 {
    let map = tiled(mesh, "0 0 0 0 0");
    let at = |x: f64| map.points(&[f as i64], &[x], &[x]).unwrap()[0];
    let (mut lo, mut hi) = (0.0, 0.4);
    for _ in 0..80 {
        let middle = 0.5 * (lo + hi);
        let far = length(less(at(middle), at(0.0))) * (depth as f64).exp2();
        *(if far < off { &mut lo } else { &mut hi }) = middle;
    }
    hi
}

/// A level as it was found: how many map units a tile is, whether it may be drawn as supertiles and cut near the foot,
/// and how many of its tiles' places in sight are on the face the drone is over and on others
struct Seen {
    unit: f64,
    whole: bool,
    near: bool,
    own: usize,
    others: usize,
}

/// Every level of the map as the game would draw it from its faces' models with the drone at p: those that stray from
/// the surface no more than a bar may have each tile's place within `share` of how far it is
fn look(map: &Surface, depth: usize, p: V3, share: f64, what: &str) -> Vec<Seen> {
    let chart = map.chart();
    let (_, world) = World::from_text(&map.text, map.rho, 2, &map.mesh).unwrap();
    let of = map.levels_map(&chart).unwrap();
    let rule = of.rule;
    let under = map.asked(|| below(&map.mesh, &chart, &map.search, &world, p, None)).unwrap();
    let here = Here { text: &map.text, world: &world, levels: depth as i64 };
    let point_below = map.asked(|| sub_ground::below_seen(&of, &here, &under)).unwrap().unwrap();
    let unit = |d: i64| map.rho * rule.shrink_float(d, depth as i64);
    let (mut found, mut parent) = (Vec::new(), None);
    for d in (0..).take_while(|&d| unit(d) > 0.4) {
        let (unit, small) = (unit(d), rule.shrink_float(d, 0));
        // (wide enough for the finer ones' too)
        let window = (SIGHT + 11.0 * unit).min(1e7);
        let mut rung =
            map.asked(|| sub_ground::cut_rung(&of, &here, &under, parent.clone(), d, window, under.foot)).unwrap();
        let whole_rung = rung.clone();
        let level = rung.level.clone();
        let (mut stray, mut near_stray, mut worst) = (0.0f64, 0.0f64, [0.0f64; 2]);
        let (mut own, mut others) = (0, 0);
        for face in rung.faces.iter_mut() {
            let root = &level.roots[&face.face];
            let over = face.face as usize == under.face;
            let exact = over.then(|| sub_ground::below_at(rule, &point_below, root, d));
            let point = over.then_some(under.foot);
            let place = |face: &RungFace| exact.unwrap_or_else(|| sub_ground::from_root(face, under.foot));
            // (in one tick, and in the next)
            let mut off = 0.0;
            for _ in 0..2 {
                let (at, reach) = (place(face), SIGHT / unit * narrow(face, unit));
                off = map.asked(|| sub_ground::fitted(&of, &level, face, at, reach, FLAT * HEIGHT, point)).unwrap();
            }
            stray = stray.max(off);
            let at = place(face);
            let local = map.asked(|| sub_ground::local(&of, &level, face, at, point)).unwrap();
            let box_corner = 1.25 * 2f64.sqrt() * SIGHT / unit * narrow(&local, unit);
            if sub_ground::tiles_near(rule, &whole_rung, face, at, 5.0 * SIGHT / unit) {
                let off = map.asked(|| sub_ground::local_stray(&of, &level, &local, at, box_corner)).unwrap();
                near_stray = near_stray.max(off);
            }
            // The tiles' places on the face
            let placed = root.placed.unwrap();
            let (ex, ey) = (of.faces.frames.ev_x[face.face as usize], of.faces.frames.ev_y[face.face as usize]);
            let m = IBig::ONE << (depth + 40);
            for q in face.rows.iter().step_by(1 + face.rows.len() / 500).map(|&t| level.rel[t]).chain(exact) {
                let step = [small * (q[0] - q[1] * ex / ey), small * q[1] / ey];
                let uv = [0, 1].map(|a| {
                    let [uv, rest, step] = [placed.uv[a], placed.rest[a], step[a]].map(|x| float_rational(x).unwrap());
                    uv + rest + step
                });
                if uv.iter().any(|x| *x < RBig::ZERO || *x > RBig::ONE) {
                    continue;
                }
                let [i, j] = uv.map(|x| (x * RBig::from(m.clone())).round());
                let truth = map.asked(|| world.offset_at(&chart, face.face as usize, &i, &j, &m)).unwrap();
                let truth = truth.map(|x| x * map.rho);
                let far = length(less(truth, under.foot));
                if far > SIGHT || (q[0] - at[0]).hypot(q[1] - at[1]) > box_corner {
                    continue;
                }
                *(if over { &mut own } else { &mut others }) += 1;
                for (most, model) in worst.iter_mut().zip([&*face, &local]) {
                    let on = model.surface_at(q);
                    let on = [0, 1, 2].map(|k| on[k] + model.place[k]);
                    *most = most.max(length(less(on, truth)) / far.max(HEIGHT));
                }
            }
        }
        let [whole, near] =
            [("as supertiles", stray, worst[0]), ("cut near", near_stray, worst[1])].map(|(way, off, worst)| {
                let drawn = off <= FLAT * SIGHT;
                assert!(
                    !drawn || worst < share,
                    "{what}, level {d} ({unit:.1} a tile), {way}: {worst:.3} of its distance off"
                );
                drawn
            });
        found.push(Seen { unit, whole, near, own, others });
        parent = Some(level);
    }
    found
}

/// How many more of a face's level units the sight is across where the face is squeezed (sub_patches.rs)
fn narrow(face: &RungFace, unit: f64) -> f64 {
    let [a, b] = face.frame;
    let c = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    (unit * length(a).max(length(b)) / length(c)).clamp(1.0, 4.0)
}

#[test]
fn a_smooth_maps_big_tiles_are_on_it_by_its_corners() {
    let (mut looked, mut drawn) = (0, 0);
    // (faces whose first corner is one of three faces, or of five: a level's tiles start from there)
    for (name, mesh) in [("a cube", cube()), ("thirty quads", thirty())] {
        for (depth, off) in [(12, 300.0), (12, 1e9), (26, 30.0), (40, 3.0), (40, 300.0), (40, 1e9)] {
            let x = from_corner(&mesh, depth, 0, off);
            let (map, p) = over(&mesh, depth, 0, [x, x]);
            let what = format!("{name}, {depth} down, {off} from a corner");
            let found = look(&map, depth, p, 0.01, &what);
            looked += found.iter().map(|level| level.own + level.others).sum::<usize>();
            drawn += found.iter().filter(|level| level.whole || level.near).count();
        }
    }
    println!("{looked} places looked at, {drawn} levels drawn");
    assert!(looked > 5000 && drawn > 200, "{looked} places looked at, {drawn} levels drawn");
}

/// Anywhere: a face's root may be at a corner it isn't near, and the drone behind a corner of the next one
#[test]
fn a_smooth_maps_big_tiles_are_on_it_anywhere() {
    let (mut drawn, mut dice) = (0, Dice::new(1));
    for mesh in [cube(), thirty()] {
        for _ in 0..40 {
            let (depth, f) = (10 + dice.below(18), dice.below(mesh.1.len()));
            // (half of them toward a corner)
            let toward = if dice.roll() < 0.5 { 1.0 } else { (-12.0 * dice.roll()).exp2() };
            let at = [0, 1].map(|_| {
                let (end, x) = (dice.below(2) as f64, dice.roll());
                end + toward * (x - end)
            });
            let (map, p) = over(&mesh, depth, f, at);
            let what = format!("{} faces, {depth} down on face {f} at {at:?}", mesh.1.len());
            let found = look(&map, depth, p, 0.03, &what);
            drawn += found.iter().filter(|level| level.whole || level.near).count();
        }
    }
    println!("{drawn} levels drawn");
    assert!(drawn > 1500, "{drawn} levels drawn");
}

/// By a side of a face a coarse level's tile reaches over from the next face: its bars are drawn from under the drone,
/// however deep, not from as far as the face they start on goes
#[test]
fn a_tile_that_reaches_over_a_side_is_right_under_the_drone() {
    for (u, v) in [(0.1, 0.004), (0.004, 0.1)] {
        let (map, p) = over(&cube(), 26, 0, [u, v]);
        let found = look(&map, 26, p, 0.01, "by a side");
        let coarse: Vec<_> = found.iter().filter(|level| level.unit > 100.0 * SIGHT).collect();
        assert!(coarse.len() > 15 && coarse.iter().all(|level| level.near), "a coarse level left to a build");
    }
}

#[test]
fn a_narrow_gaps_far_wall_has_its_big_tiles() {
    let (depth, wide) = (12, 6.0);
    let gap = Gap { joined: Joined::Case, smooth: true, triangles: false, rule: Some("penrose"), depth, wide };
    let (map, ..) = gap.made(false, [0.35, 0.4]);
    let found = look(&map, depth, [HEIGHT, 0.1, -0.2], 0.01, "a narrow gap");
    let far: usize = found.iter().filter(|level| level.whole).map(|level| level.others).sum();
    let near = found.iter().filter(|level| level.near).count();
    println!("{far} places on the far wall, {near} levels cut near");
    assert!(far > 30 && near > 5, "{far} places on the far wall, {near} levels cut near");
}
