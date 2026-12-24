//! The point below past 2^CORNER_BITS cells across a face of the smooth Darb torus where darb_corner_ticks.rs doesn't
//! look: inside the first cell by a vertex of many faces (a cell there is thousands of units deep down, and more the
//! deeper), along a triangle's long side, and past corners from a last foot far off. Until 22 December 2026 the foot
//! was the vertex for a camera anywhere over the first cell (8.4 for 3 a mere 10 units beside it), stood still while the
//! camera went along a long side, and was told from cells too far off to say.

mod common;
#[path = "common/sub_map.rs"]
mod sub_map;

use dashu::integer::IBig;
use dashu::rational::RBig;
use eternal_return_engine::below::{World, below};
use eternal_return_engine::chart::V3;
use std::f64::consts::TAU;
use std::sync::OnceLock;

/// A lattice point of a face
type Place = (usize, IBig, IBig);

/// The map, loaded once for every test here (about 470 MB a copy), its chart searching as the Godot host's does
fn darb() -> &'static sub_map::SubMap {
    static MAP: OnceLock<sub_map::SubMap> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = sub_map::sub_map("darb_torus_smooth");
        map.smooth.as_mut().unwrap().chart.vertex_fix = true;
        map
    })
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}

fn unit(a: V3) -> V3 {
    a.map(|x| x / norm(a))
}

/// p + s a + t b
fn along(p: V3, s: f64, a: V3, t: f64, b: V3) -> V3 {
    [0, 1, 2].map(|k| p[k] + s * a[k] + t * b[k])
}

/// Two directions in the plane of a normal, square to each other
fn in_plane(up: V3) -> (V3, V3) {
    let a = unit(cross(up, if up[0].abs() < 0.6 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
    (a, cross(up, a))
}

/// The point (a, b) steps in from the corner (i, j) of a face of n cells across
fn inward(sides: usize, (i, j): (&IBig, &IBig), n: &IBig, a: i64, b: i64) -> (IBig, IBig) {
    let (a, b) = (IBig::from(a), IBig::from(b));
    match (sides, *i == IBig::ZERO, *j == IBig::ZERO) {
        (_, true, true) => (a, b),
        (3, false, _) => (n - &a - &b, b),
        (3, true, false) => (a.clone(), n - &a - &b),
        (_, u_low, v_low) => (if u_low { a } else { n - &a }, if v_low { b } else { n - &b }),
    }
}

/// Every face round a corner of a face: each with where the corner is on it
fn round(face: usize, i: &IBig, j: &IBig, n: &IBig) -> Vec<Place> {
    let mesh = &darb().mesh;
    let key = mesh.key(face, i, j, n);
    (0..mesh.len()).filter_map(|g| mesh.param_in(&key, n, g).map(|(i, j)| (g, i, j))).collect()
}

/// The point (a, b) steps in from a corner on the first level finer than n where it's within `away` units (n's) of it:
/// its offset from the corner in those units
fn beside(corner: &Place, n: &IBig, (a, b): (i64, i64), away: f64) -> V3 {
    let map = darb();
    let (chart, sides) = (map.chart(), map.mesh.sides(corner.0));
    let offset = |halvings: usize| {
        let (i, j, m) = (&corner.1 << halvings, &corner.2 << halvings, n << halvings);
        let (u, v) = inward(sides, (&i, &j), &m, a, b);
        let world = World::new(m, map.rho, corner.0, i, j);
        map.asked(|| world.offset(&chart, corner.0, &u, &v)).unwrap().map(|x| x * 2f64.powi(-(halvings as i32)))
    };
    let (mut low, mut high) = (0, 1024);
    while high > low {
        let middle = (low + high) / 2;
        if norm(offset(middle)) <= away {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    offset(low)
}

fn rolled(seed: &mut u64) -> f64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 11) as f64 / (1u64 << 53) as f64
}

/// A camera 3 over points of the surface 10 to 1e9 units from a vertex of fourteen faces, all of them inside its first
/// cell once a cell is that big: the point below is 3 off, asked from the vertex and from the last foot
#[test]
fn inside_the_first_cell_by_a_vertex_of_many_faces() {
    let map = darb();
    let chart = map.chart();
    let (mut tried, mut off) = (0, Vec::new());
    for levels in [24usize, 50, 150] {
        let n = IBig::from(488) << levels;
        let world = World::new(n.clone(), map.rho, 594, IBig::ZERO, IBig::ZERO);
        let up = unit(map.asked(|| chart.normal(594, 0.0, 0.0)).unwrap());
        let corners = round(594, &IBig::ZERO, &IBig::ZERO, &n);
        assert!(corners.len() > 10, "a vertex of many faces");
        let mut last: Option<Place> = None;
        for corner in corners.iter().step_by(4) {
            for steps in [(1, 1), (1, 7)] {
                for away in [1e1, 1e3, 1e6, 1e9] {
                    let foot = beside(corner, &n, steps, away);
                    if norm(foot) < 0.01 * away {
                        continue; // (the cell itself is smaller: not inside it)
                    }
                    let camera = [0, 1, 2].map(|k| map.rho * foot[k] + 3.0 * up[k]);
                    for start in [Some((594, IBig::ZERO, IBig::ZERO)), last.clone()] {
                        let found =
                            map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, start.clone())).unwrap();
                        tried += 1;
                        let height = found.height.abs() * map.rho;
                        if (height - 3.0).abs() > 0.01 {
                            off.push(format!(
                                "depth {levels} face {} {:.1e} units off: {height}",
                                corner.0,
                                norm(foot)
                            ));
                        }
                        last = Some((found.face, found.base.0, found.base.1));
                    }
                }
            }
        }
    }
    println!("{} of {tried} off: {:#?}", off.len(), &off[..off.len().min(12)]);
    assert!(tried > 100 && off.is_empty(), "{} of {tried} off the height 3", off.len());
}

/// Flights over triangles' long sides, 3 up, each tick started from the last foot, the first from a point on the side
#[test]
fn along_a_triangles_long_side() {
    let map = darb();
    let chart = map.chart();
    let (mut tried, mut off) = (0, Vec::new());
    let triangles = (0..map.mesh.len()).filter(|&f| map.mesh.sides(f) == 3).step_by(97);
    for (number, face) in triangles.enumerate() {
        for levels in [26usize, 33, 45] {
            let n = IBig::from(488) << levels;
            let i = &n * IBig::from(1 + number % 7) / IBig::from(8);
            let j = &n - &i;
            let world = World::new(n.clone(), map.rho, face, i, j);
            let u = (1 + number % 7) as f64 / 8.0;
            let up = unit(map.asked(|| chart.normal(face, u, 1.0 - u)).unwrap());
            let (a, b) = in_plane(up);
            let turn = number as f64;
            let way = along([0.0; 3], turn.cos(), a, turn.sin(), b);
            let mut start: Option<Place> = None;
            for tick in -6..=6 {
                let camera = along([0.0; 3], 3.0, up, 2.0 * tick as f64, way);
                let found = map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, start.clone())).unwrap();
                tried += 1;
                let height = found.height.abs() * map.rho;
                if (height - 3.0).abs() > 0.01 {
                    off.push(format!("face {face} depth {levels} tick {tick}: {height}"));
                }
                start = Some((found.face, found.base.0, found.base.1));
            }
        }
    }
    println!("{} of {tried} off: {:#?}", off.len(), &off[..off.len().min(12)]);
    assert!(tried > 500 && off.is_empty(), "{} of {tried} off the height 3", off.len());
}

/// Flights past corners of faces all over the map, 3 over the plane of the surface's own points about the corner, the
/// first tick started from a foot up to a million cells off, the rest from the last: steps of 0.1 to 10 units
#[test]
fn past_corners_from_far_starts() {
    let map = darb();
    let chart = map.chart();
    let mut seed = 22_122_026u64;
    let (mut tried, mut off) = (0, Vec::new());
    for levels in [26usize, 33] {
        let n = IBig::from(488) << levels;
        for flight in 0..24 {
            let face = (rolled(&mut seed) * map.mesh.len() as f64) as usize;
            let (i, j) = if flight % 2 == 0 { (IBig::ZERO, IBig::ZERO) } else { (n.clone(), IBig::ZERO) };
            let corner = (face, i.clone(), j.clone());
            let world = World::new(n.clone(), map.rho, face, i.clone(), j.clone());
            let guess = map.asked(|| chart.normal(face, if flight % 2 == 0 { 0.0 } else { 1.0 }, 0.0)).unwrap();
            // (a normal by a corner in floats is good to some 1e-2)
            let up = unit(cross(beside(&corner, &n, (1, 0), 20.0), beside(&corner, &n, (0, 1), 20.0)));
            let up = up.map(|x| x * dot(up, guess).signum());
            let (a, b) = in_plane(up);
            let corners = round(face, &i, &j, &n);
            let (g, gi, gj) = &corners[(rolled(&mut seed) * corners.len() as f64) as usize];
            let mut cells = || 10f64.powf(6.0 * rolled(&mut seed)) as i64;
            let (si, sj) = inward(map.mesh.sides(*g), (gi, gj), &n, cells(), cells());
            let mut start = Some((*g, si, sj));
            let (turn, step) = (TAU * rolled(&mut seed), 10f64.powf(-1.0 + 2.0 * rolled(&mut seed)));
            let way = along([0.0; 3], turn.cos(), a, turn.sin(), b);
            let aside = cross(up, way);
            for tick in -6..=6 {
                let camera = along(along([0.0; 3], 3.0, up, 0.37 * step, aside), tick as f64 * step, way, 0.0, a);
                let found = map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, start.clone())).unwrap();
                tried += 1;
                let height = found.height.abs() * map.rho;
                if (height - 3.0).abs() > 0.02 + 0.005 * (tick as f64 * step).abs() {
                    off.push(format!("face {face} depth {levels} step {step:.2} tick {tick}: {height}"));
                }
                start = Some((found.face, found.base.0, found.base.1));
            }
        }
    }
    println!("{} of {tried} off: {:#?}", off.len(), &off[..off.len().min(12)]);
    assert!(tried > 600 && off.is_empty(), "{} of {tried} off the height 3", off.len());
}

/// A dive at a vertex of fourteen faces, its foot a height and a half beside it: a level down each time the height is
/// under 4, the first point below there from the corner the last was told from (Below::corner_in(), as the Godot host
/// does), the height right all the way and the same as from the vertex as another face has it
#[test]
fn diving_at_a_vertex_of_many_faces() {
    let map = darb();
    let chart = map.chart();
    let up = {
        let n = IBig::from(488) << 40usize;
        let corner = (594, IBig::ZERO, IBig::ZERO);
        let up = unit(cross(beside(&corner, &n, (1, 0), 20.0), beside(&corner, &n, (0, 1), 20.0)));
        up.map(|x| x * dot(up, map.asked(|| chart.normal(594, 0.0, 0.0)).unwrap()).signum())
    };
    let (a, b) = in_plane(up);
    let world = |levels: usize| World::new(IBig::from(488) << levels, map.rho, 594, IBig::ZERO, IBig::ZERO);
    let (mut levels, mut height, mut tick, mut carried) = (24usize, 7.9, 0, 0);
    let mut here = world(levels);
    let mut start: Option<Place> = None;
    let mut off = Vec::new();
    while levels < 60 {
        let turn = 0.05 * tick as f64;
        let camera = along([0.0; 3], height, up, 1.5 * height * turn.cos(), a);
        let camera = along(camera, 1.5 * height * turn.sin(), b, 0.0, a);
        let ask = |start: Option<Place>| {
            map.asked(|| below(&map.mesh, &chart, &map.search, &here, camera, start.clone())).unwrap()
        };
        let found = ask(start.clone());
        let other = ask(Some(round(594, &IBig::ZERO, &IBig::ZERO, &here.n)[levels % 14].clone()));
        for told in [found.height, other.height].map(|h| h.abs() * map.rho) {
            if (told / height - 1.0).abs() > 0.004 {
                off.push(format!("depth {levels} tick {tick}: {told} for {height}"));
            }
        }
        height *= 0.8;
        tick += 1;
        start = Some((found.face, found.base.0.clone(), found.base.1.clone()));
        if height < 4.0 {
            (levels, height) = (levels + 1, 2.0 * height);
            let next = world(levels);
            start = found.corner_in(&chart, &here, &next);
            carried += start.is_some() as usize;
            here = next;
        }
    }
    println!(
        "{} of {} off, {carried} loops from the last corner: {:#?}",
        off.len(),
        2 * tick,
        &off[..off.len().min(12)]
    );
    assert!(off.is_empty(), "{} of {} off their height", off.len(), 2 * tick);
    assert!(carried > 30, "{carried} loops of 36 from the last foot's corner");
}

/// A camera over random points a tenth of a unit to a thousand from a vertex of four faces and one of three, a cell by
/// them some 1e-10 and 1e-24 units 150 halvings down: patches far smaller than they are off the base, and feet a great
/// many cells off it. By the one of three also where the eighth power of those is past a float's range, and at 1,100
/// halvings, where the patches' own coefficients are under it
#[test]
fn by_vertices_of_few_faces() {
    let map = darb();
    let chart = map.chart();
    let mut seed = 26_150u64;
    let (mut tried, mut off) = (0, Vec::new());
    for (face, depths) in [(1usize, vec![(150usize, 160usize)]), (26, vec![(150, 160), (250, 160), (1100, 20)])] {
        let corner = (face, IBig::ZERO, IBig::ZERO);
        let coarse = IBig::from(488) << 150usize;
        let up = unit(cross(beside(&corner, &coarse, (1, 0), 20.0), beside(&corner, &coarse, (0, 1), 20.0)));
        let up = up.map(|x| x * dot(up, map.asked(|| chart.normal(face, 0.0, 0.0)).unwrap()).signum());
        let (a, b) = in_plane(up);
        for (levels, points) in depths {
            let n = IBig::from(488) << levels;
            let world = World::new(n.clone(), map.rho, face, IBig::ZERO, IBig::ZERO);
            let corners = round(face, &IBig::ZERO, &IBig::ZERO, &n);
            assert!(corners.len() < 5, "a vertex of few faces");
            for number in 0..points {
                let away = 10f64.powf(-1.0 + 4.0 * rolled(&mut seed));
                let (turn, height) = (TAU * rolled(&mut seed), 10f64.powf(-1.0 + 2.5 * rolled(&mut seed)));
                let camera = along([0.0; 3], height, up, away * turn.cos(), a);
                let camera = along(camera, away * turn.sin(), b, 0.0, a);
                let start = Some(corners[number % corners.len()].clone());
                let found = map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, start.clone())).unwrap();
                tried += 1;
                let told = found.height.abs() * map.rho;
                if !((told - height).abs() <= 0.006 * away + 0.01 * height) {
                    off.push(format!("face {face} at {levels}, {away:.3} off: {told} for {height}"));
                }
            }
        }
    }
    println!("{} of {tried} off: {:#?}", off.len(), &off[..off.len().min(12)]);
    assert!(off.is_empty(), "{} of {tried} off their height", off.len());
}

/// One face's nearest point, straight from its corner of fourteen faces 900 halvings down: the search there is some
/// 1,250 down, where the numbers it goes by (a cell's size in its patch, its units, the fourth powers of those) are
/// past a float's range one by one. (The whole point below looks at all fourteen faces: a minute the first time)
#[test]
fn by_a_vertex_of_many_faces_past_a_floats_range() {
    let map = darb();
    let smooth = &map.smooth.as_ref().unwrap().chart;
    let n = IBig::from(488) << 900usize;
    let corner = (24usize, IBig::ZERO, IBig::ZERO);
    let (a, b) = (beside(&corner, &n, (1, 0), 20.0), beside(&corner, &n, (0, 1), 20.0));
    let up = unit(cross(a, b));
    let foot = beside(&corner, &n, (1, 1), 20.0);
    assert!(dot(foot, up).abs() < 1e-6 * norm(foot), "flat to a float by the corner, so deep");
    for (share, height) in [(1.0, 3.0), (0.03, 0.2), (0.4, -9.0)] {
        let camera = along([0.0; 3], share, foot, height, up);
        let found = map.asked(|| smooth.nearest(24, &corner.1, &corner.2, &n, camera)).unwrap();
        let told = norm([0, 1, 2].map(|k| found.place[k] - camera[k]));
        assert!((told - f64::abs(height)).abs() < 1e-3 * height.abs(), "{told} for {height}, {share} of the way out");
    }
}

/// Random places inside irregular faces past 2^1024 cells across a face, where the middle of a face is past a float's
/// range in cells: the point below a camera a few units up, and the points of the drawn surface about it against the
/// exact ones
#[test]
fn inside_faces_past_a_floats_range() {
    let map = darb();
    let chart = map.chart();
    let smooth = &map.smooth.as_ref().unwrap().chart;
    let mut seed = 1_100u64;
    let (mut tried, mut off) = (0, Vec::new());
    while tried < 60 {
        let n = IBig::from(488) << [1020usize, 1100, 1500][tried % 3];
        let face = (rolled(&mut seed) * map.mesh.len() as f64) as usize;
        let (u, v) = (0.02 + 0.9 * rolled(&mut seed), 0.02 + 0.9 * rolled(&mut seed));
        if smooth.regular[face] || u + v > 0.97 {
            continue;
        }
        tried += 1;
        let place = |x: f64| (IBig::from((x * 2f64.powi(52)) as i64) * &n) >> 52usize;
        let (i, j) = (place(u), place(v));
        let world = World::new(n.clone(), map.rho, face, i.clone(), j.clone());
        let up = unit(map.asked(|| chart.normal(face, u, v)).unwrap());
        let height = 10f64.powf(-1.0 + 2.5 * rolled(&mut seed));
        let start = Some((face, &i + IBig::from(30), &j - IBig::from(20)));
        let camera = up.map(|x| x * height);
        let found = map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, start.clone())).unwrap();
        let told = found.height.abs() * map.rho;
        if !((told - height).abs() <= 0.01 * height) {
            off.push(format!("face {face} at ({u:.3}, {v:.3}): {told} for {height}"));
        }
        let cells = [(700, 300), (-900, 20), (-5, -800), (0, 1)];
        let (gi, gj): (Vec<f64>, Vec<f64>) = cells.iter().map(|&(a, b)| (a as f64, b as f64)).unzip();
        let of = |x: &IBig| RBig::from(x.clone()) / RBig::from(n.clone());
        let drawn = map.asked(|| smooth.offsets(face, &of(&i), &of(&j), &of(&IBig::ONE), &gi, &gj)).unwrap();
        for (&(a, b), drawn) in cells.iter().zip(&drawn) {
            let point = (&i + IBig::from(a), &j + IBig::from(b));
            let exact = map.asked(|| world.offset(&chart, face, &point.0, &point.1)).unwrap();
            if !(0..3).all(|k| (drawn[k] - exact[k]).abs() <= 1e-9 * norm(exact)) {
                off.push(format!("face {face} at ({u:.3}, {v:.3}), ({a}, {b}) on: drawn at {drawn:?} for {exact:?}"));
            }
        }
    }
    println!("{} off at {tried} places: {:#?}", off.len(), &off[..off.len().min(12)]);
    assert!(off.is_empty(), "{} off at {tried} places", off.len());
}
