//! The Menger sponge by folding: a cube of 27 cubes less its middle one and its faces' 6, each of the 20 left the same
//! again, without end. A step mirrors a point into the one corner all 20 look alike from ([`MIRRORS`]) and makes that
//! corner's cube as big as the whole: y -> 3 y' - (2, 2, 0). So every cube of it is the whole sponge again, exactly, and
//! a dive meets the same rooms for ever.
//!
//! A point's distance from the sponge is no less than its folded point's from the whole cube over 3 a step: folding
//! brings no two points further apart, and the sponge folds into itself.

use super::{Place, Real, SHELL_STEP, SHELLS, Wide, dot, length, plus, real3, shell_of, turned};
use crate::chart::V3;
use crate::mandelbrot::to_float;
use dashu::base::BitTest;
use dashu::integer::IBig;

/// How many times bigger a step makes what it folded, and what it then takes from it
pub const SCALE: i64 = 3;
pub const SHIFT: [i64; 3] = [2, 2, 0];
/// The mirrors a step folds by, in order: a point keeps to the side where m . y + d / 3 is 0 or more. The cube's three
/// middles, the diagonals that sort x >= y >= z, and the third of the way out along z that the middle cube of an edge
/// and its corner's share.
pub const MIRRORS: [([i64; 3], i64); 7] = [
    ([1, 0, 0], 0),
    ([0, 1, 0], 0),
    ([0, 0, 1], 0),
    ([1, -1, 0], 0),
    ([1, 0, -1], 0),
    ([0, 1, -1], 0),
    ([0, 0, -1], 1),
];
/// The most mirrors a ball's list holds: one more ends the skipping there
pub const MOST_MIRRORS: usize = 8;
/// The most levels a point is folded through past its ball's start
pub const MOST_LEVELS: usize = 24;
/// A ball starts at the last level where its radius is no more than this (the level's cube is 1 across its half)
const ROOM: f64 = 1.0;

/// How a ball of a view starts: the levels bigger than it folded in one go
#[derive(Clone, Debug)]
pub struct Shell {
    pub radius: f64,
    /// The mirrors that cross the ball, in order, in the view's axes and units: (normal, the camera's distance)
    pub mirrors: Vec<(V3, f64)>,
    /// The level it starts at, and a point there: at + scale (turn p)
    pub level: i64,
    pub at: V3,
    pub turn: [[f64; 3]; 3],
    pub scale: f64,
    pub cells: Cells,
}

/// The sponge about a camera, in the view's units
#[derive(Clone, Debug)]
pub struct View {
    pub shells: Vec<Shell>,
}

/// The cubes about the camera's as big as a ball's first, 3 a side, which hold all of the ball (or the whole and all about
/// it, for a ball that starts at the whole: it may be far bigger): which of the levels before cut each out. A space cut before its ball starts has its walls' color by them. Told by where a point lies across such
/// a cube, a float32 has the wall right before the camera's eyes on either side of its face: the cube may be a hundred
/// thousand times as big as the wall is far, and a pixel of it a millionth of that. So a cube's faces are kept by how
/// far they are from the camera.
#[derive(Clone, Debug)]
pub struct Cells {
    /// How far the middle one goes down and up each axis from the camera (view units)
    pub down: V3,
    pub up: V3,
    /// By x, then y, then z (None: not cut, sponge down to there)
    pub cut: [Option<i64>; 27],
}

/// Of the cubes as big as the whole about one of them, by which one it is, all but the whole are off it
fn whole_cut(camera: V3) -> [Option<i64>; 27] {
    std::array::from_fn(|k| (0..3).any(|a| camera[a] + beside(k)[a] as f64 != 0.0).then_some(0))
}

/// Those a third as big about the third of its cube the camera is in: the middle one and its faces' 6 are cut out at that
/// level
fn thirds_cut(cut: &[Option<i64>; 27], camera: [i64; 3], level: i64) -> [Option<i64>; 27] {
    std::array::from_fn(|k| {
        let third: [i64; 3] = std::array::from_fn(|a| camera[a] + beside(k)[a]);
        let of = third.iter().fold(0, |at, t| 3 * at + t.div_euclid(3) + 1);
        let middles = third.iter().filter(|t| t.rem_euclid(3) == 1).count();
        cut[of as usize].or((middles >= 2).then_some(level))
    })
}

impl Cells {
    /// The level that cut out the cube the view point p is in
    fn cut<T: Real>(&self, p: [T; 3]) -> Option<i64> {
        let at = [0, 1, 2].map(|a| 1 + (p[a] > T::of(self.up[a])) as usize - (p[a] < T::of(-self.down[a])) as usize);
        self.cut[at.iter().fold(0, |k, a| 3 * k + a)]
    }
}

/// Which way from the middle one a view's k-th cube is
fn beside(k: usize) -> [i64; 3] {
    [k / 9, k / 3 % 3, k % 3].map(|a| a as i64 - 1)
}

/// One step for the camera, exactly: folded (turn, the way the view's axes lie there, with it), then scaled. each: told
/// each mirror's normal in the view's axes and the camera's distance from it (the fractal's units at this level), those
/// 2^within or more away left out
fn step(y: &mut [IBig; 3], bits: i64, turn: &mut [[f64; 3]; 3], within: i64, mut each: impl FnMut(V3, f64)) {
    let third = (IBig::ONE << bits as usize) / IBig::from(3);
    for (m, d) in MIRRORS {
        let mut side = if d == 0 { IBig::ZERO } else { &third * IBig::from(d) };
        for k in 0..3 {
            match m[k] {
                1 => side += &y[k],
                -1 => side -= &y[k],
                _ => {}
            }
        }
        let square: i64 = m.iter().map(|x| x * x).sum();
        let size = (square as f64).sqrt();
        let n = m.map(|x| x as f64 / size);
        if side < IBig::ZERO {
            // (2 / square is 1 or 2: exact)
            for k in 0..3 {
                y[k] -= &side * IBig::from(m[k] * 2 / square);
            }
            for column in 0..3 {
                let along: f64 = (0..3).map(|k| m[k] as f64 * turn[k][column]).sum();
                for k in 0..3 {
                    turn[k][column] -= along * (m[k] * 2 / square) as f64;
                }
            }
        }
        // (nearly every mirror of a deep dive's big levels: told by how many bits its distance has)
        if side.bit_len() as i64 > bits + within + 1 {
            continue;
        }
        let normal = std::array::from_fn(|column| (0..3).map(|k| n[k] * turn[k][column]).sum());
        let away = if side < IBig::ZERO { -side } else { side };
        each(normal, to_float(&away, bits) / size);
    }
    for k in 0..3 {
        y[k] = &y[k] * IBig::from(SCALE) - (IBig::from(SHIFT[k]) << bits as usize);
    }
}

/// A half space every point of a ball is in once it's folded by the ball's mirrors so far: n . p + away >= 0, n a unit
/// vector and the camera inside (away >= 0)
type Side = (V3, f64);

/// Whether the points of a ball already known to be within some half spaces are all within this one: it holds the whole
/// ball (folding brings none further from the camera), or it's one of them, or two of them together make it
fn holds(side: &Side, known: &[Side], radius: f64) -> bool {
    let (normal, away) = side;
    let near = 1e-9 * radius;
    if *away >= radius {
        return true;
    }
    known.iter().enumerate().any(|(k, (a, off_a))| {
        let along = dot(*a, *normal);
        if along > 1.0 - 1e-12 && *off_a <= away + near {
            return true;
        }
        // (normal = i a + j b, both 0 or more)
        known[..k].iter().any(|(b, off_b)| {
            let across = dot(*a, *b);
            let share = 1.0 - across * across;
            if share < 1e-6 {
                return false;
            }
            let other = dot(*b, *normal);
            let (i, j) = ((along - across * other) / share, (other - across * along) / share);
            let rest: V3 = std::array::from_fn(|k| normal[k] - i * a[k] - j * b[k]);
            i >= 0.0 && j >= 0.0 && length(rest) < 1e-9 && i * off_a + j * off_b <= away + near
        })
    })
}

/// What's known of a ball's points once they're folded by one mirror more: its own side, and what's left of each side
/// known before
fn folded_by(mirror: Side, known: &[Side], radius: f64) -> Vec<Side> {
    let (normal, away) = mirror;
    let mut now = vec![mirror];
    for side in known {
        // A point is moved along the mirror's normal, into any side that doesn't face the other way. Of one that does,
        // the side as the mirror shows it holds every point: those moved were in the side itself, the others are in both
        // it and the mirror's, which make the shown one. And the side itself still holds if the points moved were known
        // to be in the shown one too
        let along = dot(side.0, normal);
        let shown = (plus(side.0, normal.map(|x| -2.0 * along * x)), side.1 - 2.0 * along * away);
        if along >= 0.0 || holds(&shown, known, radius) {
            now.push(*side);
        }
        if along < 0.0 && !holds(&shown, &now, radius) {
            now.push(shown);
        }
    }
    now
}

impl View {
    /// The sponge about the map point eye, a view unit being size map units, as far as reach view units
    pub fn new(place: &Place, eye: V3, size: f64, reach: f64) -> View {
        // (a few of its last bits off, 1e-26 of a map unit: a camera on a mirror to the bit, as at a round number, would
        // be on either side of it, another at each level)
        let mut y = place.at(eye);
        for (k, bits) in [701, 397, 199].into_iter().enumerate() {
            y[k] += IBig::from(bits);
        }
        let mut turn = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let mut scale = place.unit.times(size);
        let radii: Vec<f64> = (0..SHELLS).map(|k| reach / SHELL_STEP.powi(k as i32)).collect();
        let mut mirrors: Vec<Vec<Side>> = vec![Vec::new(); SHELLS];
        // What each ball's points are known to be within: at a cube's corner or edge every level's mirrors are the last
        // one's again, and move nothing
        let mut known: Vec<Vec<Side>> = vec![Vec::new(); SHELLS];
        let mut shells: Vec<Shell> = Vec::new();
        let mut level = 0;
        // Where the camera is across its cube, unfolded: the cube is 2 across, its thirds told apart by digits
        let one = IBig::ONE << place.bits as usize;
        let mut across: [IBig; 3] = std::array::from_fn(|k| (&y[k] + &one) >> 1);
        let whole = |across: &mut [IBig; 3], times: i64| -> [IBig; 3] {
            std::array::from_fn(|k| {
                across[k] *= IBig::from(times);
                let whole = &across[k] >> place.bits as usize;
                across[k] -= &whole << place.bits as usize;
                whole
            })
        };
        let mut cut = whole_cut([0.0; 3]);
        while shells.len() < SHELLS {
            let at: V3 = std::array::from_fn(|k| to_float(&y[k], place.bits));
            let (now, turn_now) = (scale.float(), turn);
            let mut met: Vec<Side> = Vec::new();
            let unit = Wide::new(1.0 / scale.value, -scale.exponent).float();
            let within = (scale.log2() + reach.log2()).ceil() as i64;
            step(&mut y, place.bits, &mut turn, within, |normal, away| {
                met.push((normal, if away == 0.0 { 0.0 } else { away * unit }));
            });
            // The balls too big for the next level's cube start here, and those with too many mirrors to skip on
            for k in shells.len()..SHELLS {
                let radius = radii[k];
                let held = mirrors[k].len();
                for side in &met {
                    if !holds(side, &known[k], radius) {
                        mirrors[k].push(*side);
                        known[k] = folded_by(*side, &known[k], radius);
                    }
                }
                if k == shells.len() && (SCALE as f64 * now * radius > ROOM || mirrors[k].len() > MOST_MIRRORS) {
                    let mut mirrors = std::mem::take(&mut mirrors[k]);
                    mirrors.truncate(held);
                    // (this level's cubes are 2 of its units a side)
                    let part = |x: &IBig| 2.0 * to_float(x, place.bits) * unit;
                    let up = across.each_ref().map(|x| part(&(&one - x)));
                    let cells = Cells { down: across.each_ref().map(part), up, cut };
                    shells.push(Shell { radius, mirrors, level, at, turn: turn_now, scale: now, cells });
                }
            }
            scale = scale.times(SCALE as f64);
            if level == 0 {
                // (about the whole till here, about the camera's own from now on)
                cut = whole_cut(whole(&mut across, 1).map(|x| to_float(&x, 0)));
            }
            level += 1;
            let third = whole(&mut across, SCALE).map(|x| to_float(&x, 0) as i64);
            cut = thirds_cut(&cut, third, level);
        }
        View { shells }
    }

    /// The view in numbers a shader's float32 holds, with room to fold and square them: in a space many decades bigger
    /// than the view the cubes are too, or the camera is as many of them out of the first one. What's cut down is still
    /// further off than the view reaches.
    pub fn drawn(&self) -> View {
        let mut view = self.clone();
        for shell in &mut view.shells {
            shell.scale = shell.scale.max(1e-18);
            shell.at = shell.at.map(|x| x.clamp(-1e6, 1e6));
            for ends in [&mut shell.cells.down, &mut shell.cells.up] {
                *ends = ends.map(|far| far.min(1e18));
            }
        }
        view
    }

    /// No more than the distance from the view point p to the sponge (view units; under 0 inside a cube too small to
    /// tell from solid), told down to cubes finest across their half
    pub fn distance<T: Real>(&self, p: [T; 3], finest: f64) -> T {
        self.shells[self.shell(p)].told(p, finest)
    }

    /// How far the view point p is from the sponge and the way there (view units; None: in a cube too small to tell
    /// from solid), told down to cubes finest across their half
    pub fn measure(&self, p: V3, finest: f64) -> Option<(f64, V3)> {
        let shell = &self.shells[self.shell(p)];
        let mut crossed: Vec<V3> = Vec::new();
        let mut p = p;
        for &(normal, away) in &shell.mirrors {
            let side = dot(normal, p) + away;
            if side < 0.0 {
                p = plus(p, normal.map(|n| -2.0 * side * n));
                crossed.push(normal);
            }
        }
        // The point's place in its cube, and the view's axes as they lie there: a side mirrored turns its row round, two
        // sorted change places
        let mut y = plus(shell.at, turned(shell.turn, p).map(|x| x * shell.scale));
        let mut rows = shell.turn;
        let mut half = 1.0 / shell.scale;
        for _ in 0..MOST_LEVELS {
            if half < finest {
                break;
            }
            for k in 0..3 {
                if y[k] < 0.0 {
                    (y[k], rows[k]) = (-y[k], rows[k].map(|x| -x));
                }
            }
            for (a, b) in [(0, 1), (0, 2), (1, 2)] {
                if y[a] < y[b] {
                    y.swap(a, b);
                    rows.swap(a, b);
                }
            }
            if y[2] > 1.0 / 3.0 {
                (y[2], rows[2]) = (2.0 / 3.0 - y[2], rows[2].map(|x| -x));
            }
            y = std::array::from_fn(|k| SCALE as f64 * y[k] - SHIFT[k] as f64);
            half /= SCALE as f64;
        }
        let out: V3 = std::array::from_fn(|k| y[k] - y[k].clamp(-1.0, 1.0));
        let far = length(out);
        if !(far > 0.0) {
            return None;
        }
        let mut way: V3 = std::array::from_fn(|k| -(0..3).map(|row| rows[row][k] * out[row]).sum::<f64>() / far);
        for normal in crossed.iter().rev() {
            let along = dot(way, *normal);
            way = plus(way, normal.map(|n| -2.0 * along * n));
        }
        Some((far * half, way))
    }

    fn shell<T: Real>(&self, p: [T; 3]) -> usize {
        shell_of(self.shells[0].radius, length(p.map(T::float)))
    }

    /// The level that cut the space p is in, the first whose cube p is outside of: the color of the wall there (None: p is
    /// inside every cube down to finest)
    pub fn cut<T: Real>(&self, p: [T; 3], finest: f64) -> Option<i64> {
        self.shells[self.shell(p)].cut(p, finest)
    }
}

/// One step for a point: folded into the corner, scaled
pub fn folded<T: Real>(y: [T; 3]) -> [T; 3] {
    let [x, y, z] = y.map(T::abs);
    let (x, y) = (x.most(y), x.least(y));
    let (x, z) = (x.most(z), x.least(z));
    let (y, z) = (y.most(z), y.least(z));
    let third = T::of(1.0 / 3.0);
    let z = third - (z - third).abs();
    let (three, two) = (T::of(3.0), T::of(2.0));
    [three * x - two, three * y - two, three * z]
}

/// How far a point is from the whole cube, less than 0 inside
fn from_cube<T: Real>(y: [T; 3]) -> T {
    let zero = T::of(0.0);
    let q = y.map(|x| x.abs() - T::of(1.0));
    let out = q.map(|x| x.most(zero));
    dot(out, out).sqrt() + q[0].most(q[1]).most(q[2]).least(zero)
}

impl Shell {
    /// A point as it lies in the cube the ball starts in
    fn placed<T: Real>(&self, mut p: [T; 3]) -> [T; 3] {
        for &(normal, away) in &self.mirrors {
            let normal = real3::<T>(normal);
            let side = dot(normal, p) + T::of(away);
            if side < T::of(0.0) {
                let twice = T::of(2.0) * side;
                p = plus(p, normal.map(|n| -(twice * n)));
            }
        }
        let scale = T::of(self.scale);
        plus(real3(self.at), turned(self.turn, p).map(|x| x * scale))
    }

    fn told<T: Real>(&self, p: [T; 3], finest: f64) -> T {
        let mut y = self.placed(p);
        // (a level's cube half across, in view units)
        let mut half = T::of(1.0 / self.scale);
        let third = T::of(1.0 / 3.0);
        for _ in 0..MOST_LEVELS {
            if half < T::of(finest) {
                break;
            }
            y = folded(y);
            half = half * third;
        }
        from_cube(y) * half
    }

    fn cut<T: Real>(&self, p: [T; 3], finest: f64) -> Option<i64> {
        let before = self.cells.cut(p);
        if before.is_some() {
            return before;
        }
        // (in the cube, then, whatever a rounding says)
        let one = T::of(1.0);
        let mut y = self.placed(p).map(|x| x.most(-one).least(one));
        let mut half = T::of(1.0 / self.scale);
        for level in 1..MOST_LEVELS {
            if half < T::of(finest) {
                break;
            }
            y = folded(y);
            half = half * T::of(1.0 / 3.0);
            if from_cube(y) > T::of(0.0) {
                return Some(self.level + level as i64);
            }
        }
        None
    }
}
