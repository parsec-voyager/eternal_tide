//! Small maps made here, as the Blender add-on hands them over: the mesh and its settings, the rest left to the engine
//! (eternal_return_surface::complete).

#![allow(dead_code)]

pub mod levels;
pub mod odd;
pub mod plain;

use dashu::integer::IBig;
use eternal_return_engine::chart::Chart;
use eternal_return_engine::numbers::quotient;
use eternal_return_surface::{Surface, world_text};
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

/// Twenty triangles, each corner of five
pub fn icosahedron() -> Mesh {
    let gold = (1.0 + 5f64.sqrt()) / 2.0;
    let points: Vec<V3> = (0..12)
        .map(|c| {
            let mut point = [0.0; 3];
            point[(c / 4 + 1) % 3] = if c & 1 == 0 { 1.0 } else { -1.0 };
            point[(c / 4 + 2) % 3] = if c & 2 == 0 { gold } else { -gold };
            point
        })
        .collect();
    let beside = |a: usize, b: usize| length(less(points[a], points[b])) < 2.1;
    let mut faces = Vec::new();
    for (a, b, c) in (0..12).flat_map(|a| (a + 1..12).flat_map(move |b| (b + 1..12).map(move |c| (a, b, c)))) {
        if beside(a, b) && beside(b, c) && beside(a, c) {
            let [p, q, r] = [a, b, c].map(|k| points[k]);
            let turn = p[0] * (q[1] * r[2] - q[2] * r[1])
                + p[1] * (q[2] * r[0] - q[0] * r[2])
                + p[2] * (q[0] * r[1] - q[1] * r[0]);
            faces.push(if turn > 0.0 { vec![a, b, c] } else { vec![a, c, b] });
        }
    }
    (points, faces)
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

/// Triangles round point 0, `n` of them there and three rows out, open all round, bent like a bowl: the whole way round
/// it, or (`half`) half of it, point 0 on its open edge
pub fn fan(n: usize, half: bool) -> Mesh {
    let turn = if half { 0.5 } else { 1.0 } * std::f64::consts::TAU / n as f64;
    // (row r's points: r a triangle of the first row, and one more at the half's end)
    let around = |r: usize| if half { r * n + 1 } else { r * n };
    let first = |r: usize| if r == 0 { 0 } else { 1 + (1..r).map(around).sum::<usize>() };
    let mut points = vec![[0.0; 3]];
    for r in 1..=3 {
        for k in 0..around(r) {
            let (a, b, part) = (k / r, k / r + 1, (k % r) as f64 / r as f64);
            let [x, y] = [f64::cos, f64::sin]
                .map(|f| r as f64 * ((1.0 - part) * f(a as f64 * turn) + part * f(b as f64 * turn)));
            points.push([x, y, 0.1 * (x * x + y * y)]);
        }
    }
    let at = |r: usize, k: usize| first(r) + if r == 0 { 0 } else { k % around(r) };
    let mut faces = Vec::new();
    for (r, a) in (0..3).flat_map(|r| (0..n).map(move |a| (r, a))) {
        for k in 0..=r {
            faces.push(vec![at(r, a * r + k), at(r + 1, a * (r + 1) + k), at(r + 1, a * (r + 1) + k + 1)]);
            if k < r {
                faces.push(vec![at(r, a * r + k), at(r + 1, a * (r + 1) + k + 1), at(r, a * r + k + 1)]);
            }
        }
    }
    (points, faces)
}

/// A prism from z = -1 to 1 over a polygon (its corners counterclockwise), open at the bottom if `open`: quads round it,
/// a face of as many sides as the polygon has at each end
pub fn prism(polygon: &[[f64; 2]], open: bool) -> Mesh {
    let n = polygon.len();
    let points = [-1.0, 1.0].iter().flat_map(|&z| polygon.iter().map(move |p| [p[0], p[1], z])).collect();
    let mut faces: Vec<Vec<usize>> = (0..n).map(|k| vec![k, (k + 1) % n, n + (k + 1) % n, n + k]).collect();
    faces.push((n..2 * n).collect());
    if !open {
        faces.push((0..n).rev().collect());
    }
    (points, faces)
}

/// A regular polygon, its corners 1 from its middle
pub fn regular(n: usize) -> Vec<[f64; 2]> {
    let turn = |k: usize| k as f64 / n as f64 * std::f64::consts::TAU;
    (0..n).map(|k| [turn(k).cos(), turn(k).sin()]).collect()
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

/// What joins a narrow gap's two walls: a fold at their foot, a wide belly below them, or a rim all round as wide as the
/// gap (the only one with no open edge)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Joined {
    Wedge,
    Bottle,
    Case,
}

/// A narrow gap: two walls so many cells apart `depth` levels down, flat or smooth, of quads or triangles, with a cells
/// map's pattern or a rule's. Down there the way over the faces from one wall to the other is thousands to 2^130 times as
/// long as the way across
pub struct Gap {
    pub joined: Joined,
    pub smooth: bool,
    pub triangles: bool,
    pub rule: Option<&'static str>,
    pub depth: usize,
    pub wide: f64,
}

impl Gap {
    /// The map with its world at (u, v) of the left wall's face or the right one's: the face and where on it that is
    pub fn made(&self, right: bool, uv: [f64; 2]) -> (Surface, usize, [f64; 2]) {
        let (side, triangles) = (usize::from(right), self.triangles);
        let wide = self.wide * (-(self.depth as f64)).exp2();
        // Inside a wall, and the same place of the other: the faces go left and right by turns
        let (f, across) = if triangles { ([0, 2][side], [3, 1][side]) } else { (side, 1 - side) };
        let n = IBig::ONE << self.depth;
        let part = |x: f64| IBig::try_from((x * 1e15).round()).unwrap();
        let [i, j] = uv.map(|x| (&n * part(x)) / part(1.0));
        let [u, v] = [&i, &j].map(|x| quotient(x, &n));
        // How far apart the walls are there goes up evenly with how far apart they're modeled
        let first = self.modeled(1.0, "0 0 0 0 0");
        let apart = |map: &Surface| {
            let at = [f as i64, across as i64];
            let found = map.asked(|| match &map.chart() {
                Chart::Smooth(smooth) => Ok(smooth.evaluate(&at, &[u, v], &[v, u], &[(0, 0)], None)?.remove(0)),
                Chart::Flat(_) => Ok(map.chart().points(&at, &[u, v], &[v, u])?.concat()),
            });
            let found = found.unwrap();
            (found[0] - found[3]) * if right { 1.0 } else { -1.0 }
        };
        let (one, two) = (apart(&first), apart(&self.modeled(2.0, "0 0 0 0 0")));
        let text = world_text(self.depth as i64, &first.mesh.key(f, &i, &j, &n));
        (self.modeled((wide - (2.0 * one - two)) / (two - one), &text), f, [u, v])
    }

    fn modeled(&self, apart: f64, text: &str) -> Surface {
        // The left wall's outline from its top down (x, z), and the right one's the same turned over
        let bottle = self.joined == Joined::Bottle;
        let outline: &[[f64; 2]] =
            if bottle { &[[0.0, 1.0], [0.0, 0.0], [-1.0, -0.75]] } else { &[[0.0, 1.0], [0.0, 0.0]] };
        let n = outline.len();
        let wide = |z: f64| apart * if self.joined == Joined::Wedge { z } else { 1.0 };
        let (mut points, mut faces) = (Vec::new(), Vec::new());
        for y in [0.0, 1.0] {
            points.extend(outline.iter().map(|[x, z]| [*x, y, *z]));
            points.extend(outline.iter().map(|[x, z]| [wide(*z) - x, y, *z]));
        }
        // (point k down the outline: at y 0 or 1, of the left wall or the right one)
        let one = |k: usize| self.joined == Joined::Wedge && k + 1 == n;
        let at = |right: usize, y: usize, k: usize| 2 * n * y + n * if one(k) { 0 } else { right } + k;
        for k in 0..n - 1 {
            let quad = |right| [at(right, 0, k + 1), at(right, 1, k + 1), at(right, 1, k), at(right, 0, k)];
            let (left, [a, b, c, d]) = (quad(0), quad(1));
            // (each wall's faces up toward the other)
            faces.extend([left.to_vec(), vec![a, d, c, b]]);
        }
        if self.joined != Joined::Wedge {
            faces.push(vec![at(0, 0, n - 1), at(1, 0, n - 1), at(1, 1, n - 1), at(0, 1, n - 1)]);
        }
        if self.joined == Joined::Case {
            faces.push(vec![at(0, 0, 0), at(0, 1, 0), at(1, 1, 0), at(1, 0, 0)]);
            faces.push(vec![at(0, 0, 0), at(1, 0, 0), at(1, 0, 1), at(0, 0, 1)]);
            faces.push(vec![at(0, 1, 0), at(0, 1, 1), at(1, 1, 1), at(1, 1, 0)]);
        }
        if self.triangles {
            faces = faces.iter().flat_map(|f| [vec![f[0], f[1], f[2]], vec![f[0], f[2], f[3]]]).collect();
        }
        let chart = match (self.smooth, self.triangles) {
            (false, _) => "bilinear",
            (true, false) => "catmull_clark",
            (true, true) => "loop",
        };
        let count = faces.len();
        let mut data = cells(&(points, faces), chart, text, 2);
        if let Some(rule) = self.rule {
            data["rule"] = json!({"name": rule});
            data["motif"] = json!({"style": "hankin54", "half_width": 0.03, "outline": 0.2});
            data["faces"] = json!({"rhomb_kind": vec![1; count]});
        }
        made(data)
    }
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

/// Random checks, each all its seed's own: `<name>="600 on from 100"` in the environment asks for those of 600 seeds from
/// 100 on (without it so many from 0 on, the same in every run), on as many threads as there are cores. A seed that
/// fails is told at once, on a line of its own, and every one again at the end with how to make it again.
pub fn each_seed(name: &str, count: u64, check: impl Fn(u64) -> Result<(), String> + Sync) {
    let asked = std::env::var(name).unwrap_or(count.to_string());
    let mut numbers = asked.split(" on from ").map(|n| n.trim().parse::<u64>());
    let (Some(Ok(count)), from) = (numbers.next(), numbers.next().unwrap_or(Ok(0))) else { panic!("{name}={asked:?}") };
    let from = from.unwrap_or_else(|_| panic!("{name}={asked:?}"));
    let next = std::sync::atomic::AtomicU64::new(from);
    let found = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()) {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if seed >= from + count {
                        break;
                    }
                    let what = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check(seed)));
                    let what = match what {
                        Ok(Ok(())) => None,
                        Ok(Err(why)) => Some(why),
                        Err(why) => Some(format!("PANIC {:?}", why.downcast_ref::<String>())),
                    };
                    if let Some(why) = what {
                        // (at once: a long run is looked at while it goes)
                        eprintln!("seed {seed}: {why}");
                        found.lock().unwrap().push(format!("seed {seed}: {why}"));
                    }
                }
            });
        }
    });
    let found = found.into_inner().unwrap();
    assert!(
        found.is_empty(),
        "{} of {count} failed:\n{}\nOne of them again: {name}=\"1 on from <seed>\" cargo test --release -p \
         eternal_return_surface --test <this one>",
        found.len(),
        found.join("\n")
    );
}
