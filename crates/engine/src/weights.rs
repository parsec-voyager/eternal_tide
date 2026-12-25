//! What a smooth chart's points are made of: each a sum of weights times other points ([`Blend`]), and many of them as a
//! matrix ([`Weights`]). Only the weights that aren't 0 are kept: a split makes a point of the few round it, but a
//! corner of n faces has some 6 n points in its rings, and with a weight for every one of them a face by the middle of a
//! round cap of 256 sides had 2.4 million, 99.4 of 100 of them 0.

use crate::chart::V3;
use crate::subdivide::Coordinate;
use dashu::integer::IBig;
use dashu::rational::RBig;

/// A point as a blend of numbered points: each one's number and weight, least number first (a number left out weighs 0)
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Blend(Vec<(u32, f64)>);

impl Blend {
    /// The numbered point itself
    pub fn unit(number: usize) -> Blend {
        Blend(vec![(number as u32, 1.0)])
    }

    /// The weights that aren't 0, by the points' numbers
    pub fn weights(&self) -> impl Iterator<Item = (usize, f64)> + '_ {
        self.0.iter().map(|&(number, weight)| (number as usize, weight))
    }

    fn map(&self, by: impl Fn(f64) -> f64) -> Blend {
        Blend(self.0.iter().map(|&(number, weight)| (number, by(weight))).collect())
    }
}

/// The sum of blends is worked out as their weights' would be written out in full, zeros and all: to the bit
impl Coordinate for Blend {
    type Limit = Blend;
    const EXACT: bool = false;

    fn zero() -> Blend {
        Blend::default()
    }

    fn plus(&self, other: &Blend) -> Blend {
        let (mut a, mut b) = (self.0.iter().copied().peekable(), other.0.iter().copied().peekable());
        let mut out = Vec::with_capacity(self.0.len() + other.0.len());
        while let Some(least) = a.peek().into_iter().chain(b.peek()).map(|&(number, _)| number).min() {
            let here = |of: &mut std::iter::Peekable<_>| of.next_if(|&(number, _)| number == least);
            let (x, y): (Option<(u32, f64)>, Option<(u32, f64)>) = (here(&mut a), here(&mut b));
            out.push((least, x.map_or(0.0, |x| x.1) + y.map_or(0.0, |y| y.1)));
        }
        Blend(out)
    }

    fn times(&self, k: i64) -> Blend {
        self.map(|weight| weight.times(k))
    }

    fn weighted(&self, common: &IBig, under: u64) -> Blend {
        self.map(|weight| weight.weighted(common, under))
    }

    fn over(&self, scale: &IBig, under: u64) -> Blend {
        self.map(|weight| weight.over(scale, under))
    }

    fn mix(terms: &[(&Blend, &RBig)], _scale: &IBig) -> Blend {
        terms.iter().fold(Blend::zero(), |sum, (blend, by)| {
            let by = by.to_f64().value();
            sum.plus(&blend.map(|weight| by * weight))
        })
    }
}

/// A matrix taking some points to others, each new one a blend of the old
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Weights {
    /// How many points it takes
    from: usize,
    /// Where each new point's weights end among all of them, one point's after another's
    ends: Vec<u32>,
    all: Vec<(u32, f64)>,
}

impl Weights {
    /// The new points' blends of `from` old ones
    pub fn new(from: usize, blends: impl IntoIterator<Item = Blend>) -> Weights {
        let mut made = Weights { from, ..Weights::default() };
        for blend in blends {
            debug_assert!(blend.0.iter().all(|(number, _)| (*number as usize) < from));
            made.all.extend(blend.0);
            made.ends.push(made.all.len() as u32);
        }
        made
    }

    /// The matrix written out in full, row after row
    pub fn from_full(from: usize, full: &[f64]) -> Weights {
        let blend = |row: &[f64]| {
            Blend(row.iter().enumerate().filter(|(_, w)| **w != 0.0).map(|(k, w)| (k as u32, *w)).collect())
        };
        Weights::new(from, full.chunks_exact(from.max(1)).map(blend))
    }

    /// The matrix in full, row after row
    pub fn full(&self) -> Vec<f64> {
        let mut full = vec![0.0; self.from * self.len()];
        for (k, row) in self.rows().enumerate() {
            for &(number, weight) in row {
                full[k * self.from + number as usize] = weight;
            }
        }
        full
    }

    /// How many points it takes
    pub fn from(&self) -> usize {
        self.from
    }

    /// How many it makes
    pub fn len(&self) -> usize {
        self.ends.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    fn rows(&self) -> impl Iterator<Item = &[(u32, f64)]> {
        let begins = std::iter::once(&0).chain(&self.ends);
        begins.zip(&self.ends).map(|(&begin, &end)| &self.all[begin as usize..end as usize])
    }

    /// The new point's blend of the old ones
    pub fn blend(&self, point: usize) -> Option<Blend> {
        self.rows().nth(point).map(|row| Blend(row.to_vec()))
    }

    /// The new points of the old ones
    pub fn times(&self, points: &[V3]) -> Vec<V3> {
        let blend = |row: &[(u32, f64)]| {
            let mut point = [0.0; 3];
            for &(number, weight) in row {
                let from = points[number as usize];
                for k in 0..3 {
                    point[k] += weight * from[k];
                }
            }
            point
        };
        self.rows().map(blend).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Blends add up as their weights in full do, and a matrix kept without its zeros takes points where it did with
    /// them, to the bit
    #[test]
    fn weights_without_their_zeros_are_the_full_ones() {
        let rows = [[0.0, 0.1, 0.0, 0.7, 0.0], [0.3, 0.2, 0.0, 0.0, 0.0], [0.0; 5], [0.0, 0.0, 0.0, 0.0, 1.0]];
        let kept = Weights::from_full(5, &rows.concat());
        assert_eq!((kept.from(), kept.len(), kept.all.len()), (5, 4, 5));
        assert_eq!(kept.full(), rows.concat());
        let points: Vec<V3> = (0..5).map(|k| [k as f64 / 3.0, 1.0 / (k + 1) as f64, -(k as f64)]).collect();
        let whole = rows.map(|row| {
            let mut sum = [0.0; 3];
            for (weight, point) in row.iter().zip(&points) {
                sum = [0, 1, 2].map(|k| sum[k] + weight * point[k]);
            }
            sum
        });
        assert_eq!(kept.times(&points), whole);
        let blend = |row: &[f64]| Weights::from_full(5, row).all;
        let sum = Blend(blend(&rows[0])).plus(&Blend(blend(&rows[1])).times(3)).weighted(&IBig::ONE, 7);
        let full: Vec<f64> = (0..5).map(|k| (rows[0][k] + rows[1][k] * 3.0) * (1.0 / 7.0)).collect();
        assert_eq!(Weights::new(5, [sum]).full(), full);
    }
}
