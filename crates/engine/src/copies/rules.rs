//! A copies map's rules: its kinds of piece, each with its solids and the spots where it holds copies of the others, as
//! the map's file has them ([`Rules::from_settings`]), checked, and what's worked out from them once: each spot's move
//! in whole numbers, a ball about everything that grows from a piece of each kind, and for a map without a top what's
//! above a piece and how far up to look.
//!
//! The file's settings:
//!
//! - `kinds`: by name, each `solids`, rounded cones (`from`, `to`, `radii`: a ball at each end and what's between them;
//!   from and to alike is a ball), flat disks with a round edge (`disk`: the middle, `axis`, `radii`: how far out it
//!   goes and half how thick it is), boxes (`box`: the middle, `half`: half as long as it is along each of the piece's
//!   axes) or bends (`bend`: the middle of a circle, `axis`, across it, `from`: the point of it where the bend's middle
//!   line starts, `degrees`: how far it goes round from there, right-handed about the axis, up to 360, and `radii`: how
//!   thick it is at its two ends, each a ball), and `copies`, each with an `id` of its own for good (picks and saved
//!   places go by it, not by its place in the list), the `kind` it holds or a list to pick from by the seed, its
//!   `position`, `turn` (a quaternion, w first), `mirror` (its own X turned round, before the turn) and one even `scale`;
//! - `color`, for what's drawn (sRGB, 0 to 1): a solid's own, else its piece's, which is that of the copy it's at, else
//!   its kind's;
//! - `home`: the kind of the piece the map's own axes and unit are; `endless`: whether there's always a bigger piece
//!   it's a copy in, else it's the top; `seed`: a whole number, for every pick;
//! - `finest`, if it's there: nothing under so many radians across is drawn, however fine the screen. For a map that has
//!   more in its densest places than can be drawn: what's finest there is then the same everywhere, and nothing that's
//!   drawn goes away again as the drone comes nearer to it.

use super::bend::Bend;
use super::block::Block;
use super::cells::Whole;
use super::disk::Disk;
use super::ends::Bare;
use super::{M3, add, columns, dot, length, less, times, turned};
use crate::chart::V3;
use crate::mandelbrot::{float_parts, shifted};
use crate::numbers::{nearest_over, quotient};
use crate::place::{Place, Wide};
use dashu::integer::IBig;
use serde_json::Value;
use std::collections::HashSet;

/// A quaternion's parts are taken to 2^-TURN_BITS: what a float near 1 holds, and a few more
const TURN_BITS: usize = 60;
/// A turn's quaternion may be this far from a length of 1 (what's left is exact all the same: its length is divided
/// out)
const TURN_OFF: f64 = 1.0e-6;
/// Copies of copies that come back to the same kind must be under this much of its size: nearer to 1, nothing gets
/// small in hundreds of generations, and a search has them all to look through
const MOST_SCALE: f64 = 0.99;
/// The most kinds, and copies a kind, a map may have
const MOST_KINDS: usize = 64;
const MOST_SPOTS: usize = 1024;
/// A map's lengths are under this, and a solid is one over it thick or more (at one end)
const LARGEST: f64 = 1.0e6;
/// Up from a piece it's looked for others' limbs, and for those above it that are that much bigger, until either is
/// this rare
const RARE: f64 = 1.0e-6;
/// A bend that ends in a point counts as this thick there, of its circle's radius
const THIN: f64 = 1.0e-3;
/// The color of what isn't given one (0xRRGGBB, sRGB)
const PLAIN: u32 = 0xc8c4bc;

/// What a solid is
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    /// A rounded cone: a ball at each end and the cone that touches both
    Cone,
    /// A disk: from and to are its middle, axis is across it, radii are how far out it goes and half how thick it is,
    /// which is how round its edge is: all that's within the second of a flat disk of a radius of the one less the other
    Disk,
    /// A box, half as long as this along each of its piece's axes: from and to are its middle, radii the ball's about it
    Block(V3),
    /// A horn that goes round a part of a circle, or a ring (bend.rs): from and to are the middles of its ends, axis is
    /// across the circle. This has, for where on its middle line it's told from: how far round that the eye is, from
    /// straight out of the circle to its axis, and how far round the circle it is from there to either end (rad; a
    /// solid's own: from its start)
    Bend([f64; 3]),
}

/// A solid in its piece's units
#[derive(Clone, Debug)]
pub struct Solid {
    pub form: Form,
    pub from: V3,
    pub to: V3,
    pub radii: [f64; 2],
    /// Which way to is from from, and how far
    pub axis: V3,
    pub length: f64,
    /// The side's lean to the axis: how much narrower a unit of it is, and the rest of 1 (None: one end's ball holds
    /// the other, and that's all there is, at from)
    pub lean: Option<(f64, f64)>,
    /// A bend's circle and all else there is to it
    pub bend: Option<Box<Bend>>,
    /// Its own color (0xRRGGBB, sRGB), if not its piece's
    pub color: Option<u32>,
}

impl Solid {
    fn new(from: V3, to: V3, radii: [f64; 2], color: Option<u32>) -> Solid {
        let along = less(to, from);
        let (far, narrower) = (length(along), radii[0] - radii[1]);
        if narrower.abs() >= (1.0 - 1e-9) * far || far < 1e-9 * radii[0] {
            let (at, radius) = if narrower >= 0.0 { (from, radii[0]) } else { (to, radii[1]) };
            return Solid {
                form: Form::Cone,
                from: at,
                to: at,
                radii: [radius; 2],
                axis: [0.0, 0.0, 1.0],
                length: 0.0,
                lean: None,
                bend: None,
                color,
            };
        }
        let sine = narrower / far;
        let axis = times(along, 1.0 / far);
        let lean = Some((sine, (1.0 - sine * sine).sqrt()));
        Solid { form: Form::Cone, from, to, radii, axis, length: far, lean, bend: None, color }
    }

    pub(super) fn ball(middle: V3, radius: f64, color: Option<u32>) -> Solid {
        Solid::new(middle, middle, [radius; 2], color)
    }

    fn disk(middle: V3, axis: V3, radii: [f64; 2], color: Option<u32>) -> Solid {
        let axis = times(axis, 1.0 / length(axis));
        Solid { form: Form::Disk, from: middle, to: middle, radii, axis, length: 0.0, lean: None, bend: None, color }
    }

    fn block(middle: V3, half: V3, color: Option<u32>) -> Solid {
        let (form, radii, axis) = (Form::Block(half), [length(half); 2], [0.0, 0.0, 1.0]);
        Solid { form, from: middle, to: middle, radii, axis, length: 0.0, lean: None, bend: None, color }
    }

    fn bent(bend: Bend, color: Option<u32>) -> Solid {
        let ([(from, _), (to, _)], radii, axis) = (bend.ends(), bend.radii, bend.axis);
        let form = Form::Bend([0.0, 0.0, bend.turn]);
        Solid { form, from, to, radii, axis, length: 0.0, lean: None, bend: Some(Box::new(bend)), color }
    }

    /// Half as wide as it's seen to be, for whether it's a pixel ([`Form::wide`])
    pub fn wide(&self) -> f64 {
        self.form.wide(self.radii)
    }

    /// Of a bend, which isn't convex, how thick it is at the least; but for a point all but that thick
    pub(super) fn thick(&self) -> Option<f64> {
        let bend = self.bend.as_ref()?;
        Some(
            bend.radii[0]
                .min(bend.radii[1])
                .max(THIN * bend.circle)
                .min(bend.circle - bend.radii[0].max(bend.radii[1])),
        )
    }

    /// Balls that hold it all between them, each its middle and its radius
    fn balls(&self) -> Vec<(V3, f64)> {
        if let Some(bend) = &self.bend {
            return bend.balls().collect();
        }
        let Form::Block(half) = self.form else {
            return vec![(self.from, self.radii[0]), (self.to, self.radii[1])];
        };
        let corner = |n: usize| std::array::from_fn(|k| self.from[k] + if n >> k & 1 > 0 { half[k] } else { -half[k] });
        (0..8).map(|n| (corner(n), 0.0)).collect()
    }

    /// How far off none of it is left, from x
    pub fn past(&self, x: V3) -> f64 {
        if let Some(bend) = &self.bend {
            return bend.past(x);
        }
        let past = |center: V3, radius: f64| length(less(x, center)) + radius;
        past(self.from, self.radii[0]).max(past(self.to, self.radii[1]))
    }

    /// How far x is from it (under 0 inside) and the way straight out from it there
    pub fn away(&self, x: V3) -> (f64, V3) {
        let ball = |center: V3, radius: f64| {
            let out = less(x, center);
            let far = length(out);
            (far - radius, if far > 0.0 { times(out, 1.0 / far) } else { [1.0, 0.0, 0.0] })
        };
        if let Some(bend) = &self.bend {
            return bend.away(x);
        }
        match self.form {
            Form::Cone | Form::Bend(_) => (),
            Form::Disk => return Disk::new(self, x).away(),
            Form::Block(half) => return Block::new(less(x, self.from), half, Default::default()).away(),
        }
        let Some((sine, cosine)) = self.lean else { return ball(self.from, self.radii[0]) };
        let out = less(x, self.from);
        let up = dot(out, self.axis);
        let round = less(out, times(self.axis, up));
        let far = length(round);
        let along = up * cosine - far * sine;
        if along <= 0.0 {
            ball(self.from, self.radii[0])
        } else if along >= self.length * cosine {
            ball(self.to, self.radii[1])
        } else {
            let round = if far > 0.0 { times(round, 1.0 / far) } else { across(self.axis) };
            (far * cosine + up * sine - self.radii[0], add(times(round, cosine), times(self.axis, sine)))
        }
    }
}

/// How many times as long as it's wide a box is a branch from
const BRANCH: f64 = 6.0;

impl Form {
    /// Half as wide as a solid of such radii is seen to be: a branch is as wide as it's thick, all along it. A disk
    /// counts for half of that: it's seen at a slant and no longer than it's wide, so it's as much of the view as a
    /// branch a pixel wide once it's two across. A box counts for less than its width if it isn't [`BRANCH`] times as
    /// long, so that it covers as much as one a pixel wide that is: a cube is drawn from two and a half pixels on.
    pub fn wide(&self, radii: [f64; 2]) -> f64 {
        match *self {
            Form::Cone | Form::Bend(_) => radii[0].max(radii[1]),
            Form::Disk => 0.5 * radii[0],
            Form::Block([x, y, z]) => {
                let (longest, wide) = (x.max(y).max(z), x.min(y).max(x.max(y).min(z)));
                wide.min((wide * longest / BRANCH).sqrt())
            }
        }
    }
}

/// Some way across an axis
pub(super) fn across(axis: V3) -> V3 {
    let k = (0..3).min_by(|&a, &b| axis[a].abs().total_cmp(&axis[b].abs())).unwrap_or(0);
    let way: V3 = std::array::from_fn(|j| (j == k) as u8 as f64 - axis[k] * axis[j]);
    times(way, 1.0 / length(way))
}

/// Where a kind holds a copy: a point x of the copy is at + scale turn x in the piece that holds it
#[derive(Clone, Debug)]
pub struct Spot {
    pub id: String,
    pub(super) id_hash: u64,
    /// The kinds it may hold, one picked by the seed, and a ball about everything of each, in the holder's units
    pub kinds: Vec<usize>,
    pub balls: Vec<(V3, f64)>,
    pub at: V3,
    /// With the mirror, if it has one
    pub turn: M3,
    pub scale: f64,
    /// The color of the pieces it holds, if not their kinds'
    pub color: Option<u32>,
    /// What shows of each kind's solids from outside its own and the holder's (ends.rs), in that kind's units
    pub(super) bare: Vec<Vec<Bare>>,
    exact: Exact,
}

/// A spot's move in whole numbers: its floats as they are, its turn the one its quaternion stands for exactly, whatever
/// its length. The turn is matrix / norm, whose rows are at right angles and as long as each other to the last digit,
/// so the way back is as exact: no generation stretches or skews the next.
#[derive(Clone, Debug)]
struct Exact {
    matrix: [[IBig; 3]; 3],
    norm: IBig,
    scale: (IBig, i64),
    at: [(IBig, i64); 3],
}

impl Exact {
    fn new(at: V3, turn: [f64; 4], mirror: bool, scale: f64) -> Exact {
        let [w, x, y, z] = turn.map(|part| {
            let (mantissa, power) = float_parts(part);
            shifted(&mantissa, power + TURN_BITS as i64)
        });
        let two = IBig::from(2);
        let twice = |a: &IBig, b: &IBig| a * b * &two;
        let (ww, xx, yy, zz) = (&w * &w, &x * &x, &y * &y, &z * &z);
        let norm = &ww + &xx + &yy + &zz;
        let mut matrix = [
            [&ww + &xx - &yy - &zz, twice(&x, &y) - twice(&w, &z), twice(&x, &z) + twice(&w, &y)],
            [twice(&x, &y) + twice(&w, &z), &ww - &xx + &yy - &zz, twice(&y, &z) - twice(&w, &x)],
            [twice(&x, &z) - twice(&w, &y), twice(&y, &z) + twice(&w, &x), &ww - &xx - &yy + &zz],
        ];
        if mirror {
            for row in &mut matrix {
                row[0] = -&row[0];
            }
        }
        Exact { matrix, norm, scale: float_parts(scale), at: at.map(float_parts) }
    }

    fn turn(&self) -> M3 {
        self.matrix.each_ref().map(|row| row.each_ref().map(|x| quotient(x, &self.norm)))
    }

    /// Whole numbers times 2^shift over by, to the nearest
    fn rounded(x: IBig, shift: i64, by: &IBig) -> IBig {
        if shift >= 0 { nearest_over(&(x << shift as usize), by) } else { nearest_over(&x, &(by << -shift as usize)) }
    }

    /// The copy's point x (fixed point of bits) in the holder, in bits of its own
    fn out(&self, x: &[IBig; 3], bits: i64, to_bits: i64) -> [IBig; 3] {
        std::array::from_fn(|k| {
            let row = &self.matrix[k];
            let along = (&row[0] * &x[0] + &row[1] * &x[1] + &row[2] * &x[2]) * &self.scale.0;
            shifted(&self.at[k].0, self.at[k].1 + to_bits)
                + Exact::rounded(along, to_bits - bits + self.scale.1, &self.norm)
        })
    }

    /// The holder's point x in the copy
    fn inward(&self, x: &[IBig; 3], bits: i64, to_bits: i64) -> [IBig; 3] {
        let from: [IBig; 3] = std::array::from_fn(|k| &x[k] - shifted(&self.at[k].0, self.at[k].1 + bits));
        let by = &self.scale.0 * &self.norm;
        std::array::from_fn(|k| {
            let along = (0..3).map(|row| &self.matrix[row][k] * &from[row]).sum::<IBig>();
            Exact::rounded(along, to_bits - bits - self.scale.1, &by)
        })
    }
}

impl Spot {
    /// A place in the copy as a place in the piece that holds it, unit being a map unit there
    pub fn out(&self, at: &Place, unit: Wide) -> Place {
        let bits = Place::bits_at(unit);
        Place { center: self.exact.out(&at.center, at.bits, bits), bits, unit }
    }

    /// A place in the piece that holds the copy as a place in the copy, unit being a map unit there
    pub fn inward(&self, at: &Place, unit: Wide) -> Place {
        let bits = Place::bits_at(unit);
        Place { center: self.exact.inward(&at.center, at.bits, bits), bits, unit }
    }

    /// The copy's point x in the holder, in floats
    pub(super) fn out_floats(&self, x: V3) -> V3 {
        add(self.at, times(turned(self.turn, x), self.scale))
    }

    /// The holder's point x in the copy, in floats
    pub(super) fn inward_floats(&self, x: V3) -> V3 {
        times(turned(columns(&self.turn), less(x, self.at)), 1.0 / self.scale)
    }
}

/// A kind of piece
#[derive(Clone, Debug)]
pub struct Kind {
    pub name: String,
    pub solids: Vec<Solid>,
    pub spots: Vec<Spot>,
    /// What it's seen as from afar, if it's nothing but copies of itself
    pub whole: Option<Whole>,
    /// A ball about its solids and everything that grows from it
    pub center: V3,
    pub radius: f64,
    /// How wide the widest solid of all that is seen to be, half of it (Solid::wide())
    pub thickest: f64,
    /// The same of its copies alone (one of a kind with a whole shape is seen however small it is)
    pub(super) held: f64,
    pub color: Option<u32>,
    /// What shows of each of its solids from outside its others (ends.rs)
    pub(super) bare: Vec<Bare>,
}

/// A spot a piece may be the copy at, in the piece above it
#[derive(Clone, Copy, Debug)]
struct Holder {
    kind: usize,
    spot: usize,
    weight: f64,
    /// By the holding kind's name and the spot's id
    hash: u64,
}

#[derive(Clone, Debug)]
pub struct Rules {
    pub kinds: Vec<Kind>,
    pub home: usize,
    pub endless: bool,
    pub seed: u64,
    pub finest: f64,
    /// Of each kind, what may hold it above the home piece (an endless map's)
    holders: Vec<Vec<Holder>>,
    /// How many generations up others' limbs are looked for (None: to the top)
    pub look_up: Option<usize>,
}

fn number(value: Option<&Value>, name: &str) -> Result<f64, String> {
    let x = value.and_then(Value::as_f64).ok_or_else(|| format!("{name}: not a number"))?;
    if x.abs() <= LARGEST { Ok(x) } else { Err(format!("{name}: {x}, past {LARGEST}")) }
}

fn numbers<const N: usize>(value: Option<&Value>, name: &str) -> Result<[f64; N], String> {
    let list = value.and_then(Value::as_array).filter(|list| list.len() == N);
    let list = list.ok_or_else(|| format!("{name}: not {N} numbers"))?;
    let mut out = [0.0; N];
    for (x, value) in out.iter_mut().zip(list) {
        *x = number(Some(value), name)?;
    }
    Ok(out)
}

/// A color as 0xRRGGBB
pub(super) fn shade(value: &Value, name: &str) -> Result<u32, String> {
    let parts: [f64; 3] = numbers(Some(value), name)?;
    if parts.iter().any(|x| !(0.0..=1.0).contains(x)) {
        return Err(format!("{name}: {parts:?}, not from 0 to 1"));
    }
    Ok(parts.iter().fold(0, |all, x| 256 * all + (255.0 * x).round() as u32))
}

fn color(value: &Value, name: &str) -> Result<Option<u32>, String> {
    value.get("color").map(|value| shade(value, &format!("{name}, color"))).transpose()
}

fn solid(value: &Value, name: &str) -> Result<Solid, String> {
    if let Some(middle) = value.get("box") {
        let half: V3 = numbers(value.get("half"), &format!("{name}, half"))?;
        if half.iter().any(|&x| x < 1.0 / LARGEST) {
            return Err(format!("{name}: half {half:?}, no thickness"));
        }
        return Ok(Solid::block(numbers(Some(middle), &format!("{name}, box"))?, half, color(value, name)?));
    }
    let radii: [f64; 2] = numbers(value.get("radii"), &format!("{name}, radii"))?;
    if radii.iter().any(|&r| r < 0.0) || radii[0].max(radii[1]) < 1.0 / LARGEST {
        return Err(format!("{name}: radii {radii:?}, no thickness"));
    }
    let end = |key: &str| numbers::<3>(value.get(key), &format!("{name}, {key}"));
    if value.get("disk").is_some() {
        let axis = end("axis")?;
        if !(length(axis) >= 1.0 / LARGEST) {
            return Err(format!("{name}: an axis {axis:?}, no way"));
        }
        if radii[1] > radii[0] {
            return Err(format!("{name}: radii {radii:?}, a disk thicker than it's wide"));
        }
        return Ok(Solid::disk(end("disk")?, axis, radii, color(value, name)?));
    }
    if value.get("bend").is_some() {
        let degrees = value.get("degrees").and_then(Value::as_f64).ok_or(format!("{name}: no degrees"))?;
        let bend = Bend::new(end("bend")?, end("axis")?, end("from")?, degrees, radii);
        return Ok(Solid::bent(bend.map_err(|e| format!("{name}: {e}"))?, color(value, name)?));
    }
    Ok(Solid::new(end("from")?, end("to")?, radii, color(value, name)?))
}

fn spot(value: &Value, name: &str, names: &[&String]) -> Result<Spot, String> {
    let id = value.get("id").and_then(Value::as_str).unwrap_or("");
    if id.is_empty() || id.contains(['/', ':']) {
        return Err(format!("{name}: an id {id:?} (some text without / or :)"));
    }
    let name = format!("{name} {id:?}");
    let held = match value.get("kind") {
        Some(Value::Array(list)) => list.iter().collect(),
        Some(one) => vec![one],
        None => Vec::new(),
    };
    let kinds = held.into_iter().map(|kind| {
        let known = kind.as_str().and_then(|kind| names.iter().position(|name| *name == kind));
        known.ok_or_else(|| format!("{name}: holds {kind}, no kind of this map"))
    });
    let kinds = kinds.collect::<Result<Vec<usize>, String>>()?;
    if kinds.is_empty() {
        return Err(format!("{name}: holds no kind"));
    }
    let scale = value.get("scale");
    if scale.is_some_and(Value::is_array) {
        return Err(format!("{name}: stretched (a scale for each axis: a copy has one)"));
    }
    let scale = number(scale, &format!("{name}, scale"))?;
    if scale < 1.0 / LARGEST {
        return Err(format!("{name}: a scale of {scale}"));
    }
    let turn: [f64; 4] = numbers(value.get("turn"), &format!("{name}, turn"))?;
    let size = turn.iter().map(|x| x * x).sum::<f64>().sqrt();
    if (size - 1.0).abs() > TURN_OFF {
        return Err(format!("{name}: a turn {size} long, not 1 (w, x, y, z)"));
    }
    let mirror = match value.get("mirror") {
        None => false,
        Some(mirror) => mirror.as_bool().ok_or_else(|| format!("{name}, mirror: not true or false"))?,
    };
    let at = numbers(value.get("position"), &format!("{name}, position"))?;
    let exact = Exact::new(at, turn, mirror, scale);
    let (turn, id_hash, color) = (exact.turn(), text_hash(id), color(value, &name)?);
    Ok(Spot { id: id.into(), id_hash, kinds, balls: Vec::new(), at, turn, scale, color, bare: Vec::new(), exact })
}

/// A piece's hash and a number more made into another hash (splitmix64's last steps). What a saved map's picks go by,
/// so it's kept as it is
pub(super) fn mixed(hash: u64, more: u64) -> u64 {
    let mut x = (hash ^ more.wrapping_mul(0xff51_afd7_ed55_8ccd)).wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Some text's (FNV-1a), kept as it is too
fn text_hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, b| (hash ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// A hash as a share of 1, and 1 left out
fn share(hash: u64) -> f64 {
    (hash >> 11) as f64 / (1u64 << 53) as f64
}

impl Rules {
    pub fn from_settings(settings: &Value) -> Result<Rules, String> {
        let kinds = settings.get("kinds").and_then(Value::as_object).ok_or("kinds: not a list by name")?;
        if kinds.len() > MOST_KINDS {
            return Err(format!("{} kinds: more than {MOST_KINDS}", kinds.len()));
        }
        let names: Vec<&String> = kinds.keys().collect();
        let list = |kind: &Value, key: &str, name: &str| -> Result<Vec<Value>, String> {
            match kind.get(key) {
                None => Ok(Vec::new()),
                Some(Value::Array(list)) => Ok(list.clone()),
                Some(_) => Err(format!("{name}, {key}: not a list")),
            }
        };
        let mut made = Vec::with_capacity(kinds.len());
        for (name, kind) in kinds {
            let solids = list(kind, "solids", name)?;
            let solids = solids.iter().enumerate().map(|(k, s)| solid(s, &format!("{name}, solid {k}")));
            let solids = solids.collect::<Result<Vec<Solid>, String>>()?;
            let copies = list(kind, "copies", name)?;
            if copies.len() > MOST_SPOTS {
                return Err(format!("{name}: {} copies, more than {MOST_SPOTS}", copies.len()));
            }
            let spots = copies.iter().map(|copy| spot(copy, &format!("{name}, copy"), &names));
            let spots = spots.collect::<Result<Vec<Spot>, String>>()?;
            let mut ids = HashSet::new();
            if let Some(twice) = spots.iter().find(|s| !ids.insert(&s.id)) {
                return Err(format!("{name}: two copies with the id {:?}", twice.id));
            }
            if solids.is_empty() && spots.is_empty() {
                return Err(format!("{name}: a kind with nothing in it"));
            }
            let whole = kind.get("whole").map(|whole| Whole::new(whole, name, &spots, made.len())).transpose()?;
            if whole.is_some() && !solids.is_empty() {
                return Err(format!("{name}: solids, and a whole shape its copies alone are seen as"));
            }
            let color = color(kind, name)?;
            let name = name.clone();
            let (center, bare) = ([0.0; 3], Vec::new());
            made.push(Kind { name, solids, spots, whole, center, radius: 0.0, thickest: 0.0, held: 0.0, color, bare });
        }
        let home = settings.get("home").and_then(Value::as_str).unwrap_or("");
        let home = names.iter().position(|name| *name == home).ok_or_else(|| format!("home: no kind {home:?}"))?;
        let endless = settings.get("endless").and_then(Value::as_bool).ok_or("endless: not true or false")?;
        let seed = settings.get("seed").and_then(Value::as_u64).ok_or("seed: not a whole number")?;
        let finest = settings.get("finest").map_or(Ok(0.0), |value| number(Some(value), "finest"))?;
        if !(0.0..1.0).contains(&finest) {
            return Err(format!("finest: {finest}, not from 0 to 1"));
        }
        let mut rules = Rules { kinds: made, home, endless, seed, finest, holders: Vec::new(), look_up: None };
        rules.check_cycles()?;
        rules.settle_balls();
        rules.settle_thickest();
        rules.settle_held();
        rules.settle_ends();
        if endless {
            rules.settle_climb()?;
        }
        Ok(rules)
    }

    /// Every way a kind comes back to itself makes it smaller, and has something solid on it
    fn check_cycles(&self) -> Result<(), String> {
        let count = self.kinds.len();
        // The biggest a kind may be within another by any way down, and that way's first spot
        let mut most = vec![vec![(0.0f64, 0usize); count]; count];
        for (i, kind) in self.kinds.iter().enumerate() {
            for (s, spot) in kind.spots.iter().enumerate() {
                for &j in &spot.kinds {
                    if spot.scale > most[i][j].0 {
                        most[i][j] = (spot.scale, s);
                    }
                }
            }
        }
        for through in 0..count {
            for i in 0..count {
                for j in 0..count {
                    let scale = most[i][through].0 * most[through][j].0;
                    if scale > most[i][j].0 {
                        most[i][j] = (scale, most[i][through].1);
                    }
                }
            }
            if let Some(i) = (0..count).find(|&i| most[i][i].0 > MOST_SCALE) {
                let (scale, spot) = most[i][i];
                let (name, id) = (&self.kinds[i].name, &self.kinds[i].spots[spot].id);
                return Err(format!(
                    "{name}, copy {id:?}: comes back to {name} at {scale} of its size, which has to be under \
                     {MOST_SCALE}"
                ));
            }
        }
        // (kinds of copies alone, let go one by one once all they hold is kinds with solids or let go themselves)
        let nothing = |kind: &Kind| kind.solids.is_empty() && kind.whole.is_none();
        let mut bare: Vec<usize> = (0..count).filter(|&i| nothing(&self.kinds[i])).collect();
        loop {
            let holds = |i: &usize| self.kinds[*i].spots.iter().flat_map(|s| &s.kinds).any(|j| bare.contains(j));
            let left: Vec<usize> = bare.iter().copied().filter(|i| holds(i)).collect();
            if left.len() == bare.len() {
                break;
            }
            bare = left;
        }
        match bare.first() {
            Some(&i) => Err(format!("{}: copies of copies for ever with no solid among them", self.kinds[i].name)),
            None => Ok(()),
        }
    }

    /// The balls a kind's is about, in its units, by the kinds' balls so far
    fn balls_in(&self, kind: usize, balls: &[(V3, f64)]) -> Vec<(V3, f64)> {
        let kind = &self.kinds[kind];
        let ends = kind.solids.iter().flat_map(Solid::balls);
        let held = kind.spots.iter().flat_map(|s| s.kinds.iter().map(|&j| s.ball(balls[j])));
        let corners = kind.whole.iter().flat_map(|whole| whole.shape.corners()).map(|corner| (corner, 0.0));
        ends.chain(corners).chain(held).collect()
    }

    /// Each kind's ball: its center moved to where the ball is about the least, its radius the least that holds the
    /// kind's solids and every copy's ball, itself worked out from the kinds' balls, round and round until it settles
    fn settle_balls(&mut self) {
        let count = self.kinds.len();
        let reach = |center: V3, ball: &(V3, f64)| length(less(ball.0, center)) + ball.1;
        let settled = |centers: &[V3]| -> Vec<(V3, f64)> {
            let mut balls: Vec<(V3, f64)> = centers.iter().map(|&c| (c, 0.0)).collect();
            for _ in 0..10_000 {
                let mut grown = false;
                for i in 0..count {
                    let radius = self.balls_in(i, &balls).iter().map(|b| reach(balls[i].0, b)).fold(0.0, f64::max);
                    grown |= radius > balls[i].1 * (1.0 + 1e-14);
                    balls[i].1 = radius.max(balls[i].1);
                }
                if !grown {
                    break;
                }
            }
            balls
        };
        let mut centers = vec![[0.0; 3]; count];
        let mut best = settled(&centers);
        let mut least = f64::INFINITY;
        for _ in 0..30 {
            let balls = settled(&centers);
            let size: f64 = balls.iter().map(|b| b.1.ln()).sum();
            if size < least {
                (least, best) = (size, balls.clone());
            }
            // Toward the point of them all that's farthest, less each time
            for i in 0..count {
                let held = self.balls_in(i, &balls);
                // (of hundreds of copies only those all but as far as the farthest from where it began can be it, by how far
                // it has gone since)
                let began = centers[i];
                let from: Vec<f64> = held.iter().map(|ball| reach(began, ball)).collect();
                let most = from.iter().copied().fold(0.0, f64::max);
                for step in 1..200 {
                    let center = centers[i];
                    let least = most * (1.0 - 1e-12) - 2.0 * length(less(center, began));
                    let near = held.iter().zip(&from).filter(|(_, from)| **from >= least).map(|(ball, _)| ball);
                    let far = near.map(|ball| (reach(center, ball), ball)).max_by(|a, b| a.0.total_cmp(&b.0));
                    let Some((_, (at, radius))) = far else { break };
                    let way = less(*at, center);
                    let off = length(way);
                    if off > 0.0 {
                        centers[i] = add(center, times(way, (off + radius) / off / (step + 1) as f64));
                    }
                }
            }
        }
        for (i, &(center, radius)) in best.iter().enumerate() {
            // (and a hair, for its own rounding)
            (self.kinds[i].center, self.kinds[i].radius) = (center, radius * (1.0 + 1e-9));
        }
        let balls: Vec<(V3, f64)> = self.kinds.iter().map(|kind| (kind.center, kind.radius)).collect();
        for spot in self.kinds.iter_mut().flat_map(|kind| &mut kind.spots) {
            spot.balls = spot.kinds.iter().map(|&j| spot.ball(balls[j])).collect();
        }
    }

    /// Each kind's thickest copy
    fn settle_held(&mut self) {
        let of = |spot: &Spot| {
            let kinds = spot.kinds.iter().map(|&held| &self.kinds[held]);
            kinds
                .map(|held| if held.whole.is_some() { f64::INFINITY } else { spot.scale * held.thickest })
                .fold(0.0, f64::max)
        };
        let held: Vec<f64> = self.kinds.iter().map(|kind| kind.spots.iter().map(of).fold(0.0, f64::max)).collect();
        for (kind, held) in self.kinds.iter_mut().zip(held) {
            kind.held = held;
        }
    }

    /// Each kind's thickest solid, its own or a copy's: gone round until none gets thicker (what comes round again to a
    /// kind is smaller, so a way through each kind once has it)
    fn settle_thickest(&mut self) {
        for _ in 0..self.kinds.len() {
            for i in 0..self.kinds.len() {
                let kind = &self.kinds[i];
                let own = kind.solids.iter().map(Solid::wide).chain(kind.whole.iter().map(|_| 0.5));
                let held = kind.spots.iter().flat_map(|s| s.kinds.iter().map(|&j| s.scale * self.kinds[j].thickest));
                self.kinds[i].thickest = own.chain(held).fold(0.0, f64::max);
            }
        }
    }

    /// The color of a kind's piece at a spot of a holder with such a color (None: the top), 0xRRGGBB; of a kind with a
    /// whole shape, whose shades its walls have (Whole::walls())
    pub(super) fn color(&self, kind: usize, held: Option<(usize, usize, u32)>) -> u32 {
        if let Some(whole) = &self.kinds[kind].whole {
            return match held {
                Some((holder, spot, walls)) if holder == kind => whole.walls(spot, walls),
                _ => Whole::plain_walls(),
            };
        }
        let spot = held.and_then(|(holder, spot, _)| self.kinds[holder].spots[spot].color);
        spot.or(self.kinds[kind].color).unwrap_or(PLAIN)
    }

    /// The kinds' copies weighed by their scales to a power: how many times more of that weight a generation down has
    /// than the one above, and each kind's share of it as many generations go by
    fn growth(&self, power: f64) -> (f64, Vec<f64>) {
        let count = self.kinds.len();
        let mut shares = vec![1.0 / count as f64; count];
        let mut times = 0.0;
        // (each generation with the one before it: kinds that take turns don't swing for ever)
        for _ in 0..2000 {
            let mut next = shares.clone();
            for (i, kind) in self.kinds.iter().enumerate() {
                for spot in &kind.spots {
                    for &j in &spot.kinds {
                        next[j] += shares[i] * spot.scale.powf(power) / spot.kinds.len() as f64;
                    }
                }
            }
            let all: f64 = next.iter().sum();
            times = all - 1.0;
            shares = next.iter().map(|x| x / all).collect();
        }
        (times, shares)
    }

    /// An endless map's way up: which spots a piece of each kind may be the copy at, each as likely as a place in the
    /// map picked anywhere has it (by its scale to the power of the map's dimension), and how far up to look for
    /// others' limbs
    fn settle_climb(&mut self) -> Result<(), String> {
        // How much of the room about a place the next generation up's limbs take
        let room = self.growth(3.0).0;
        if room >= 1.0 {
            return Err(format!(
                "too dense to climb without end: each generation up has {room:.2} of the last one's limbs"
            ));
        }
        // How big a piece is in one that holds it, at the most, by the generation (from a power so high that the
        // biggest copies are all it counts, and a hair over): the share of a big limb's neighborhood that's as near its
        // side
        let size = self.growth(12.0).0.max(0.0).powf(1.0 / 12.0);
        self.look_up = Some((RARE.ln() / room.max(size).ln()).ceil().max(1.0) as usize);
        let (mut low, mut high) = (0.0, 3.0);
        for _ in 0..60 {
            let middle = 0.5 * (low + high);
            if self.growth(middle).0 > 1.0 {
                low = middle;
            } else {
                high = middle;
            }
        }
        let shares = self.growth(high).1;
        self.holders = vec![Vec::new(); self.kinds.len()];
        for (i, kind) in self.kinds.iter().enumerate().filter(|(i, _)| shares[*i] > 1e-9) {
            for (s, spot) in kind.spots.iter().enumerate() {
                let weight = shares[i] * spot.scale.powf(high) / spot.kinds.len() as f64;
                let hash = mixed(text_hash(&kind.name), spot.id_hash);
                for &j in &spot.kinds {
                    self.holders[j].push(Holder { kind: i, spot: s, weight, hash });
                }
            }
        }
        if self.holders[self.home].is_empty() {
            return Err(format!("endless, and no copy that comes round again holds a {}", self.kinds[self.home].name));
        }
        Ok(())
    }

    /// What the piece height generations above home is the copy at, being of a kind: the kind above it and its spot
    /// (None: it's the top)
    pub(super) fn holder(&self, kind: usize, height: usize) -> Option<(usize, usize)> {
        let height = mixed(self.seed, height as u64);
        // (each waits a random time, the shorter the more it weighs, and the first is it: whatever order the file has
        // them in, and another copy added changes no pick but those it takes)
        let wait = |holder: &Holder| -(1.0 - share(mixed(height, holder.hash))).ln() / holder.weight;
        let first = self.holders.get(kind)?.iter().min_by(|a, b| wait(a).total_cmp(&wait(b)))?;
        Some((first.kind, first.spot))
    }

    /// Which of its kinds a spot holds in the piece with a hash
    pub(super) fn picked(&self, spot: &Spot, hash: u64) -> usize {
        if spot.kinds.len() == 1 {
            return 0;
        }
        (share(mixed(mixed(hash, spot.id_hash), 2)) * spot.kinds.len() as f64) as usize
    }
}

impl Spot {
    /// A ball of the copy's in the holder's units
    fn ball(&self, ball: (V3, f64)) -> (V3, f64) {
        (self.out_floats(ball.0), self.scale * ball.1)
    }
}
