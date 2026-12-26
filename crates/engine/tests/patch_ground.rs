//! What a floor level's patch is let be (ground.rs's `strays()`): a level taken for the surface by all of its
//! polynomial at the foot is on the smooth surface itself, everywhere the patch reaches, on the drone's face and on
//! every face round it, by its extraordinary corners and by a rim too.
use dashu::integer::IBig;
use eternal_return_engine::below::{Below, World};
use eternal_return_engine::chart::{Bilinear, Chart};
use eternal_return_engine::ground::{away, grounds};
use eternal_return_engine::mesh::Mesh;
use eternal_return_engine::smooth::Stop;
use eternal_return_engine::supply::Supplier;

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// How many levels on the faces round `feet` places were taken for the surface, how many of them the quick bound alone
/// would have, and how far the furthest one taken is off the surface, a share of what's allowed
fn taken(positions: Vec<[f64; 3]>, corners: Vec<Vec<usize>>, feet: usize) -> (usize, usize, f64) {
    const LEVELS: i64 = 30;
    const RADIUS: f64 = 12.0;
    let mut supplier = Supplier::new(positions.clone(), corners.clone()).unwrap();
    let smooth = supplier.chart().unwrap();
    supplier.give_floats(&smooth).unwrap();
    let chart = Chart::Smooth(&smooth);
    let flat = Bilinear::new(&positions, &corners).unwrap();
    let mesh =
        Mesh::new(corners.clone(), flat.sigma_lo.clone(), flat.sigma_hi.clone(), vec![0.0; corners.len()]).unwrap();
    let mut seed = 987654321u64;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let big = (1u64 << LEVELS) as f64;
    let (mut on, mut bound, mut worst) = (0, 0, 0.0f64);
    for foot in 0..feet {
        let f = (random() * corners.len() as f64) as usize;
        // (half the feet by a corner of their face, as a dive beside one is)
        let near = if foot % 2 == 0 { 0.12 } else { 1.0 };
        let (mut u, mut v) = (random(), random());
        if corners[f].len() == 3 && u + v > 1.0 {
            (u, v) = (1.0 - u, 1.0 - v);
        }
        let base = (IBig::from((u * near * big) as u64), IBig::from((v * near * big) as u64));
        let world = World::new(IBig::from(1u64 << LEVELS), 1.0, f, base.0.clone(), base.1.clone());
        let below =
            Below { face: f, base, d: [0.0; 2], base_offset: [0.0; 3], foot: [0.0; 3], normal: None, height: 1.0 };
        // (as far as a patch of the coarsest level tried reaches)
        let found = loop {
            match grounds(&mesh, &chart, &world, LEVELS, 2, &below, 0.4 * big) {
                Err(Stop::Need(need)) => supplier.give(&smooth, &need).unwrap(),
                other => break other.unwrap(),
            }
        };
        for ground in &found {
            let triangle = ground.sides == 3;
            for d in 5..13 {
                let lattice = ground.level(d);
                let cell = norm(lattice.eu).max(norm(lattice.ev));
                let allowed = 0.25 * 0.002 * (RADIUS + 1.0) * cell;
                let across = 2f64.powi(-(d as i32));
                // The face's points under the patch, a cell apart
                let (mut us, mut vs, mut offs) = (vec![ground.at[0]], vec![ground.at[1]], vec![[0.0; 2]]);
                for (x, y) in (-12..=12).flat_map(|i| (-12..=12).map(move |j| (i as f64, j as f64))) {
                    let (x_on, y_on) = (x - lattice.curve_at[0], y - lattice.curve_at[1]);
                    let (u, v) = (ground.at[0] + x_on * across, ground.at[1] + y_on * across);
                    let past = if triangle { u + v > 1.0 } else { u > 1.0 || v > 1.0 };
                    if away(x, y, triangle) <= RADIUS && u >= 0.0 && v >= 0.0 && !past {
                        us.push(u);
                        vs.push(v);
                        offs.push([x_on, y_on]);
                    }
                }
                if us.len() < 2 {
                    continue;
                }
                let points = chart.points_deep(&vec![ground.face as i64; us.len()], &us, &vs).unwrap();
                let apart = points.iter().zip(&offs).skip(1).fold(0.0f64, |most, (p, &[x, y])| {
                    let (off, _) = lattice.bent(x, y);
                    most.max(norm(
                        [0, 1, 2].map(|c| x * lattice.eu[c] + y * lattice.ev[c] + off[c] - big * (p[c] - points[0][c])),
                    ))
                });
                if !ground.strays(&chart, d, &lattice, RADIUS + 1.0, [0.0; 2], allowed) {
                    on += 1;
                    bound += (lattice.stray(RADIUS + 1.0, [0.0; 2]) <= allowed) as usize;
                    worst = worst.max(apart / allowed);
                }
            }
        }
    }
    (on, bound, worst)
}

/// Each level taken is on the surface, and by its polynomial many more are than by the bound of its third order
fn all_on_it(name: &str, positions: Vec<[f64; 3]>, corners: Vec<Vec<usize>>) {
    let (on, bound, worst) = taken(positions, corners, 60);
    println!("{name}: {on} taken, {bound} by the bound alone, the furthest off {worst:.2} of what's allowed");
    assert!(on > 200 && on > 3 * bound, "{name}: {on} levels taken for the surface, {bound} by the bound alone");
    assert!(worst <= 1.05, "{name}: one taken for the surface is {worst:.2} times what's allowed off it");
}

#[test]
fn a_level_taken_for_the_surface_is_on_it_round_a_triangles_corners() {
    // An octahedron: four faces round every corner, each an extraordinary one of Loop's, one of them across no side
    let positions =
        vec![[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.3, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];
    let corners = [[0, 2, 4], [2, 1, 4], [1, 3, 4], [3, 0, 4], [2, 0, 5], [1, 2, 5], [3, 1, 5], [0, 3, 5]];
    all_on_it("octahedron", positions.clone(), corners.map(|c| c.to_vec()).to_vec());
    // And with a face away, so by a rim, as the monkeys' eyes are
    all_on_it("with a rim", positions, corners[..7].iter().map(|c| c.to_vec()).collect());
}

#[test]
fn a_level_taken_for_the_surface_is_on_it_round_a_quads_corners() {
    // A cube: three faces round every corner, each an extraordinary one of Catmull and Clark's
    let positions = (0..8).map(|i| [(i & 1) as f64, (i >> 1 & 1) as f64, 1.4 * (i >> 2 & 1) as f64]).collect();
    let corners = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    all_on_it("cube", positions, corners.map(|c| c.to_vec()).to_vec());
}
