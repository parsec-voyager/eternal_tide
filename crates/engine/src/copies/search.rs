//! The search through what's near ([`Near`]) for the solid nearest a point ([`Near::nearest`]) or the first a line comes to
//! ([`Near::first`]): pieces opened in the order nothing in them can be nearer than, from a queue, until what's been found
//! is nearer than all that's left. Each opened piece gives its own solids and puts its copies in the queue.

use super::address::Name;
use super::near::{Near, Twig};
use super::rules::Rules;
use super::{M3, add, columns, dot, length, less, product, times, turned};
use crate::chart::V3;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// A piece this share of its distance in size (its ball's radius) or less isn't opened: its own solids stand for it, or in
/// a step its ball does. Twice this and it's open all the way.
const SMALL: f64 = 0.005;
/// The most pieces a search looks at: past it, it answers what's surely clear
const MOST: usize = 100_000;
/// The most steps in finding where a line meets one solid, each some ten digits' nearer but beside a graze
const MEETING: usize = 60;

/// Something to look at next, by how near it can be at the least
struct Due(f64, u32);

impl Ord for Due {
    fn cmp(&self, other: &Due) -> Ordering {
        // (a heap gives its largest first)
        other.0.total_cmp(&self.0).then(other.1.cmp(&self.1))
    }
}
impl PartialOrd for Due {
    fn partial_cmp(&self, other: &Due) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl PartialEq for Due {
    fn eq(&self, other: &Due) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Due {}

struct Queue<T> {
    due: BinaryHeap<Due>,
    all: Vec<T>,
}

impl<T: Copy> Queue<T> {
    fn new() -> Queue<T> {
        Queue { due: BinaryHeap::new(), all: Vec::new() }
    }

    fn add(&mut self, least: f64, item: T) {
        self.due.push(Due(least, self.all.len() as u32));
        self.all.push(item);
    }

    fn next(&mut self) -> Option<(f64, T)> {
        self.due.pop().map(|Due(least, k)| (least, self.all[k as usize]))
    }
}

/// The nearest solid as a search has it: how far (under 0 inside one), the way there, and whether the search came to its
/// limit (then it's a length that's surely clear)
#[derive(Clone, Copy, Debug)]
pub(super) struct Nearest {
    pub distance: f64,
    pub way: V3,
    pub limited: bool,
}

impl Nearest {
    fn take(&mut self, distance: f64, way: impl FnOnce() -> V3) {
        if distance < self.distance {
            (self.distance, self.way) = (distance, way());
        }
    }
}

/// A piece beside a point: the point in it, and how far it's held back
#[derive(Clone, Copy)]
struct Beside {
    name: Name,
    turn: M3,
    size: f64,
    x: V3,
    back: f64,
}

/// A line, and what counts as meeting something on it: within[0] + within[1] t of it, t along; a piece smaller than
/// finest[0] + finest[1] t counts as its ball
pub(super) struct Line {
    pub a: V3,
    pub way: V3,
    pub from: f64,
    pub to: f64,
    pub within: [f64; 2],
    pub finest: [f64; 2],
}

/// A piece a line goes by: the line's start and way in it
#[derive(Clone, Copy)]
struct Passed {
    name: Name,
    size: f64,
    x: V3,
    way: V3,
}

impl Near {
    /// The solid nearest the map point p of all that's in here. Eased: a piece's copies come in smoothly as it nears
    /// (measure()); else never further than it is (step()).
    pub fn nearest(&self, rules: &Rules, p: V3, finest: f64, eased: bool) -> Nearest {
        let by = less(p, self.eye);
        let mut best = Nearest { distance: f64::INFINITY, way: [1.0, 0.0, 0.0], limited: false };
        for limb in &self.limbs {
            let (away, out) = limb.away(by);
            best.take(away, || times(out, -1.0));
        }
        let mut queue = Queue::new();
        for twig in &self.twigs {
            let kind = &rules.kinds[twig.name.kind];
            let x = add(twig.x, times(turned(columns(&twig.turn), by), 1.0 / twig.size));
            let least = (length(less(x, kind.center)) - kind.radius) * twig.size;
            queue.add(least, Beside { name: twig.name, turn: twig.turn, size: twig.size, x, back: 0.0 });
        }
        while let Some((least, piece)) = queue.next() {
            if least >= best.distance {
                break;
            }
            let Beside { name, turn, size, x, back } = piece;
            let kind = &rules.kinds[name.kind];
            let to = less(kind.center, x);
            let (away, radius) = (length(to) * size, kind.radius * size);
            let limited = queue.all.len() > MOST;
            if limited || radius <= finest || (!eased && radius <= SMALL * away) {
                let way = || if away > 0.0 { turned(turn, times(to, size / away)) } else { [1.0, 0.0, 0.0] };
                best.take(least, way);
                if limited {
                    best.limited = true;
                    break;
                }
                continue;
            }
            for solid in &kind.solids {
                let (away, out) = solid.away(x);
                best.take(away * size + back, || turned(turn, times(out, -1.0)));
            }
            // How far it's open. What's in it is held back by the rest of its ball's width, so that by the time it's shut its
            // copies are all behind its own solids
            let open = if eased && !kind.solids.is_empty() { (radius / (SMALL * away) - 1.0).min(1.0) } else { 1.0 };
            if open <= 0.0 {
                continue;
            }
            let back = back + (1.0 - open) * 2.0 * radius;
            for (which, spot) in kind.spots.iter().enumerate() {
                let (picked, name) = name.copy(rules, &self.home, which);
                let (center, radius) = spot.balls[picked];
                let least = (length(less(x, center)) - radius) * size + back;
                if least < best.distance {
                    let (turn, x) = (product(&turn, &spot.turn), spot.inward_floats(x));
                    queue.add(least, Beside { name, turn, size: size * spot.scale, x, back });
                }
            }
        }
        best
    }

    /// How far along the line it first meets something (None: nothing in here, by its end), and whether the search came to
    /// its limit (then it's clear up to there)
    pub fn first(&self, rules: &Rules, line: &Line) -> (Option<f64>, bool) {
        let by = less(line.a, self.eye);
        let mut first = f64::INFINITY;
        for limb in &self.limbs {
            let met = line.meets(line.from, |t| {
                let (away, out) = limb.away(add(by, times(line.way, t)));
                (away, dot(out, line.way))
            });
            first = first.min(met.unwrap_or(f64::INFINITY));
        }
        let mut queue = Queue::new();
        for &Twig { name, turn, size, x } in &self.twigs {
            let kind = &rules.kinds[name.kind];
            let back = columns(&turn);
            let x = add(x, times(turned(back, by), 1.0 / size));
            let way = turned(back, line.way);
            if let Some(t) = line.enters(times(less(x, kind.center), size), way, kind.radius * size) {
                queue.add(t, Passed { name, size, x, way });
            }
        }
        while let Some((t, piece)) = queue.next() {
            if t >= first {
                break;
            }
            let Passed { name, size, x, way } = piece;
            let kind = &rules.kinds[name.kind];
            let limited = queue.all.len() > MOST;
            if limited || kind.radius * size <= line.finest[0] + line.finest[1] * t {
                return (Some(t), limited);
            }
            for solid in &kind.solids {
                let met = line.meets(t, |t| {
                    let (away, out) = solid.away(add(x, times(way, t / size)));
                    (away * size, dot(out, way))
                });
                first = first.min(met.unwrap_or(f64::INFINITY));
            }
            for (which, spot) in kind.spots.iter().enumerate() {
                let (picked, name) = name.copy(rules, &self.home, which);
                let (center, radius) = spot.balls[picked];
                let enters = line.enters(times(less(x, center), size), way, radius * size);
                if let Some(t) = enters.filter(|&t| t < first) {
                    let way = turned(columns(&spot.turn), way);
                    queue.add(t, Passed { name, size: size * spot.scale, x: spot.inward_floats(x), way });
                }
            }
        }
        (Some(first).filter(|first| first.is_finite()), false)
    }
}

impl Line {
    /// Where it comes within reach of a ball, w being from its center to the line's start
    fn enters(&self, w: V3, way: V3, radius: f64) -> Option<f64> {
        let w = add(w, times(way, self.from));
        let (radius, slope) = (radius + self.within[0] + self.within[1] * self.from, self.within[1]);
        let far = length(w);
        if far <= radius {
            return Some(self.from);
        }
        // |w + way t| = radius + slope t, its square's halves by the line's nearest point: no digits lost to a small ball
        let up = dot(w, way);
        let aside = less(w, times(way, up));
        let (lead, steep) = (radius - slope * up, 1.0 - slope * slope);
        let square = lead * lead - steep * dot(aside, aside);
        let toward = radius * slope - up;
        if !(toward > 0.0 && square >= 0.0) {
            return None;
        }
        let t = self.from + (far - radius) * (far + radius) / (toward + square.sqrt());
        (t <= self.to).then_some(t)
    }

    /// Where it comes within reach of a solid from t on, away(t) being how far that is there and how that changes along the
    /// line. A solid is convex, so it bends up from any tangent: Newton's steps come to the first such place from this side
    fn meets(&self, mut t: f64, away: impl Fn(f64) -> (f64, f64)) -> Option<f64> {
        for _ in 0..MEETING {
            let within = self.within[0] + self.within[1] * t;
            let (away, slope) = away(t);
            let (left, slope) = (away - within, slope - self.within[1]);
            if left <= 1e-9 * within {
                return Some(t);
            }
            if !(slope < 0.0) {
                return None;
            }
            let next = t - left / slope;
            if next > self.to {
                return None;
            }
            if next <= t {
                break;
            }
            t = next;
        }
        Some(t)
    }
}
