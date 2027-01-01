//! Caves in the walls of caves: a smooth wave of space ([`wave`], the gyroid's) at every size, each a whole number of
//! times smaller than the last, and of a ball of it all only what every one of them leaves. A wave's two mazes of
//! caves, which never meet, are where it's far over nothing and far under it ([`Waves::wall`]); the next one's caves
//! are cut into the walls between, and so on without end, as the Menger sponge's holes are. So the whole's a fixed set
//! of points: a smaller cave is there all along, and only too small to see from afar.
//!
//! Where two sizes of cave meet the rim between them is round, by the smaller one's size ([`Waves::soft`]; the smooth
//! maximum is I. Quilez's quadratic one, as published).
//!
//! The gyroid is A. Schoen's (1970), here as sin x cos y + sin y cos z + sin z cos x, its usual stand-in. The sine in
//! it is three halves of a turn's quarter less half its cube ([`sine`]): as smooth to look at, and a whole number's
//! arithmetic makes it exactly. That's what a dive needs: a wall a thousand decades bigger than the view is as far off
//! as the difference of two numbers alike in their first thousand digits.
//!
//! A ball of the view ([`Ball`]) has the caves far bigger than itself as one curved wall, worked out about the camera
//! to the last digit that counts, and then goes through the smaller ones by where the camera is in each
//! ([`View::phases`]).

use super::curve::Curve;
use super::{Place, Real, SHELL_STEP, SHELLS, Wide, dot, length, shell_of};
use crate::chart::V3;
use crate::mandelbrot::{float_parts, shifted, to_float};
use dashu::base::{SquareRoot, UnsignedAbs};
use dashu::integer::IBig;
use std::sync::Arc;

/// The caves of a wave: a quarter of the biggest one's period is 1 long
#[derive(Clone, Debug, PartialEq)]
pub struct Waves {
    /// How many times smaller each size of cave is than the last
    pub ratio: i64,
    /// A wall is where the wave is within this of nothing (under [`MOST`]: the more, the thicker the walls)
    pub wall: f64,
    /// The rim of a smaller cave is round by this share of a quarter of its period
    pub soft: f64,
    /// How far from the middle it all goes
    pub within: f64,
    /// A wave's most slope where there's no wall: its value over it is no more than the distance to one
    slope: f64,
    /// What that comes to at the least where rims are round
    sure: f64,
}

/// The most a wave comes to
pub const MOST: f64 = 1.4177;
/// A wave's most curvature (where it's some way over nothing)
const CURVED: f64 = 4.6;
/// A size of cave counts as far bigger than a ball whose radius is under this share of a quarter of its period; but
/// under the other, where the ball has a line across it that a wall's curve breaks at, a rim's edge
const FAR_BIGGER: f64 = 2.0e-3;
const FAR_BIGGER_BROKEN: f64 = 2.0e-5;
/// No wall's value, nor how far apart two are, changes by more than so many times the way gone
const CHANGING: f64 = 3.0;
/// The most sizes of cave a view keeps
pub const MOST_SIZES: usize = 24;
/// A size of cave this many times smaller than the smallest ball is too small for anything to ask about
const TOO_SMALL: f64 = 1.0e6;

/// The sine's stand-in, of a number of quarter periods, its slope and how that bends
pub fn sine(quarters: f64) -> [f64; 3] {
    let at = (quarters + 1.0).rem_euclid(4.0);
    let (up, along) = if at < 2.0 { (1.0, at - 1.0) } else { (-1.0, 3.0 - at) };
    [0.5 * along * (3.0 - along * along), up * 1.5 * (1.0 - along * along), -3.0 * along]
}

/// The same in fixed point, of a number of them from 0 to 4
fn sine_exactly(quarters: &IBig, bits: usize) -> IBig {
    let one = IBig::ONE << bits;
    let at = quarters + &one;
    let at = if at >= (IBig::ONE << (bits + 2)) { at - (IBig::ONE << (bits + 2)) } else { at };
    let along = if at < (IBig::ONE << (bits + 1)) { at - &one } else { &one * IBig::from(3) - at };
    let left = &one * IBig::from(3) - (IBig::from(along.sqr()) >> bits);
    (along * left) >> (bits + 1)
}

/// The gyroid's wave made of its three numbers' sines and cosines
fn joined<T: Real>(s: [T; 3], c: [T; 3]) -> T {
    s[0] * c[1] + s[1] * c[2] + s[2] * c[0]
}

/// The wave at a point, in quarter periods, and its slopes
pub fn wave(p: V3) -> (f64, V3) {
    let (s, c) = (p.map(sine), p.map(|x| sine(x + 1.0)));
    let value = joined(s.map(|x| x[0]), c.map(|x| x[0]));
    (value, std::array::from_fn(|k| s[k][1] * c[(k + 1) % 3][0] + s[(k + 2) % 3][0] * c[k][1]))
}

/// The greater of two numbers, rounded where they're within soft of each other; and the second's share in it
fn rounded<T: Real>(a: T, b: T, soft: T) -> (T, T) {
    let (one, half) = (T::of(1.0), T::of(0.5));
    let share = (half + half * (b - a).over(soft)).most(T::of(0.0)).least(one);
    let less = share.least(one - share);
    (a.most(b) + soft * less * less, share)
}

impl Waves {
    pub fn new(ratio: i64, wall: f64, soft: f64, within: f64) -> Result<Waves, String> {
        if !((4..=64).contains(&ratio) && (0.2..1.35).contains(&wall) && (0.05..=1.0).contains(&soft) && within > 0.0) {
            return Err(format!("waves {ratio} times smaller each, walls {wall}, rims {soft}, within {within}"));
        }
        // The wave's most slope wherever it's at least so much, by its values over a period
        const SIDE: usize = 64;
        const KINDS: usize = 64;
        let mut steepest = [0.0f64; KINDS];
        for k in 0..SIDE * SIDE * SIDE {
            let (value, slope) =
                wave([k / SIDE / SIDE, k / SIDE % SIDE, k % SIDE].map(|i| i as f64 * 4.0 / SIDE as f64));
            let kind = (value.abs() / MOST * KINDS as f64) as usize;
            steepest[kind.min(KINDS - 1)] = steepest[kind.min(KINDS - 1)].max(length(slope));
        }
        let steepest = |value: f64| {
            let from = (value.max(0.0) / MOST * KINDS as f64) as usize;
            1.01 * steepest[from.min(KINDS - 1)..].iter().fold(0.0f64, |most, x| most.max(*x))
        };
        let slope = steepest(wall);
        // (a rim's slope is its two walls', shared; the smaller cave's own is the steeper the deeper in its wall that
        // is, and the bigger wall may be a rim itself, of a rim)
        let rim = |bigger: f64| {
            (0..=32).map(|k| k as f64 / 32.0).fold(1.0f64, |most, share| {
                let deep = (1.0 - share) * (1.0 - share) * soft * slope;
                most.max((1.0 - share) * bigger + share * steepest(wall - deep) / slope)
            })
        };
        let most = rim(rim(1.0));
        Ok(Waves { ratio, wall, soft, within, slope, sure: 1.0 / most })
    }

    /// What a shader needs of it: its wall, what makes a wave's value a distance, the rims, and how sure that is
    pub fn numbers(&self) -> [f64; 4] {
        [self.wall, 1.0 / self.slope, self.soft, self.sure]
    }

    /// How far over its wall the wave is at a point, as a distance in quarter periods, and which of its mazes that's in
    fn over(&self, p: V3) -> (f64, V3, usize) {
        let (value, slope) = wave(p);
        let side = if value < 0.0 { -1.0 } else { 1.0 };
        ((value.abs() - self.wall) / self.slope, slope.map(|x| x * side / self.slope), (value < 0.0) as usize)
    }

    /// The same by its value and how it curves about the camera, in whole numbers and floats: p the camera's place,
    /// from 0 to 4
    fn curved(&self, p: &[IBig; 3], bits: i64) -> (IBig, Curve, usize) {
        let places = bits as usize;
        let one = IBig::ONE << places;
        let sines = p.each_ref().map(|x| sine_exactly(x, places));
        let cosines = p.each_ref().map(|x| sine_exactly(&wrapped(&(x + &one), places), places));
        let value = (&sines[0] * &cosines[1] + &sines[1] * &cosines[2] + &sines[2] * &cosines[0]) >> places;
        let under = value < IBig::ZERO;
        let value = IBig::from(value.unsigned_abs()) - fixed(self.wall, bits);
        let value = (value * fixed(1.0 / self.slope, bits)) >> places;
        let near = p.each_ref().map(|x| to_float(x, bits));
        let bent = |more: f64| -> [Curve; 3] {
            std::array::from_fn(|k| {
                let [at, slope, bend] = sine(near[k] + more);
                let mut by = [0.0; 9];
                by[k] = 1.0;
                Curve { at: 0.0, by }.through(at, slope, bend)
            })
        };
        let scale = if under { -1.0 } else { 1.0 } / self.slope;
        let mut curve = Curve::of(scale) * joined(bent(0.0), bent(1.0));
        curve.at = to_float(&value, bits);
        (value, curve, under as usize)
    }
}

fn fixed(x: f64, bits: i64) -> IBig {
    let (mantissa, power) = float_parts(x);
    shifted(&mantissa, power + bits)
}

/// A number of quarter periods, from 0 to 4
fn wrapped(x: &IBig, bits: usize) -> IBig {
    x - ((x >> (bits + 2)) << (bits + 2))
}

/// A view's ball: the caves far bigger than it as one wall
#[derive(Clone, Debug)]
pub struct Ball {
    pub radius: f64,
    /// How far over the wall a view point near the camera is, and the wall's color: its shares of the palette's four
    pub wall: Curve,
    pub color: [f64; 4],
    /// The first size of cave it goes through one by one, of those the view keeps
    pub first: usize,
}

/// The caves about a camera, in the view's units
#[derive(Clone, Debug)]
pub struct View {
    pub waves: Arc<Waves>,
    pub balls: Vec<Ball>,
    /// The sizes of cave it keeps, the biggest first: where the camera is in each (quarter periods, from -1 to 3),
    /// which size the first is, and how many of its quarter periods a view unit is
    pub phases: Vec<V3>,
    pub size: i64,
    pub scale: f64,
    /// The first is the biggest there is: where the camera is from the middle of it all, in quarter periods
    pub top: Option<V3>,
}

/// The color of a cave's wall: its maze's, of four that go round with the sizes
fn colored(size: i64, maze: usize) -> [f64; 4] {
    let which = (2 * size + maze as i64).rem_euclid(4) as usize;
    std::array::from_fn(|k| (k == which) as usize as f64)
}

/// The color of the outermost wall: all four
const OUTSIDE: [f64; 4] = [0.25; 4];

fn mixed(a: [f64; 4], b: [f64; 4], share: f64) -> [f64; 4] {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * share)
}

impl View {
    /// The caves about the map point eye, a view unit being size map units, as far as reach view units
    pub fn new(waves: &Arc<Waves>, place: &Place, eye: V3, size: f64, reach: f64) -> View {
        let (bits, places) = (place.bits, place.bits as usize);
        let mut p = place.at(eye);
        let mut scale = place.unit.times(size);
        let middle: V3 = std::array::from_fn(|k| to_float(&p[k], bits));
        // The ball it's all in: how far over its wall the camera is, kept in whole numbers from size to size
        let square = p.iter().fold(IBig::ZERO, |sum, x| sum + IBig::from(x.sqr()));
        let mut over = IBig::from(square.unsigned_abs().sqrt()) - fixed(waves.within, bits);
        let far = length(middle).max(1e-9);
        let out = middle.map(|x| x / far);
        let mut wall = Curve { at: to_float(&over, bits), by: [0.0; 9] };
        for (k, (a, b)) in super::curve::PAIRS.into_iter().enumerate() {
            let same = if a == b { 0.5 } else { 0.0 };
            wall.by[3 + k] = (same - if a == b { 0.5 } else { 1.0 } * out[a] * out[b]) / far;
        }
        wall.by[..3].copy_from_slice(&out);
        let mut color = OUTSIDE;
        let radii: Vec<f64> = (0..SHELLS).map(|k| reach / SHELL_STEP.powi(k as i32)).collect();
        let (mut balls, mut phases): (Vec<Ball>, Vec<V3>) = (Vec::new(), Vec::new());
        let (mut first, mut first_scale) = (0, 0.0);
        let ratio = IBig::from(waves.ratio);
        let soft = fixed(waves.soft, bits);
        for n in 0.. {
            let now = scale.float();
            p = p.each_ref().map(|x| wrapped(x, places));
            // This size's caves, and how they join the wall of all before it
            let joining = (balls.len() < SHELLS).then(|| {
                let (own, curve, maze) = waves.curved(&p, bits);
                let apart = to_float(&(&own - &over), bits) / waves.soft;
                (own, curve, maze, apart)
            });
            while balls.len() < SHELLS {
                let across = now * radii[balls.len()];
                let broken = joining.as_ref().is_some_and(|(own, _, _, apart)| {
                    let most = CHANGING * across / waves.soft;
                    let turned = to_float(own, bits) * waves.slope + waves.wall;
                    (apart.abs() - 1.0).abs() < most || (*apart > -1.0 && turned < CHANGING * across)
                });
                if across <= if broken { FAR_BIGGER_BROKEN } else { FAR_BIGGER } {
                    break;
                }
                if phases.is_empty() {
                    (first, first_scale) = (n, now);
                }
                // (a view unit is scale of this size's quarter periods)
                let mut told = Curve { at: Wide::of(&over, bits).over(scale).float(), by: wall.by };
                told.by[3..].iter_mut().for_each(|x| *x *= now);
                balls.push(Ball { radius: radii[balls.len()], wall: told, color, first: (n - first) as usize });
            }
            if !balls.is_empty() {
                phases.push(p.each_ref().map(|x| (to_float(x, bits) + 1.0).rem_euclid(4.0) - 1.0));
            }
            if phases.len() == MOST_SIZES || (balls.len() == SHELLS && now * radii[SHELLS - 1] > TOO_SMALL) {
                break;
            }
            if let Some((own, curve, maze, apart)) = joining {
                let share = (0.5 + 0.5 * apart).clamp(0.0, 1.0);
                color = mixed(color, colored(n, maze), share);
                if share >= 1.0 {
                    (over, wall) = (own, curve);
                } else if share > 0.0 {
                    // ((a + b) / 2 + (a - b)^2 / 4 soft + soft / 4)
                    let more = IBig::from((&own - &over).sqr()) / &soft + &soft;
                    over = (((&own + &over) << 1) + more) >> 2;
                    let (half, away) = (Curve::of(0.5), curve - wall);
                    wall = half * (curve + wall) + Curve::of(0.25 / waves.soft) * away * away;
                }
                over *= &ratio;
                wall.at = to_float(&over, bits);
                wall.by[3..].iter_mut().for_each(|x| *x /= waves.ratio as f64);
            }
            p = p.map(|x| x * &ratio);
            scale = scale.times(waves.ratio as f64);
        }
        let top = (first == 0).then_some(middle);
        View { waves: waves.clone(), balls, phases, size: first, scale: first_scale, top }
    }

    /// The view in numbers a shader's float32 holds, with room to square them: what's cut down is still further off
    /// than the view reaches
    pub fn drawn(&self) -> View {
        let mut view = self.clone();
        for ball in &mut view.balls {
            ball.wall.at = ball.wall.at.clamp(-1.0e15, 1.0e15);
        }
        view
    }

    /// How many numbers of quarter periods a view unit is in the size k kept
    pub fn scale_of(&self, k: usize) -> f64 {
        self.scale * (self.waves.ratio as f64).powi(k as i32)
    }

    /// No more than the distance from the view point p to a wall (view units; 0 or less: in one), told down to caves
    /// finest across a quarter of their period
    pub fn distance<T: Real>(&self, p: [T; 3], finest: f64) -> T {
        let waves = &self.waves;
        let [wall, steep, soft, sure] = waves.numbers().map(T::of);
        let ball = &self.balls[shell_of(self.balls[0].radius, length(p.map(T::float)))];
        let (four, two, one, half) = (T::of(4.0), T::of(2.0), T::of(1.0), T::of(0.5));
        let mut over = ball.wall.told(p);
        for k in ball.first..self.phases.len() {
            let scale = T::of(self.scale_of(k));
            let quarter = one.over(scale);
            if k == 0
                && let Some(middle) = self.top
            {
                let q: [T; 3] = std::array::from_fn(|k| T::of(middle[k]) + p[k] * scale);
                over = (dot(q, q).sqrt() - T::of(waves.within)) * quarter;
            }
            if quarter < T::of(finest) || over > (T::of(MOST) - wall) * steep * quarter + soft * quarter {
                break;
            }
            let along = |more: f64| -> [T; 3] {
                std::array::from_fn(|a| {
                    let at = T::of(self.phases[k][a] + 1.0 + more) + p[a] * scale;
                    let at = at - four * T::of((at.float() / 4.0).floor());
                    let x = one - (at - two).abs();
                    half * x * (T::of(3.0) - x * x)
                })
            };
            let own = (joined(along(0.0), along(1.0)).abs() - wall) * steep * quarter;
            over = rounded(over, own, soft * quarter).0;
        }
        sure * over
    }

    /// How far the view point p is from a wall and the way there (view units; None: in one), told down to caves finest
    /// across a quarter of their period. That far by how fast it nears, and no less than is sure
    pub fn measure(&self, p: V3, finest: f64) -> Option<(f64, V3)> {
        let (over, slope, bend, _) = self.told(p, finest);
        if !(over > 0.0) {
            return None;
        }
        let steep = length(slope);
        let far = 2.0 * over / (steep + (steep * steep + 2.0 * bend * over).sqrt());
        // (in the very middle of a cave every way is as good)
        let way = if steep > 1.0e-9 { slope.map(|x| -x / steep) } else { [0.0, 0.0, -1.0] };
        Some((far.max(self.waves.sure * over), way))
    }

    /// How far over the walls' the view point p is, its slopes, how much they bend at the most, and the color there
    pub fn told(&self, p: V3, finest: f64) -> (f64, V3, f64, [f64; 4]) {
        let waves = &self.waves;
        let ball = &self.balls[shell_of(self.balls[0].radius, length(p))];
        let b = &ball.wall.by;
        let mut over = ball.wall.told(p);
        let mut slope = [
            b[0] + 2.0 * b[3] * p[0] + b[6] * p[1] + b[7] * p[2],
            b[1] + 2.0 * b[4] * p[1] + b[6] * p[0] + b[8] * p[2],
            b[2] + 2.0 * b[5] * p[2] + b[7] * p[0] + b[8] * p[1],
        ];
        let mut color = ball.color;
        let mut bend = 0.0;
        for k in ball.first..self.phases.len() {
            let scale = self.scale_of(k);
            let quarter = 1.0 / scale;
            if k == 0
                && let Some(middle) = self.top
            {
                let q: V3 = std::array::from_fn(|k| middle[k] + p[k] * scale);
                let far = length(q);
                over = (far - waves.within) * quarter;
                slope = q.map(|x| x / far.max(1e-300));
                color = OUTSIDE;
            }
            if quarter < finest || over > ((MOST - waves.wall) / waves.slope + waves.soft) * quarter {
                break;
            }
            let (own, its, maze) = waves.over(std::array::from_fn(|a| self.phases[k][a] + p[a] * scale));
            let share;
            (over, share) = rounded(over, own * quarter, waves.soft * quarter);
            slope = std::array::from_fn(|a| slope[a] + (its[a] - slope[a]) * share);
            // (a rim, and the ball it's all in, bend away from p)
            bend = if share > 0.0 { scale * CURVED / waves.slope } else { bend };
            color = mixed(color, colored(self.size + k as i64, maze), share);
        }
        (over, slope, bend, color)
    }
}
