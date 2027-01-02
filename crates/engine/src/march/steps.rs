//! A solid fractal as a list of steps, each applied to a point over and over: fold it at a box's faces, turn it inside out
//! about a ball, mirror it, turn it, scale it, raise it to a power, add the point it started from. The Mandelbox is four
//! of them, the Mandelbulb two, the Menger sponge nine.
//!
//! A step is written once, as the arithmetic it does to a point's three numbers ([`Step::write`], on [`Math`]). What a
//! dive needs is made from that arithmetic, an operation at a time, by rules that hold for any step:
//!
//! - its value in whole numbers with as many bits as the dive is deep ([`Math::exactly`]): the camera's own orbit;
//! - how much it changes for a point an offset from the camera ([`Math::apart`]): no two nearly equal numbers are taken
//!   from each other, so an offset keeps a float's digits however small it is. The host's shader is these same lines;
//! - its derivative ([`Math::along`]): which way the surface faces;
//! - what it does to a whole ball of the view at once ([`Math::over_all`]): the rounds so far down that the ball only
//!   turns, grows and moves are taken in one go, as one matrix. A fold's plane that goes through the ball cuts it in two,
//!   each with a matrix of its own ([`Split`]): a dive aimed right at a crease has it in view at every depth.

use super::{Place, Real, SHELL_STEP, SHELLS, Wide, dot, length, plus, real3, shell_of, stretches};
use crate::chart::V3;
use crate::mandelbrot::{float_parts, shifted, to_float};
use dashu::base::{RemEuclid, SquareRoot, UnsignedAbs};
use dashu::integer::IBig;
use std::sync::Arc;

/// An operation's place in the list it's in
pub type Node = usize;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    /// The point as the last round left it (the 4th: whether it's asleep, [`Step::Sleep`]), and the one the orbit started
    /// from, by its k-th number
    Z(usize),
    C(usize),
    Of(f64),
    Add(Node, Node),
    Sub(Node, Node),
    Mul(Node, Node),
    Times(Node, f64),
    Plus(Node, f64),
    Over(Node, Node),
    Root(Node),
    Abs(Node),
    Clamp(Node, f64, f64),
    /// Mirrored back at a lower and an upper end as often as it takes to be between them
    Wave(Node, f64, f64),
    /// 1 where the first is under 0 and the second is this (a 1 of this sort, or a 0), else 0
    Under(Node, Node, bool),
    /// What an `Under` asked of, turned round where that's 1
    Turned(Node),
}

/// A point on its orbit: its three numbers, and 1 if it's asleep ([`Step::Sleep`]), else 0
pub type At<T> = [T; 4];

/// A point that isn't
pub fn awake<T: Real>([x, y, z]: [T; 3]) -> At<T> {
    [x, y, z, T::of(0.0)]
}

pub fn place_of<T>([x, y, z, _]: At<T>) -> [T; 3] {
    [x, y, z]
}

/// 1 or 0
fn one_if<T: Real>(so: bool) -> T {
    T::of(so as u8 as f64)
}

/// How wide a wave is, and how far along its way there and back a number is
fn wave_of(x: &IBig, low: &IBig, high: &IBig) -> (IBig, IBig) {
    let wide = high - low;
    let along = (x - low).rem_euclid(&wide * IBig::from(2));
    (wide, IBig::from(along))
}

/// Arithmetic on a point, one operation after another
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Math {
    pub ops: Vec<Op>,
}

/// What the camera's orbit is at one round of the steps, as an offset from it needs it: each operation's value, and how
/// far its number is from where a fold turns it back (an absolute value's from 0, a clamp's over its lower end and under
/// its upper, a wave's the same once it's folded, both under 0 if it goes the other way then): exactly worked out, as near
/// a crease they're far smaller than the number, and than any float
#[derive(Clone, Debug)]
pub struct Round {
    pub at: Vec<f64>,
    pub ends: Vec<[Wide; 2]>,
}

/// A clamp's three numbers, by how far its own is over the lower end and under the upper: how far it's outside them, and
/// from what it gives to each end
pub fn clamped([over, under]: [f64; 2], wide: f64) -> [f64; 3] {
    if under < 0.0 {
        [-under, -wide, 0.0]
    } else if over < 0.0 {
        [over, 0.0, wide]
    } else {
        [0.0, -over, under]
    }
}

/// How much a wave changes for a number that changes by d, the one it started from being so far over its lower end and
/// under its upper ([`Round::ends`])
pub fn waved<T: Real>([over, under]: [T; 2], wide: f64, d: T) -> T {
    let back = over < T::of(0.0) || under < T::of(0.0);
    let (d, over, under) = if back { (-d, -over, -under) } else { (d, over, under) };
    // (past one end it comes back by as much)
    let once = d.least(under + under - d).most(-(d + over + over));
    if once <= under && once >= -over {
        return once;
    }
    // (and past the next one too: as good as a float has it)
    let wide = T::of(wide);
    let turns = T::of(0.5) * (d + over).over(wide);
    let along = (turns - turns.floor()) * (wide + wide);
    wide - (along - wide).abs() - over
}

impl Round {
    pub fn clamp(&self, node: Node, wide: f64) -> [f64; 3] {
        clamped(self.ends[node].map(Wide::float), wide)
    }
}

/// A number over a ball of the view: how much it differs from the camera's own at the view point p, by . (p, 1), and at
/// most how far off that is
#[derive(Clone, Copy, Debug, Default)]
pub struct Spread {
    pub by: [f64; 4],
    pub off: f64,
    /// For a 1 or a 0: the plane (as [`Went::Cut`]'s) that it isn't the same on both sides of
    unsure: Option<[f64; 4]>,
}

impl Spread {
    fn of(by: [f64; 4], off: f64) -> Spread {
        Spread { by, off, unsure: None }
    }
}

/// What a round does to a part of a ball
pub enum Went {
    /// Turned, grown and moved, no more; and how much more asleep than the camera's own orbit it is (1, 0 or -1)
    On([[f64; 4]; 3], f64),
    /// Bent: by more than a matrix tells
    Bent,
    /// A fold's plane goes through it, where this . (p, 1) is 0
    Cut([f64; 4]),
}

/// A part of a ball about the camera: within the radius, and on the side of each plane where cut . (p, 1) is 0 or more
/// (their normals unit ones)
#[derive(Clone, Debug)]
pub struct Part {
    pub radius: f64,
    pub cuts: Vec<[f64; 4]>,
}

impl Part {
    /// The most a . p is over the part: at the ball's own end that way, or where up to three of its planes meet it
    fn most(&self, a: V3) -> f64 {
        let r = self.radius;
        let size = length(a);
        if !(size > 0.0) || r == 0.0 {
            return 0.0;
        }
        let mut most = f64::NEG_INFINITY;
        let mut look = |p: V3| {
            if self.cuts.iter().all(|c| dot([c[0], c[1], c[2]], p) + c[3] >= -1.0e-9 * r) {
                most = most.max(dot(a, p));
            }
        };
        look(a.map(|x| x * r / size));
        let cross =
            |a: V3, b: V3| -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] };
        let to = |a: V3, b: V3, k: f64| -> V3 { std::array::from_fn(|i| a[i] + b[i] * k) };
        for (i, c) in self.cuts.iter().enumerate() {
            let n = [c[0], c[1], c[2]];
            let middle = n.map(|x| -x * c[3]);
            let across = (r * r - c[3] * c[3]).max(0.0).sqrt();
            let along = to(a, n, -dot(a, n));
            let its = length(along);
            look(if its > 1.0e-12 * size { to(middle, along, across / its) } else { middle });
            for (j, d) in self.cuts[..i].iter().enumerate() {
                let m = [d[0], d[1], d[2]];
                let line = cross(n, m);
                let square = dot(line, line);
                if square < 1.0e-18 {
                    continue;
                }
                // (the line's point nearest the camera)
                let near = to(cross(m, line).map(|x| -x * c[3]), cross(line, n), -d[3]).map(|x| x / square);
                let left = (r * r - dot(near, near)).max(0.0).sqrt() / square.sqrt();
                look(to(near, line, left));
                look(to(near, line, -left));
                for e in &self.cuts[..j] {
                    let o = [e[0], e[1], e[2]];
                    let steep = dot(o, line);
                    if steep.abs() > 1.0e-9 {
                        let p = to(near, line, -(dot(o, near) + e[3]) / steep);
                        if length(p) <= r {
                            look(p);
                        }
                    }
                }
            }
        }
        if most.is_finite() { most } else { 0.0 }
    }
}

/// A list's constants in fixed point ([`Math::fixed`])
pub struct Fixed {
    pub bits: i64,
    own: Vec<[IBig; 2]>,
    by: Vec<(IBig, i64)>,
    /// The numbers an offset's rules need as floats
    told: Vec<bool>,
}

impl Math {
    /// An operation, the one there already if it was asked before
    fn put(&mut self, op: Op) -> Node {
        self.ops.iter().position(|o| *o == op).unwrap_or_else(|| {
            self.ops.push(op);
            self.ops.len() - 1
        })
    }

    pub fn of(&mut self, x: f64) -> Node {
        self.put(Op::Of(x))
    }

    pub fn add(&mut self, a: Node, b: Node) -> Node {
        self.put(Op::Add(a, b))
    }

    pub fn sub(&mut self, a: Node, b: Node) -> Node {
        self.put(Op::Sub(a, b))
    }

    /// Whether an operation's number is never 0
    pub fn never_0(&self, a: Node) -> bool {
        matches!(self.ops[a], Op::Clamp(_, low, _) if low > 0.0)
    }

    /// What's divided, if it's a constant over a number that's never 0: how the share changes then goes by itself alone
    pub fn constant_over(&self, a: Node, b: Node) -> Option<f64> {
        match self.ops[a] {
            Op::Of(x) if self.never_0(b) => Some(x),
            _ => None,
        }
    }

    pub fn mul(&mut self, a: Node, b: Node) -> Node {
        match (self.ops[a], self.ops[b]) {
            (_, Op::Of(x)) => self.times(a, x),
            (Op::Of(x), _) => self.times(b, x),
            _ => self.put(Op::Mul(a.min(b), a.max(b))),
        }
    }

    pub fn times(&mut self, a: Node, x: f64) -> Node {
        match self.ops[a] {
            _ if x == 1.0 => a,
            Op::Of(y) => self.of(x * y),
            _ => self.put(Op::Times(a, x)),
        }
    }

    pub fn plus(&mut self, a: Node, x: f64) -> Node {
        if x == 0.0 { a } else { self.put(Op::Plus(a, x)) }
    }

    pub fn over(&mut self, a: Node, b: Node) -> Node {
        self.put(Op::Over(a, b))
    }

    pub fn root(&mut self, a: Node) -> Node {
        self.put(Op::Root(a))
    }

    pub fn abs(&mut self, a: Node) -> Node {
        self.put(Op::Abs(a))
    }

    pub fn clamp(&mut self, a: Node, low: f64, high: f64) -> Node {
        self.put(Op::Clamp(a, low, high))
    }

    pub fn wave(&mut self, a: Node, low: f64, high: f64) -> Node {
        self.put(Op::Wave(a, low, high))
    }

    /// What an Under asked of
    pub fn asked(&self, under: Node) -> Node {
        let Op::Under(a, ..) = self.ops[under] else { unreachable!("turned by what's no Under") };
        a
    }

    pub fn under(&mut self, a: Node, b: Node, is: bool) -> Node {
        self.put(Op::Under(a, b, is))
    }

    pub fn turned(&mut self, under: Node) -> Node {
        self.put(Op::Turned(under))
    }

    pub fn most(&mut self, a: Node, b: Node) -> Node {
        let (sum, apart) = (self.add(a, b), self.sub(a, b));
        let apart = self.abs(apart);
        let twice = self.add(sum, apart);
        self.times(twice, 0.5)
    }

    pub fn dot(&mut self, a: [Node; 3], b: [Node; 3]) -> Node {
        let [x, y, z] = [0, 1, 2].map(|k| self.mul(a[k], b[k]));
        let sum = self.add(x, y);
        self.add(sum, z)
    }

    /// Its constants in fixed point of bits: an operation's own, or a clamp's two ends; stretch: the operation that tells
    /// how much it stretches
    pub fn fixed(&self, bits: i64, stretch: Node) -> Fixed {
        let fixed = |x: f64| {
            let (mantissa, power) = float_parts(x);
            shifted(&mantissa, power + bits)
        };
        let own = self.ops.iter().map(|op| match *op {
            Op::Of(x) | Op::Plus(_, x) => [fixed(x), IBig::ZERO],
            Op::Clamp(_, low, high) | Op::Wave(_, low, high) => [fixed(low), fixed(high)],
            _ => [IBig::ZERO, IBig::ZERO],
        });
        let own = own.collect();
        // (a multiplier as a whole number, its zeros at the end taken off, and a power of two)
        let by = self.ops.iter().map(|op| match *op {
            Op::Times(_, x) => {
                let (mantissa, power) = float_parts(x);
                let zeros = mantissa.trailing_zeros().unwrap_or(0);
                (mantissa >> zeros, power + zeros as i64)
            }
            _ => (IBig::ZERO, 0),
        });
        let mut told = vec![false; self.ops.len()];
        for (node, op) in self.ops.iter().enumerate() {
            match *op {
                Op::Z(_) => told[node] = true,
                Op::Mul(a, b) => (told[a], told[b]) = (true, true),
                Op::Over(a, b) => (told[a], told[b], told[node]) = (true, true, true),
                Op::Root(a) => (told[a], told[node]) = (true, true),
                Op::Abs(a) => (told[a], told[node]) = (true, true),
                Op::Clamp(a, ..) => told[a] = true,
                Op::Wave(a, ..) => (told[a], told[node]) = (true, true),
                Op::Under(a, ..) => (told[a], told[node]) = (true, true),
                Op::Turned(_) => told[node] = true,
                _ => {}
            }
        }
        told[stretch] = true;
        Fixed { bits, own, by: by.collect(), told }
    }

    /// Every operation's value in fixed point, for a point z of the orbit of c
    pub fn exactly(&self, z: &At<IBig>, c: &[IBig; 3], fixed: &Fixed) -> Vec<IBig> {
        let b = fixed.bits as usize;
        let mut made: Vec<IBig> = Vec::with_capacity(self.ops.len());
        for (node, op) in self.ops.iter().enumerate() {
            let value = match *op {
                Op::Z(k) => z[k].clone(),
                Op::C(k) => c[k].clone(),
                Op::Of(_) => fixed.own[node][0].clone(),
                Op::Add(a, b) => &made[a] + &made[b],
                Op::Sub(a, b) => &made[a] - &made[b],
                Op::Mul(a, d) if a == d => IBig::from(made[a].sqr()) >> b,
                Op::Mul(a, d) => (&made[a] * &made[d]) >> b,
                Op::Times(a, _) => {
                    let (whole, power) = &fixed.by[node];
                    if *whole == IBig::ONE { shifted(&made[a], *power) } else { shifted(&(&made[a] * whole), *power) }
                }
                Op::Plus(a, _) => &made[a] + &fixed.own[node][0],
                Op::Over(a, d) if made[d] == IBig::ZERO => made[a].clone(),
                Op::Over(a, d) => (&made[a] << b) / &made[d],
                Op::Root(a) if made[a] <= IBig::ZERO => IBig::ZERO,
                Op::Root(a) => IBig::from((&made[a] << b).unsigned_abs().sqrt()),
                Op::Abs(a) => IBig::from((&made[a]).unsigned_abs()),
                Op::Clamp(a, ..) => {
                    let [low, high] = &fixed.own[node];
                    (&made[a]).clamp(low, high).clone()
                }
                Op::Wave(a, ..) => {
                    let [low, high] = &fixed.own[node];
                    let (wide, along) = wave_of(&made[a], low, high);
                    if along > wide { high - (along - wide) } else { low + along }
                }
                Op::Under(a, b, is) if made[a] < IBig::ZERO && (made[b] != IBig::ZERO) == is => {
                    IBig::ONE << fixed.bits as usize
                }
                Op::Under(..) => IBig::ZERO,
                Op::Turned(b) => {
                    let a = &made[self.asked(b)];
                    if made[b] == IBig::ZERO { a.clone() } else { -a }
                }
            };
            made.push(value);
        }
        made
    }

    /// The orbit's round as floats
    pub fn round(&self, made: &[IBig], fixed: &Fixed) -> Round {
        let bits = fixed.bits;
        let ends = self.ops.iter().enumerate().map(|(node, op)| match *op {
            Op::Abs(a) | Op::Under(a, ..) => [Wide::of(&made[a], bits); 2],
            Op::Clamp(a, ..) => {
                let [low, high] = &fixed.own[node];
                [Wide::of(&(&made[a] - low), bits), Wide::of(&(high - &made[a]), bits)]
            }
            Op::Wave(a, ..) => {
                let [low, high] = &fixed.own[node];
                let (wide, along) = wave_of(&made[a], low, high);
                let back = along > wide;
                let ends = [&made[node] - low, high - &made[node]];
                ends.map(|end| Wide::of(&if back { -end } else { end }, bits))
            }
            _ => [Wide { value: 0.0, exponent: 0 }; 2],
        });
        let at = made.iter().zip(&fixed.told).map(|(x, &told)| if told { to_float(x, bits) } else { 0.0 });
        Round { at: at.collect(), ends: ends.collect() }
    }

    /// Every operation's value for a point plainly, in floats
    pub fn plainly<T: Real>(&self, z: At<T>, c: [T; 3], made: &mut Vec<T>) {
        made.clear();
        for op in &self.ops {
            let value = match *op {
                Op::Z(k) => z[k],
                Op::C(k) => c[k],
                Op::Of(x) => T::of(x),
                Op::Add(a, b) => made[a] + made[b],
                Op::Sub(a, b) => made[a] - made[b],
                Op::Mul(a, b) => made[a] * made[b],
                Op::Times(a, x) => made[a] * T::of(x),
                Op::Plus(a, x) => made[a] + T::of(x),
                Op::Over(a, b) if made[b] == T::of(0.0) => made[a],
                Op::Over(a, b) => made[a].over(made[b]),
                Op::Root(a) => made[a].most(T::of(0.0)).sqrt(),
                Op::Abs(a) => made[a].abs(),
                Op::Clamp(a, low, high) => made[a].most(T::of(low)).least(T::of(high)),
                Op::Wave(a, low, high) => {
                    let x = made[a] - T::of(low);
                    T::of(low) + waved([T::of(0.0), T::of(high - low)], high - low, x)
                }
                Op::Under(a, b, is) => one_if(made[a] < T::of(0.0) && (made[b] > T::of(0.5)) == is),
                Op::Turned(b) => {
                    let a = made[self.asked(b)];
                    if made[b] > T::of(0.5) { -a } else { a }
                }
            };
            made.push(value);
        }
    }

    /// How much every operation's value differs from the orbit's own, for a point z off it in the round and c off it at
    /// the start: exactly but for rounding, and the rounding a share of the difference
    pub fn apart<T: Real>(&self, round: &Round, z: At<T>, c: [T; 3], made: &mut Vec<T>) {
        made.clear();
        let zero = T::of(0.0);
        for (node, op) in self.ops.iter().enumerate() {
            let at = |a: Node| T::of(round.at[a]);
            let value = match *op {
                Op::Z(k) => z[k],
                Op::C(k) => c[k],
                Op::Of(_) => zero,
                Op::Add(a, b) => made[a] + made[b],
                Op::Sub(a, b) => made[a] - made[b],
                Op::Mul(a, b) if a == b => made[a] * (at(a) + at(a) + made[a]),
                Op::Mul(a, b) => at(a) * made[b] + made[a] * (at(b) + made[b]),
                Op::Times(a, x) => made[a] * T::of(x),
                Op::Plus(a, _) => made[a],
                Op::Over(a, b) if self.constant_over(a, b).is_some() => {
                    // (x / (b + d) - q = -q^2 d / (x + q d))
                    let q = at(node);
                    -(q * q * made[b]).over(at(a) + q * made[b])
                }
                Op::Over(a, b) => {
                    let under = at(b) + made[b];
                    if under == zero { zero } else { (made[a] - at(node) * made[b]).over(under) }
                }
                Op::Root(a) => {
                    let both = at(node) + (at(node) * at(node) + made[a]).most(zero).sqrt();
                    if both == zero { zero } else { made[a].over(both) }
                }
                Op::Abs(a) => {
                    // (as it is on its own side of 0, the other way past it)
                    let on = if round.at[a] < 0.0 { -made[a] } else { made[a] };
                    on.most(-(on + at(node) + at(node)))
                }
                Op::Clamp(a, low, high) => {
                    let [off, down, up] = round.clamp(node, high - low).map(T::of);
                    (made[a] + off).most(down).least(up)
                }
                Op::Wave(a, low, high) => waved(round.ends[node].map(|end| T::of(end.float())), high - low, made[a]),
                Op::Under(a, b, is) => {
                    let under = T::of(round.ends[node][0].float()) + made[a] < zero;
                    one_if::<T>(under && (at(b) + made[b] > T::of(0.5)) == is) - at(node)
                }
                Op::Turned(b) => {
                    // (the other way round than the orbit's own: by twice that one's number too)
                    let a = self.asked(b);
                    let on = if at(b) + made[b] > T::of(0.5) { -made[a] } else { made[a] };
                    on - made[b] * (at(a) + at(a))
                }
            };
            made.push(value);
        }
    }

    /// Every operation's derivative where its values are at, for a point whose own are the rows z and c (each number's
    /// change along the three ways the point may move)
    pub fn along(&self, at: &[f64], z: &[V3; 3], c: &[V3; 3], made: &mut Vec<V3>) {
        made.clear();
        let mix = |a: V3, x: f64, b: V3, y: f64| -> V3 { std::array::from_fn(|k| a[k] * x + b[k] * y) };
        for (node, op) in self.ops.iter().enumerate() {
            let value = match *op {
                Op::Z(k) => z.get(k).copied().unwrap_or_default(),
                Op::C(k) => c[k],
                Op::Of(_) | Op::Under(..) => [0.0; 3],
                Op::Add(a, b) => plus(made[a], made[b]),
                Op::Sub(a, b) => mix(made[a], 1.0, made[b], -1.0),
                Op::Mul(a, b) => mix(made[a], at[b], made[b], at[a]),
                Op::Times(a, x) => made[a].map(|m| m * x),
                Op::Plus(a, _) => made[a],
                Op::Over(a, b) if at[b] == 0.0 => made[a],
                Op::Over(a, b) => mix(made[a], 1.0 / at[b], made[b], -at[node] / at[b]),
                Op::Root(_) if at[node] == 0.0 => [0.0; 3],
                Op::Root(a) => made[a].map(|m| 0.5 * m / at[node]),
                Op::Abs(a) if at[a] < 0.0 => made[a].map(|m| -m),
                Op::Abs(a) => made[a],
                Op::Clamp(a, low, high) if at[a] < low || at[a] > high => made[a].map(|m| 0.0 * m),
                Op::Clamp(a, ..) => made[a],
                Op::Wave(a, low, high) => {
                    let turns = 0.5 * (at[a] - low) / (high - low);
                    if turns - turns.floor() > 0.5 { made[a].map(|m| -m) } else { made[a] }
                }
                Op::Turned(b) => {
                    let a = made[self.asked(b)];
                    if at[b] > 0.5 { a.map(|m| -m) } else { a }
                }
            };
            made.push(value);
        }
    }

    /// What the round does to a part of a ball, whose points are off the camera's orbit by the rows z (and by so much more
    /// asleep) and at its start by c, both in scale's units; made: each operation's number over it
    pub fn over_all(
        &self,
        round: &Round,
        (part, longest): (&Part, f64),
        (z, asleep, c): ([[f64; 4]; 3], f64, [[f64; 4]; 3]),
        scale: Wide,
        out: At<Node>,
        made: &mut Vec<Spread>,
    ) -> Went {
        made.clear();
        let mix =
            |a: [f64; 4], x: f64, b: [f64; 4], y: f64| -> [f64; 4] { std::array::from_fn(|k| a[k] * x + b[k] * y) };
        let way = |by: [f64; 4]| [by[0], by[1], by[2]];
        // (the most a number is off the camera's own over the ball)
        let most = |s: &Spread| part.radius * length(way(s.by)) + s.by[3].abs() + s.off;
        let units = scale.float();
        let allowed = STRAIGHT * longest * part.radius;
        // Which side of a crease a part is on, the camera's own number being far over it; and how much of it isn't, at
        // most, if that's little enough to leave be
        let side = |s: &Spread, far: f64| -> Result<(bool, f64), [f64; 4]> {
            let (at, reach) = (far + s.by[3], part.radius * length(way(s.by)) + s.off);
            if at.abs() >= reach {
                return Ok((at > 0.0 || (at == 0.0 && far >= 0.0), 0.0));
            }
            let under = part.most(way(s.by).map(|x| -x)) + s.off - at;
            let over = part.most(way(s.by)) + s.off + at;
            if under.min(over) <= allowed || part.cuts.len() == MOST_CUTS {
                let past = under.min(over).clamp(0.0, allowed);
                return Ok((over >= under, past));
            }
            Err([s.by[0], s.by[1], s.by[2], at])
        };
        for (node, op) in self.ops.iter().enumerate() {
            let at = |a: Node| round.at[a];
            let far = |end: Wide| scale.share(end) / scale.value;
            let value = match *op {
                Op::Z(3) => Spread::of([0.0, 0.0, 0.0, asleep], 0.0),
                Op::Z(k) => Spread::of(z[k], 0.0),
                Op::C(k) => Spread::of(c[k], 0.0),
                Op::Of(_) => Spread::default(),
                Op::Add(a, b) => Spread::of(mix(made[a].by, 1.0, made[b].by, 1.0), made[a].off + made[b].off),
                Op::Sub(a, b) => Spread::of(mix(made[a].by, 1.0, made[b].by, -1.0), made[a].off + made[b].off),
                Op::Mul(a, b) => Spread::of(
                    mix(made[a].by, at(b), made[b].by, at(a)),
                    made[a].off * at(b).abs() + made[b].off * at(a).abs() + most(&made[a]) * most(&made[b]) * units,
                ),
                Op::Times(a, x) => Spread::of(made[a].by.map(|m| m * x), made[a].off * x.abs()),
                Op::Plus(a, _) => made[a],
                Op::Over(a, b) => {
                    // (B + d within a share of B: what's left out is at most that share of the difference)
                    let bend = most(&made[b]) * units / at(b).abs();
                    if !(bend < 0.5) {
                        return Went::Bent;
                    }
                    let by = mix(made[a].by, 1.0 / at(b), made[b].by, -at(node) / at(b));
                    let whole = most(&made[a]) + most(&made[b]) * at(node).abs();
                    let off = made[a].off + made[b].off * at(node).abs() + 2.0 * bend * whole;
                    Spread::of(by, off / at(b).abs())
                }
                Op::Root(a) => {
                    let bend = most(&made[a]) * units / at(a).abs();
                    if !(bend < 0.5) {
                        return Went::Bent;
                    }
                    let half = 0.5 / at(node);
                    let off = made[a].off + bend * most(&made[a]);
                    Spread::of(made[a].by.map(|m| m * half), off * half)
                }
                Op::Abs(a) => {
                    let far = far(round.ends[node][0]);
                    let (over, past) = match side(&made[a], far) {
                        Ok(told) => told,
                        Err(plane) => return Went::Cut(plane),
                    };
                    // (as it is on its own side of 0, the other way past it)
                    let mut by = made[a].by.map(|m| if over { m } else { -m });
                    if over != (far >= 0.0) {
                        by[3] -= 2.0 * far.abs();
                    }
                    Spread::of(by, made[a].off + 2.0 * past)
                }
                Op::Clamp(a, low, high) => {
                    let [over, under] = round.ends[node].map(far);
                    let [off, down, up] = clamped([over, under], (high - low) / units);
                    let s = made[a];
                    let mirrored = Spread::of(s.by.map(|m| -m), s.off);
                    let (above, past) = match side(&s, over) {
                        Ok(told) => told,
                        Err(plane) => return Went::Cut(plane),
                    };
                    let (below, more) = match side(&mirrored, under) {
                        Ok(told) => told,
                        Err(plane) => return Went::Cut(plane.map(|x| -x)),
                    };
                    if above && below {
                        let mut by = s.by;
                        by[3] += off;
                        Spread::of(by, s.off + past + more)
                    } else {
                        Spread::of([0.0, 0.0, 0.0, if above { up } else { down }], past + more)
                    }
                }
                Op::Wave(a, low, high) => {
                    let ends = round.ends[node].map(far);
                    let back = ends[0] < 0.0 || ends[1] < 0.0;
                    let [over, under] = ends.map(f64::abs);
                    // (as it goes once it's folded, and its two ends from there)
                    let on = Spread::of(made[a].by.map(|m| if back { -m } else { m }), made[a].off);
                    let mirrored = Spread::of(on.by.map(|m| -m), on.off);
                    if most(&on) + on.by[3].abs() > (high - low) / units {
                        return Went::Bent;
                    }
                    let (above, past) = match side(&on, over) {
                        Ok(told) => told,
                        Err(plane) => return Went::Cut(plane),
                    };
                    let (below, more) = match side(&mirrored, under) {
                        Ok(told) => told,
                        Err(plane) => return Went::Cut(plane.map(|x| -x)),
                    };
                    let mut by = if above && below { on.by } else { mirrored.by };
                    if !above {
                        by[3] -= 2.0 * over;
                    } else if !below {
                        by[3] += 2.0 * under;
                    }
                    Spread::of(by, on.off + 2.0 * (past + more))
                }
                Op::Under(a, b, is) => {
                    let told = |own: bool, off: f64| Spread::of([0.0, 0.0, 0.0, own as u8 as f64 - at(node)], off);
                    let other = made[b];
                    if other.unsure.is_none() && (at(b) + other.by[3] > 0.5) != is {
                        told(false, 0.0)
                    } else {
                        // (a plane where the other is a 0 on both sides, or this is, cuts nothing)
                        match (side(&made[a], far(round.ends[node][0])), other.unsure) {
                            // (one that goes uncut: what's past it would stay awake, and unmirrored)
                            (Ok((_, past)), _) if past > allowed => return Went::Bent,
                            (Ok((true, past)), _) => told(false, past),
                            (_, Some(plane)) | (Err(plane), _) => Spread { unsure: Some(plane), ..told(false, 0.0) },
                            (Ok((false, past)), _) => told(true, past),
                        }
                    }
                }
                Op::Turned(b) => {
                    let (s, turned) = (made[self.asked(b)], made[b]);
                    if let Some(plane) = turned.unsure {
                        return Went::Cut(plane);
                    }
                    let mut by = s.by.map(|m| if at(b) + turned.by[3] > 0.5 { -m } else { m });
                    // (no product: 300 decades down how far it is from the plane is past any float)
                    if turned.by[3] != 0.0 {
                        by[3] -= turned.by[3] * 2.0 * far(round.ends[b][0]);
                    }
                    Spread::of(by, s.off + 2.0 * turned.off)
                }
            };
            made.push(value);
        }
        let [x, y, w, asleep] = out.map(|node| made[node]);
        if [x, y, w].iter().any(|s| s.off > allowed) {
            return Went::Bent;
        }
        Went::On([x.by, y.by, w.by], asleep.by[3])
    }
}

/// A point after some of a round's steps, and how much they stretch there at most
#[derive(Clone, Copy)]
pub struct Written {
    pub z: [Node; 3],
    pub asleep: Node,
    pub stretch: Node,
}

impl Written {
    /// Before a round's steps
    fn new(m: &mut Math) -> Written {
        Written { z: [0, 1, 2].map(|k| m.put(Op::Z(k))), asleep: m.of(0.0), stretch: m.of(1.0) }
    }

    /// Moved so far along a plane's normal (by it as it's given: a whole number's half is exact, a unit one's root isn't)
    fn moved(self, m: &mut Math, far: Node, normal: V3) -> Written {
        let z = std::array::from_fn(|k| {
            if normal[k] == 0.0 {
                return self.z[k];
            }
            let moved = m.times(far, normal[k] / dot(normal, normal));
            m.add(self.z[k], moved)
        });
        Written { z, ..self }
    }
}

/// How far over a plane a point is, in its normal's own lengths
fn side_of(m: &mut Math, z: [Node; 3], (normal, offset): (V3, f64)) -> Node {
    let mut side = m.of(0.0);
    for k in 0..3 {
        if normal[k] != 0.0 {
            let part = m.times(z[k], normal[k]);
            side = if m.ops[side] == Op::Of(0.0) { part } else { m.add(side, part) };
        }
    }
    m.plus(side, offset)
}

/// One of a fractal's steps
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Each number past the box's faces, this far out, mirrored back at them
    Box(f64),
    /// Turned inside out about the ball of the second radius if it's inside it: r to radius^2 / r, those within the first
    /// all grown as much as at it
    Ball(f64, f64),
    /// Mirrored to the side of a plane where normal . z + offset is 0 or more
    Mirror(V3, f64),
    /// ... if it's no point that's asleep
    Awake(V3, f64),
    /// A point past both planes is mirrored in the first, and asleep the next round (one asleep already isn't). So a
    /// fractal's piece that's as much smaller again than the others is brought onto a piece of one of those, a round
    /// before they come to that, and in that round nothing else of the other is taken for its own.
    Sleep([(V3, f64); 2]),
    Turn([[f64; 3]; 3]),
    Scale(f64),
    Shift(V3),
    /// Its distance from the origin to the power, its angles from the pole and round it as many times
    Power(u32),
    /// The point the orbit started from added
    Add,
    /// Each number mirrored back at the box's faces, this far out, as often as it takes: space folded up as it is between
    /// mirrors that face each other, a room like every other
    Rooms(f64),
}

impl Step {
    /// The step's arithmetic on a point, the c it started from
    pub fn write(&self, m: &mut Math, from: Written, c: [Node; 3]) -> Written {
        let Written { z, stretch, .. } = from;
        let to = |z: [Node; 3], stretch: Node| Written { z, stretch, ..from };
        match *self {
            Step::Box(side) => {
                // Twice what's within the faces, less itself
                let folded = z.map(|x| {
                    let held = m.clamp(x, -side, side);
                    let twice = m.times(held, 2.0);
                    m.sub(twice, x)
                });
                to(folded, stretch)
            }
            Step::Ball(inner, outer) => {
                let square = m.dot(z, z);
                let within = m.clamp(square, inner * inner, outer * outer);
                let whole = m.of(outer * outer);
                let by = m.over(whole, within);
                to(z.map(|x| m.mul(x, by)), m.mul(stretch, by))
            }
            Step::Mirror(normal, offset) => {
                // (twice what it's past the plane by, or 0)
                let side = side_of(m, z, (normal, offset));
                let away = m.abs(side);
                let past = m.sub(away, side);
                from.moved(m, past, normal)
            }
            Step::Awake(normal, offset) => {
                let side = side_of(m, z, (normal, offset));
                let was = m.put(Op::Z(3));
                let under = m.under(side, was, false);
                let away = m.turned(under);
                let past = m.sub(away, side);
                from.moved(m, past, normal)
            }
            Step::Sleep([plane @ (normal, _), nearer]) => {
                let nearer = side_of(m, z, nearer);
                let was = m.put(Op::Z(3));
                let nearer = m.under(nearer, was, false);
                let side = side_of(m, z, plane);
                let asleep = m.under(side, nearer, true);
                let away = m.turned(asleep);
                let past = m.sub(away, side);
                Written { asleep, ..from.moved(m, past, normal) }
            }
            Step::Turn(rows) => {
                let made = rows.map(|row| {
                    let parts: [Node; 3] = std::array::from_fn(|k| m.times(z[k], row[k]));
                    let sum = m.add(parts[0], parts[1]);
                    m.add(sum, parts[2])
                });
                to(made, stretch)
            }
            Step::Scale(by) => to(z.map(|x| m.times(x, by)), m.times(stretch, by.abs())),
            Step::Shift(by) => to(std::array::from_fn(|k| m.plus(z[k], by[k])), stretch),
            Step::Power(n) => {
                let times = |m: &mut Math, a: [Node; 2], b: [Node; 2]| -> [Node; 2] {
                    let (x, y) = (m.mul(a[0], b[0]), m.mul(a[1], b[1]));
                    let (s, t) = (m.mul(a[0], b[1]), m.mul(a[1], b[0]));
                    [m.sub(x, y), m.add(s, t)]
                };
                let to_the = |m: &mut Math, a: [Node; 2]| -> [Node; 2] {
                    let (mut power, mut made, mut left) = (a, None, n);
                    loop {
                        if left & 1 == 1 {
                            made = Some(made.map_or(power, |made| times(m, made, power)));
                        }
                        left >>= 1;
                        if left == 0 {
                            return made.unwrap_or(power);
                        }
                        power = times(m, power, power);
                    }
                };
                // With w = x + i y, rho = |w| and q = z + i rho: z' = Re q^n, w' = (w / rho)^n Im q^n
                let (xx, yy, zz) = (m.mul(z[0], z[0]), m.mul(z[1], z[1]), m.mul(z[2], z[2]));
                let round = m.add(xx, yy);
                let rho = m.root(round);
                let around = [m.over(z[0], rho), m.over(z[1], rho)];
                let around = to_the(m, around);
                let out = to_the(m, [z[2], rho]);
                let made = [m.mul(around[0], out[1]), m.mul(around[1], out[1]), out[0]];
                // Along the orbit and toward the pole n r^(n - 1), round the pole that times |sin n a / sin a|
                let square = m.add(round, zz);
                let r = m.root(square);
                let (mut toward, mut power, mut left) = (None, r, n - 1);
                while left > 0 {
                    if left & 1 == 1 {
                        toward = Some(toward.map_or(power, |t| m.mul(t, power)));
                    }
                    left >>= 1;
                    power = if left > 0 { m.mul(power, power) } else { power };
                }
                let toward = toward.unwrap_or(r);
                let round = m.abs(out[1]);
                let round = m.over(round, rho);
                let by = m.most(toward, round);
                let by = m.times(by, n as f64);
                to(made, m.mul(stretch, by))
            }
            Step::Add => to(std::array::from_fn(|k| m.add(z[k], c[k])), stretch),
            Step::Rooms(side) => to(z.map(|x| m.wave(x, -side, side)), stretch),
        }
    }
}

/// How far a part of a ball may bend, or be over a crease, in a round taken with those before it in one go: this share of
/// its size
pub const STRAIGHT: f64 = 1.0e-4;
/// The most planes a part of a ball is cut by (one more goes uncut: its smaller side is drawn as if it weren't folded),
/// and how many rounds later than the fold a cut's sides must start for it to be worth making
pub const MOST_CUTS: usize = 4;
const WORTH: usize = 6;
/// The most cuts a view keeps
pub const MOST_SPLITS: usize = 16;
/// The most rounds kept of the camera's orbit past the first ball's start, and the most a point is taken after it. (With
/// these the numbers of a view the shader looks up take under 7 KB. Past some 7.4 an Adreno GPU, a headset's, reads them
/// from the memory it shares, each time: Qualcomm's "Adreno GPU on Mobile: Best Practices".)
pub const MOST_KEPT: usize = 40;
pub const MOST_AFTER: usize = 24;
/// The camera's orbit is followed until it has stretched a view unit this far: what's told apart by later rounds is far
/// under a pixel at the clip start
const STRETCHED: f64 = 1.0e7;

/// What a round of an orbit adds to its point's color, in rounds of the palette. The sum over an orbit is the point's own,
/// wherever it's seen from; a round too fine for the pixel is left out, so what a point shows nearer by is more of the same
/// sum: best little of it, or its color would run through the palette as the drone nears it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    /// A quarter where the point is within a ball fold's inner radius (this clamp's lower end), else nothing: every knob a
    /// new color, all round it left as it was. Over 25,000 places seen from 4 times nearer (2026-12-22) the Mandelbox's
    /// colors shifted by 0.7 of how much they vary over a view, and 1.3 by where the orbit is round an axis.
    Held(Node),
    /// Where the point is round the pole, even all the way round it (the bulb's: [`super::bulb::tone`])
    Around,
    /// A quarter where the point is within this of the middle, else nothing: the walls of a hole through what's made of
    /// copies of itself, and of the holes in those, each a new color
    Inside(f64),
    /// A quarter where the round stretches by more than this, else nothing
    Grown(f64),
}

/// How much of the palette's round each is worth
pub const HELD: f64 = 0.25;
pub const AROUND: f64 = 0.22;

const TOLD: f64 = 4.0;
/// From when on a point's rounds are worked out on their own, not by its offset from the camera's orbit: when the finest
/// thing told apart has been stretched this far. A float of the point's is good to some 1e-6 then, a hundredth of that
/// thing, and less with every round, if none shrinks it.
const PLAIN: f64 = 1.0e-4;

/// Where an orbit that never leaves stays, for steps that fold each number at a box, turn a ball inside out, scale and add
/// the point: each number within `half` of `share` of the point's own. One further out is so by as many times more each
/// round as it's stretched, so how far the fractal is can be told at once, and closer than by the ball about all of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cube {
    pub share: f64,
    pub half: f64,
    /// The steps' own numbers: the box's side, the ball's radii squared, the scale
    pub side: f64,
    pub inner: f64,
    pub outer: f64,
    pub by: f64,
    /// Their clamps (the box's three, the ball's), the numbers those hold, and what the box folds its own to
    pub clamps: [Node; 4],
    pub held: [Node; 4],
    pub folded: [Node; 3],
}

impl Cube {
    fn of(steps: &[Step], math: &Math) -> Option<Cube> {
        // (a number z over the side goes to by (2 side - z) + c, or further if the ball fold grows it)
        let [Step::Box(side), Step::Ball(inner, outer), Step::Scale(by), Step::Add] = *steps else { return None };
        if by.abs() <= 1.0 {
            return None;
        }
        let ops = || math.ops.iter().enumerate();
        let clamps = ops().filter_map(|(n, op)| if let Op::Clamp(a, ..) = *op { Some((n, a)) } else { None });
        let (clamps, held): (Vec<Node>, Vec<Node>) = clamps.unzip();
        // (twice what a clamp makes of a number, less that)
        let twice = |a: Node| matches!(math.ops[a], Op::Times(of, _) if clamps.contains(&of));
        let folded = ops().filter_map(|(n, op)| matches!(*op, Op::Sub(a, _) if twice(a)).then_some(n));
        Some(Cube {
            share: 1.0 / (1.0 + by),
            half: 2.0 * side * by.abs() / (by.abs() - 1.0),
            side,
            inner: inner * inner,
            outer: outer * outer,
            by,
            folded: folded.collect::<Vec<_>>().try_into().ok()?,
            clamps: clamps.try_into().ok()?,
            held: held.try_into().ok()?,
        })
    }

    /// How far out of it an orbit's point is, by the number that's furthest (under 0: in it)
    pub(super) fn past<T: Real>(&self, z: [T; 3], c: [T; 3]) -> T {
        let [x, y, w]: [T; 3] = std::array::from_fn(|k| (z[k] - T::of(self.share) * c[k]).abs());
        x.most(y).most(w) - T::of(self.half)
    }

    /// How far its middle moves, as the point does, against the orbit's first rounds: with a scale under 0, whose
    /// fractal a ray from outside would go past the edges of without it. (With one over 0 it moves with them, or by a
    /// third of a later round's at most, which [`CAREFUL`] has room for.)
    pub(super) fn against(&self) -> f64 {
        (-self.share).max(0.0)
    }
}

/// How far out of its cube an orbit's distance is told: nearer to it another of its numbers may yet leave by more
pub const CLEAR: f64 = 0.5;
/// The share of that distance that's gone. Of 1,188 places' nearest points on rays deep in the Mandelbox (24 December 2026)
/// the nearest were 0.90 to 0.95 of it away, the middle ones 1.44 times: how much a round stretches is told by where the
/// point is, and it's more a little nearer the fractal.
pub const CAREFUL: f64 = 0.9;
/// How much of a pixel off a ray then stops, over what it does by the ball: as near the fractal itself, by the middle one
const NEARER: f64 = 1.2;

/// For steps that only mirror a point and turn balls inside out: a round that does neither leaves it where it is, and every
/// round after that, so its orbit settles. What the steps leave as it is over and over, their fractal, is then as far from
/// it as from the nearest of some marks: points of the fractal by the region where orbits settle, so many that the nearest
/// is no more than some percent further than the fractal is. (No orbit but the fractal's own goes on and on, and none
/// leaves: how far the point was is told by where it settled, as such steps turn a small ball into a ball.)
#[derive(Clone, Debug, PartialEq)]
pub struct Settling {
    /// Further mirrors that leave the fractal as it is, for a point that has settled: fewer marks do then
    pub math: Math,
    pub out: [Node; 3],
    pub marks: Vec<V3>,
    /// All the marks that one of these may be the image of, from anywhere that settles to it
    around: Vec<V3>,
}

/// A round that stretches by no more than this has done nothing (in floats: one by the rim of a ball turned inside out)
pub const SETTLED: f64 = 1.00001;
/// The share of the marks' distance that a ray may go. The steps to where a point settled, done backwards, bring the
/// fractal nearer than their stretch there says by what it changes on the way to it: at worst, with the point they take to
/// infinity just past the mark, to half.
pub const MARKED: f64 = 0.5;

/// So far off the ball it's all in, a share of how far that goes, a fractal whose orbits settle is told by that ball alone.
/// (Where they settle says nothing of how far off a place is whose orbit ends where the far ones all do.)
pub const OUTSIDE: f64 = 0.5;

impl Settling {
    pub fn new(steps: &[Step], mirrors: &[Step], marks: Vec<V3>) -> Settling {
        let mut math = Math::default();
        let mut made = Written::new(&mut math);
        let c = made.z;
        for step in mirrors {
            made = step.write(&mut math, made, c);
        }
        // (all that the further mirrors make of them, then what one of the steps' own makes of those)
        let (mut around, mut known) = (Vec::new(), std::collections::HashSet::new());
        let mut new = |point: &V3| length(*point) < FAR && known.insert(point.map(|x| (1e6 * x).round() as i64));
        let mut next = marks.clone();
        while let Some(point) = next.pop().filter(|_| around.len() < MOST_AROUND) {
            if new(&point) {
                around.push(point);
                next.extend(mirrored(mirrors, point));
            }
        }
        let beyond: Vec<V3> = around.iter().flat_map(|&point| mirrored(steps, point)).filter(new).collect();
        around.extend(beyond);
        Settling { math, out: made.z, marks, around }
    }

    /// How far a settled point z is from the nearest mark
    fn nearest<T: Real>(&self, z: [T; 3], made: &mut Vec<T>) -> T {
        self.math.plainly(awake(z), z, made);
        let z = self.out.map(|node| made[node]);
        let square = |mark: &V3| {
            let to: [T; 3] = std::array::from_fn(|k| T::of(mark[k]) - z[k]);
            dot(to, to)
        };
        self.marks.iter().map(square).reduce(|a, b| if b < a { b } else { a }).expect("marks").sqrt()
    }

    /// The nearest mark as it is before the steps, from a point there that they settled at z: turn is what they make of a
    /// small way there, and bend half what the logarithm of how much they stretch changes by along each axis. (Mirrors and
    /// balls turned inside out, one after the other, come to a turn, a scaling and one such ball, which these three tell
    /// whole: what's here is no approximation, however far the mark.)
    fn back(&self, z: V3, turn: [V3; 3], bend: V3) -> V3 {
        let stretched = stretches(&turn).0;
        let turned = turn.map(|row| dot(row, bend) / (stretched * stretched));
        let square = dot(turned, turned);
        let to = |mark: &V3| -> V3 { [mark[0] - z[0], mark[1] - z[1], mark[2] - z[2]] };
        // (how far each is there, squared and stretched)
        let far = |to: V3| dot(to, to) / (1.0 + 2.0 * dot(turned, to) + square * dot(to, to));
        let (_, to) = self
            .around
            .iter()
            .map(|mark| (far(to(mark)), to(mark)))
            .fold((f64::INFINITY, [0.0; 3]), |a, b| if b.0 < a.0 { b } else { a });
        let way: V3 = std::array::from_fn(|k| (0..3).map(|row| turn[row][k] / stretched * to[row]).sum());
        let way = way.map(|x| x / stretched);
        let by = 1.0 + 2.0 * dot(turned, to) + square * dot(to, to);
        [0, 1, 2].map(|k| (way[k] + bend[k] * dot(way, way)) / by)
    }
}

/// Further out than anything settles
const FAR: f64 = 1.0e9;
/// More marks than any mirrors that come back to where they began make of some (a map file's might not)
const MOST_AROUND: usize = 1 << 13;

/// A point in each of the mirrors that steps fold by, and turned inside out in each of their balls
fn mirrored(steps: &[Step], point: V3) -> impl Iterator<Item = V3> {
    let (mut all, mut center) = (Vec::new(), [0.0; 3]);
    for step in steps {
        let from: V3 = std::array::from_fn(|k| point[k] - center[k]);
        let mut put = |off: V3| all.push([0, 1, 2].map(|k| center[k] + off[k]));
        match *step {
            Step::Mirror(way, offset) => {
                let past = 2.0 * (dot(way, from) + offset) / dot(way, way);
                put([0, 1, 2].map(|k| from[k] - past * way[k]));
            }
            Step::Ball(_, outer) => put(from.map(|x| x * outer * outer / dot(from, from))),
            Step::Rooms(side) => {
                for (k, wall) in (0..3).flat_map(|k| [(k, side), (k, -side)]) {
                    let mut off = from;
                    off[k] = 2.0 * wall - off[k];
                    put(off);
                }
            }
            Step::Shift(by) => center = std::array::from_fn(|k| center[k] - by[k]),
            _ => {}
        }
    }
    all.into_iter()
}

/// A list of steps has at most MOST_STEPS, and powers of MOST_POWER in all; and one that scales, by SLOWEST or more a round:
/// the camera's orbit is followed for as many rounds a bit of its place as it takes to stretch by two (patience), each
/// kept, and at 1.000001 those of a place on the surface were more than there's memory for
pub const MOST_STEPS: usize = 64;
pub const MOST_POWER: f64 = 16.0;
pub const SLOWEST: f64 = 1.05;

/// A fractal as its steps, and how a point's distance is told from where its orbit ends
#[derive(Clone, Debug, PartialEq)]
pub struct Formula {
    pub steps: Vec<Step>,
    pub math: Math,
    /// The point after the steps, and how much they stretch at most where it is
    pub out: At<Node>,
    pub stretch: Node,
    /// Whether they add the point itself (each round then stretches by a unit more)
    pub adds: bool,
    /// The power they raise a point far out to (1: they scale it)
    pub power: f64,
    /// An orbit further out than this is on its way to infinity; the fractal is within this of its middle
    pub bailout: f64,
    pub within: f64,
    pub cube: Option<Cube>,
    /// An orbit still about when it has stretched the finest thing told apart this far is taken as the fractal's own: the
    /// fractal is some TOLD-th of that thing away or nearer
    pub told: f64,
    /// ... and one stretched it this far goes on on its own (PLAIN; for steps that may shrink it: told)
    pub plain: f64,
    /// The most rounds a camera's orbit is followed for each bit its place has: by the fractal's surface a round
    /// stretches by more than that on average, and inside it the orbit may settle and never stretch at all
    pub patience: f64,
    pub tone: Tone,
    /// For steps whose orbits settle
    pub settling: Option<Settling>,
    /// Whether a point's asleep ([`Step::Sleep`]), if any ever is
    pub slept: Option<Node>,
}

/// The power a list raises a point far out to, and how much it scales it
fn raised_and_scaled(steps: &[Step]) -> (f64, f64) {
    let power = steps.iter().map(|s| if let Step::Power(n) = s { *n as f64 } else { 1.0 }).product();
    let scaled: f64 = steps.iter().map(|s| if let Step::Scale(by) = s { by.abs() } else { 1.0 }).product();
    // (scales that undo each other, but for their last digit)
    (power, if (scaled - 1.0).abs() < 1e-9 { 1.0 } else { scaled })
}

impl Formula {
    /// A map file's: new() of steps that can be followed (MOST_STEPS, MOST_POWER, SLOWEST), or what's wrong with them
    pub fn from_file(steps: &[Step], bailout: f64, within: f64) -> Result<Formula, String> {
        let (power, scaled) = raised_and_scaled(steps);
        if steps.len() > MOST_STEPS {
            return Err(format!("{} steps, over {MOST_STEPS}", steps.len()));
        }
        if power > MOST_POWER {
            return Err(format!("steps of power {power} in all, over {MOST_POWER}"));
        }
        if scaled > 1.0 && scaled < SLOWEST {
            return Err(format!("steps that scale by {scaled} a round, over 1 but under {SLOWEST}"));
        }
        if steps.iter().filter(|s| matches!(s, Step::Sleep(_))).count() > 1 {
            return Err(String::from("steps with more than one that sleeps"));
        }
        Ok(Formula::new(steps, bailout, within))
    }

    pub fn new(steps: &[Step], bailout: f64, within: f64) -> Formula {
        let mut math = Math::default();
        let mut made = Written::new(&mut math);
        let c = [0, 1, 2].map(|k| math.put(Op::C(k)));
        for step in steps {
            made = step.write(&mut math, made, c);
        }
        let ([x, y, z], stretch) = (made.z, made.stretch);
        let adds = steps.contains(&Step::Add);
        // (a list that scales stretches by that each round at least, a ball fold only by more)
        let (power, scaled) = raised_and_scaled(steps);
        let patience = if scaled > 1.0 { 1.0 + 1.0 / scaled.log2() } else { 2.0 };
        let held = math.ops.iter().position(|op| matches!(op, Op::Clamp(a, ..) if matches!(math.ops[*a], Op::Add(..))));
        let tone = match held.filter(|_| steps.iter().any(|s| matches!(s, Step::Ball(..)))) {
            Some(node) => Tone::Held(node),
            None => Tone::Around,
        };
        let cube = Cube::of(steps, &math);
        let steps = steps.to_vec();
        let told = if power > 1.0 { 1.0 } else { TOLD * bailout };
        let plain = if power == 1.0 && scaled > 1.0 { PLAIN } else { told };
        let (settling, slept) = (None, math.ops.iter().position(|op| *op == Op::Z(3)));
        Formula {
            steps,
            math,
            out: [x, y, z, made.asleep],
            stretch,
            adds,
            power,
            bailout,
            within,
            cube,
            told,
            plain,
            patience,
            tone,
            settling,
            slept,
        }
    }

    /// Steps that only mirror and turn balls inside out ([`Settling`]), a round of them leaving a point settled if it
    /// turned none; within: how far from the middle their fractal goes, if it ends
    pub fn group(steps: &[Step], within: Option<f64>, settling: Settling) -> Result<Formula, String> {
        let keeps = |s: &Step| matches!(s, Step::Mirror(..) | Step::Shift(_) | Step::Rooms(_));
        if !steps.iter().all(|s| keeps(s) || matches!(s, Step::Ball(..))) {
            return Err(String::from("steps that settle, with one that's neither a mirror nor a ball"));
        }
        if settling.marks.is_empty() {
            return Err(String::from("steps that settle without marks"));
        }
        let formula = Formula::from_file(steps, FAR, within.unwrap_or(FAR))?;
        // (every round stretches, but some by little: where a few mirrors and a ball meet)
        Ok(Formula { told: 1.0, plain: PLAIN, patience: 6.0, settling: Some(settling), ..formula })
    }

    /// Whether a round that stretched by so much left its point settled
    fn settles<T: Real>(&self, by: T) -> bool {
        self.settling.is_some() && by <= T::of(SETTLED)
    }

    /// The distance told by an orbit of c settled at z, stretched so far
    fn marked<T: Real>(&self, z: [T; 3], c: [T; 3], stretched: T, unit: f64, made: &mut Vec<T>) -> T {
        // (from outside no nearer than the ball it's all in; and from far outside no further)
        let past = dot(c, c).sqrt() - T::of(1.001 * self.within);
        if past > T::of(OUTSIDE * self.within) {
            return past.over(T::of(unit));
        }
        let near = self.settling.as_ref().expect("it settles").nearest(z, made);
        let by = (T::of(MARKED) * near * self.far_out(z)).over(stretched);
        if past > T::of(0.0) { by.most(past.over(T::of(unit))) } else { by }
    }

    /// How many times further the fractal is than where a point settled says, if that's far out of one that ends: the
    /// point was by one that the steps take to infinity, where they stretch without end. (Of 12,000 points about the
    /// Apollonian gasket's sort none was told to be further than 0.9 of what it is.)
    fn far_out<T: Real>(&self, z: [T; 3]) -> T {
        (T::of(0.5) * dot(z, z).sqrt().over(T::of(self.within))).most(T::of(1.0))
    }

    /// How far on along each axis it's the same again, of endless rooms: a place many rooms away is as well told by the
    /// floats of the one like it about the middle, which have more digits for it
    fn period(&self) -> Option<f64> {
        match self.steps.first() {
            Some(Step::Rooms(side)) if !self.adds && self.within == FAR => Some(4.0 * side),
            _ => None,
        }
    }

    /// How much of a pixel a ray of it stops off, over 1 (the shaders' NEARER)
    pub fn nearer(&self) -> f64 {
        if self.cube.is_some() { NEARER } else { 1.0 }
    }

    /// Whether every round stretches: a point gone out then only gets further out, by as many times
    pub fn grows(&self) -> bool {
        self.plain < self.told
    }

    /// The Mandelbox: a box fold, a ball fold, a scaling, the point added
    pub fn mandelbox(scale: f64, inner: f64) -> Formula {
        // (it's within 2 (s + 1) / (s - 1) of its middle each way for a scale s over 1, within 2 for one under -1)
        let side = if scale > 0.0 { 2.0 * (scale + 1.0) / (scale - 1.0) } else { 2.0 };
        let steps = [Step::Box(1.0), Step::Ball(inner, 1.0), Step::Scale(scale), Step::Add];
        Formula::new(&steps, 4.0 * side, side * 3f64.sqrt())
    }

    pub fn mandelbulb(power: u32) -> Formula {
        Formula::new(&[Step::Power(power), Step::Add], 2.0, 1.25)
    }

    /// The point so far off an orbit's own at the start of its round
    pub fn off_orbit<T: Real>(&self, round: &Round, d: At<T>) -> At<T> {
        let asleep = if let Some(node) = self.slept { round.at[node] } else { 0.0 };
        let at = [round.at[0], round.at[1], round.at[2], asleep];
        std::array::from_fn(|k| T::of(at[k]) + d[k])
    }

    /// What the camera's own round adds to the color
    fn tone(&self, round: &Round) -> f64 {
        match self.tone {
            Tone::Held(node) => HELD * (round.ends[node][0].value <= 0.0) as u8 as f64,
            Tone::Around => {
                let r = length([round.at[0], round.at[1], round.at[2]]);
                if r > 0.0 { AROUND * round.at[0] / r } else { 0.0 }
            }
            Tone::Grown(by) => HELD * (round.at[self.stretch] > by) as u8 as f64,
            Tone::Inside(within) => HELD * (length([round.at[0], round.at[1], round.at[2]]) < within) as u8 as f64,
        }
    }

    /// The distance told by an orbit that has left, r out and stretched this far at most. No longer steps are worth taking:
    /// of 432 places' nearest points (2026-12-22: the Mandelbox at scales -1.5, 2 and 3, and the bulb) the nearest were
    /// 1.00 to 1.07 of it away, the middle ones 1.25 to 2.7; steps 1.15 times it took 8% fewer, and 1.6% of the rays
    /// through a wall's edge for 0.3%.
    fn left(&self, r: f64, stretched: f64) -> f64 {
        if self.power > 1.0 { 0.5 * r * r.ln() / stretched } else { (r - self.within) / stretched }
    }
}

/// How a part of a ball starts: the first rounds taken in one go
#[derive(Clone, Copy, Debug, Default)]
pub struct Start {
    /// The round it starts at (an index of the view's orbit), a point's offset from the orbit there (turn (p, 1)), and how
    /// far a view unit has been stretched at most
    pub round: usize,
    pub turn: [[f64; 4]; 3],
    pub stretch: f64,
    /// What the rounds before it add to the color
    pub tone: f64,
    /// How much more asleep than the orbit it is there (1, 0 or -1: [`Step::Sleep`])
    pub asleep: f64,
}

/// Where a ball, or a cut's side, goes on: cut again, or started
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Next {
    Split(usize),
    Start(usize),
}

/// A ball cut in two by a fold's plane: where cut . (p, 1) is under 0, and where it isn't
#[derive(Clone, Copy, Debug)]
pub struct Split {
    pub cut: [f64; 4],
    pub sides: [Next; 2],
}

/// A fractal about a camera, in the view's units
#[derive(Clone, Debug)]
pub struct View {
    pub formula: Arc<Formula>,
    /// The balls about the camera, the largest first, and the cuts and starts they lead to
    pub radius: f64,
    pub shells: [Next; SHELLS],
    pub splits: Vec<Split>,
    pub starts: Vec<Start>,
    /// The camera's orbit, from the first start on; and the rounds before it
    pub orbit: Vec<Round>,
    pub skipped: usize,
    /// The camera's place (the fractal's units) and a view unit there, as floats: a point's once it's left the orbit
    pub at: V3,
    pub unit: f64,
}

/// A part of a ball on its way down the rounds
struct Way {
    part: Part,
    /// Whose it is: a ball's, or a cut's side (and with it all smaller balls, not yet cut or bent)
    whose: Whose,
    rest: bool,
    /// Its points' offsets from the camera's orbit, kept near 1, their size apart: no float holds a deep dive's
    turn: [[f64; 4]; 3],
    asleep: f64,
    scale: Wide,
    longest: f64,
}

#[derive(Clone, Copy)]
enum Whose {
    Ball(usize),
    Side(usize, usize),
    Camera,
}

impl Way {
    /// A round further
    fn go(&mut self, turn: [[f64; 4]; 3], asleep: f64) {
        self.asleep = asleep;
        let by = stretches(&turn.map(|row| [row[0], row[1], row[2]])).0;
        self.longest = 1.0;
        if by > 0.0 && by.is_finite() {
            self.turn = turn.map(|row| row.map(|x| x / by));
            self.scale = self.scale.times(by);
        } else {
            self.turn = turn;
        }
    }

    fn start(&self, round: usize, tone: f64) -> Start {
        let by = self.scale.float();
        let turn = self.turn.map(|row| row.map(|x| x * by));
        Start { round, turn, stretch: self.longest * by, tone, asleep: self.asleep }
    }
}

/// All the cuts, each with where its ball would start without it, and all the starts
struct Made {
    splits: Vec<(Split, Start)>,
    starts: Vec<Start>,
}

/// The first and the last round that a ball's points start at, and its cuts
struct Span {
    first: usize,
    last: usize,
    cuts: usize,
}

impl Made {
    /// Of a ball's cuts only those worth making: one whose sides all start fewer than so many rounds after it is a start
    fn span(&self, next: Next, worth: usize) -> Span {
        let whole = |start: &Start| Span { first: start.round, last: start.round, cuts: 0 };
        match next {
            Next::Start(at) => whole(&self.starts[at]),
            Next::Split(at) => {
                let (split, start) = &self.splits[at];
                let [one, other] = split.sides.map(|side| self.span(side, worth));
                let last = one.last.max(other.last);
                if last < start.round + worth {
                    whole(start)
                } else {
                    Span { first: one.first.min(other.first), last, cuts: one.cuts + other.cuts + 1 }
                }
            }
        }
    }
}

impl View {
    /// The fractal about the map point eye, a view unit being size map units, as far as reach view units
    pub fn new(formula: &Arc<Formula>, place: &Place, eye: V3, size: f64, reach: f64) -> View {
        let mut c = place.at(eye);
        if let Some(period) = formula.period() {
            let (whole, power) = float_parts(period);
            let period = shifted(&whole, power + place.bits);
            c = c.map(|x| IBig::from(x.rem_euclid(&period)));
        }
        let unit = place.unit.times(size);
        let math = &formula.math;
        let fixed = math.fixed(place.bits, formula.stretch);
        let radius = |ball: usize| if ball < SHELLS { reach / SHELL_STEP.powi(ball as i32) } else { 0.0 };
        let [x, y, z] = c.clone();
        let mut z = [x, y, z, IBig::ZERO];
        let mut orbit: Vec<Round> = Vec::new();
        let (mut splits, mut starts): (Vec<(Split, Start)>, Vec<Start>) = (Vec::new(), Vec::new());
        let mut shells = [Next::Start(0); SHELLS];
        let first = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];
        let part = Part { radius: reach, cuts: Vec::new() };
        let whose = Whose::Ball(0);
        let mut ways = vec![Way { part, whose, rest: true, turn: first, asleep: 0.0, scale: unit, longest: 1.0 }];
        let mut spread: Vec<Spread> = Vec::new();
        // The rounds so far, and those before the first one kept
        let (mut rounds, mut before, mut tone) = (0usize, 0, 0.0);
        loop {
            let made = math.exactly(&z, &c, &fixed);
            let round = math.round(&made, &fixed);
            let out = length([round.at[0], round.at[1], round.at[2]]) > formula.bailout
                || formula.settling.is_some() && round.at[formula.stretch] == 1.0;
            let mut going: Vec<Way> = Vec::new();
            let tired = rounds as f64 > formula.patience * place.bits as f64;
            let mut last = out || tired;
            while let Some(mut way) = ways.pop() {
                let own = way.scale.share(unit) / way.scale.value;
                let c = [[own, 0.0, 0.0, 0.0], [0.0, own, 0.0, 0.0], [0.0, 0.0, own, 0.0]];
                let went = if out || tired {
                    Went::Bent
                } else {
                    let whole = (&way.part, way.longest);
                    math.over_all(&round, whole, (way.turn, way.asleep, c), way.scale, formula.out, &mut spread)
                };
                if let Whose::Camera = way.whose {
                    // (the camera's own: no ball's)
                    if let Went::On(turn, asleep) = went {
                        way.go(turn, asleep);
                        last |= way.scale.times(way.longest).float() > STRETCHED;
                        going.push(way);
                    }
                    continue;
                }
                if let Went::On(turn, asleep) = went {
                    way.go(turn, asleep);
                    going.push(way);
                    continue;
                }
                if way.rest {
                    // The smaller balls go on without this one
                    let Whose::Ball(ball) = way.whose else { unreachable!() };
                    let next = if ball + 1 < SHELLS { Whose::Ball(ball + 1) } else { Whose::Camera };
                    let part = Part { radius: radius(ball + 1), cuts: Vec::new() };
                    ways.push(Way { part, whose: next, rest: ball + 1 < SHELLS, ..way });
                    way.rest = false;
                }
                let start = way.start(rounds, tone);
                let next = if let Went::Cut(cut) = went {
                    let size = length([cut[0], cut[1], cut[2]]);
                    let cut = cut.map(|x| x / size);
                    let at = splits.len();
                    for side in 0..2 {
                        let mut part = way.part.clone();
                        part.cuts.push(if side == 0 { cut.map(|x| -x) } else { cut });
                        ways.push(Way { part, whose: Whose::Side(at, side), ..way });
                    }
                    splits.push((Split { cut, sides: [Next::Start(0); 2] }, start));
                    Next::Split(at)
                } else {
                    starts.push(start);
                    Next::Start(starts.len() - 1)
                };
                match way.whose {
                    Whose::Ball(ball) => shells[ball] = next,
                    Whose::Side(split, side) => splits[split].0.sides[side] = next,
                    Whose::Camera => {}
                }
            }
            ways = going;
            tone = (tone + formula.tone(&round)).fract();
            if splits.is_empty() && starts.is_empty() {
                before += 1;
            } else {
                orbit.push(round);
            }
            rounds += 1;
            if last {
                break;
            }
            z = formula.out.map(|node| made[node].clone());
        }
        let at = std::array::from_fn(|k| to_float(&c[k], place.bits));
        let mut view = View {
            formula: formula.clone(),
            radius: reach,
            shells,
            splits: Vec::new(),
            starts: Vec::new(),
            orbit,
            skipped: before,
            at,
            unit: unit.float(),
        };
        // The largest ball's cuts, no more than there's room for and all starting within the rounds kept from its first on;
        // then each smaller one's, or if they don't fit too it goes by the ball about it
        let made = Made { splits, starts };
        let mut worth = WORTH;
        let mut whole = made.span(shells[0], worth);
        while whole.cuts > MOST_SPLITS || whole.last >= whole.first + MOST_KEPT {
            worth *= 2;
            whole = made.span(shells[0], worth);
        }
        view.shells[0] = view.keep(shells[0], &made, worth);
        for ball in 1..SHELLS {
            let span = made.span(shells[ball], worth);
            let fits = span.first >= whole.first && span.last < whole.first + MOST_KEPT;
            view.shells[ball] = if fits && view.splits.len() + span.cuts <= MOST_SPLITS {
                view.keep(shells[ball], &made, worth)
            } else {
                view.shells[ball - 1]
            };
        }
        view.orbit.drain(..whole.first - before);
        view.orbit.truncate(MOST_KEPT);
        view.skipped = whole.first;
        for start in &mut view.starts {
            start.round -= whole.first;
        }
        view
    }

    /// A ball's cuts and starts, those worth making
    fn keep(&mut self, next: Next, made: &Made, worth: usize) -> Next {
        let start = match next {
            Next::Start(at) => made.starts[at],
            Next::Split(at) if made.span(next, worth).cuts == 0 => made.splits[at].1,
            Next::Split(at) => {
                let Split { cut, sides } = made.splits[at].0;
                let sides = sides.map(|side| self.keep(side, made, worth));
                self.splits.push(Split { cut, sides });
                return Next::Split(self.splits.len() - 1);
            }
        };
        self.starts.push(start);
        Next::Start(self.starts.len() - 1)
    }

    /// Where the view point p starts that its ball's shell leads to, and its offset there; told: each cut it's told by,
    /// and how far over that it is
    pub(super) fn starting<T: Real>(
        &self,
        mut next: Next,
        p: [T; 3],
        mut told: impl FnMut(&[f64; 4], T),
    ) -> (&Start, At<T>) {
        let along = |row: [f64; 4]| dot(real3([row[0], row[1], row[2]]), p) + T::of(row[3]);
        loop {
            match next {
                Next::Split(at) => {
                    let Split { cut, sides } = &self.splits[at];
                    let over = along(*cut);
                    told(cut, over);
                    next = sides[(over >= T::of(0.0)) as usize];
                }
                Next::Start(at) => {
                    let start = &self.starts[at];
                    let [x, y, z] = start.turn.map(along);
                    return (start, [x, y, z, T::of(start.asleep)]);
                }
            }
        }
    }

    pub fn at_start<T: Real>(&self, p: [T; 3]) -> (&Start, At<T>) {
        self.starting(self.shells[shell_of(self.radius, length(p.map(T::float)))], p, |_, _| {})
    }

    /// How far a ray may go from the view point p without passing the fractal, about (view units; 0 inside it, and where
    /// nothing finer than finest could be told)
    pub fn distance<T: Real>(&self, p: [T; 3], finest: f64) -> T {
        let formula = &self.formula;
        let (start, mut d) = self.at_start(p);
        let own = p.map(|x| x * T::of(self.unit));
        let grown = if formula.adds { T::of(self.unit) } else { T::of(0.0) };
        let mut stretched = T::of(start.stretch);
        let mut made: Vec<T> = Vec::with_capacity(formula.math.ops.len());
        let (bailout, finest) = (T::of(formula.bailout), T::of(finest));
        let gone = |z: At<T>| dot(place_of(z), place_of(z)) > bailout * bailout;
        // By its offset from the camera's orbit while that's finer than a float of its own
        let mut i = start.round;
        let on = |i: usize, d: At<T>| formula.off_orbit(&self.orbit[i], d);
        while i + 1 < self.orbit.len()
            && stretched * finest <= T::of(formula.plain)
            && (formula.grows() || !gone(on(i, d)))
        {
            let round = &self.orbit[i];
            formula.math.apart(round, d, own, &mut made);
            let by = T::of(round.at[formula.stretch]) + made[formula.stretch];
            stretched = stretched * by + grown;
            d = formula.out.map(|node| made[node]);
            i += 1;
            if formula.settles(by) {
                break;
            }
        }
        // Then plainly
        let mut z = on(i, d);
        let c = plus(real3(self.at), own);
        for i in i..self.orbit.len() + MOST_AFTER {
            if let Some(cube) = &formula.cube {
                let past = cube.past(place_of(z), c);
                if past > T::of(CLEAR) {
                    return T::of(CAREFUL) * past.over(stretched + T::of(cube.against() * self.unit));
                }
            } else if gone(z) {
                let r = dot(place_of(z), place_of(z)).sqrt();
                return if self.skipped + i == 0 {
                    (r - T::of(formula.within)).over(T::of(self.unit))
                } else {
                    T::of(formula.left(r.float(), stretched.float()))
                };
            }
            let far = if formula.settling.is_some() { formula.far_out(place_of(z)) } else { T::of(1.0) };
            if stretched * finest > T::of(formula.told) * far * far {
                break;
            }
            formula.math.plainly(z, c, &mut made);
            let by = made[formula.stretch];
            stretched = stretched * by + grown;
            z = formula.out.map(|node| made[node]);
            if formula.settles(by) {
                return formula.marked(place_of(z), c, stretched, self.unit, &mut made);
            }
        }
        T::of(0.0)
    }

    /// How far the view point p is from the fractal and the way there (view units; None: inside it), by how far and which
    /// way p would have to move for its orbit's end to come back to the origin's side (or, where orbits settle, to the
    /// nearest mark)
    pub fn measure(&self, p: V3) -> Option<(f64, V3)> {
        let formula = &self.formula;
        // (the small balls leave out what the rounds they skip bend, by which the marks are brought back: begun as the
        // largest is)
        let shell = if formula.settling.is_some() { 0 } else { shell_of(self.radius, length(p)) };
        let (start, mut d) = self.starting(self.shells[shell], p, |_, _| {});
        let mut bend = [0.0; 3];
        let mut turn = start.turn.map(|row| [row[0], row[1], row[2]]);
        let own = p.map(|x| x * self.unit);
        let mut unit3 = [[0.0; 3]; 3];
        for (k, row) in unit3.iter_mut().enumerate() {
            row[k] = self.unit;
        }
        let c = plus(self.at, own);
        let mut at = [0.0; 4];
        let (mut made, mut along): (Vec<f64>, Vec<V3>) = (Vec::new(), Vec::new());
        for index in (start.round..).take(2 * MOST_KEPT + MOST_AFTER) {
            let round = self.orbit.get(index);
            if let Some(round) = round {
                at = formula.off_orbit(round, d);
            }
            let z = place_of(at);
            let r = length(z);
            if r > formula.bailout {
                if self.skipped + index == 0 {
                    return Some(((r - formula.within) / self.unit, z.map(|x| -x / r)));
                }
                let way: V3 = std::array::from_fn(|k| (0..3).map(|row| turn[row][k] * z[row]).sum::<f64>() / r);
                let size = length(way);
                return (size > 0.0).then(|| (formula.left(r, size), way.map(|x| -x / size)));
            }
            match round.zip(self.orbit.get(index + 1)) {
                Some((round, next)) => {
                    formula.math.apart(round, d, own, &mut made);
                    d = formula.out.map(|node| made[node]);
                    at = formula.off_orbit(next, d);
                    for (value, at) in made.iter_mut().zip(&round.at) {
                        *value += at;
                    }
                }
                None => {
                    formula.math.plainly(at, c, &mut made);
                    at = formula.out.map(|node| made[node]);
                }
            }
            formula.math.along(&made, &turn, &unit3, &mut along);
            turn = place_of(formula.out).map(|node| along[node]);
            if formula.settles(made[formula.stretch]) {
                let way = formula.settling.as_ref()?.back(place_of(at), turn, bend);
                let size = length(way);
                return (size > 0.0).then(|| (size, way.map(|x| x / size)));
            }
            let by = made[formula.stretch];
            bend = [0, 1, 2].map(|k| bend[k] + 0.5 * along[formula.stretch][k] / by);
        }
        None
    }
}

/// How deep a place is, by the bits its numbers need
pub fn decades(unit: Wide) -> f64 {
    -unit.log2() * std::f64::consts::LOG10_2
}
