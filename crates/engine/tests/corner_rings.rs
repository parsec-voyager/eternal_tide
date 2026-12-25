//! A smooth chart by an extraordinary corner, told by the corner's rings of pieces (smooth/rings.rs) in place of a walk
//! down to each point: the same steps and offsets as worked out exactly, and nothing asked of the exact trees further
//! down than where the rings settle, however deep the drone is. A map saved 600 halvings down over such a corner stood
//! for minutes as it was opened: a walk of hundreds of nodes for each of its floor's tiles.

use dashu::integer::IBig;
use dashu::rational::RBig;
use eternal_return_engine::below::World;
use eternal_return_engine::chart::{Chart, V3};
use eternal_return_engine::smooth::{Need, Smooth, Stop};
use eternal_return_engine::supply::Supplier;

type Mesh = (Vec<V3>, Vec<Vec<usize>>);

/// Places a little off the ones they'd have on a body all alike
fn uneven(points: Vec<V3>) -> Vec<V3> {
    let off = |k: usize| ((k * 7919 % 101) as f64 / 101.0 - 0.5) * 0.2;
    points
        .iter()
        .enumerate()
        .map(|(p, x)| [0, 1, 2].map(|k| ((x[k] + off(3 * p + k)) * 1024.0).round() / 1024.0))
        .collect()
}

/// Two points with `n` triangles each on a ring between them, whose corners have four
fn triangles(n: usize) -> Mesh {
    let turn = |k: usize| (std::f64::consts::TAU * k as f64 / n as f64).sin_cos();
    let mut points = vec![[0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];
    points.extend((0..n).map(|k| [turn(k).1, turn(k).0, 0.0]));
    let side = |k: usize| (2 + k, 2 + (k + 1) % n);
    let faces = (0..n).map(|k| vec![0, side(k).0, side(k).1]).chain((0..n).map(|k| vec![1, side(k).1, side(k).0]));
    (uneven(points), faces.collect())
}

/// The first point's triangles alone
fn open(n: usize) -> Mesh {
    let (mut points, mut faces) = triangles(n);
    points.remove(1);
    faces.truncate(n);
    let faces = faces.into_iter().map(|face| face.into_iter().map(|p| p - (p > 0) as usize).collect());
    (points, faces.collect())
}

/// Two points with `n` quads each and a ring of 2 n corners of three between them (three: a cube)
fn quads(n: usize) -> Mesh {
    let turn = |k: usize| (std::f64::consts::PI * k as f64 / n as f64).sin_cos();
    let mut points = vec![[0.0, 0.0, 1.5], [0.0, 0.0, -1.5]];
    points.extend((0..2 * n).map(|k| [turn(k).1, turn(k).0, if k % 2 == 0 { 0.4 } else { -0.4 }]));
    let at = |k: usize| 2 + k % (2 * n);
    let faces = (0..n)
        .map(|k| vec![0, at(2 * k), at(2 * k + 1), at(2 * k + 2)])
        .chain((0..n).map(|k| vec![1, at(2 * k + 3), at(2 * k + 2), at(2 * k + 1)]));
    (uneven(points), faces.collect())
}

/// Bodies whose first point is a corner of so many faces, one of them open round its foot (by its edge no piece is ever
/// regular)
fn bodies() -> Vec<(String, Mesh)> {
    let named = |kind: &str, n: usize, mesh: Mesh| (format!("a corner of {n} {kind}"), mesh);
    [3, 4, 5, 7, 12]
        .map(|n| named("triangles", n, triangles(n)))
        .into_iter()
        .chain([3, 5, 6, 9].map(|n| named("quads", n, quads(n))))
        .chain([3, 5].map(|n| named("triangles, open", n, open(n))))
        .collect()
}

/// A chart given what it asks for, and the furthest down a face's exact tree it asked
struct Asked {
    chart: Smooth,
    supplier: Supplier,
    deepest: usize,
}

impl Asked {
    fn new((points, faces): Mesh, vertex_fix: bool) -> Asked {
        let supplier = Supplier::new(points, faces).unwrap();
        let mut chart = supplier.chart().unwrap();
        chart.vertex_fix = vertex_fix;
        Asked { chart, supplier, deepest: 0 }
    }

    fn ask<T>(&mut self, ask: impl Fn(&Smooth) -> Result<T, Stop>) -> T {
        loop {
            match ask(&self.chart) {
                Ok(found) => return found,
                Err(Stop::Need(need)) => {
                    let depth = match &need {
                        Need::Node(_, path) => path.len(),
                        Need::Nodes(nodes) => nodes.iter().map(|(_, path)| path.len()).max().unwrap(),
                        _ => 0,
                    };
                    self.deepest = self.deepest.max(depth);
                    self.supplier.give(&self.chart, &need).unwrap();
                }
                Err(stop) => panic!("{stop:?}"),
            }
        }
    }
}

fn dice(seed: u64) -> impl FnMut() -> f64 {
    let mut state = seed;
    move || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn length(x: V3) -> f64 {
    x[0].hypot(x[1]).hypot(x[2])
}

/// A place by the corner (0, 0) of a face, `far` steps of 2^-levels off it: (u, v, the step)
fn by_corner(levels: usize, far: f64, turn: f64) -> (RBig, RBig, RBig) {
    let h = RBig::from(IBig::ONE) / RBig::from(IBig::ONE << levels);
    let steps = |x: f64| RBig::from(IBig::from((x * 1024.0) as i128)) / RBig::from(1024) * &h;
    (steps(far * turn), steps(far * (1.0 - turn)), h)
}

#[test]
fn steps_by_a_corner_are_the_exact_ones() {
    let mut roll = dice(5);
    let mut worst = 0.0f64;
    for (name, mesh) in bodies() {
        let (mut rings, mut walks) = (Asked::new(mesh.clone(), true), Asked::new(mesh, false));
        for round in 0..12 {
            // At the corner, some steps off it, and up to 2^40 of them off it
            let levels = 50 + (90.0 * roll()) as usize;
            let far = if round % 4 == 0 { 0.0 } else { (roll() * [0.0, 3.0, 10.0, 40.0][round % 4]).exp2() };
            let (u, v, h) = by_corner(levels, far, roll());
            let reach = (roll() * 12.0).exp2();
            let (mut gi, mut gj) = (Vec::new(), Vec::new());
            // (off the face's sides too, as a tile's far corners are; every third time by the side next to the corner)
            let side = to_steps(&u, &h);
            for _ in 0..40 {
                gi.push(if round % 3 == 2 { 0.1 * roll() - side } else { (2.0 * roll() - 1.0) * reach });
                gj.push((2.0 * roll() - 1.0) * reach);
            }
            let got = rings.ask(|chart| chart.offsets(0, &u, &v, &h, &gi, &gj));
            let want = walks.ask(|chart| chart.offsets(0, &u, &v, &h, &gi, &gj));
            for (k, (a, b)) in got.iter().zip(&want).enumerate() {
                let off = length([0, 1, 2].map(|x| a[x] - b[x])) / length(*b);
                worst = worst.max(off);
                assert!(
                    off < 1e-9,
                    "{name}, {levels} halvings, {far} off: step {k} of {} is {off} off",
                    gi[k].hypot(gj[k])
                );
            }
        }
    }
    println!("the most off: {worst:e}");
}

fn to_steps(x: &RBig, h: &RBig) -> f64 {
    (x / h).to_f64().value()
}

/// The faces' corners' offsets from a world's anchor (World::offset_at(): what the map's own surface is cut by), on the
/// anchor's face and the others round the corner
#[test]
fn offsets_by_a_corner_are_the_exact_ones() {
    let mut roll = dice(6);
    let mut worst = 0.0f64;
    for (name, mesh) in bodies() {
        let faces: Vec<usize> = (0..mesh.1.len()).filter(|&f| mesh.1[f][0] == 0).collect();
        let (mut rings, mut walks) = (Asked::new(mesh.clone(), true), Asked::new(mesh, false));
        for round in 0..9 {
            let levels = 70 + (70.0 * roll()) as usize;
            let n = IBig::ONE << levels;
            let lattice = |x: f64| IBig::from(x as i128);
            let far = if round % 3 == 0 { 0.0 } else { (roll() * 40.0).exp2() };
            let turn = roll();
            let anchor = (lattice(far * turn), lattice(far * (1.0 - turn)));
            let world = World::new(n.clone(), 1.0, faces[0], anchor.0, anchor.1);
            for _ in 0..12 {
                let f = faces[(roll() * faces.len() as f64) as usize];
                let (reach, turn) = ((roll() * 45.0).exp2(), roll());
                let (i, j) = (lattice(reach * turn), lattice(reach * (1.0 - turn)));
                let got = rings.ask(|chart| world.offset_at(&Chart::Smooth(chart), f, &i, &j, &n));
                // (a world of its own: the first's keeps what it was told)
                let apart = World::new(n.clone(), 1.0, faces[0], world.u.clone(), world.v.clone());
                let want = walks.ask(|chart| apart.offset_at(&Chart::Smooth(chart), f, &i, &j, &n));
                let off = length([0, 1, 2].map(|x| got[x] - want[x])) / length(want).max(f64::MIN_POSITIVE);
                worst = worst.max(off);
                assert!(off < 1e-9, "{name}, {levels} halvings, {far} off: ({i}, {j}) of face {f} is {off} off");
            }
        }
    }
    println!("the most off: {worst:e}");
}

/// Over a corner itself 600 halvings down, and the tiles of a place by it, none of the splits past where the corner's
/// rings settle is asked for
#[test]
fn a_corner_is_no_deeper_for_a_drone_far_down() {
    let levels = 600;
    let n = IBig::ONE << levels;
    for (name, mesh) in bodies() {
        let mut rings = Asked::new(mesh, true);
        let tiles: Vec<f64> = (0..20).map(|k| k as f64).collect();
        for far in [0.0, 5.0] {
            let (u, v, h) = by_corner(levels, far, 0.4);
            rings.ask(|chart| chart.offsets(0, &u, &v, &h, &tiles, &tiles));
        }
        let world = World::new(n.clone(), 1.0, 0, IBig::ZERO, IBig::ZERO);
        for at in (0..levels).step_by(7) {
            let cell = IBig::ONE << at;
            rings.ask(|chart| world.offset_at(&Chart::Smooth(chart), 0, &cell, &cell, &n));
        }
        // (twelve triangles' settle last)
        assert!(rings.deepest < 260, "{name}: asked {} splits down", rings.deepest);
    }
}
