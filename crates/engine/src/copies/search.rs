//! The search through what's near ([`Near`]) for the solid nearest a point ([`Near::nearest`]) or the first a line
//! comes to ([`Near::first`]): pieces opened in the order nothing in them can be nearer than, from a queue, until
//! what's been found is nearer than all that's left. Each opened piece gives its own solids and puts its copies in the
//! queue.
//!
//! A solid is the wall about it, the same from inside: how far off it is is how far that is, and a line begun in one
//! comes to it where it leaves.

use super::address::Name;
use super::bend::Hollow;
use super::near::{Near, Twig};
use super::rules::Rules;
use super::{M3, add, columns, dot, length, less, product, times, turned};
use crate::chart::V3;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// A piece this share of its distance in size (its ball's radius) or less isn't opened: its own solids stand for it, or
/// in a step its ball does. Twice this and it's open all the way.
const SMALL: f64 = 0.005;
/// The most pieces a search looks at: past it, it answers what's surely clear
const MOST: usize = 100_000;
/// The most steps in finding where a line meets one solid: a handful, but where it all but grazes it
const MEETING: usize = 60;
/// The same for a bend, which a line may pass the near side of and meet farther on
const TRACING: usize = 5000;
/// A line this near a bend's wall, as a share of how thick it is there, and as far from where it meets it, sees it as a
/// flat one
const FLAT: f64 = 0.01;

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

/// The nearest solid as a search has it: how far its wall is, the way there, how big its piece is (its ball's radius),
/// and whether the search came to its limit (then it's a length that's surely clear)
#[derive(Clone, Copy, Debug)]
pub(super) struct Nearest {
    pub distance: f64,
    pub way: V3,
    pub piece: f64,
    pub limited: bool,
}

impl Nearest {
    fn take(&mut self, distance: f64, piece: f64, way: impl FnOnce() -> V3) {
        if distance < self.distance {
            (self.distance, self.way, self.piece) = (distance, way(), piece);
        }
    }

    /// A solid's wall, the point being so far out from it (under 0: in it), out being the way straight out; held back
    /// by so much
    fn wall(&mut self, away: f64, back: f64, piece: f64, out: impl FnOnce() -> V3) {
        self.take(away.abs() + back, piece, || times(out(), if away < 0.0 { 1.0 } else { -1.0 }));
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
/// finest counts as its ball; what's thinner than thin of how far it is from a isn't there (shown.rs's: it's not drawn)
pub(super) struct Line {
    pub a: V3,
    pub way: V3,
    pub from: f64,
    pub to: f64,
    pub within: [f64; 2],
    pub finest: f64,
    pub thin: f64,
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
        let mut best = Nearest { distance: f64::INFINITY, way: [1.0, 0.0, 0.0], piece: 0.0, limited: false };
        if self.crowded {
            return Nearest { distance: 0.0, piece: f64::INFINITY, limited: true, ..best };
        }
        for limb in &self.limbs {
            let (away, out) = limb.away(by);
            best.wall(away, 0.0, limb.piece, || out);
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
                best.take(least.max(0.0), radius, way);
                if limited {
                    best.limited = true;
                    break;
                }
                continue;
            }
            for solid in &kind.solids {
                let (away, out) = solid.away(x);
                best.wall(away * size, back, radius, || turned(turn, out));
            }
            // How far it's open. What's in it is held back by the rest of its ball's width, so that by the time it's
            // shut its copies are all behind its own solids
            let eased = eased && (!kind.solids.is_empty() || kind.whole.is_some());
            let open = if eased { (radius / (SMALL * away) - 1.0).min(1.0) } else { 1.0 };
            if kind.whole.is_some() && open < 1.0 {
                // (its ball stands for one that has no solids, and is held back in turn, as its copies come in)
                let away = least + open.max(0.0) * 2.0 * radius;
                best.take(away.max(0.0), radius, || turned(turn, times(to, 1.0 / length(to))));
            }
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

    /// How far off the wall is of the solids the eye is in, the nearest's (None: it's in none, but for those whose wall
    /// is over most away). None is nearer than least.
    pub fn holds(&self, rules: &Rules, least: f64, most: f64) -> Option<f64> {
        let mut wall = f64::INFINITY;
        let mut take = |away: f64| {
            if away < 0.0 && -away <= most {
                wall = wall.min(-away);
            }
        };
        self.limbs.iter().for_each(|limb| take(limb.away([0.0; 3]).0));
        let mut left: Vec<(Name, f64, V3)> = self.twigs.iter().map(|twig| (twig.name, twig.size, twig.x)).collect();
        let mut looked = 0;
        while let Some((name, size, x)) = left.pop().filter(|_| looked < MOST) {
            looked += 1;
            let kind = &rules.kinds[name.kind];
            // (what the eye is least deep in is that thick, and the ball about it)
            if !(length(less(x, kind.center)) <= kind.radius && kind.radius * size >= least) {
                continue;
            }
            kind.solids.iter().for_each(|solid| take(solid.away(x).0 * size));
            for (which, spot) in kind.spots.iter().enumerate() {
                let (_, name) = name.copy(rules, &self.home, which);
                left.push((name, size * spot.scale, spot.inward_floats(x)));
            }
        }
        Some(wall).filter(|wall| wall.is_finite())
    }

    /// How far along the line it first meets something (None: nothing in here, by its end), and whether the search came
    /// to its limit (then it's clear up to there)
    pub fn first(&self, rules: &Rules, line: &Line) -> (Option<f64>, bool) {
        if self.crowded {
            return (Some(line.from), true);
        }
        let by = less(line.a, self.eye);
        let mut first = f64::INFINITY;
        for limb in &self.limbs {
            if line.leaves_out(limb.wide(), 1.0, limb.away(by).0) {
                continue;
            }
            let away = |t: f64| {
                let (away, out) = limb.away(add(by, times(line.way, t)));
                (away, dot(out, line.way))
            };
            let met = match limb.hollow() {
                Some(hollow) => line.traces(line.from, hollow, away),
                None => line.meets(line.from, || limb.past(by), away),
            };
            first = first.min(met.unwrap_or(f64::INFINITY));
        }
        let mut queue = Queue::new();
        for &Twig { name, turn, size, x, .. } in &self.twigs {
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
            if limited || kind.radius * size <= line.finest {
                return (Some(t), limited);
            }
            if let Some(whole) = &kind.whole
                && line.thin > 0.0
                && whole.is_whole(size, length(x) * size, line.thin)
            {
                let met = whole.enters(x, way).map(|t| t * size).filter(|&t| t >= line.from && t <= line.to);
                first = first.min(met.unwrap_or(f64::INFINITY));
                continue;
            }
            for solid in &kind.solids {
                if line.leaves_out(solid.wide(), size, solid.away(x).0) {
                    continue;
                }
                let away = |t: f64| {
                    let (away, out) = solid.away(add(x, times(way, t / size)));
                    (away * size, dot(out, way))
                };
                let met = match solid.hollow() {
                    Some(hollow) => line.traces(t, hollow.times(size), away),
                    None => line.meets(t, || size * solid.past(x), away),
                };
                first = first.min(met.unwrap_or(f64::INFINITY));
            }
            for (which, spot) in kind.spots.iter().enumerate() {
                let (picked, name) = name.copy(rules, &self.home, which);
                let (center, radius) = spot.balls[picked];
                let thickest = rules.kinds[name.kind].thickest * spot.scale;
                // (what's of a kind with a whole shape is there as far down as that's seen into)
                if kind.whole.is_none() && line.leaves_out(thickest, size, length(less(x, center)) - radius) {
                    continue;
                }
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
    /// Whether a solid of a piece half so wide (or all of a ball, none of it wider) is too thin to be there, the line's
    /// start being so far from it, in units of size
    fn leaves_out(&self, wide: f64, size: f64, far: f64) -> bool {
        self.thin > 0.0 && 2.0 * wide * size < self.thin * far * size
    }

    /// Where it comes within reach of a ball, w being from its center to the line's start
    fn enters(&self, w: V3, way: V3, radius: f64) -> Option<f64> {
        let w = add(w, times(way, self.from));
        let (radius, slope) = (radius + self.within[0] + self.within[1] * self.from, self.within[1]);
        let far = length(w);
        if far <= radius {
            return Some(self.from);
        }
        // |w + way t| = radius + slope t, its square's halves by the line's nearest point: no digits lost to a small
        // ball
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

    /// Where it comes within reach of a solid's wall from t on, away(t) being how far out from it the line is there and
    /// how that changes along it, past() how far along none of the solid is left. It's a convex one, so it bends up
    /// from any tangent: Newton's steps come to the first such place from this side
    fn meets(&self, mut t: f64, past: impl Fn() -> f64, away: impl Fn(f64) -> (f64, f64)) -> Option<f64> {
        if away(t).0 < -(self.within[0] + self.within[1] * t) {
            // (a line not begun in it is in it by rounding alone, where it comes to the ball about its piece)
            return if away(0.0).0 < 0.0 { self.leaves(t, past(), away) } else { Some(t) };
        }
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

    /// Where a line that's in a solid at from comes within reach of its wall, by the place past which none of it is
    /// left: from there back, by Newton's steps again, which on that side come to the last such place, and it's the
    /// only one
    fn leaves(&self, from: f64, past: f64, away: impl Fn(f64) -> (f64, f64)) -> Option<f64> {
        // (a hair more, for its own rounding)
        let mut t = (1.000_001 * past).min(self.to);
        for step in 0..MEETING {
            let (away, slope) = away(t);
            let (left, slope) = (away + self.within[0] + self.within[1] * t, slope + self.within[1]);
            if step == 0 && left < 0.0 {
                return None;
            }
            let next = (t - left / slope).max(from);
            if !(next < t) {
                break;
            }
            t = next;
        }
        Some(t)
    }

    /// The same for a solid that isn't convex, a bend: no wall is nearer than it's told, so as far on as that is clear,
    /// again and again, and the last of the way by Newton's steps. Low over a big one that would be for ever (a level
    /// ray met it there, till 2 January 2027): near its wall as far as one as hollow as it is anywhere wouldn't be met
    fn traces(&self, mut t: f64, hollow: Hollow, away: impl Fn(f64) -> (f64, f64)) -> Option<f64> {
        let thick = hollow.thick;
        let within = |t: f64| self.within[0] + self.within[1] * t;
        // (from in it, as leaves(): to where it comes within reach of the wall. One that isn't begun in it is in it by
        // rounding alone: meets())
        let inside = away(t).0 < -within(t);
        if inside && !(away(0.0).0 < 0.0) {
            return Some(t);
        }
        let left = |t: f64| {
            let (away, slope) = away(t);
            let way = if inside { -1.0 } else { 1.0 };
            (way * away - within(t), way * slope - self.within[1])
        };
        let round = if inside { hollow.inside } else { hollow.outside };
        let further = |t: f64, clear: f64, slope: f64| {
            let (next, room) = (clear / (1.0 + self.within[1]), 0.25 * round);
            if clear + within(t) < room && within(t + room) < room {
                // (how far off it is bends down from its slope by 2 over that radius at the most, up to half as far off)
                let root = (slope * slope + 4.0 * clear / round).sqrt();
                let on = if slope > 0.0 { 0.5 * round * (root + slope) } else { 2.0 * clear / (root - slope) };
                return next.max(on.min(room));
            }
            next
        };
        for _ in 0..TRACING {
            let (clear, slope) = left(t);
            if clear <= 1e-9 * within(t) {
                return Some(t);
            }
            let ahead = -clear / slope;
            if slope < 0.0 && clear < FLAT * thick && ahead < FLAT * thick {
                let mut met = t + ahead;
                for _ in 0..MEETING {
                    let (clear, slope) = left(met);
                    let next = met - clear / slope;
                    if !(slope < 0.0 && (next - t).abs() < 2.0 * FLAT * thick) || next == met {
                        break;
                    }
                    met = next;
                }
                // (one that only comes near it there goes on past it)
                if left(met).0 <= 1e-9 * within(met) + 1e-13 * thick {
                    return (met <= self.to).then_some(met.max(t));
                }
            }
            let next = t + further(t, clear, slope);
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
