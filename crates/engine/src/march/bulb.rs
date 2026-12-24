//! The Mandelbulb: the points c whose orbit 0, c, c^8 + c, ... stays bounded, a point's 8th power being its distance
//! from the origin to the 8th with its angle from the pole and its angle round it both times 8 (White and Nylander's).
//!
//! Worked out with no angles: with w = x + i y, rho = |w| and q = z + i rho, the power is z' = Re q^8 and
//! w' = (w / rho)^8 Im q^8, three squarings each.
//!
//! An orbit near the camera's is its offset from it, d: from z to z + d the power changes by d times what depends on
//! both, with nothing large taken from anything large ([`apart`]), so d keeps a float's digits however small it is.
//! While d is under [`STRAIGHT`] of the orbit's distance from the pole it only turns and stretches, by the power's
//! derivative there: those steps are one matrix for a whole ball of the view.

use super::curve::Curve;
use super::{Place, Real, SHELL_STEP, SHELLS, dot, length, plus, real3, shell_of, stretches, turned};
use crate::chart::V3;
use crate::mandelbrot::to_float;
use dashu::base::{SquareRoot, UnsignedAbs};
use dashu::integer::IBig;

/// Offsets under this share of the orbit's own distance from the pole and the origin are taken as straight: what's left
/// out moves a point by some 4 times this share of its distance from the camera, under a tenth of a pixel
pub const STRAIGHT: f64 = 2.0e-5;
/// Under this share as curved, to the second order ([`Curve`]), which leaves out as little (of 150 places' balls,
/// 2026-12-24: 99 in 100 offsets within 1.2e-4 of themselves, hardly more than at a 25th of this share; 4.3e-4 at 6e-3).
/// A drawn ray's points start there, 2.3 of their some 8 steps further along in the middle
pub const CURVED: f64 = 2.5e-3;
/// An orbit further out than this is on its way to infinity (its next steps are the 8th power alone, near enough)
pub const BAILOUT: f64 = 2.0;
/// The bulb is within this of its middle: a point further out than BAILOUT itself is told by it
pub const WITHIN: f64 = 1.25;
/// How much further a ray may step than an orbit's end tells: the nearest point of the bulb was never nearer than 1.48 of
/// it, and 3.8 in the middle of 24 dives' (2026-12-22)
pub const LENGTHEN: f64 = 1.4;
/// How much further than that a drawn ray may step: this many times for each step of the orbit worked out after the
/// first, times how much more those stretched round the pole than along the orbit, to the power of UNEVEN; MOST_LONGER
/// at most. Each step takes the most it stretches any way for what it stretches the way that counts, so the estimate
/// gets more careful with every one, the more so the more its ways differ: of 100,000 places (200 dives, 2026-12-24)
/// the bulb was 1.7 times it away in the middle after 1 step, 4.2 after 4, 10 after 8. Told by LENGTHEN alone, a ray
/// crept up to a wall close by: 41 to 47 steps for its 24 to 26 now. MOST_LONGER is for orbits that linger: without it
/// nearly all rays of a rare view slipped past an edge. With it 8 in 100,000 do over 1,245 views, 1 in 40 of one view
/// at most.
pub const LONGER: f64 = 1.07;
pub const UNEVEN: f64 = 0.3;
pub const MOST_LONGER: f64 = 2.0;
/// How many times as far as it's clear a ray steps ([`crate::surface::RELAX`])
pub const RELAX: f64 = 1.3;
/// A ray takes this share of a pixel for one. As the estimate is still several times too careful, a ray's end stands 1
/// to 1.5 pixels off the bulb itself in the middle; twice that, and bumps it couldn't tell swell out of a smooth wall
/// as the drone nears (2026-12-24)
pub const NEARER: f64 = 0.9;
/// Where a step of an orbit begins to color its point, and where it does in full ([`tone`])
pub const CAPS: [f64; 2] = [0.80, 0.88];
/// The most steps kept of the camera's orbit past the first ball's start, and the most steps a point is taken after it
pub const MOST_KEPT: usize = 64;
pub const MOST_AFTER: usize = 12;
/// The camera's orbit is followed until its steps have stretched a view unit this far: what's told apart by later ones is
/// far under a pixel at the clip start
const STRETCHED: f64 = 1.0e7;

/// One step of the camera's orbit, as a point's offset from it needs it: z and rho; q, q^2, q^4; w / rho and its 2nd, 4th
/// and 8th powers
#[derive(Clone, Copy, Debug, Default)]
pub struct Step {
    pub z: V3,
    pub rho: f64,
    pub q: [[f64; 2]; 3],
    pub u: [[f64; 2]; 4],
}

/// How a ball of a view starts: the first steps taken in one go
#[derive(Clone, Debug)]
pub struct Shell {
    pub radius: f64,
    /// The step it starts at (an index of the view's orbit), a point's offset from the orbit there (turn p), and how
    /// far a view unit has been stretched at most
    pub start: usize,
    pub turn: [[f64; 3]; 3],
    pub stretch: f64,
    /// What the steps before it add to the color ([`tone`])
    pub tone: f64,
    pub bent: Bent,
}

/// Where a ball's points may start by a curve ([`CURVED`])
#[derive(Clone, Debug)]
pub struct Bent {
    /// The step, and a point's offset from the orbit there
    pub start: usize,
    pub offset: [Curve; 3],
    /// How far a view unit has been stretched at most, and along the orbit alone, by the steps since the ball's start
    /// on top of what it was there
    pub stretch: f64,
    pub even: f64,
}

/// What a step of an orbit adds to its point's color: 1 (the palette's next color) where the orbit is near its axis, over
/// either pole, 0 all round, run into each other between CAPS (the height over the distance from the middle). The sum over
/// an orbit's steps is the point's own, wherever it's seen from. Near by there are steps to tell that couldn't be from
/// further off, and each colors only the small spots its caps are on the surface: all round them the color stays as it was.
pub fn tone(z: V3) -> f64 {
    let r = length(z);
    let up = if r > 0.0 { ((z[2] / r).abs() - CAPS[0]) / (CAPS[1] - CAPS[0]) } else { 0.0 }.clamp(0.0, 1.0);
    up * up * (3.0 - 2.0 * up)
}

impl Shell {
    /// The ball's start taken on along the camera's orbit for as long as a curve holds its points
    fn bend(&mut self, orbit: &[Step], unit: f64) {
        let axis = |k: usize| Curve { at: 0.0, by: std::array::from_fn(|j| (j == k) as u8 as f64) };
        let point = [0, 1, 2].map(axis);
        let bent = &mut self.bent;
        while bent.start + 1 < orbit.len() {
            let (step, r) = (&orbit[bent.start], orbit[bent.start].radius());
            let longest = stretches(&bent.offset.map(|c| [c.by[0], c.by[1], c.by[2]])).0;
            if !(longest * self.radius <= CURVED * step.rho.min(r)) {
                break;
            }
            let (moved, rho, out) = apart(step, bent.offset);
            let by = stretch(r * r, rho.float(), out.float());
            (bent.stretch, bent.even) = (bent.stretch * by.0 + unit, bent.even * by.1 + unit);
            bent.offset = plus(moved, point.map(|x| x * Curve::of(unit)));
            bent.start += 1;
        }
    }
}

/// The bulb about a camera, in the view's units
#[derive(Clone, Debug)]
pub struct View {
    pub shells: Vec<Shell>,
    /// The camera's orbit, from the first ball's start on; and the steps before it
    pub orbit: Vec<Step>,
    pub skipped: usize,
    /// The camera's place (the fractal's units) and a view unit there, as floats: a point's once it's left the orbit
    pub at: V3,
    pub unit: f64,
}

fn times<T: Real>(a: [T; 2], b: [T; 2]) -> [T; 2] {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}

fn twice_plus<T: Real>(a: [T; 2], d: [T; 2]) -> [T; 2] {
    [a[0] + a[0] + d[0], a[1] + a[1] + d[1]]
}

fn square<T: Real>(a: [T; 2]) -> [T; 2] {
    times(a, a)
}

impl Step {
    pub fn new(z: V3) -> Step {
        let rho = z[0].hypot(z[1]);
        let q = [z[2], rho];
        let u = if rho > 0.0 { [z[0] / rho, z[1] / rho] } else { [1.0, 0.0] };
        let (q2, u2) = (square(q), square(u));
        let u4 = square(u2);
        Step { z, rho, q: [q, q2, square(q2)], u: [u, u2, u4, square(u4)] }
    }

    fn radius(&self) -> f64 {
        length(self.z)
    }
}

/// A point's 8th power (its q^8's parts with it, for the stretch)
fn power<T: Real>(z: [T; 3]) -> ([T; 3], T, T) {
    let rho = (z[0] * z[0] + z[1] * z[1]).sqrt();
    let u = if rho > T::of(0.0) { [z[0].over(rho), z[1].over(rho)] } else { [T::of(1.0), T::of(0.0)] };
    let q8 = square(square(square([z[2], rho])));
    let u8 = square(square(square(u)));
    ([u8[0] * q8[1], u8[1] * q8[1], q8[0]], rho, q8[1])
}

/// How the power of a point d from the orbit's differs from the orbit's own, exactly but for rounding: (the difference,
/// the point's rho, its q^8's second part)
fn apart<T: Real>(step: &Step, d: [T; 3]) -> ([T; 3], T, T) {
    let two = |a: [f64; 2]| [T::of(a[0]), T::of(a[1])];
    let [z0, z1, _] = real3::<T>(step.z);
    let rho = ((z0 + d[0]) * (z0 + d[0]) + (z1 + d[1]) * (z1 + d[1])).sqrt();
    let both = rho + T::of(step.rho);
    if !(both > T::of(0.0)) {
        // (both on the pole's axis: only along it)
        let q = [d[2], T::of(0.0)];
        let q2 = times(q, twice_plus(two(step.q[0]), q));
        let q4 = times(q2, twice_plus(two(step.q[1]), q2));
        let q8 = times(q4, twice_plus(two(step.q[2]), q4));
        return ([T::of(0.0), T::of(0.0), q8[0]], rho, T::of(0.0));
    }
    let further = ((z0 + z0 + d[0]) * d[0] + (z1 + z1 + d[1]) * d[1]).over(both);
    let q = [d[2], further];
    let q2 = times(q, twice_plus(two(step.q[0]), q));
    let q4 = times(q2, twice_plus(two(step.q[1]), q2));
    let q8 = times(q4, twice_plus(two(step.q[2]), q4));
    let u0 = two(step.u[0]);
    let u = if rho > T::of(0.0) {
        [(d[0] - u0[0] * further).over(rho), (d[1] - u0[1] * further).over(rho)]
    } else {
        [T::of(0.0), T::of(0.0)]
    };
    let u2 = times(u, twice_plus(u0, u));
    let u4 = times(u2, twice_plus(two(step.u[1]), u2));
    let u8 = times(u4, twice_plus(two(step.u[2]), u4));
    let orbits = square(two(step.q[2]))[1];
    let out = orbits + q8[1];
    let around = two(step.u[3]);
    ([u8[0] * out + around[0] * q8[1], u8[1] * out + around[1] * q8[1], q8[0]], rho, out)
}

/// How much a step stretches at most: 8 r^7 along the orbit and toward the pole, and round the pole that times
/// |sin 8a / sin a|, a the angle from it (up to 8 at the pole itself); and along the orbit alone
fn stretch<T: Real>(r2: T, rho: T, out: T) -> (T, T) {
    let r = r2.sqrt();
    let r7 = r2 * r2 * r2 * r;
    let round = if rho > T::of(0.0) { out.abs().over(rho) } else { T::of(8.0) * r7 };
    (T::of(8.0) * r7.most(round), T::of(8.0) * r7)
}

/// The step's derivative at the orbit, on each column of a matrix
fn along(step: &Step, columns: &mut [[f64; 3]; 3]) {
    let [q, q2, q4] = step.q;
    let q7 = times(times(q4, q2), q);
    let out = square(q4)[1];
    let u = step.u[0];
    let u7 = times(times(step.u[2], step.u[1]), u);
    let u8 = step.u[3];
    for column in 0..3 {
        let d: V3 = std::array::from_fn(|row| columns[row][column]);
        let further = u[0] * d[0] + u[1] * d[1];
        let dq = times(q7, [8.0 * d[2], 8.0 * further]);
        let du = if step.rho > 0.0 {
            times(u7, [8.0 * (d[0] - u[0] * further) / step.rho, 8.0 * (d[1] - u[1] * further) / step.rho])
        } else {
            [0.0; 2]
        };
        let made = [du[0] * out + u8[0] * dq[1], du[1] * out + u8[1] * dq[1], dq[0]];
        for row in 0..3 {
            columns[row][column] = made[row];
        }
    }
}

/// The exact 8th power plus c, in fixed point of bits
fn exact_step(z: &[IBig; 3], c: &[IBig; 3], bits: i64) -> [IBig; 3] {
    let b = bits as usize;
    let times = |a: &[IBig; 2], d: &[IBig; 2]| -> [IBig; 2] {
        [(&a[0] * &d[0] - &a[1] * &d[1]) >> b, (&a[0] * &d[1] + &a[1] * &d[0]) >> b]
    };
    let eighth = |a: [IBig; 2]| {
        let a = times(&a, &a);
        let a = times(&a, &a);
        times(&a, &a)
    };
    let square = &z[0] * &z[0] + &z[1] * &z[1];
    let rho = IBig::from(square.unsigned_abs().sqrt());
    let u = if rho > IBig::ZERO { [(&z[0] << b) / &rho, (&z[1] << b) / &rho] } else { [IBig::ONE << b, IBig::ZERO] };
    let (q8, u8) = (eighth([z[2].clone(), rho]), eighth(u));
    [((&u8[0] * &q8[1]) >> b) + &c[0], ((&u8[1] * &q8[1]) >> b) + &c[1], &q8[0] + &c[2]]
}

impl View {
    /// The bulb about the map point eye, a view unit being size map units, as far as reach view units
    pub fn new(place: &Place, eye: V3, size: f64, reach: f64) -> View {
        let c = place.at(eye);
        let unit = place.unit.times(size);
        let float = |z: &[IBig; 3]| -> V3 { std::array::from_fn(|k| to_float(&z[k], place.bits)) };
        let radii: Vec<f64> = (0..SHELLS).map(|k| reach / SHELL_STEP.powi(k as i32)).collect();
        // The first step's offset is the point's own, turned by nothing, a view unit long
        let mut turn = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let mut scale = unit;
        let mut z = c.clone();
        let mut orbit: Vec<Step> = Vec::new();
        let mut shells: Vec<Shell> = Vec::new();
        let (mut skipped, mut toned) = (0, 0.0);
        loop {
            let step = Step::new(float(&z));
            let r = step.radius();
            let longest = scale.times(stretches(&turn).0).float();
            // Straight from here for a ball: its offsets small next to the orbit's distance from the pole. (Inside the bulb
            // the orbit may settle and never stretch: given up after twice the steps that a place of so many bits by its
            // surface could need. And between two lobes it may take any number of steps to get by, hardly stretching:
            // what the kept ones don't reach counts as inside too.)
            let inside = skipped + orbit.len() > 2 * place.bits as usize;
            let last = r > BAILOUT || longest > STRETCHED || inside || orbit.len() + 1 == MOST_KEPT;
            while let Some(&radius) = radii.get(shells.len()) {
                if !last && longest * radius <= STRAIGHT * step.rho.min(r) {
                    break;
                }
                let by = scale.float();
                let turn = turn.map(|row| row.map(|x| x * by));
                let start = orbit.len();
                let row = |r: V3| Curve { at: 0.0, by: std::array::from_fn(|k| if k < 3 { r[k] } else { 0.0 }) };
                let bent = Bent { start, offset: turn.map(row), stretch: longest, even: longest };
                shells.push(Shell { radius, start, turn, stretch: longest, tone: toned, bent });
            }
            toned += tone(step.z);
            if shells.is_empty() {
                skipped += 1;
            } else {
                orbit.push(step);
            }
            if last {
                break;
            }
            // (the step's derivative, then c's own offset, the point's)
            along(&step, &mut turn);
            let own = scale.share(unit) / scale.value;
            for k in 0..3 {
                turn[k][k] += own;
            }
            // (kept near 1, its size apart: no float holds a deep dive's)
            let by = stretches(&turn).0;
            if by > 0.0 && by.is_finite() {
                turn = turn.map(|row| row.map(|x| x / by));
                scale = scale.times(by);
            }
            z = exact_step(&z, &c, place.bits);
        }
        let unit = unit.float();
        shells.iter_mut().for_each(|shell| shell.bend(&orbit, unit));
        View { shells, orbit, skipped, at: float(&c), unit }
    }

    /// How far a line may go from the view point p without passing the bulb, about (view units; 0 inside it, and where
    /// nothing finer than finest could be told)
    pub fn distance<T: Real>(&self, p: [T; 3], finest: f64) -> T {
        let shell = self.shell(p);
        let stretched = T::of(shell.stretch);
        self.told(p, finest, shell.start, turned(shell.turn, p), [stretched; 2]).0
    }

    fn shell<T: Real>(&self, p: [T; 3]) -> &Shell {
        &self.shells[shell_of(self.shells[0].radius, length(p.map(T::float)))]
    }

    /// How far a drawn ray may ([`LONGER`], from where a curve starts it: the shader's)
    pub fn stride<T: Real>(&self, p: [T; 3], finest: f64) -> T {
        let bent = &self.shell(p).bent;
        let d = bent.offset.map(|c| c.told(p));
        let (clear, longer) = self.told(p, finest, bent.start, d, [bent.stretch, bent.even].map(T::of));
        clear * T::of(longer)
    }

    /// distance() by a point's offset d from the orbit's step from on, the most a view unit has been stretched by then
    /// (and what it would have been with no more of it round the pole); and how many times further a drawn ray may go
    fn told<T: Real>(&self, p: [T; 3], finest: f64, from: usize, d: [T; 3], stretched: [T; 2]) -> (T, f64) {
        let first = self.shell(p).start;
        let bailout = T::of(BAILOUT * BAILOUT);
        let (mut d, [mut stretched, mut even]) = (d, stretched);
        let near = plus::<T>;
        // The estimate from an orbit that has left: 0.5 r ln r / how far a view unit has stretched
        let left = |r2: T, stretched: T, even: T, steps: usize| {
            let longer = LONGER.powi(steps as i32 - 1) * stretched.over(even).float().powf(UNEVEN);
            let clear = T::of(LENGTHEN * 0.25 * r2.float().ln()) * r2.sqrt().over(stretched);
            (clear, if steps > 0 { longer.min(MOST_LONGER) } else { 1.0 })
        };
        let mut z = [T::of(0.0); 3];
        for (i, step) in self.orbit.iter().enumerate().skip(from) {
            z = near(real3(step.z), d);
            let r2 = dot(z, z);
            if r2 > bailout {
                if self.skipped + i == 0 {
                    return ((r2.sqrt() - T::of(WITHIN)).over(T::of(self.unit)), 1.0);
                }
                return left(r2, stretched, even, i - first);
            }
            if stretched * T::of(finest) > T::of(1.0) {
                return (T::of(0.0), 1.0);
            }
            if i + 1 == self.orbit.len() {
                break;
            }
            let (moved, rho, out) = apart(step, d);
            let by = stretch(r2, rho, out);
            stretched = stretched * by.0 + T::of(self.unit);
            even = even * by.1 + T::of(self.unit);
            d = near(moved, p.map(|x| x * T::of(self.unit)));
        }
        // Past the camera's orbit: the point's own, plainly
        let before = self.orbit.len() - 1 - first;
        for i in 0..MOST_AFTER {
            let r2 = dot(z, z);
            if r2 > bailout {
                return left(r2, stretched, even, before + i);
            }
            if stretched * T::of(finest) > T::of(1.0) {
                return (T::of(0.0), 1.0);
            }
            let (next, rho, out) = power(z);
            let by = stretch(r2, rho, out);
            stretched = stretched * by.0 + T::of(self.unit);
            even = even * by.1 + T::of(self.unit);
            z = near(next, near(real3(self.at), p.map(|x| x * T::of(self.unit))));
        }
        (T::of(0.0), 1.0)
    }

    /// How far the view point p is from the bulb and the way there (view units; None: inside it), by how far and which
    /// way p would have to move for its orbit's end to come back to the origin's side: the estimate with each way's own
    /// stretch, not the most of any ([`View::distance`]'s, never too far but often several times too near). What auto
    /// scale and the wall's normal go by: it changes smoothly along a flight.
    pub fn measure(&self, p: V3) -> Option<(f64, V3)> {
        let shell = &self.shells[shell_of(self.shells[0].radius, length(p))];
        let mut turn = shell.turn;
        let mut d = turned(turn, p);
        let at = plus(self.at, p.map(|x| x * self.unit));
        let mut z = [0.0; 3];
        for index in (shell.start..).take(MOST_KEPT + MOST_AFTER) {
            let step = self.orbit.get(index);
            if let Some(step) = step {
                z = plus(step.z, d);
            }
            let r = length(z);
            if r > BAILOUT {
                if self.skipped + index == 0 {
                    return Some(((r - WITHIN) / self.unit, z.map(|x| -x / r)));
                }
                let way: V3 = std::array::from_fn(|k| (0..3).map(|row| turn[row][k] * z[row]).sum());
                let size = length(way);
                return (size > 0.0).then(|| (0.5 * r * r * r.ln() / size, way.map(|x| -x / size)));
            }
            along(&Step::new(z), &mut turn);
            for k in 0..3 {
                turn[k][k] += self.unit;
            }
            match step.filter(|_| index + 1 < self.orbit.len()) {
                Some(step) => d = plus(apart(step, d).0, p.map(|x| x * self.unit)),
                None => z = plus(power(z).0, at),
            }
        }
        None
    }
}
