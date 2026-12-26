//! Kinds that are nothing but smaller copies of themselves, side by side on a lattice ([`Whole`]): the Cantor cubes (a
//! cube's eight corners, each a cube with eight corners), the Sierpinski tetrahedron (a tetrahedron's four). There's no
//! solid in them at any size, only finer dust, so such a kind says the shape its copies are the corners of, a cube or a
//! tetrahedron, and a piece too small to see into is that shape, whole.
//!
//! The rule is the piece's and the eye's alone: it's whole while its side is under [`WHOLE`] pixels from the drone's
//! camera, else it's its copies. So the dust is one fixed thing to within some pixels wherever it's seen from, and all
//! that comes with coming nearer is that specks a few pixels wide turn out to be made of specks: the gaps between those
//! come in where they are, a little at a time (the shader's er_whole_below()), and nothing moves.
//!
//! Opening every piece down to there would take millions of triangles. What's picked ([`Cell`]) is pieces up to
//! [`CUT`] times as small as they're far, some thousands, and a host's shader follows each pixel's ray on inside the
//! piece it comes to, by the lattice, to the first copy that's whole. Which of a piece and its copies was picked
//! changes nothing it meets, so nothing drawn tells when that was, and a click's ray here
//! ([`super::Flown::seen`]) goes by the same rule to the same place.
//!
//! A wall keeps its color for good. It's that of the face it's on, by which way that faces, times the shade of the
//! biggest piece whose face that is: a copy at a corner has three walls (one, in a tetrahedron) of its own, on the gaps
//! between it and its neighbors, and its others are its holder's. So as a piece opens up its walls stay as they were,
//! and the new ones, in its gaps, have its copies' shades.

use super::near::Twig;
use super::rules::Spot;
use super::{M3, dot, length, times, turned};
use crate::chart::V3;
use serde_json::Value;

/// A piece with a side under so many pixels is whole, unless its kind says another number (Whole::pixels)
pub const WHOLE: f64 = 6.0;
/// What's picked to be drawn has a side under this share of how far off it is, or if that's more than MOST_CELLS (few of
/// a lattice's places empty, and a far reach) under twice that and so on, up to MOST_CUT, and as many levels of copies as
/// a host sees into a piece by (Whole::levels())
pub const CUT: f64 = 1.0 / 20.0;
pub(super) const MOST_CELLS: usize = 40_000;
pub(super) const MOST_CUT: f64 = 0.4;
/// ... and no copies are picked with a side under so many pixels: a wall that small is drawn by how big the piece is whose
/// it is, which a piece within that can't tell (the shader's OWN_FROM, and as much again for the eye's way till the next
/// pick)
const LEAST_CELL: f64 = 10.0;
/// The fewest pixels a kind may say its pieces are whole under (finer, and the pieces picked would have to be far smaller:
/// Whole::levels()), and the most
const LEAST_WHOLE: f64 = 4.0;
const MOST_WHOLE: f64 = 100.0;
/// The wall of no piece's shade (a piece held by another kind), in a piece's walls ([`Whole::walls()`])
pub const PLAIN_WALL: u32 = 31;
/// The most a lattice splits a side in: a digit has 5 bits in a piece's walls, and one of its values is no digit
const MOST_FACTOR: usize = 3;
/// A copy may be this far off its place on the lattice, in sides
const OFF: f64 = 1.0e-9;
/// How far each corner of a piece is from its middle, in sides
const HALF: f64 = 0.5;
/// How far a piece reaches from its middle, in sides
const OUT: f64 = 0.8661;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// The cube a unit to each side about the piece's origin. Its faces: the low and the high along x, y and z
    Cube,
    /// The regular tetrahedron on alternate corners of that cube. Its faces: across from each corner
    Tetra,
}

/// The tetrahedron's corners
pub const CORNERS: [V3; 4] = [[-HALF, -HALF, -HALF], [HALF, HALF, -HALF], [HALF, -HALF, HALF], [-HALF, HALF, HALF]];

impl Shape {
    pub fn faces(self) -> usize {
        match self {
            Shape::Cube => 6,
            Shape::Tetra => 4,
        }
    }

    /// A face as a plane: the way out from it, and how far that way from the middle it is
    pub fn plane(self, face: usize) -> (V3, f64) {
        match self {
            Shape::Cube => {
                let mut out = [0.0; 3];
                out[face / 2] = if face.is_multiple_of(2) { -1.0 } else { 1.0 };
                (out, HALF)
            }
            Shape::Tetra => {
                let far = length(CORNERS[face]);
                (times(CORNERS[face], -1.0 / far), 0.25 / far)
            }
        }
    }

    pub(super) fn corners(self) -> Vec<V3> {
        match self {
            Shape::Cube => (0..8).map(|k| [4, 2, 1].map(|bit| if k & bit == 0 { -HALF } else { HALF })).collect(),
            Shape::Tetra => CORNERS.to_vec(),
        }
    }
}

/// What a kind is seen as while it's too small to be seen into, and the lattice its copies are on
#[derive(Clone, Debug)]
pub struct Whole {
    pub shape: Shape,
    /// Each face's color, 0xRRGGBB, sRGB
    pub colors: Vec<u32>,
    /// A piece with a side under so many pixels is whole
    pub pixels: f64,
    /// How many copies fit along a side
    pub factor: usize,
    /// Each spot's digit: of a cube, which along x, y and z, as one number (the last the lowest); of a tetrahedron, its
    /// corner
    pub digits: Vec<usize>,
    /// Each digit's shade, a color its walls' are multiplied by (None: nothing's there)
    pub shades: Vec<Option<u32>>,
}

impl Whole {
    /// From the file's "whole", with the kind's copies as read; own: this kind
    pub(super) fn new(value: &Value, name: &str, spots: &[Spot], own: usize) -> Result<Whole, String> {
        let shape = match value.get("shape").and_then(Value::as_str) {
            Some("cube") => Shape::Cube,
            Some("tetra") => Shape::Tetra,
            other => return Err(format!("{name}, whole: a shape {other:?}, not cube or tetra")),
        };
        let colors = value.get("colors").and_then(Value::as_array).filter(|list| list.len() == shape.faces());
        let colors = colors.ok_or_else(|| format!("{name}, whole: not {} colors, one for each face", shape.faces()))?;
        let colors = colors.iter().map(|color| super::rules::shade(color, &format!("{name}, whole, colors")));
        let colors = colors.collect::<Result<Vec<u32>, String>>()?;
        let first = spots.first().ok_or_else(|| format!("{name}: whole, and no copies"))?;
        let factor = (1.0 / first.scale).round() as usize;
        let fits = match shape {
            Shape::Cube => (2..=MOST_FACTOR).contains(&factor),
            Shape::Tetra => factor == 2,
        };
        if !fits {
            return Err(format!("{name}: whole, and copies at {} of its size: 1/2, or in a cube 1/3", first.scale));
        }
        let places = if shape == Shape::Cube { factor.pow(3) } else { CORNERS.len() };
        let pixels = value.get("pixels").map_or(Some(WHOLE), Value::as_f64);
        let pixels = pixels.filter(|pixels| (LEAST_WHOLE..=MOST_WHOLE).contains(pixels));
        let pixels =
            pixels.ok_or_else(|| format!("{name}, whole, pixels: not a number from {LEAST_WHOLE} to {MOST_WHOLE}"))?;
        let mut shades = vec![None; places];
        let mut digits = Vec::with_capacity(spots.len());
        for spot in spots {
            let digit = (0..places).find(|&digit| {
                let at = at(shape, factor, digit);
                (0..3).all(|k| (spot.at[k] - at[k]).abs() <= OFF)
            });
            let straight = spot.turn == super::same() && (spot.scale * factor as f64 - 1.0).abs() <= OFF;
            let digit = digit.filter(|_| straight && spot.kinds == [own]).ok_or_else(|| {
                format!("{name}, copy {:?}: a kind with a whole shape holds itself alone, on its lattice", spot.id)
            })?;
            if shades[digit].replace(spot.color.unwrap_or(0xffffff)).is_some() {
                return Err(format!("{name}, copy {:?}: a second one there", spot.id));
            }
            digits.push(digit);
        }
        Ok(Whole { shape, colors, pixels, factor, digits, shades })
    }

    /// Whose shade each of a copy's walls has, a digit in 5 bits a face, its holder's being so
    pub(super) fn walls(&self, spot: usize, holder: u32) -> u32 {
        let digit = self.digits[spot];
        (0..self.shape.faces()).fold(0, |all, face| {
            let shared = match self.shape {
                Shape::Cube => {
                    let along = digit / self.factor.pow(2 - face as u32 / 2) % self.factor;
                    along == if face % 2 == 0 { 0 } else { self.factor - 1 }
                }
                Shape::Tetra => face != digit,
            };
            let holders = holder >> (5 * face) & PLAIN_WALL;
            all | if shared { holders } else { digit as u32 } << (5 * face)
        })
    }

    /// The walls of a piece that's a copy in none of its own kind
    pub(super) fn plain_walls() -> u32 {
        (1 << 30) - 1
    }

    /// The walls of a piece as far as they're its own, with its holder's where they aren't
    pub(super) fn filled(&self, own: u32, holder: u32) -> u32 {
        (0..self.shape.faces())
            .map(|face| PLAIN_WALL << (5 * face))
            .fold(own, |all, face| if all & face == face { all & !face | holder & face } else { all })
    }

    /// Whether every wall's shade is known
    pub(super) fn settled(&self, walls: u32) -> bool {
        (0..self.shape.faces()).all(|face| walls >> (5 * face) & PLAIN_WALL != PLAIN_WALL)
    }

    /// Whether a piece with a side so long and its middle so far off is whole, thin being a pixel (radians)
    pub(super) fn is_whole(&self, size: f64, far: f64, thin: f64) -> bool {
        size < self.pixels * thin * far
    }

    /// Whether a piece is drawn as whole at all. It's seen through more and more as it nears, evenly by the logarithm of
    /// how far off it is, from the root of its factor beyond where it's whole by is_whole() to as much nearer: by then
    /// its copies begin to be
    fn is_seen(&self, size: f64, far: f64, thin: f64) -> bool {
        self.is_whole(size, far * (self.factor as f64).sqrt(), thin)
    }

    /// The most levels of copies a piece that's picked is seen into by. A host's shader has the gaps along a cube's side
    /// as one number then, a bit for each of the last level's copies there'd be (27 of thirds, 16 of halves), and finds a
    /// gap's end in one step; a tetrahedron's places it has as numbers of so many binary digits
    pub fn levels(&self) -> usize {
        match (self.shape, self.factor) {
            (Shape::Tetra, _) => 16,
            (Shape::Cube, 3) => 3,
            (Shape::Cube, _) => 4,
        }
    }

    /// The kind's own lattice as a shader's source has it, #define a line (copies_cube, copies_tetra: a constant there
    /// costs a GPU far less than a number it's told)
    pub fn defines(&self) -> String {
        let bits = |there: &dyn Fn(usize) -> bool, many: usize| {
            (0..many).filter(|&bit| there(bit)).fold(0u32, |all, bit| all | 1 << bit)
        };
        let (factor, places) = (self.factor, self.shades.len());
        let kept = bits(&|digit| self.shades[digit].is_some(), places);
        let mut defines = format!("#define KEPT {kept:#x}\n");
        if self.shape == Shape::Tetra {
            return defines;
        }
        let along = |digit: usize, axis: usize| digit / factor.pow(2 - axis as u32) % factor;
        let levels = self.levels();
        let cells = factor.pow(levels as u32);
        // (some slab at a place along an axis that has a copy in it)
        let slab = |axis: usize, place: usize| {
            (0..places).any(|digit| self.shades[digit].is_some() && along(digit, axis) == place)
        };
        let there = |up: bool| {
            let axes = |level: usize| {
                [0, 1, 2].map(|axis| {
                    let seen = |cell: usize| {
                        let cell = if up { cell } else { cells - 1 - cell };
                        (0..level).all(|k| slab(axis, cell / factor.pow((levels - 1 - k) as u32) % factor))
                    };
                    format!("{:#x}u", bits(&seen, cells) | 1 << cells)
                })
            };
            let each = (0..=levels).map(|level| format!("uvec3({})", axes(level).join(", ")));
            each.collect::<Vec<String>>().join(", ")
        };
        defines += &format!("#define FACTOR {factor}\n#define LEVELS {levels}\n#define CELLS {cells}\n");
        defines += &format!("#define UP {{ {} }}\n#define DOWN {{ {} }}\n", there(true), there(false));
        let hole = |digit: usize| self.shades[digit].is_none() && (0..3).all(|axis| slab(axis, along(digit, axis)));
        if (0..places).any(hole) {
            defines += "#define HOLES\n";
        }
        defines
    }

    /// Whether a piece so far off is seen into by no more levels than that, wherever in it a ray goes
    fn is_seen_into(&self, size: f64, far: f64, thin: f64) -> bool {
        let deepest = size / (self.factor as f64).powi(self.levels() as i32);
        self.is_whole(deepest * (self.factor as f64).sqrt(), far - OUT * size, thin)
    }

    /// Where a line comes into the whole shape, x being where it starts in the piece and way its way there (None: it
    /// goes by, or begins inside)
    pub(super) fn enters(&self, x: V3, way: V3) -> Option<f64> {
        let (mut enters, mut leaves) = (f64::NEG_INFINITY, f64::INFINITY);
        for face in 0..self.shape.faces() {
            let (out, far) = self.shape.plane(face);
            let (left, slope) = (far - dot(x, out), dot(way, out));
            if slope < 0.0 {
                enters = enters.max(left / slope);
            } else if slope > 0.0 {
                leaves = leaves.min(left / slope);
            } else if left < 0.0 {
                return None;
            }
        }
        (enters >= 0.0 && enters < leaves).then_some(enters)
    }
}

/// Where the copy of a digit is, in sides from the middle
fn at(shape: Shape, factor: usize, digit: usize) -> V3 {
    match shape {
        Shape::Cube => [2, 1, 0].map(|k| ((digit / factor.pow(k) % factor) as f64 + 0.5) / factor as f64 - HALF),
        Shape::Tetra => times(CORNERS[digit], 0.5),
    }
}

/// A piece of such a kind to be drawn, in map units and axes
#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub kind: usize,
    /// Its middle, from the eye
    pub center: V3,
    pub turn: M3,
    /// How long its side is
    pub size: f64,
    /// Whose shade each of its walls has ([`Whole::walls()`])
    pub walls: u32,
}

impl Cell {
    /// The piece of a twig, if it's to be drawn as it is (None: its copies are), for eyes that go by slack at the most,
    /// nothing nearer than least being seen: small enough for how far it is (cut), or seen as whole from some of them
    pub(super) fn of(twig: &Twig, whole: &Whole, slack: f64, least: f64, thin: f64, cut: f64) -> Option<Cell> {
        let center = turned(twig.turn, times(twig.x, -twig.size));
        let far = length(center);
        let cut = cut.max(LEAST_CELL * whole.factor as f64 * thin);
        let near = (far - slack).max(least);
        let small = twig.size <= cut * near && whole.is_seen_into(twig.size, near, thin)
            || whole.is_seen(twig.size, far + slack, thin);
        small.then_some(Cell { kind: twig.name.kind, center, turn: twig.turn, size: twig.size, walls: twig.color })
    }
}
