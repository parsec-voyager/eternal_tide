//! Long steps along a ray for the lists that fold at a box, turn a ball inside out, scale and add the point
//! ([`steps::Cube`]: the Mandelbox).
//!
//! Stepping by the ball that's clear about its point, a ray along a wall creeps: of a close view's (25 December 2026) one
//! in seven took over 64 steps, and a GPU's rays wait for each other. But a box fold mirrors, a ball fold leaves a point,
//! scales it or turns the ball inside out, and each of these takes a circle's arc to an arc (a line's one too). So up to
//! the first place where a ray's orbit crosses a crease (a face of the box, a rim of the ball), what a round makes of the
//! whole ray is an arc: s further on it's at
//!
//! ```text
//! at + s (2 speed - s bow) / (1 - 2 lean s + turn s^2)
//! ```
//!
//! and one that's so far out of the orbits' cube tells how far the fractal is ([`steps::CAREFUL`]). Where the ray comes
//! too near the cube, or to the next crease, is a square root away: that's how far on it goes in one step. The rays of
//! that view took 1.7 steps instead of 13.9.
//!
//! Such a step is dear, though, and looking far past edge after edge of the fractal a ray needs as many of them as it has
//! creases to cross: there its rays go by balls ([`Tried`]).
//!
//! The shader's own is march_arcs.gdshaderinc, the same line by line.

use super::steps::{self, CAREFUL, CLEAR, Cube, MOST_AFTER, awake, place_of};
use super::{Real, SHELL_STEP, dot, length, plus, real3, shell_of};
use crate::chart::V3;
use crate::surface::{self, FINE, MOST_STEPS, TOUCH};

/// How many of the finest things told apart the creases of a round must be away for the ray's next step to go on from it,
/// not from its first round
const KEPT: f64 = 32.0;
/// How far past the nearest crease a step ends, of the finest thing told apart: it may not, further than it's clear
const OVER: f64 = 0.5;
/// The point itself, added each round, moves along a line as the ray goes on, and an arc and a line's sum is an arc but for a
/// part that grows with the cube of how far that is. In a view so wide that it counts, a view unit being more than DRIFTS
/// of how far one has been stretched before the first round, a round's arc holds no further than where that's MISSED of
/// what the ray is kept clear by.
const DRIFTS: f64 = 1.0e-5;
const MISSED: f64 = 0.2;
/// What a round's numbers may be off by, as float32
const ROUNDED: f64 = 4.0e-6;

/// What a round makes of a ray from its point far along it on
#[derive(Clone, Copy, Debug)]
pub struct Along<T> {
    far: T,
    round: usize,
    /// The point's own (its offset from the camera's orbit, for as long as that lasts), and the arc from there
    at: [T; 3],
    speed: [T; 3],
    bow: [T; 3],
    lean: T,
    turn: T,
    /// How far a view unit has been stretched at most
    stretched: T,
    /// One over how far on the nearest crease is that any round so far folds at
    near: T,
}

/// How clear of the fractal a ray is from a point on
#[derive(Clone, Copy, Debug)]
pub struct Clear<T> {
    /// How far off it is there, as good as told (0: nearer than the finest thing told apart)
    pub off: T,
    /// How far it surely is: no further than the orbit's end being just out of the cube tells, since how much a round
    /// stretches is another matter past its creases, and more on the side its arcs bend to. (By all of off 1 ray in 2,000
    /// slipped past an edge, by this 1 in 30,000; stepping by balls it was 1 in 5,000, 25 December 2026.)
    pub ball: T,
    /// How far on along the ray none of it is within what's kept clear, as far as that can be told in one go
    pub on: T,
}

/// Where a round folds: the numbers its box does and that one's faces, what they're folded to, the square its ball goes by
/// and that one's rims (all but folded by their distance from anything near)
struct Folds<T> {
    at: [T; 3],
    low: [T; 3],
    high: [T; 3],
    to: [T; 3],
    square: T,
    inner: T,
    outer: T,
}

impl<T: Real> Along<T> {
    /// One over how far on a number that changes at this speed, with this bow, crosses the crease ahead of it, gap away
    /// (both the way it's going); if it never does, one over where it's back, as far as it surely stays this side of the
    /// one behind (or under 0)
    fn crossing(&self, speed: T, bow: T, gap: T) -> T {
        let b = speed + gap * self.lean;
        let d = b * b - gap * (bow + gap * self.turn);
        let (up, down) = if d < T::of(0.0) || gap < T::of(0.0) { (bow, speed + speed) } else { (b + d.sqrt(), gap) };
        up.over(down.most(T::of(1e-30)))
    }

    /// The crease ahead of a number between low and high, or outside them, that changes at this speed
    fn ahead(&mut self, at: T, low: T, high: T, speed: T, bow: T) {
        let one = if speed < T::of(0.0) {
            self.crossing(-speed, -bow, at - if at > high { high } else { low })
        } else {
            self.crossing(speed, bow, if at < low { low } else { high } - at)
        };
        self.near = one.most(self.near);
    }

    /// A round further, but for its point: the folds, by how much it stretches there, and half what the point adds each
    /// unit along the ray
    fn fold(&mut self, cube: &Cube, folds: &Folds<T>, by: T, down: [T; 3]) {
        for k in 0..3 {
            let (at, low, high) = (folds.at[k], folds.low[k], folds.high[k]);
            self.ahead(at, low, high, self.speed[k], self.bow[k]);
            if at < low || at > high {
                (self.speed[k], self.bow[k]) = (-self.speed[k], -self.bow[k]);
            }
        }
        let mut lean = T::of(2.0) * dot(folds.to, self.speed);
        let mut turn = T::of(4.0) * dot(self.speed, self.speed) - T::of(2.0) * dot(folds.to, self.bow);
        self.ahead(folds.square, folds.inner, folds.outer, lean, -turn);
        // (between the ball's rims it turns inside out: over the square)
        let within = folds.square > folds.inner && folds.square < folds.outer;
        let over = if within { by * T::of(1.0 / (cube.by.abs() * cube.outer)) } else { T::of(0.0) };
        (lean, turn) = (lean * over, turn * over);
        let grown = by * T::of(cube.by.signum());
        self.lean = self.lean - lean;
        self.turn = self.turn + turn;
        let bent = T::of(4.0) * self.lean;
        for k in 0..3 {
            self.speed[k] = grown * (self.speed[k] - lean * folds.to[k]) + down[k];
            self.bow[k] = grown * (self.bow[k] + turn * folds.to[k]) + bent * down[k];
        }
    }

    /// The same round from s further along the ray on, short of its nearest crease
    fn further(mut self, s: T) -> Along<T> {
        let one = T::of(1.0);
        let over = one.over(one + s * (s * self.turn - T::of(2.0) * self.lean));
        self.lean = (self.lean - s * self.turn) * over;
        self.turn = self.turn * over;
        for k in 0..3 {
            let moved = s * over * (T::of(2.0) * self.speed[k] - s * self.bow[k]);
            self.speed[k] = over * (self.speed[k] - s * self.bow[k]) + self.lean * moved;
            self.bow[k] = over * self.bow[k] + self.turn * moved;
            self.at[k] = self.at[k] + moved;
        }
        self.near = self.near.over(one - s * self.near);
        self.far = self.far + s;
        self
    }
}

impl steps::View {
    /// The first round of the ray from the view point p on: where its ball ends or a cut is, others start
    fn begun<T: Real>(&self, cube: &Cube, p: [T; 3], way: [T; 3], far: T) -> Along<T> {
        let away = length(p.map(T::float));
        let shell = shell_of(self.radius, away);
        let ball = self.radius / SHELL_STEP.powi(shell as i32);
        // (never as far as the crease that isn't there)
        let mut near = T::of(1.0 / if shell > 0 { (ball - away).max(1e-30) } else { self.radius });
        let (start, at) = self.starting(self.shells[shell_of(self.radius, length(p.map(T::float)))], p, |cut, over| {
            let speed = dot(real3([cut[0], cut[1], cut[2]]), way);
            near = (-speed).over(if over == T::of(0.0) { T::of(1e-30) } else { over }).most(near);
        });
        let speed = start.turn.map(|row| T::of(0.5) * dot(real3([row[0], row[1], row[2]]), way));
        // (what's out of the cube is so by as much less as that moves with the point)
        let (none, stretched) = (T::of(0.0), T::of(start.stretch + cube.share.abs() * self.unit));
        Along {
            far,
            round: start.round,
            at: place_of(at),
            speed,
            bow: [none; 3],
            lean: none,
            turn: none,
            stretched,
            near,
        }
    }

    /// Where a ray's next round folds, by its point (o's, the ray's own place c), and by how much it stretches there; made:
    /// that point's numbers
    fn folds<T: Real>(&self, cube: &Cube, o: &Along<T>, c: [T; 3], made: &mut Vec<T>) -> (Folds<T>, T) {
        let formula = &self.formula;
        let Some(round) = self.orbit.get(o.round) else {
            formula.math.plainly(awake(o.at), c, made);
            let folds = Folds {
                at: o.at,
                low: [T::of(-cube.side); 3],
                high: [T::of(cube.side); 3],
                to: cube.folded.map(|n| made[n]),
                square: made[cube.held[3]],
                inner: T::of(cube.inner),
                outer: T::of(cube.outer),
            };
            return (folds, made[formula.stretch]);
        };
        formula.math.apart(round, awake(o.at), c, made);
        let clamp = |k: usize, wide: f64| real3::<T>(round.clamp(cube.clamps[k], wide));
        let faces = [0, 1, 2].map(|k| clamp(k, 2.0 * cube.side));
        let rims = clamp(3, cube.outer - cube.inner);
        let folds = Folds {
            at: [0, 1, 2].map(|k| made[cube.held[k]] + faces[k][0]),
            low: faces.map(|f| f[1]),
            high: faces.map(|f| f[2]),
            to: cube.folded.map(|n| T::of(round.at[n]) + made[n]),
            square: made[cube.held[3]] + rims[0],
            inner: rims[1],
            outer: rims[2],
        };
        (folds, T::of(round.at[formula.stretch]) + made[formula.stretch])
    }

    /// How clear of the fractal a ray is from its point far along it on, told down to finest, need of the way gone being
    /// kept clear. kept: the round the last call's ray may go on from
    pub fn clear_along<T: Real>(
        &self,
        cube: &Cube,
        [from, way]: [[T; 3]; 2],
        [far, need, finest]: [T; 3],
        kept: &mut Option<Along<T>>,
    ) -> Clear<T> {
        let formula = &self.formula;
        let (none, one) = (T::of(0.0), T::of(1.0));
        let p = plus(from, way.map(|x| x * far));
        let mut o = match kept {
            Some(kept) if (far - kept.far) * kept.near < one => kept.further(far - kept.far),
            _ => self.begun(cube, p, way, far),
        };
        let unit = T::of(self.unit);
        let own = p.map(|x| x * unit);
        let c = plus(real3(self.at), own);
        let down = way.map(|x| x * unit * T::of(0.5));
        let kept_to = one.over(T::of(KEPT) * finest);
        let drifts = unit > T::of(DRIFTS) * o.stretched;
        let mut near = T::of(1e30);
        let mut made = Vec::with_capacity(formula.math.ops.len());
        for _ in 0..self.orbit.len() + MOST_AFTER {
            // (by its offset from the camera's orbit while that's finer than a float of its own)
            let mut z = o.at;
            if let Some(round) = self.orbit.get(o.round) {
                z = plus(real3([round.at[0], round.at[1], round.at[2]]), o.at);
                if o.round + 1 == self.orbit.len() || o.stretched * finest > T::of(formula.plain) {
                    (o.at, o.round) = (z, self.orbit.len());
                }
            }
            if o.near < kept_to {
                *kept = Some(o);
            }
            // Out of the cube, by the number that's furthest out: all the way on where it's so by keep times how far the ray
            // is, and as many times more as it's stretched more there (1 over the arc's own divisor), the ray is clear
            let past = cube.past(z, c);
            if past > none {
                let off: [T; 3] = [0, 1, 2].map(|k| z[k] - T::of(cube.share) * c[k]);
                let k = (0..3).find(|&k| off[k].abs() - T::of(cube.half) == past).unwrap_or(0);
                let sign = if off[k] < none { -one } else { one };
                let keep = need * o.stretched * T::of(1.0 / CAREFUL);
                let room = past - keep * far - T::of(ROUNDED);
                if room > none {
                    // (the cube moves with the point: a part of s cubed, taken as if it were as far as the nearest crease)
                    let drift = sign * T::of(2.0 * cube.share) * down[k];
                    let speed = sign * o.speed[k] - T::of(0.5) * (keep + drift) - past * o.lean;
                    let bow = sign * o.bow[k] - past * o.turn - T::of(2.0) * o.lean * drift
                        + (o.turn * drift.most(none)).over(o.near);
                    let d = speed * speed + room * bow;
                    let end = if d < none { none } else { (d.sqrt() - speed).over(room) };
                    near = near.least(end.most(o.near));
                }
                if past > T::of(CLEAR) {
                    let stretched = o.stretched + T::of(CLEAR) * o.turn.sqrt();
                    return Clear {
                        off: T::of(CAREFUL) * past.over(o.stretched),
                        ball: T::of(CAREFUL * CLEAR).over(stretched),
                        on: one.over(near),
                    };
                }
            }
            if o.stretched * finest > T::of(formula.told) {
                break;
            }
            let (folds, by) = self.folds(cube, &o, if o.round < self.orbit.len() { own } else { c }, &mut made);
            o.fold(cube, &folds, by, down);
            o.at = place_of(formula.out).map(|node| made[node]);
            o.stretched = o.stretched * by + unit;
            if drifts {
                let by = (unit * o.turn).over(o.stretched * T::of(MISSED) * need * far);
                o.near = o.near.most(T::of(by.float().max(0.0).cbrt()));
            }
            o.round += (o.round < self.orbit.len()) as usize;
        }
        Clear { off: none, ball: none, on: one.over(near) }
    }

    /// Where a ray meets the fractal ([`crate::surface::Surface::meets`]), as the shader finds it by these steps alone, and
    /// in how many
    pub(super) fn met_by(&self, cube: &Cube, from: V3, way: V3, pixel: f64, most: f64) -> (Option<f64>, usize) {
        let pixel = self.formula.nearer() * pixel;
        let (mut far, mut kept) = (0.0, None);
        for step in 1..=MOST_STEPS {
            let finest = pixel * far;
            let clear = self.clear_along(cube, [from, way], [far, TOUCH * pixel, FINE * finest], &mut kept);
            if clear.off < TOUCH * finest {
                return (Some(far), step);
            }
            // (just over a crease)
            far += clear.ball.max(clear.on + OVER * clear.off.min(finest));
            if far > most {
                return (None, step);
            }
        }
        (Some(far), MOST_STEPS)
    }
}

/// How many steps a ray takes by balls in a view where they're the cheaper, if its shader holds both sorts
/// ([`super::shader::Sort::Either`]), before it goes on by arcs
pub const SHORT: usize = 64;
/// The most it takes by balls alone: the shaders' own MOST_STEPS (march_head.gdshaderinc)
const MOST: usize = 160;
/// A view's rays go by arcs once those take the second of these times fewer steps, till they take the first again. (Over 63
/// views, 46 of them from random dives, 1 January 2027, that came to 1 to 2% over the cheaper of the two each time by the
/// Mac's compiler and the headset's, whether what a shader by arcs holds makes each of its instructions a third dearer or
/// not at all.)
const FEWER: [f64; 2] = [3.2, 3.8];
/// How many rays tell, and from how many on
const TRIED: usize = 64;
const FIRST: usize = 8;

/// Whether a view's rays had better go by arcs alone. A step by arcs takes a GPU some three to five times as long as one
/// by the ball (1 January 2027, by the compilers for the Mac's and the headset's: docs/research.md): close to the fractal
/// it saves more than that, where the rays pass edge after edge of it, it doesn't, and a view is mostly the one or the
/// other. So one of its rays a frame is tried both ways.
#[derive(Clone, Debug, Default)]
pub struct Tried {
    /// How many so far, and the last TRIED ones' steps by balls and by arcs
    count: usize,
    steps: Vec<[usize; 2]>,
    arcs: bool,
}

impl Tried {
    /// Where in the view the frame's ray goes, across and down it (0 to 1): the same TRIED places over and over, spread
    /// evenly, so a view that holds still is told the same by each round of them
    pub fn place(&self) -> [f64; 2] {
        // (by the plastic number: M. Roberts, "The Unreasonable Effectiveness of Quasirandom Sequences", 2018)
        [0.754_877_666_246_692_7, 0.569_840_290_998_053_2].map(|x| (self.count % TRIED) as f64 * x % 1.0)
    }

    /// A frame's ray tried, from the view's camera along way, a pixel being so many radians, as far as reach
    pub fn frame(&mut self, view: &super::View, way: V3, pixel: f64, reach: f64) {
        let super::View::Steps(steps) = view else { return };
        let Some(cube) = &steps.formula.cube else { return };
        let balls = surface::met_in(view, [0.0; 3], way, pixel, reach, MOST).1;
        let took = [balls, steps.met_by(cube, [0.0; 3], way, pixel, reach).1];
        match self.steps.get_mut(self.count % TRIED) {
            Some(old) => *old = took,
            None => self.steps.push(took),
        }
        self.count += 1;
        let [balls, arcs] = [0, 1].map(|k| self.steps.iter().map(|took| took[k]).sum::<usize>() as f64);
        self.arcs = self.count >= FIRST && balls > FEWER[!self.arcs as usize] * arcs;
    }

    /// Whether the view's rays had better go by arcs
    pub fn arcs(&self) -> bool {
        self.arcs
    }
}
