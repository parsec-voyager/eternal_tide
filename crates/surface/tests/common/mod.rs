//! Small maps made here, as the Blender add-on hands them over: the mesh and its settings, the rest left to the engine
//! (eternal_return_surface::complete).

#![allow(dead_code)]

use eternal_return_surface::Surface;
use serde_json::{Value, json};

pub type V3 = [f64; 3];
pub type Mesh = (Vec<V3>, Vec<Vec<usize>>);

/// A box from -1 to 1: six quads, each corner of three
pub fn cube() -> Mesh {
    let points = (0..8).map(|c| [0, 1, 2].map(|a| if c >> a & 1 == 1 { 1.0 } else { -1.0 })).collect();
    let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    (points, faces.map(|f| f.to_vec()).to_vec())
}

/// Eight triangles, each corner of four
pub fn octahedron() -> Mesh {
    let points =
        [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];
    let faces = [[0, 2, 4], [2, 1, 4], [1, 3, 4], [3, 0, 4], [2, 0, 5], [1, 2, 5], [3, 1, 5], [0, 3, 5]];
    (points.to_vec(), faces.map(|f| f.to_vec()).to_vec())
}

/// The box with a pyramid of four triangles for its top: quads and triangles, borders between them
pub fn house() -> Mesh {
    let (mut points, mut faces) = cube();
    points.push([0.0, 0.0, 2.0]);
    let top = faces.remove(1);
    faces.extend((0..4).map(|k| vec![top[k], top[(k + 1) % 4], 8]));
    (points, faces)
}

/// n x n quads, open all round, bent like a saddle
pub fn sheet(n: usize) -> Mesh {
    let at = |k: usize| k as f64 / n as f64 * 2.0 - 1.0;
    let points = (0..=n)
        .flat_map(|j| (0..=n).map(move |i| (at(i), at(j))))
        .map(|(x, y)| [x, y, 0.3 * (x * x - y * y)])
        .collect();
    let corner = |i: usize, j: usize| j * (n + 1) + i;
    let faces = (0..n)
        .flat_map(|j| (0..n).map(move |i| (i, j)))
        .map(|(i, j)| vec![corner(i, j), corner(i + 1, j), corner(i + 1, j + 1), corner(i, j + 1)])
        .collect();
    (points, faces)
}

/// The cells map of a mesh, `text` its world, its cells split k x k: a frame's two bars in each square and triangle,
/// outlined
pub fn cells(mesh: &Mesh, chart: &str, text: &str, k: i64) -> Value {
    let (points, faces) = mesh;
    let piece = |uv: [f64; 8]| json!({"uv": uv, "paint": "gold"});
    let side = [piece([0.0, 0.0, 1.0, 0.0, 0.9, 0.1, 0.1, 0.1]), piece([0.1, 0.1, 0.1, 0.9, 0.0, 1.0, 0.0, 0.0])];
    json!({
        "mesh": {"chart": chart, "corners": faces, "positions": points.concat()},
        "world": {"text": text, "rho": 1.0, "k": k},
        "motif": {"outline": 0.2, "strips": [], "pieces": side},
    })
}

pub fn made(data: Value) -> Surface {
    Surface::completed(data).expect("a map")
}

pub fn less(a: V3, b: V3) -> V3 {
    [0, 1, 2].map(|k| a[k] - b[k])
}

pub fn length(a: V3) -> f64 {
    a.iter().map(|x| x * x).sum::<f64>().sqrt()
}

/// Numbers in 0..1, the same every run
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn roll(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.roll() * n as f64) as usize
    }
}
