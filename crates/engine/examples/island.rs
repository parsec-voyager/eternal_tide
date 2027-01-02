//! An island whose rivers are grown first, for a land's map (the engine's march::land): land rises everywhere at a steady
//! pace, each river wears its bed down the faster the more land drains into it, and where the two come even is the land
//! (the stream power law, solved upstream from the sea as in J. Braun and S. D. Willett, "A very efficient O(n), implicit
//! and parallel method to solve the stream power equation", 2013). Mountains are what's left between the rivers.
//!
//!     cargo run --release -p eternal_tide_engine --example island -- <seed> <points a side> > island.json
//!
//! It prints what tools/march_map.py (--island) writes into a map, a row after the other: each point's height over the sea,
//! in 1/256 of the distance between two points, and how near it is to a river's line (-127) or a ridge's (127).

use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// How many times the land rises and is worn down, and how much time passes each time
const ROUNDS: usize = 90;
const TIME: f32 = 4.0;
/// No slope is steeper than this
const STEEPEST: f32 = 1.3;

/// Four chances of two numbers and a seed, 0 to 1
fn chances(x: u64, y: u64, seed: u64) -> [f32; 4] {
    let mut h = x.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ y.wrapping_mul(0xC2B2_AE3D_27D4_EB4F).rotate_left(31)
        ^ seed.wrapping_mul(0x1656_67B1_9E37_79F9).rotate_left(47);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;
    [0, 16, 32, 48].map(|bits| ((h >> bits) & 0xffff) as f32 / 65536.0)
}

/// Smooth hills and hollows of some 1 across, -1 to 1
fn noise(x: f32, y: f32, seed: u64) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let eased = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (eased(x - i), eased(y - j));
    let at = |di: i64, dj: i64| 2.0 * chances((i as i64 + di) as u64, (j as i64 + dj) as u64, seed)[0] - 1.0;
    let low = at(0, 0) + (at(1, 0) - at(0, 0)) * u;
    let high = at(0, 1) + (at(1, 1) - at(0, 1)) * u;
    low + (high - low) * v
}

/// The same with smaller ones on them, each half as wide and half as high
fn hills(x: f32, y: f32, seed: u64, sizes: i32) -> f32 {
    let one = |k: i32| noise(x * 2f32.powi(k), y * 2f32.powi(k), seed + k as u64) * 0.5f32.powi(k);
    (0..sizes).map(one).sum()
}

fn eased(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A point to go on from, the lowest first
struct Next(f32, usize);

impl Ord for Next {
    fn cmp(&self, other: &Next) -> Ordering {
        other.0.total_cmp(&self.0).then(other.1.cmp(&self.1))
    }
}

impl PartialOrd for Next {
    fn partial_cmp(&self, other: &Next) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Next {
    fn eq(&self, other: &Next) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Next {}

/// Heights over the sea (in steps between points), and how near a river's line or a ridge's (-1 to 1)
fn island(size: usize, seed: u64) -> (Vec<f32>, Vec<f32>) {
    let seed = seed.wrapping_mul(7919) + 3;
    let (points, wide) = (size * size, size as f32);
    // Which is land: over 0
    let inland = |i: usize, j: usize| {
        let [x, y] = [i, j].map(|i| i as f32 / wide * 2.0 - 1.0);
        0.66 - (x * x + y * y).sqrt() + 0.2 * hills(x * 2.2 + 9.0, y * 2.2 + 5.0, seed, 4)
    };
    let (mut land, mut high) = (vec![false; points], vec![0f32; points]);
    let (mut rise, mut soft) = (vec![0f32; points], vec![0f32; points]);
    for at in 0..points {
        let (i, j) = (at % size, at / size);
        let [x, y] = [i, j].map(|i| i as f32 / wide);
        land[at] = inland(i, j) > 0.0 && [i, j].iter().all(|i| (3..size - 3).contains(i));
        // (chains of mountains: it rises more along some lines)
        let chain = 1.0 - hills(x * 3.0 + 40.0, y * 3.0, seed + 50, 3).abs() * 1.6;
        rise[at] = 0.25 + 1.1 * chain.clamp(0.0, 1.0).powi(2);
        soft[at] = 1.0 + 0.5 * hills(x * 24.0, y * 24.0, seed + 90, 2);
        if land[at] {
            high[at] = inland(i, j) * 3.0 + 0.5 * chances(i as u64, j as u64, seed)[0];
        }
    }
    let across = size as i64;
    let around = [1, -1, across, -across, across + 1, 1 - across, across - 1, -across - 1].map(|by| {
        let far = if by == 1 || by == -1 || by == across || by == -across { 1.0 } else { 2f32.sqrt() };
        (by, far)
    });
    let beside = |at: usize, by: i64| (at as i64 + by) as usize;

    // Where each point's water goes next, how far that is, and how many points' water goes through it
    let (mut to, mut far, mut drains) = (vec![0usize; points], vec![1f32; points], vec![1f32; points]);
    for round in 0..ROUNDS {
        // Every point's way to the sea, with no pit on it: from the sea up, the lowest first
        let mut seen: Vec<bool> = land.iter().map(|land| !land).collect();
        let (mut order, mut next) = (Vec::with_capacity(points), BinaryHeap::new());
        for at in (0..points).filter(|at| land[*at]) {
            for (by, off) in around {
                if !land[beside(at, by)] && !seen[at] {
                    (seen[at], to[at], far[at]) = (true, beside(at, by), off);
                    next.push(Next(high[at], at));
                }
            }
        }
        while let Some(Next(level, at)) = next.pop() {
            order.push(at);
            for (by, off) in around {
                let other = beside(at, by);
                if !seen[other] {
                    (seen[other], to[other], far[other]) = (true, at, off);
                    next.push(Next(high[other].max(level + 1e-4), other));
                }
            }
        }
        // (the steepest way down where there's one, give or take a little)
        for &at in &order {
            let mut best = (high[at] - high[to[at]]) / far[at];
            if best <= 0.0 {
                continue;
            }
            for (by, off) in around {
                let other = beside(at, by);
                let liked = 0.8 + 0.4 * chances(at as u64, other as u64, seed)[1];
                let slope = (high[at] - high[other]) / off * liked;
                if slope > best {
                    (best, to[at], far[at]) = (slope, other, off);
                }
            }
        }
        if round > 0 {
            order.sort_by(|a, b| high[*a].total_cmp(&high[*b]));
        }
        drains.fill(1.0);
        for &at in order.iter().rev() {
            let own = drains[at];
            drains[to[at]] += own;
        }
        for &at in &order {
            let wear = TIME * 0.38 * soft[at] * drains[at].powf(0.3) / far[at];
            let below = high[to[at]];
            let new = (high[at] + TIME * rise[at] + wear * below) / (1.0 + wear);
            high[at] = new.min(below + STEEPEST * far[at]).max(below + 1e-3);
        }
    }
    let mut lines = vec![0f32; points];
    for at in 0..points {
        if !land[at] {
            // The sea's floor
            high[at] = (inland(at % size, at / size).min(0.0) * 0.2 * wide).max(-12.0) - 0.15;
        } else if drains[at] <= 1.0 {
            lines[at] = 0.6;
        } else {
            lines[at] = -0.95 * eased(2.0, 5.0, drains[at].ln());
        }
    }
    (high, lines)
}

fn main() {
    let args: Vec<usize> = std::env::args().skip(1).filter_map(|arg| arg.parse().ok()).collect();
    let [seed, size] = args[..] else { panic!("island <seed> <points a side>") };
    let (high, lines) = island(size, seed as u64);
    let list = |numbers: Vec<i32>| numbers.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
    let high = list(high.iter().map(|x| (x * 256.0).round() as i32).collect());
    let lines = list(lines.iter().map(|x| (x * 127.0).round() as i32).collect());
    println!("{{\"high\": [{high}], \"lines\": [{lines}]}}");
}
