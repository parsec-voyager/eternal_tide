//! What's wholly behind big triangles near an eye: a thing behind a wall costs a graphics card as much as one in plain
//! view, though nobody sees it. The triangles are drawn into a small picture of how near they are ([`Screen`]), and a
//! box that every pixel about it has something nearer than is behind them.
//!
//! It never takes for hidden what shows: a pixel counts only where a triangle covers all of it, as far off as it is
//! anywhere in it, and only as far in from the triangle's sides as those may move against what's behind them, were the
//! eye not quite where it's said to be (a headset's, asked again as the picture is drawn). But for a side that two
//! triangles share, seen beyond each other there: a wall is no less one for being made of many.

use crate::chart::V3;

/// A picture's pixels across
const ACROSS: usize = 256;
/// The side of the squares of pixels looked at as one first
const TILE: usize = 8;

/// Where a picture is drawn from: the eye, its axes (right, up, back: unit), the tangents of its view's sides (left,
/// right, down, up: the first and the third under 0, as a rule), and how far ahead things start to be drawn
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub at: V3,
    pub axes: [V3; 3],
    pub sides: [f64; 4],
    pub start: f64,
}

/// Big triangles, and which of them share a side
pub struct Walls {
    triangles: Vec<[V3; 3]>,
    /// A triangle, its side (from this corner to the next) and the corner across it of another with that side
    beside: Vec<(usize, usize, V3)>,
}

/// How near the nearest triangle is (1 over how far ahead) at each pixel, 0 where none covers all of it; and the
/// farthest of those in each tile
pub struct Screen {
    eye: Eye,
    /// A pixel's width (a tangent)
    pixel: f64,
    high: usize,
    near: Vec<f32>,
    tiles: Vec<f32>,
}

/// What an eye sees of a box: something, or it can't be told; nothing, as it's behind the walls; or it's not in its view
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sight {
    Seen,
    Behind,
    Outside,
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

impl Eye {
    /// Whether all of these points, and what's between them, are past one side of its view or before its start
    pub fn misses(&self, points: &[V3]) -> bool {
        let [left, right, down, up] = self.sides;
        // (a bit for each side that a point's past)
        let past = |&p: &V3| {
            let [x, y, back] = self.axes.map(|axis| dot(axis, sub(p, self.at)));
            let ahead = -back;
            [x < left * ahead, x > right * ahead, y < down * ahead, y > up * ahead, ahead < self.start]
                .iter()
                .fold(0, |bits, &past| bits << 1 | u8::from(past))
        };
        points.iter().map(past).fold(u8::MAX, |all, one| all & one) != 0
    }
}

impl Walls {
    pub fn new(triangles: Vec<[V3; 3]>) -> Walls {
        // (a side's name: its two corners', in either order)
        let name = |p: V3| {
            let mixed = p.iter().fold(0x9e37_79b9_7f4a_7c15u64, |h, x| {
                let h = (h ^ (x + 0.0).to_bits()).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                h ^ (h >> 31)
            });
            mixed.wrapping_mul(0x94d0_49bb_1331_11eb)
        };
        let mut sides: Vec<(u64, usize, usize)> = Vec::with_capacity(3 * triangles.len());
        for (i, t) in triangles.iter().enumerate() {
            let names = t.map(name);
            sides.extend((0..3).map(|k| (names[k].wrapping_add(names[(k + 1) % 3]), i, k)));
        }
        sides.sort_unstable();
        let mut beside = Vec::new();
        for same in sides.chunk_by(|a, b| a.0 == b.0).filter(|same| same.len() > 1) {
            for &(_, i, k) in same {
                let others = same.iter().filter(|other| other.1 != i);
                beside.extend(others.map(|&(_, j, l)| (i, k, triangles[j][(l + 2) % 3])));
            }
        }
        Walls { triangles, beside }
    }

    pub fn len(&self) -> usize {
        self.triangles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }
}

impl Screen {
    /// The walls as an eye sees them that may be up to `slack` from where it's said to be
    pub fn new(eye: Eye, walls: &Walls, slack: f64) -> Screen {
        let [left, right, down, up] = eye.sides;
        let pixel = (right - left) / ACROSS as f64;
        let high = (((up - down) / pixel).ceil() as usize).clamp(1, 4 * ACROSS);
        let mut screen = Screen { eye, pixel, high, near: vec![0.0; ACROSS * high], tiles: Vec::new() };
        // How far a point that's 1 ahead can move in the picture (pixels), the eye off by all it may be
        let widest = left.abs().max(right.abs()).hypot(down.abs().max(up.abs()));
        let moves = slack * widest.hypot(1.0) / pixel;
        let mut joined = vec![[false; 3]; walls.triangles.len()];
        for &(i, k, across) in &walls.beside {
            let t = &walls.triangles[i];
            // (the plane through the eye and the side: another triangle's a wall with this one there if it's seen past
            // the side, by more than what the side is drawn in by)
            let (a, b) = (sub(t[k], eye.at), sub(t[(k + 1) % 3], eye.at));
            let plane = cross(a, b);
            let long = dot(plane, plane).sqrt();
            let off = |p: V3| {
                let p = sub(p, eye.at);
                (dot(plane, p) / long, dot(p, p).sqrt())
            };
            let ((own, _), (other, away)) = (off(t[(k + 2) % 3]), off(across));
            let ahead = away.min(dot(a, a).sqrt()).min(dot(b, b).sqrt());
            let least = pixel * (1.0 + moves / ahead);
            joined[i][k] |= own * other < 0.0 && other.abs() > least * away;
        }
        for (t, joined) in walls.triangles.iter().zip(joined) {
            screen.draw(t, joined, moves);
        }
        screen.tiles = vec![f32::INFINITY; high.div_ceil(TILE) * (ACROSS / TILE)];
        for (y, row) in screen.near.as_chunks::<ACROSS>().0.iter().enumerate() {
            let tiles = &mut screen.tiles[y / TILE * (ACROSS / TILE)..][..ACROSS / TILE];
            for (tile, pixels) in tiles.iter_mut().zip(row.as_chunks::<TILE>().0) {
                *tile = pixels.iter().fold(*tile, |least, &near| if near < least { near } else { least });
            }
        }
        screen
    }

    /// A way as the eye has it: to its right, up and ahead
    fn turned(&self, way: V3) -> V3 {
        let [x, y, back] = self.eye.axes.map(|axis| dot(axis, way));
        [x, y, -back]
    }

    fn pixels(&self, [x, y, ahead]: V3) -> (f64, f64) {
        ((x / ahead - self.eye.sides[0]) / self.pixel, (y / ahead - self.eye.sides[2]) / self.pixel)
    }

    /// A triangle's nearness put where it covers a pixel; `joined`: its sides that are another's too
    fn draw(&mut self, t: &[V3; 3], joined: [bool; 3], moves: f64) {
        let placed = t.map(|p| self.turned(sub(p, self.eye.at)));
        // What's ahead of the view's start: its corners, and whether the side from each to the next is another's too
        let mut ahead: [(V3, bool); 4] = [([0.0; 3], false); 4];
        let (mut count, start) = (0, self.eye.start);
        for k in 0..3 {
            let (a, b) = (placed[k], placed[(k + 1) % 3]);
            let (in_a, in_b) = (a[2] >= start, b[2] >= start);
            if in_a {
                ahead[count] = (a, joined[k]);
                count += 1;
            }
            if in_a != in_b {
                let share = (start - a[2]) / (b[2] - a[2]);
                let cut = [a[0] + share * (b[0] - a[0]), a[1] + share * (b[1] - a[1]), start];
                // (from where it leaves, along the start: nobody else's side)
                ahead[count] = (cut, in_b && joined[k]);
                count += 1;
            }
        }
        if count < 3 {
            return;
        }
        let corners: [(f64, f64); 4] =
            std::array::from_fn(|k| if k < count { self.pixels(ahead[k].0) } else { (0.0, 0.0) });
        let corners = &corners[..count];
        // How near the plane is that it lies in: 1 / ahead, even across the picture (n . p = c, so n . (x, y, 1) / c)
        let normal = cross(sub(placed[1], placed[0]), sub(placed[2], placed[0]));
        let c = dot(normal, placed[0]);
        let across = [normal[0] * self.pixel / c, normal[1] * self.pixel / c];
        let first = (normal[0] * self.eye.sides[0] + normal[1] * self.eye.sides[2] + normal[2]) / c;
        if !(across[0].is_finite() && across[1].is_finite() && first.is_finite()) {
            return;
        }
        // Each side as what's to be 0 or over inside: x, y and 1 times these
        let around: f64 = (0..count)
            .map(|k| {
                let (a, b) = (corners[k], corners[(k + 1) % count]);
                a.0 * b.1 - a.1 * b.0
            })
            .sum();
        let mut sides = [[0.0; 3]; 4];
        for k in 0..count {
            let (a, b) = (corners[k], corners[(k + 1) % count]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let long = dx.hypot(dy) * around.signum();
            if long == 0.0 {
                // (no side at all: two corners at one place)
                sides[k] = [0.0, 0.0, 1.0];
                continue;
            }
            let (x, y) = (-dy / long, dx / long);
            let mut side = [x, y, -(x * a.0 + y * a.1)];
            if ahead[k].1 {
                // (a hair over it: a pixel right on it was neither's, by the numbers' last digits)
                side[2] += 1e-3;
            } else {
                // Drawn in by half a pixel's reach that way, and by how far it may move, which goes with how near it is
                side[0] -= moves * across[0];
                side[1] -= moves * across[1];
                side[2] -= moves * first + 0.5 * (x.abs() + y.abs());
            }
            sides[k] = side;
        }
        let farther = 0.5 * (across[0].abs() + across[1].abs());
        // (and by the last digits lost to numbers of half the length below)
        let farther = farther + 4.0 * f64::from(f32::EPSILON) * (first.abs() + ACROSS as f64 * across[0].abs());
        let low = corners.iter().map(|c| c.1).fold(f64::INFINITY, f64::min).max(0.0) as usize;
        let top = corners.iter().map(|c| c.1).fold(f64::NEG_INFINITY, f64::max).min(self.high as f64);
        for y in low..(top.max(0.0).ceil() as usize).min(self.high) {
            let middle = y as f64 + 0.5;
            let (mut from, mut to) = (0.5, ACROSS as f64 - 0.5);
            for [x, y, one] in &sides[..count] {
                let rest = y * middle + one;
                if *x > 0.0 {
                    from = f64::max(from, -rest / x);
                } else if *x < 0.0 {
                    to = f64::min(to, -rest / x);
                } else if rest < 0.0 {
                    to = f64::NEG_INFINITY;
                }
            }
            if from > to {
                continue;
            }
            let (from, to) = ((from - 0.5).ceil() as usize, (to - 0.5).floor() as usize);
            let row = &mut self.near[y * ACROSS..(y + 1) * ACROSS];
            let start = first + across[1] * middle - farther;
            let (start, step) = ((start + across[0] * (from as f64 + 0.5)) as f32, across[0] as f32);
            for (x, pixel) in row[from..(to + 1).min(ACROSS)].iter_mut().enumerate() {
                let near = start + step * x as f32;
                *pixel = if near > *pixel { near } else { *pixel };
            }
        }
    }

    /// What the eye sees of what's in a box, given as one of its corners and the ways from there to the three next to it;
    /// `off`: how much nearer to the eye than that it may be, which what hides it has to be nearer than
    pub fn sees(&self, [corner, ways @ ..]: &[V3; 4], off: f64) -> Sight {
        let (mut low, mut high, mut nearest) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2], f64::INFINITY);
        let mut behind = 0;
        let (first, ways) = (self.turned(sub(*corner, self.eye.at)), ways.map(|way| self.turned(way)));
        for i in 0..8 {
            let mut at = first;
            for way in (0..3).filter(|k| i >> k & 1 == 1).map(|k| ways[k]) {
                at = [at[0] + way[0], at[1] + way[1], at[2] + way[2]];
            }
            let ahead = at[2];
            if ahead < self.eye.start {
                behind += 1;
                continue;
            }
            let (x, y) = self.pixels(at);
            (low[0], low[1]) = (low[0].min(x), low[1].min(y));
            (high[0], high[1]) = (high[0].max(x), high[1].max(y));
            nearest = nearest.min(ahead - off);
        }
        if behind > 0 {
            return if behind == 8 { Sight::Outside } else { Sight::Seen };
        }
        if nearest <= 0.0 {
            return Sight::Seen;
        }
        // (a pixel more about it: the outlines drawn round things, a coarser level of one)
        let (from, to) = (low.map(|x| x - 1.0), high.map(|x| x + 1.0));
        let size = [ACROSS as f64, self.high as f64];
        if (0..2).any(|k| to[k] <= 0.0 || from[k] >= size[k]) {
            return Sight::Outside;
        }
        let from = from.map(|x| x.max(0.0) as usize);
        let to: [usize; 2] = std::array::from_fn(|k| (to[k].min(size[k]).ceil() as usize).max(from[k] + 1));
        let least = (1.0 / nearest) as f32 * (1.0 + 2.0 * f32::EPSILON);
        for ty in from[1] / TILE..=(to[1] - 1) / TILE {
            for tx in from[0] / TILE..=(to[0] - 1) / TILE {
                if self.tiles[ty * (ACROSS / TILE) + tx] >= least {
                    continue;
                }
                let rows = (TILE * ty).max(from[1])..(TILE * (ty + 1)).min(to[1]);
                let (left, right) = ((TILE * tx).max(from[0]), (TILE * (tx + 1)).min(to[0]));
                for y in rows {
                    if self.near[y * ACROSS + left..y * ACROSS + right].iter().any(|&near| near < least) {
                        return Sight::Seen;
                    }
                }
            }
        }
        Sight::Behind
    }

    /// How much of the picture the walls cover
    pub fn covered(&self) -> f64 {
        self.near.iter().filter(|&&near| near > 0.0).count() as f64 / self.near.len() as f64
    }
}
