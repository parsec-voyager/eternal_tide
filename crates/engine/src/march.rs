//! Solid fractals drawn by marching rays (no mesh, nothing built): the Mandelbulb ([`bulb`]), a folded one, the Menger
//! sponge ([`folds`]), and any other that a list of steps makes, the Mandelbox first ([`steps`], its shader written from
//! the list by [`shader`]), told by how far the nearest surface is from a point. The host's shader steps along each
//! pixel's ray by that distance; the flight measures by the same numbers here, in float64.
//!
//! All are maps applied over and over: the sponge folds space and makes it 3 times bigger, the bulb takes z to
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
//! The sponge and the bulb could be lists too, as deep and the same to look at (22 December 2026, drawn in software): the
//! sponge's frame took 2.1 to 2.7 times as long and the camera's own math 5 to 40 times, the bulb's 1.8 to 2.3 and 2 to 3.
//! So each keeps its own code (the sponge's knows that it repeats, cube by cube); a list is for new shapes.
//!
//! Written from the published math, no code read or taken: the bulb's power is Daniel White's and Paul Nylander's (2009;
//! Wikipedia's "Mandelbulb"), its distance estimate 0.5 r ln r / dr as in V. da Silva, T. Novello, H. Lopes and L. Velho,
//! "Real-time rendering of complex fractals" (arXiv 2102.01747); folding as a way to iterated function systems is
//! Knighty's "Kaleidoscopic (escape time) IFS" (2010), as told in M. H. Christensen's "Distance Estimated 3D Fractals
//! III: Folding Space" (2011); the Mandelbox is Tom Lowe's (2010), its distance as in Christensen's "Distance Estimated 3D
//! Fractals VI: The Mandelbox" (2011); following one exact orbit by its neighbors' offsets is K. I. Martin's perturbation of the
//! Mandelbrot set (2013), taken here to three dimensions.

pub mod arcs;
pub mod buds;
pub mod bulb;
pub mod cubes;
pub mod curve;
pub mod file;
pub mod folds;
pub mod koch;
pub mod land;
pub mod shader;
pub mod steps;
pub mod waves;

use crate::chart::V3;
pub use crate::place::{Place, Wide};
use crate::surface::{self, RELAX, Surface};
use std::ops::{Add, Mul, Neg, Sub};
use std::sync::Arc;

/// The balls about the camera a view is worked out for, and how many times smaller each is than the one round it
pub const SHELLS: usize = 8;
pub const SHELL_STEP: f64 = 4.0;
/// A share of a ball's radius too small for anything: what a ray goes down to at the camera itself, where a pixel is 0
const NOTHING: f64 = 1.0e-12;

/// A float the distances are worked out in: float64 for the flight, float32 for what a GPU makes of the same numbers
/// (the tests')
pub trait Real:
    Copy + PartialOrd + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Neg<Output = Self>
{
    fn of(x: f64) -> Self;
    fn float(self) -> f64;
    fn sqrt(self) -> Self;
    fn floor(self) -> Self;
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
            fn floor(self) -> $t {
                self.floor()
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

/// The solid fractals there are: some with a code of their own, any list of steps ([`steps`]), and any land ([`land`])
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Bulb,
    Folds,
    Buds,
    Steps(Arc<steps::Formula>),
    Waves(Arc<waves::Waves>),
    Cubes,
    Koch,
    Land(Arc<land::Land>),
}

impl Kind {
    /// By a map file's name for it, those that have one
    pub fn named(name: &str) -> Option<Kind> {
        match name {
            "mandelbulb" => Some(Kind::Bulb),
            "menger" => Some(Kind::Folds),
            "romanesco" => Some(Kind::Buds),
            "hilbert" => Some(Kind::Cubes),
            "koch" => Some(Kind::Koch),
            _ => None,
        }
    }
}

/// A fractal about a camera: what a frame draws and the next one's flight measures by, in the view's units
#[derive(Clone, Debug)]
pub enum View {
    Bulb(bulb::View),
    Folds(folds::View),
    Buds(buds::View),
    Steps(steps::View),
    Waves(waves::View),
    Cubes(cubes::View),
    Koch(koch::View),
    Land(land::View),
}

impl View {
    /// The fractal about the map point eye, a view unit being size map units, as far as reach view units
    pub fn new(kind: &Kind, place: &Place, eye: V3, size: f64, reach: f64) -> View {
        match kind {
            Kind::Bulb => View::Bulb(bulb::View::new(place, eye, size, reach)),
            Kind::Folds => View::Folds(folds::View::new(place, eye, size, reach)),
            Kind::Buds => View::Buds(buds::View::new(place, eye, size, reach)),
            Kind::Steps(formula) => View::Steps(steps::View::new(formula, place, eye, size, reach)),
            Kind::Waves(waves) => View::Waves(waves::View::new(waves, place, eye, size, reach)),
            Kind::Cubes => View::Cubes(cubes::View::new(place, eye, size, reach)),
            Kind::Koch => View::Koch(koch::View::new(place, eye, size, reach)),
            Kind::Land(land) => View::Land(land.about(place, eye, size)),
        }
    }
}

/// A fractal's surface is never told as more than this many times as far as it's surely clear ([`Surface::step`]). Down
/// four dives into the bulb it was some 40 to 300 times that far, in the middle of each, and told as 4 to 6; the
/// Mandelbox's was never told as over 5 (25 December 2026)
const MOST_CLEAR: f64 = 32.0;

impl View {
    /// How far the surface is from p, and the way, by what an orbit's end tells: how fast it nears the origin's side as p
    /// moves. Halfway between two walls that turns round, and it says thousands of times too far, however thin the gap:
    /// a drone sized for that had both walls too near to move at all, on or back (5 of 8 dives of the bulb came to
    /// stand like that, 50 to 117 decades down). So no more than MOST_CLEAR.
    fn told(&self, p: V3, (far, way): (f64, V3)) -> Option<(f64, V3)> {
        let clear = self.step(p, 0.0);
        (clear > 0.0).then(|| (far.min(MOST_CLEAR * clear), way))
    }
}

/// In the view's own units, about its camera
impl Surface for View {
    fn step(&self, p: V3, finest: f64) -> f64 {
        match self {
            View::Bulb(view) => view.distance(p, finest),
            View::Folds(view) => view.distance(p, finest),
            View::Buds(view) => view.clear(p, finest),
            View::Steps(view) => view.distance(p, finest),
            View::Waves(view) => view.distance(p, finest),
            View::Cubes(view) => view.distance(p, finest),
            View::Koch(view) => view.distance(p, finest),
            View::Land(view) => view.step(p),
        }
    }

    fn measure(&self, p: V3, finest: f64) -> Option<(f64, V3)> {
        match self {
            View::Bulb(view) => self.told(p, view.measure(p)?),
            View::Folds(view) => view.measure(p, finest),
            View::Buds(view) => view.measure(p, finest),
            View::Steps(view) => self.told(p, view.measure(p)?),
            View::Waves(view) => view.measure(p, finest),
            View::Cubes(view) => view.measure(p, finest),
            View::Koch(view) => view.measure(p, finest),
            View::Land(view) => view.measure(p),
        }
    }

    fn stride(&self, p: V3, finest: f64) -> f64 {
        match self {
            View::Bulb(view) => view.stride(p, finest),
            View::Buds(view) => view.distance(p, finest),
            View::Folds(_) | View::Steps(_) | View::Waves(_) | View::Cubes(_) | View::Koch(_) | View::Land(_) => {
                self.step(p, finest)
            }
        }
    }

    fn relax(&self) -> f64 {
        match self {
            View::Bulb(_) => bulb::RELAX,
            View::Buds(_) => buds::RELAX,
            View::Folds(_) | View::Steps(_) | View::Waves(_) | View::Cubes(_) | View::Koch(_) | View::Land(_) => RELAX,
        }
    }

    /// All of a pixel where the distances are the fractal's own (the shaders' NEARER)
    fn nearer(&self) -> f64 {
        match self {
            View::Bulb(_) => bulb::NEARER,
            View::Folds(_) | View::Buds(_) | View::Waves(_) | View::Cubes(_) | View::Koch(_) | View::Land(_) => 1.0,
            View::Steps(view) => view.formula.nearer(),
        }
    }

    fn meets(&self, from: V3, way: V3, pixel: f64, far: f64) -> Option<f64> {
        match self {
            View::Steps(view) if let Some(cube) = &view.formula.cube => view.met_by(cube, from, way, pixel, far).0,
            View::Cubes(view) => view.met(from, way, pixel, far).0,
            View::Koch(view) => view.met(from, way, pixel, far).0,
            _ => surface::met(self, from, way, pixel, far),
        }
    }
}

/// A fractal as last worked out, for a flight about it in map units: its view about the map point eye, a view unit size map
/// units
#[derive(Clone, Debug)]
pub struct Seen {
    pub view: View,
    pub eye: V3,
    pub size: f64,
}

impl Seen {
    /// The fractal about the map point eye, a view unit being size map units, as far as reach view units
    pub fn new(kind: &Kind, place: &Place, eye: V3, size: f64, reach: f64) -> Seen {
        Seen { view: View::new(kind, place, eye, size, reach), eye, size }
    }

    /// The world was made by times bigger, its origin moved to offset (a loop): every point p is at by p + offset now
    pub fn rescale(&mut self, by: f64, offset: V3) {
        self.eye = [0, 1, 2].map(|k| by * self.eye[k] + offset[k]);
        self.size *= by;
    }

    fn in_view(&self, p: V3) -> V3 {
        [0, 1, 2].map(|k| (p[k] - self.eye[k]) / self.size)
    }
}

impl Surface for Seen {
    fn step(&self, p: V3, finest: f64) -> f64 {
        self.size * self.view.step(self.in_view(p), finest / self.size)
    }

    fn measure(&self, p: V3, finest: f64) -> Option<(f64, V3)> {
        let (far, way) = self.view.measure(self.in_view(p), finest / self.size)?;
        Some((self.size * far, way))
    }

    fn stride(&self, p: V3, finest: f64) -> f64 {
        self.size * self.view.stride(self.in_view(p), finest / self.size)
    }

    fn relax(&self) -> f64 {
        self.view.relax()
    }

    fn nearer(&self) -> f64 {
        self.view.nearer()
    }

    fn meets(&self, from: V3, way: V3, pixel: f64, far: f64) -> Option<f64> {
        Some(self.size * self.view.meets(self.in_view(from), way, pixel, far / self.size)?)
    }
}

/// Which of a view's balls a point this far from its middle is worked out in: the smallest that holds it
pub fn shell_of(reach: f64, away: f64) -> usize {
    let steps = (reach / away.max(1e-300)).ln() / SHELL_STEP.ln();
    (steps.max(0.0) as usize).min(SHELLS - 1)
}
