//! Solid fractals drawn by marching rays (no mesh, nothing built): the Mandelbulb ([`bulb`]) and a folded one, the
//! Menger sponge ([`folds`]), told by how far the nearest surface is from a point. The host's shader steps along each
//! pixel's ray by that distance; the flight measures by the same numbers here, in float64.
//!
//! Both are maps applied over and over: the sponge folds space and makes it 3 times bigger, the bulb takes z to
//! z^8 + c. How far a point is from the surface is how far its orbit ends from the shape, over how much the steps on
//! the way stretched. Worked out plainly, a point's place holds only a float's digits, and a dive runs out of them:
//! float32 (a GPU's) some 5 decades in, float64 some 13. Here it never does:
//!
//! - where the map's origin is in the fractal is exact ([`Place`]: whole numbers with as many bits as the dive is deep),
//!   and so is one orbit, the camera's, worked out a frame at a time;
//! - every other point is its offset from the camera, whose orbit differs from the camera's by an offset too, small
//!   while the levels are far bigger than the view. Over those levels the offset only turns and grows (and, in the
//!   sponge, is mirrored where a fold's plane crosses the view), the same way for the whole view: they're worked out
//!   once, here, into a matrix ([`folds::Shell`], [`bulb::Shell`]), and a pixel starts from the first level about its
//!   own distance's size;
//! - so a pixel's work and its rounding are the same at every depth, and its numbers ordinary float32 ones.
//!
//! (A drawn ray's points in the bulb start later still, by a curve: [`bulb::CURVED`].)
//!
//! The nearer a point is to the camera the later the level it may start from: the view is a set of balls about the
//! camera ([`SHELLS`] of them, each [`SHELL_STEP`] times smaller than the last) with a start of its own each.
//!
//! Written from the published math, no code read or taken: the bulb's power is Daniel White's and Paul Nylander's (2009;
//! Wikipedia's "Mandelbulb"), its distance estimate 0.5 r ln r / dr as in V. da Silva, T. Novello, H. Lopes and L. Velho,
//! "Real-time rendering of complex fractals" (arXiv 2102.01747); folding as a way to iterated function systems is
//! Knighty's "Kaleidoscopic (escape time) IFS" (2010), as told in M. H. Christensen's "Distance Estimated 3D Fractals
//! III: Folding Space" (2011); following one exact orbit by its neighbors' offsets is K. I. Martin's perturbation of the
//! Mandelbrot set (2013), taken here to three dimensions.

pub mod bulb;
pub mod curve;
pub mod folds;

use crate::chart::V3;
use crate::mandelbrot::{decimal, float_parts, frexp, shifted, to_float};
use dashu::integer::IBig;
use std::ops::{Add, Mul, Neg, Sub};

/// Fixed point bits a place has beyond what tells apart points a map unit apart: a float64's worth, and room for the
/// rounding of an orbit's steps to grow along it
pub const MARGIN: i64 = 96;
/// The balls about the camera a view is worked out for, and how many times smaller each is than the one round it
pub const SHELLS: usize = 8;
pub const SHELL_STEP: f64 = 4.0;

/// A float the distances are worked out in: float64 for the flight, float32 for what a GPU makes of the same numbers
/// (the tests')
pub trait Real:
    Copy + PartialOrd + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Neg<Output = Self>
{
    fn of(x: f64) -> Self;
    fn float(self) -> f64;
    fn sqrt(self) -> Self;
    fn over(self, by: Self) -> Self;
    fn abs(self) -> Self {
        if self < Self::of(0.0) { -self } else { self }
    }
    fn most(self, other: Self) -> Self {
        if self > other { self } else { other }
    }
    fn least(self, other: Self) -> Self {
        if self < other { self } else { other }
    }
}

macro_rules! real {
    ($t:ty) => {
        impl Real for $t {
            fn of(x: f64) -> $t {
                x as $t
            }
            fn float(self) -> f64 {
                self as f64
            }
            fn sqrt(self) -> $t {
                self.sqrt()
            }
            fn over(self, by: $t) -> $t {
                self / by
            }
        }
    };
}
real!(f64);
real!(f32);

pub(crate) fn real3<T: Real>(v: V3) -> [T; 3] {
    v.map(T::of)
}

pub(crate) fn dot<T: Real>(a: [T; 3], b: [T; 3]) -> T {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn plus<T: Real>(a: [T; 3], b: [T; 3]) -> [T; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// A matrix's rows times a vector
pub(crate) fn turned<T: Real>(m: [[f64; 3]; 3], v: [T; 3]) -> [T; 3] {
    m.map(|row| dot(real3(row), v))
}

pub(crate) fn length(a: V3) -> f64 {
    dot(a, a).sqrt()
}

/// How much a matrix stretches the way it stretches most and the way it stretches least (its largest and smallest
/// singular values: the square roots of the ends of m^T m's eigenvalues, a cubic's by its cosines)
pub fn stretches(m: &[[f64; 3]; 3]) -> (f64, f64) {
    let s = |a: usize, b: usize| (0..3).map(|k| m[k][a] * m[k][b]).sum::<f64>();
    let (a, b, c, d, e, f) = (s(0, 0), s(1, 1), s(2, 2), s(0, 1), s(0, 2), s(1, 2));
    let middle = (a + b + c) / 3.0;
    let (a, b, c) = (a - middle, b - middle, c - middle);
    let spread = ((a * a + b * b + c * c + 2.0 * (d * d + e * e + f * f)) / 6.0).sqrt();
    if !(spread > 0.0) {
        return (middle.sqrt(), middle.sqrt());
    }
    let half = 0.5 * (a * (b * c - f * f) - d * (d * c - f * e) + e * (d * f - b * e)) / spread.powi(3);
    let angle = half.clamp(-1.0, 1.0).acos() / 3.0;
    let most = middle + 2.0 * spread * angle.cos();
    // (the least by what the whole comes to: taken from the middle, it's lost in rounding once it's small)
    let whole = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    let second =
        (3.0 * middle - most - (middle + 2.0 * spread * (angle + 2.0 * std::f64::consts::FRAC_PI_3).cos())).max(0.0);
    (most.sqrt(), whole.abs() / (most * second).sqrt())
}

/// A number whose size no float may hold: value 2^exponent
#[derive(Clone, Copy, Debug)]
pub struct Wide {
    pub value: f64,
    pub exponent: i64,
}

impl Wide {
    pub fn new(value: f64, exponent: i64) -> Wide {
        let (mantissa, more) = frexp(value);
        Wide { value: mantissa, exponent: exponent + more }
    }

    pub fn times(self, k: f64) -> Wide {
        Wide::new(self.value * k, self.exponent)
    }

    /// As a float: 0 or an infinity past its range
    pub fn float(self) -> f64 {
        if self.exponent < -1070 {
            return 0.0;
        }
        crate::numbers::ldexp(self.value, self.exponent.min(2000))
    }

    /// A fixed point number of bits over this one, as a float (an infinity past its range)
    pub fn under(self, x: &IBig, bits: i64) -> f64 {
        to_float(x, bits + self.exponent.clamp(-(1 << 40), 1 << 40)) / self.value
    }

    /// Another number in this one's power of two
    pub fn share(self, other: Wide) -> f64 {
        Wide { value: other.value, exponent: other.exponent - self.exponent }.float()
    }

    pub fn log2(self) -> f64 {
        self.value.log2() + self.exponent as f64
    }
}

/// Where the map is in the fractal, exactly: a map point p is at center + unit p, the center in fixed point, the unit
/// (the fractal's own a map unit) as a mantissa and an exponent
#[derive(Clone, Debug)]
pub struct Place {
    pub center: [IBig; 3],
    pub bits: i64,
    pub unit: Wide,
}

impl Place {
    /// The bits a place needs at a unit's size
    fn bits_at(unit: Wide) -> i64 {
        MARGIN + ((-unit.log2()).ceil() as i64).max(0)
    }

    /// From decimal strings, exact to their last digit
    pub fn new(center: [&str; 3], unit: f64) -> Result<Place, String> {
        if !(unit > 0.0 && unit.is_finite()) {
            return Err(format!("the unit: {unit}"));
        }
        let unit = Wide::new(unit, 0);
        let digits = center.iter().map(|c| c.len()).max().unwrap_or(0) as i64;
        let bits = Place::bits_at(unit).max(4 * digits + MARGIN);
        let [x, y, z] = center.map(|c| decimal(c, bits));
        Ok(Place { center: [x?, y?, z?], bits, unit })
    }

    /// Where a map point is, in the place's bits
    pub fn at(&self, p: V3) -> [IBig; 3] {
        let (mantissa, power) = float_parts(self.unit.value);
        std::array::from_fn(|k| {
            let (along, its) = float_parts(p[k]);
            &self.center[k] + shifted(&(&mantissa * along), power + its + self.unit.exponent + self.bits)
        })
    }

    /// The map scaled by k about pivot, which lands on the map's origin: every point of the fractal is where it was
    pub fn scale(&mut self, k: f64, pivot: V3) {
        let center = self.at(pivot);
        self.unit = self.unit.times(1.0 / k);
        let bits = Place::bits_at(self.unit);
        (self.center, self.bits) = (center.map(|x| shifted(&x, bits - self.bits)), bits);
    }
}

/// The solid fractals there are
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bulb,
    Folds,
}

impl Kind {
    /// By a map file's name for it
    pub fn named(name: &str) -> Option<Kind> {
        match name {
            "mandelbulb" => Some(Kind::Bulb),
            "menger" => Some(Kind::Folds),
            _ => None,
        }
    }
}

/// A fractal about a camera: what a frame draws and the next one's flight measures by, in the view's units
#[derive(Clone, Debug)]
pub enum View {
    Bulb(bulb::View),
    Folds(folds::View),
}

/// A ray has met the fractal within this share of a pixel of it, and what's finer than FINE of a pixel isn't told apart
/// (the shaders' own, march_head.gdshaderinc)
pub const TOUCH: f64 = 0.5;
pub const FINE: f64 = 1.0;
/// A ray steps this many times as far as it's clear: where the ball clear of the fractal at the step's end doesn't reach
/// back to the one at its start, something may lie between them, and the step is taken again without (B. Keinert and
/// others, "Enhanced Sphere Tracing", 2014). Over 8 dives' views (2026-12-22) it took 18.5 steps a ray for the sponge's
/// 23.5, the rays still under way after MOST_STEPS a fifth as many. (The bulb's: [`bulb::RELAX`].)
pub const RELAX: f64 = 1.5;
pub const MOST_STEPS: usize = 160;

impl View {
    /// The fractal about the map point eye, a view unit being size map units, as far as reach view units
    pub fn new(kind: Kind, place: &Place, eye: V3, size: f64, reach: f64) -> View {
        match kind {
            Kind::Bulb => View::Bulb(bulb::View::new(place, eye, size, reach)),
            Kind::Folds => View::Folds(folds::View::new(place, eye, size, reach)),
        }
    }

    /// How far a ray may step from the view point p without passing the fractal, told down to finest
    pub fn step(&self, p: V3, finest: f64) -> f64 {
        match self {
            View::Bulb(view) => view.distance(p, finest),
            View::Folds(view) => view.distance(p, finest),
        }
    }

    /// How far the view point p is from the fractal and the way there (None: inside it, as far as finest can tell)
    pub fn measure(&self, p: V3, finest: f64) -> Option<(f64, V3)> {
        match self {
            View::Bulb(view) => view.measure(p),
            View::Folds(view) => view.measure(p, finest),
        }
    }

    /// How clear a drawn ray takes the view point p to be: [`View::step`], or what's further and as good as sure
    pub fn stride(&self, p: V3, finest: f64) -> f64 {
        match self {
            View::Bulb(view) => view.stride(p, finest),
            View::Folds(view) => view.distance(p, finest),
        }
    }

    /// The share of a pixel that a ray takes for one, all of it where the distances are the fractal's own (the shaders'
    /// NEARER)
    pub fn nearer(&self) -> f64 {
        match self {
            View::Bulb(_) => bulb::NEARER,
            View::Folds(_) => 1.0,
        }
    }

    /// How many times as far as it's clear a ray steps (the shaders' RELAX)
    fn relax(&self) -> f64 {
        match self {
            View::Bulb(_) => bulb::RELAX,
            View::Folds(_) => RELAX,
        }
    }

    /// How far along the ray from from along way (a unit vector) meets the fractal, within far, a pixel being pixel
    /// radians: marched as the shaders march it (None: it doesn't)
    pub fn meets(&self, from: V3, way: V3, pixel: f64, far: f64) -> Option<f64> {
        let pixel = self.nearer() * pixel;
        let (mut along, mut clear_before, mut went) = (0.0, 0.0, 0.0);
        for _ in 0..MOST_STEPS {
            let clear = self.stride(plus(from, way.map(|w| w * along)), FINE * pixel * along);
            if went > clear_before && clear + clear_before < went {
                along += clear_before - went;
                (went, clear_before) = (0.0, 0.0);
                continue;
            }
            if clear < TOUCH * pixel * along {
                return Some(along);
            }
            (went, clear_before) = (self.relax() * clear, clear);
            along += went;
            if along > far {
                return None;
            }
        }
        Some(along)
    }
}

/// Which of a view's balls a point this far from its middle is worked out in: the smallest that holds it
pub fn shell_of(reach: f64, away: f64) -> usize {
    let steps = (reach / away.max(1e-300)).ln() / SHELL_STEP.ln();
    (steps.max(0.0) as usize).min(SHELLS - 1)
}
