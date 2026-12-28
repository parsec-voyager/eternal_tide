//! Odd shapes and maps on them, made by dice.

#![allow(dead_code)]

use super::{Dice, Mesh, V3, cells, cube, fan, house, icosahedron, length, less, octahedron, prism, regular, sheet};
use eternal_return_surface::Surface;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// One to five boxes side by side, their sides quads or triangles, some of them with a few faces missing
pub fn lump(dice: &mut Dice) -> Mesh {
    let (n, triangles, holes) =
        (1 + dice.below(5), dice.roll() < 0.5, if dice.roll() < 0.4 { 1 + dice.below(3) } else { 0 });
    let (points, faces) = boxes(dice, n, triangles, holes);
    (points.into_iter().map(|p| p.map(|x| x as f64)).collect(), faces)
}

/// So many unit boxes side by side, their corners on whole numbers
fn boxes(dice: &mut Dice, n: usize, triangles: bool, holes: usize) -> (Vec<[i64; 3]>, Vec<Vec<usize>>) {
    let mut boxes = BTreeSet::from([[0i64; 3]]);
    while boxes.len() < n {
        let mut next = *boxes.iter().nth(dice.below(boxes.len())).unwrap();
        next[dice.below(3)] += if dice.roll() < 0.5 { 1 } else { -1 };
        boxes.insert(next);
    }
    let mut points: BTreeMap<[i64; 3], usize> = BTreeMap::new();
    let mut faces = Vec::new();
    for at in &boxes {
        for (axis, side) in (0..3).flat_map(|axis| [(axis, 0), (axis, 1)]) {
            let mut beside = *at;
            beside[axis] += 2 * side - 1;
            if boxes.contains(&beside) {
                continue;
            }
            let mut face: Vec<usize> = [(0, 0), (1, 0), (1, 1), (0, 1)]
                .map(|(x, y)| {
                    let mut p = *at;
                    p[axis] += side;
                    p[(axis + 1) % 3] += x;
                    p[(axis + 2) % 3] += y;
                    let next = points.len();
                    *points.entry(p).or_insert(next)
                })
                .to_vec();
            if side == 0 {
                face.reverse();
            }
            face.rotate_left(dice.below(4));
            if triangles {
                faces.extend([vec![face[0], face[1], face[2]], vec![face[0], face[2], face[3]]]);
            } else {
                faces.push(face);
            }
        }
    }
    for _ in 0..holes {
        if faces.len() > 3 {
            faces.remove(dice.below(faces.len()));
        }
    }
    let mut places = vec![[0; 3]; points.len()];
    points.iter().for_each(|(at, &k)| places[k] = *at);
    (places, faces)
}

/// A shape and its name, stretched or not, its points shaken out of place or not
pub fn shape(dice: &mut Dice) -> (String, Mesh) {
    let (name, mut mesh) = match dice.below(10) {
        0 => ("cube".into(), cube()),
        1 => ("octahedron".into(), octahedron()),
        2 => ("icosahedron".into(), icosahedron()),
        3 => ("house".into(), house()),
        4 => {
            let n = 1 + dice.below(4);
            (format!("sheet {n}"), sheet(n))
        }
        5 | 6 => {
            let (n, half) = (3 + dice.below(6), dice.roll() < 0.4);
            (format!("fan {n} {half}"), fan(n, half))
        }
        7 => {
            let (n, open) = (3 + dice.below(2), dice.roll() < 0.4);
            (format!("prism {n} {open}"), prism(&regular(n), open))
        }
        _ => ("lump".into(), lump(dice)),
    };
    // Bent and stretched
    let mut name: String = name;
    if dice.roll() < 0.5 {
        let stretch = [0, 1, 2].map(|_| [1.0, 1.0, 0.25, 0.5, 2.0, 4.0][dice.below(6)]);
        name += &format!(" stretched {stretch:?}");
        mesh.0.iter_mut().for_each(|p| *p = [0, 1, 2].map(|k| p[k] * stretch[k]));
    }
    if dice.roll() < 0.4 {
        name += " shaken";
        mesh.0.iter_mut().for_each(|p| *p = p.map(|x| (x + 0.25 * (dice.roll() - 0.5)) as f32 as f64));
    }
    (name, mesh)
}

/// A shape's map, flat or smooth, split in two a level or in three; every fifth seed's with some of the shape's faces
/// turned inside out (by dice of its own: the other seeds are the dives they were before that)
pub fn map(dice: &mut Dice, seed: u64) -> (String, Surface) {
    let mut turns = seed.is_multiple_of(5).then(|| Dice::new(!seed));
    loop {
        let (mut name, mut mesh) = shape(dice);
        if let Some(turns) = &mut turns {
            name += " turned";
            let share = [0.1, 0.5][turns.below(2)];
            mesh.1.iter_mut().filter(|_| turns.roll() < share).for_each(|face| face.reverse());
        }
        let sides = |n: usize| mesh.1.iter().any(|f| f.len() == n);
        let smooth = dice.roll() < 0.5;
        let chart = match (smooth, sides(4), sides(3)) {
            (false, ..) => "bilinear",
            (_, true, true) => "stam_loop",
            (_, true, false) => "catmull_clark",
            _ => "loop",
        };
        let k = if chart == "bilinear" && dice.roll() < 0.3 { 3 } else { 2 };
        let first = mesh.1[0][0];
        if let Ok(map) = Surface::completed(cells(&mesh, chart, &format!("0 0 {first:x} 0 0"), k)) {
            return (format!("{name}, {chart} {k}"), map);
        }
    }
}

/// What a sculpted head has, made of boxes: corners of three to six faces and more, thin walls, and narrow gaps between
/// walls joined a long way round. Three to eight boxes side by side, some of the layers they're in squeezed to a tenth of the
/// others at the thinnest (thinner, faces are needles that no map has, bare of a rule's tiles deep down); with no face missing, and no two of its parts joined at a side or a corner alone
pub fn folded(dice: &mut Dice, triangles: bool) -> Mesh {
    let (points, faces) = loop {
        let n = 3 + dice.below(6);
        let made = boxes(dice, n, triangles, 0);
        if whole(&made.1) {
            break made;
        }
    };
    let layers =
        [0, 1, 2].map(|_| (0..18).map(|_| [1.0, 1.0, 1.0, 0.4, 0.2, 0.1][dice.below(6)]).collect::<Vec<f64>>());
    let at = |axis: usize, x: i64| layers[axis][..(x + 9) as usize].iter().sum::<f64>();
    (points.iter().map(|p| [0, 1, 2].map(|k| at(k, p[k]) - at(k, 0))).collect(), faces)
}

/// Whether a mesh is one closed skin: two faces at each side, and one ring of them round each corner
fn whole(faces: &[Vec<usize>]) -> bool {
    let mut sides: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    let mut next: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for face in faces {
        for k in 0..face.len() {
            let (before, here, after) = (face[(k + face.len() - 1) % face.len()], face[k], face[(k + 1) % face.len()]);
            *sides.entry((here.min(after), here.max(after))).or_default() += 1;
            next.insert((here, after), before);
        }
    }
    let round = |corner: usize| {
        let ways: Vec<usize> = next.range((corner, 0)..(corner + 1, 0)).map(|(&(_, to), _)| to).collect();
        let (mut at, mut count) = (ways[0], 0);
        while count == 0 || (at != ways[0] && count < ways.len()) {
            at = next[&(corner, at)];
            count += 1;
        }
        count == ways.len()
    };
    sides.values().all(|&n| n == 2) && faces.iter().flatten().all(|&corner| round(corner))
}

/// Quads round two tips, `n` round each, three at every other corner: a kite each
pub fn kites(n: usize) -> Mesh {
    let mut points: Vec<V3> = (0..2 * n)
        .map(|k| {
            let turn = k as f64 / (2 * n) as f64 * std::f64::consts::TAU;
            [turn.cos(), turn.sin(), if k % 2 == 0 { 0.15 } else { -0.15 }]
        })
        .collect();
    points.extend([[0.0, 0.0, 1.0], [0.0, 0.0, -1.0]]);
    let at = |k: usize| k % (2 * n);
    let up = (0..n).map(|k| vec![2 * n, at(2 * k), at(2 * k + 1), at(2 * k + 2)]);
    let down = (0..n).map(|k| vec![2 * n + 1, at(2 * k + 3), at(2 * k + 2), at(2 * k + 1)]);
    let faces = up.chain(down).collect();
    (points, faces)
}

/// Triangles round two tips, `n` round each, four at every other corner
pub fn spindle(n: usize) -> Mesh {
    let mut points: Vec<V3> = regular(n).iter().map(|p| [p[0], p[1], 0.0]).collect();
    points.extend([[0.0, 0.0, 1.0], [0.0, 0.0, -1.0]]);
    let faces = (0..n).flat_map(|k| [vec![k, (k + 1) % n, n], vec![(k + 1) % n, k, n + 1]]).collect();
    (points, faces)
}

/// A closed shape of quads, or of triangles, with uneven corners (other than four quads or six triangles meeting), thin
/// walls and narrow gaps, its points shaken out of place or not
pub fn uneven(dice: &mut Dice, triangles: bool) -> (String, Mesh) {
    let kind = if triangles { "triangles" } else { "quads" };
    let (mut name, mut mesh) = match (dice.below(6), triangles) {
        (0, false) => ("kites 3".into(), kites(3)),
        (0, true) => ("icosahedron".into(), icosahedron()),
        (1, false) => ("thirty".into(), thirty()),
        (1 | 2, _) => {
            let n = 3 + dice.below(7);
            if triangles { (format!("spindle {n}"), spindle(n)) } else { (format!("kites {n}"), kites(n)) }
        }
        _ => (format!("folded {kind}"), folded(dice, triangles)),
    };
    if dice.roll() < 0.5 {
        name += " shaken";
        // (by a tenth of its shortest side at most: no wall goes through another)
        let sides = mesh.1.iter().flat_map(|face| face.iter().zip(face.iter().cycle().skip(1)));
        let room = 0.1 * sides.map(|(&a, &b)| length(less(mesh.0[a], mesh.0[b]))).fold(f64::INFINITY, f64::min);
        mesh.0.iter_mut().for_each(|p| *p = p.map(|x| (x + room * (2.0 * dice.roll() - 1.0)) as f32 as f64));
    }
    (name, mesh)
}

/// Thirty quads: twelve corners of five of them, twenty of three
pub fn thirty() -> Mesh {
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

/// The map of a rule's tiles on a mesh: Penrose's rhombs, a quad each (thick ones), or Darb-i Imam's pieces, a triangle a
/// tenth of a decagon, a quad a rhomb by one of its corners
pub fn ruled(mesh: &Mesh, chart: &str, text: &str, rule: &str) -> Value {
    let mut data = cells(mesh, chart, text, 2);
    data["rule"] = json!({"name": rule});
    data["motif"] = json!({"style": "hankin54", "half_width": 0.03, "outline": 0.2});
    data["faces"] = if rule == "penrose" {
        json!({"rhomb_kind": vec![1; mesh.1.len()]})
    } else {
        // (ring points: 1 and the first three powers of a tenth of a turn)
        let [a, b, middle, c, d] = [[0, 0, 0, 0], [0, 0, 0, -1], [1, 0, 1, -1], [0, 0, 1, -1], [0, 0, 1, 0]];
        let ideal = |face: &Vec<usize>| if face.len() == 3 { [a, b, middle].concat() } else { [a, b, c, d].concat() };
        json!({"ideal": mesh.1.iter().map(ideal).collect::<Vec<_>>(), "tiles": vec![[0; 7]; mesh.1.len()]})
    };
    data
}

/// A ground `wide` across in one face, and over its middle a ball of quads half a unit in radius, `sides` round and half
/// as many from top to bottom less the two at its poles, left open: its surface wavy, a share `waves` of that in and out
pub fn ball_on_ground(wide: f64, sides: usize, waves: f64) -> Mesh {
    let (w, rows, radius) = (wide / 2.0, sides / 2 - 1, 0.5);
    let mut points = vec![[-w, -w, 0.0], [w, -w, 0.0], [w, w, 0.0], [-w, w, 0.0]];
    for (row, side) in (0..rows).flat_map(|row| (0..sides).map(move |side| (row, side))) {
        let down = std::f64::consts::PI * (row + 1) as f64 / (rows + 1) as f64;
        let round = std::f64::consts::TAU * side as f64 / sides as f64;
        let radius = radius * (1.0 + waves * (5.0 * round).sin() * (6.0 * down).sin());
        points.push([radius * down.sin() * round.cos(), radius * down.sin() * round.sin(), 0.75 - radius * down.cos()]);
    }
    let at = |row: usize, side: usize| 4 + row * sides + side % sides;
    let ball = (0..rows - 1).flat_map(|row| (0..sides).map(move |side| (row, side)));
    let ball = ball.map(|(row, side)| vec![at(row, side), at(row, side + 1), at(row + 1, side + 1), at(row + 1, side)]);
    (points, std::iter::once(vec![0, 1, 2, 3]).chain(ball).collect())
}

/// A ground `wide` across, and in its middle a patch a unit across of n x n quads, up and down by `bump` at most: one
/// mesh all through, the ground round it thin triangles from its corners to the patch's rim
pub fn patch_in_ground(wide: f64, n: usize, bump: f64, dice: &mut Dice) -> Mesh {
    let inside = |i: usize| 0 < i && i < n;
    let mut points = Vec::new();
    for (j, i) in (0..=n).flat_map(|j| (0..=n).map(move |i| (j, i))) {
        let high = if inside(i) && inside(j) { bump * (2.0 * dice.roll() - 1.0) } else { 0.0 };
        points.push([i as f64 / n as f64 - 0.5, j as f64 / n as f64 - 0.5, high]);
    }
    let at = |i: usize, j: usize| j * (n + 1) + i;
    let mut faces: Vec<Vec<usize>> = (0..n)
        .flat_map(|j| (0..n).map(move |i| (i, j)))
        .map(|(i, j)| vec![at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)])
        .collect();
    let (w, first) = (wide / 2.0, points.len());
    points.extend([[-w, -w, 0.0], [w, -w, 0.0], [w, w, 0.0], [-w, w, 0.0]]);
    let rim = |side: usize, k: usize| [at(k, 0), at(n, k), at(n - k, n), at(0, n - k)][side];
    for side in 0..4 {
        let (from, to) = (first + side, first + (side + 1) % 4);
        for k in 0..n {
            faces.push(vec![rim(side, k + 1), rim(side, k), if 2 * k < n { from } else { to }]);
        }
        faces.push(vec![from, to, rim(side, n.div_ceil(2))]);
    }
    (points, faces)
}

/// A ground `wide` across, and on it up to three closed things of sizes of their own, up to 0.7 of a unit in radius: cubes,
/// or balls of so many sides at most, which come together at their poles
pub fn things_on_ground(wide: f64, sides: usize, dice: &mut Dice) -> Mesh {
    let w = wide / 2.0;
    let mut points = vec![[-w, -w, 0.0], [w, -w, 0.0], [w, w, 0.0], [-w, w, 0.0]];
    let mut faces = vec![vec![0, 1, 2, 3]];
    let cubes = dice.roll() < 0.4;
    for _ in 0..1 + dice.below(3) {
        let (of, on) = if cubes { cube() } else { ball(3 + dice.below(sides - 2)) };
        let (size, turn) = (0.7 * 4f64.powf(-dice.roll()), std::f64::consts::TAU * dice.roll());
        let at = [1.5 * dice.roll(), 1.5 * dice.roll(), size * (1.2 * dice.roll() - 0.1)];
        let first = points.len();
        points.extend(of.iter().map(|p| {
            let p = [turn.cos() * p[0] - turn.sin() * p[2], p[1], turn.sin() * p[0] + turn.cos() * p[2]];
            [0, 1, 2].map(|k| at[k] + size * p[k])
        }));
        faces.extend(on.iter().map(|face| face.iter().map(|v| v + first).collect::<Vec<_>>()));
    }
    (points, faces)
}

/// A ball a unit in radius of so many sides round, closed at its poles by as many triangles, as Blender's UV sphere is
pub fn ball(sides: usize) -> Mesh {
    let rows = (sides / 2).max(2) - 1;
    let mut points = vec![[0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];
    for (row, side) in (0..rows).flat_map(|row| (0..sides).map(move |side| (row, side))) {
        let down = std::f64::consts::PI * (row + 1) as f64 / (rows + 1) as f64;
        let round = std::f64::consts::TAU * side as f64 / sides as f64;
        points.push([down.sin() * round.cos(), down.sin() * round.sin(), down.cos()]);
    }
    let at = |row: usize, side: usize| 2 + row * sides + side % sides;
    let mut faces: Vec<Vec<usize>> = Vec::new();
    for side in 0..sides {
        faces.push(vec![0, at(0, side), at(0, side + 1)]);
        faces.push(vec![1, at(rows - 1, side + 1), at(rows - 1, side)]);
        faces.extend(
            (1..rows).map(|row| vec![at(row - 1, side), at(row, side), at(row, side + 1), at(row - 1, side + 1)]),
        );
    }
    (points, faces)
}

/// Faces up to `ratio` times as long as others, in one mesh: things of all sizes on a wide ground (0), a ball over it (1),
/// or a finely cut patch in its middle (2): which, its name and the mesh
pub fn unlike_shape(dice: &mut Dice, ratio: f64) -> (usize, &'static str, Mesh) {
    let kind = dice.below(3);
    let (name, mesh) = if kind == 0 {
        ("things on a ground", things_on_ground(ratio, 10, dice))
    } else if kind == 1 {
        let sides = 6 + 2 * dice.below(5);
        ("ball on a ground", ball_on_ground(ratio * 3.0 / sides as f64, sides, 0.2 * dice.roll()))
    } else {
        let n = 3 + dice.below(8);
        ("patch in a ground", patch_in_ground(1.0 + ratio / n as f64, n, 0.3 / n as f64 * dice.roll(), dice))
    };
    (kind, name, mesh)
}
