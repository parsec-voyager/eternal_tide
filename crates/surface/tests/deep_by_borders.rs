//! Smooth maps with borders, which no regular piece touches (an open edge, a line between quads and triangles), past
//! 2^32 cells across a face, where the point below is searched for on exact pieces. Till 25 December 2026 there was none
//! there, nor by some corners of seven or eight triangles anywhere on such a map: a dive onto one froze.

mod common;

use common::{Mesh, V3, cells, fan, house, length, less, made, sheet};
use dashu::base::BitTest;
use dashu::integer::IBig;
use eternal_return_engine::below::{Below, World, below};
use eternal_return_engine::numbers::{integer_ratio, quotient};
use eternal_return_surface::Surface;
use eternal_return_surface::floor::Look;
use eternal_return_surface::flown::{Ask, Flown};
use std::sync::Arc;

/// How high the cameras are (the point below is no further than that, however the surface bends)
const HEIGHT: f64 = 3.0;

/// A point of a map, in eighths of a face's side: which face, and where in it
type Spot = (usize, [i64; 2]);

/// The map of a mesh, a point of it on a border or by a corner of a map that has one, and how many halvings down to look
fn spots() -> Vec<(&'static str, Surface, Spot, usize)> {
    let made = |mesh: &Mesh, chart: &str| made(cells(mesh, chart, "0 0 0 0 0", 2));
    let between = {
        let map = made(&house(), "stam_loop");
        let other = |f: usize, s: usize| map.mesh.across(f, s).is_some_and(|g| map.mesh.sides(g) == 3);
        // (a quad's side: from its corner s to the next)
        let quad = (0..map.mesh.len()).filter(|&f| map.mesh.sides(f) == 4);
        let (f, s) = quad.flat_map(|f| (0..4).map(move |s| (f, s))).find(|&(f, s)| other(f, s)).unwrap();
        (f, [[3, 0], [8, 3], [3, 8], [0, 3]][s])
    };
    vec![
        ("a corner of seven triangles", made(&fan(7, false), "loop"), (0, [0, 0]), 200),
        ("a corner of eight triangles", made(&fan(8, false), "loop"), (0, [0, 0]), 200),
        ("an open edge's corner of five triangles", made(&fan(5, true), "loop"), (0, [0, 0]), 200),
        ("an open edge of quads", made(&sheet(4), "catmull_clark"), (0, [3, 0]), 200),
        // (a corner of one quad: 2^200 cells across, a point 3 steps off it along the edges is 2^100 of them into the
        // face, more than a float has digits for)
        ("a corner of the open edge of quads", made(&sheet(4), "catmull_clark"), (0, [0, 0]), 60),
        ("a side between a quad and a triangle", made(&house(), "stam_loop"), between, 200),
    ]
}

/// The world 2^bits cells across a face whose anchor is the spot
fn world(map: &Surface, (face, at): Spot, bits: usize) -> World {
    let [u, v] = at.map(|x| IBig::from(x) << (bits - 3));
    World::new(IBig::ONE << bits, map.rho, face, u, v)
}

/// Where a point below was said to be, from the anchor, against where the surface has it exactly
fn off(map: &Surface, world: &World, found: &Below) -> f64 {
    let finer = 24 + world.n.bit_len();
    let of = |base: &IBig, d: f64| {
        let (over, halvings) = integer_ratio(d).unwrap();
        (base << finer) + ((over << finer) >> halvings)
    };
    let n = &world.n << finer;
    let (i, j) = (of(&found.base.0, found.d[0]), of(&found.base.1, found.d[1]));
    length(less(map.asked(|| world.offset_at(&map.chart(), found.face, &i, &j, &n)).unwrap(), found.foot))
}

/// Cameras HEIGHT over points of the faces round the anchor, `far` from it: in each face toward its corners and its
/// middle
fn cameras(map: &Surface, world: &World, far: f64) -> Vec<V3> {
    let (chart, bits) = (map.chart(), world.n.bit_len() - 1);
    let n = &world.n << (bits + 20);
    let key = map.mesh.key(world.face, &world.u, &world.v, &world.n);
    let mut found = Vec::new();
    for face in 0..map.mesh.len() {
        let Some((i, j)) = map.mesh.param_in(&key, &world.n, face) else { continue };
        let from = [i, j].map(|x| x << (bits + 20));
        // (24ths of a side)
        let ends: &[[i64; 2]] = match map.mesh.sides(face) {
            3 => &[[0, 0], [24, 0], [0, 24], [8, 8]],
            _ => &[[0, 0], [24, 0], [24, 24], [0, 24], [12, 12]],
        };
        for end in ends {
            let way = [0, 1].map(|k| (&n * IBig::from(end[k])) / IBig::from(24) - &from[k]);
            if way.iter().all(|x| *x == IBig::ZERO) {
                continue;
            }
            // Halved till it's no further than `far`
            let (mut near, mut out) = (2 * bits + 20, 0);
            let at = |halvings: usize| [0, 1].map(|k| &from[k] + (&way[k] >> halvings));
            let place = |[i, j]: &[IBig; 2]| map.asked(|| world.offset_at(&chart, face, i, j, &n)).unwrap();
            while near - out > 1 {
                let middle = (near + out) / 2;
                if length(place(&at(middle))) > far { out = middle } else { near = middle }
            }
            let point = at(near);
            // (its normal a millionth of the side further in)
            let middle = if map.mesh.sides(face) == 3 { 1.0 / 3.0 } else { 0.5 };
            let [u, v] = point.each_ref().map(|x| quotient(x, &n)).map(|x| x + 1e-6 * (middle - x));
            let normal = map.asked(|| chart.normals(&[face as i64], &[u], &[v])).unwrap()[0];
            let point = place(&point);
            found.push([0, 1, 2].map(|k| point[k] + HEIGHT * normal[k]));
        }
    }
    found
}

/// A point below everywhere round it, a point of the surface, and no further than one that's known to be there
#[test]
fn theres_a_point_below_by_every_border() {
    for (name, map, spot, deepest) in spots() {
        for bits in [33, 60, deepest] {
            let world = world(&map, spot, bits);
            for far in [0.3, 3.0, 30.0] {
                for camera in cameras(&map, &world, far) {
                    let found = map.asked(|| below(&map.mesh, &map.chart(), &map.search, &world, camera, None));
                    let found = found.unwrap_or_else(|why| panic!("{name}, 2^{bits} cells, {far} off: {why:?}"));
                    let (height, off) = (length(less(found.foot, camera)), off(&map, &world, &found));
                    assert!(
                        height < HEIGHT * (1.0 + 1e-4) && off < 1e-6,
                        "{name}, 2^{bits} cells, {far} off: {height} down, to {off} off the surface"
                    );
                }
            }
        }
    }
}

/// A dive onto a border goes on past 2^32 cells, and the floor is worked out there
#[test]
fn a_dive_onto_a_border_goes_on() {
    // (few levels: by borders their tiles take a millisecond each)
    let look = Look { focal: 20.0, half_width: 0.05, outline: 0.2, radius: 4.0, min_bar_px: 6.0, fade: vec![1.5, 3.0] };
    for (name, map, spot, deepest) in spots() {
        let map = Arc::new(map);
        let mut flown = Flown::new(map.clone());
        let mut flown_at = |bits: usize, floor: bool| -> Result<(), String> {
            let world = world(&map, spot, bits);
            let text = format!("{bits} 2 {} {:x} {:x}", world.face, world.u, world.v);
            let camera = cameras(&map, &world, 0.3)[0];
            let height = length(flown.way_down(&text, camera)?);
            assert!(height < HEIGHT * (1.0 + 1e-4), "{name}, 2^{bits} cells: {height} down");
            if floor {
                let ask = Ask {
                    text: &text,
                    camera,
                    view: 4.0 * HEIGHT,
                    window: 1.25,
                    cells: 4.0,
                    look: Some(&look),
                    now: 0.0,
                    first: true,
                    workers: false,
                    budget: 60.0,
                };
                let levels = flown.tick(&ask)?.levels.unwrap().written;
                assert!(levels.len() > 20, "{name}, 2^{bits} cells: {} levels", levels.len());
            }
            Ok(())
        };
        for bits in 28..=40 {
            // (by the corner of one quad a floor takes half a minute, at 30 halvings as at 40)
            let floor = bits == 40 && deepest > 60;
            flown_at(bits, floor).unwrap_or_else(|why| panic!("{name}, 2^{bits} cells: {why}"));
        }
    }
}
