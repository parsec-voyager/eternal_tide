//! A number that depends on a point near by, to the second order: its value at the origin and what it changes by along
//! x, y and z and with xx, yy, zz, xy, xz and yz. Any formula worked out in it instead of in floats ([`Real`]) gives
//! its own second-order curve. What's of the third order and more is left out.

use super::Real;
use std::cmp::Ordering;
use std::ops::{Add, Mul, Neg, Sub};

/// The second order's terms, as pairs of axes
pub(super) const PAIRS: [(usize, usize); 6] = [(0, 0), (1, 1), (2, 2), (0, 1), (0, 2), (1, 2)];

#[derive(Clone, Copy, Debug)]
pub struct Curve {
    pub at: f64,
    /// x, y, z, xx, yy, zz, xy, xz, yz's shares
    pub by: [f64; 9],
}

impl Curve {
    fn each(self, other: Curve, f: impl Fn(f64, f64) -> f64) -> Curve {
        Curve { at: f(self.at, other.at), by: std::array::from_fn(|k| f(self.by[k], other.by[k])) }
    }

    /// f(this), by f's value here and its first two derivatives
    pub(super) fn through(self, f: f64, first: f64, second: f64) -> Curve {
        let mut by = self.by.map(|x| first * x);
        for (k, (a, b)) in PAIRS.into_iter().enumerate() {
            by[3 + k] += if a == b { 0.5 } else { 1.0 } * second * self.by[a] * self.by[b];
        }
        Curve { at: f, by }
    }

    /// Its value at the point p
    pub fn told<T: Real>(&self, p: [T; 3]) -> T {
        let [x, y, z] = p;
        let b = self.by.map(T::of);
        let along = |a: usize, more: T| p[a] * (b[a] + p[a] * b[3 + a] + more);
        T::of(self.at) + along(0, y * b[6]) + along(1, z * b[8]) + along(2, x * b[7])
    }
}

impl Add for Curve {
    type Output = Curve;
    fn add(self, other: Curve) -> Curve {
        self.each(other, |a, b| a + b)
    }
}

impl Sub for Curve {
    type Output = Curve;
    fn sub(self, other: Curve) -> Curve {
        self.each(other, |a, b| a - b)
    }
}

impl Neg for Curve {
    type Output = Curve;
    fn neg(self) -> Curve {
        self.through(-self.at, -1.0, 0.0)
    }
}

impl Mul for Curve {
    type Output = Curve;
    fn mul(self, other: Curve) -> Curve {
        let mut made = self.each(other, |a, b| self.at * b + a * other.at);
        made.at = self.at * other.at;
        for (k, (a, b)) in PAIRS.into_iter().enumerate() {
            made.by[3 + k] += self.by[a] * other.by[b] + if a == b { 0.0 } else { self.by[b] * other.by[a] };
        }
        made
    }
}

/// (told apart by their values at the origin)
impl PartialEq for Curve {
    fn eq(&self, other: &Curve) -> bool {
        self.at == other.at
    }
}

impl PartialOrd for Curve {
    fn partial_cmp(&self, other: &Curve) -> Option<Ordering> {
        self.at.partial_cmp(&other.at)
    }
}

impl Real for Curve {
    fn of(x: f64) -> Curve {
        Curve { at: x, by: [0.0; 9] }
    }
    fn float(self) -> f64 {
        self.at
    }
    fn sqrt(self) -> Curve {
        let root = self.at.sqrt();
        self.through(root, 0.5 / root, -0.25 / (root * self.at))
    }
    fn floor(self) -> Curve {
        Curve::of(self.at.floor())
    }
    fn over(self, by: Curve) -> Curve {
        let one = 1.0 / by.at;
        self * by.through(one, -one * one, 2.0 * one * one * one)
    }
}
