//! The Romanesco broccoli: a cone covered by buds, each the whole again, smaller, turned outwards and leaned a little up.
//! Each bud is [`GROWTH`] times as big as the next one up and a golden turn round from it, so they crowd in 5 spirals one
//! way and 8 the other, without end towards the tip: a whole makes itself again made smaller and turned about its tip.
//! Nothing of it is a smooth wall: a bud's cone is only where it ends ([`hull`]), and what's drawn is the buds of its buds.
//! It's hollow, open at its foot, and its buds close it all round.
//!
//! Buds side by side reach into each other. A point is told by the one whose cone it's nearest to (deepest in), all the
//! way down: an exact rule, the same from any distance, so nothing moves or fades as a view comes closer. How far the
//! point is from that bud's surface is no less than how far it is from its cone, and a line that leaves for the next bud
//! has to cross half of how much further off that one's cone is.
//!
//! A view's digits: the camera's place in each bud it lies in is worked out exactly ([`Spot`]), down to where the bud's no
//! bigger than some hundred times the ball about the camera that's looked into ([`super::SHELLS`]); a pixel's point starts
//! there. Where a ball lies between buds it has all of them, and the buds they lie in where those part ([`Node`]): a cone's
//! distance is told by how it changes from the camera on, which takes no more digits however big the cone is.
//!
//! Buds round a stem by golden turns are H. Vogel's ("A better way to construct the sunflower head", 1979) and the
//! botanists' of the century before him; that a bud's neighbors are told by the spirals' two numbers in closed form is the
//! lattice of R. V. Jean's "Phyllotaxis" (1994). The cones' angles and the rest were picked here, by eye.

use super::{Place, Real, SHELL_STEP, SHELLS, Wide, dot, length, plus, shell_of};
use crate::chart::V3;
use crate::mandelbrot::{float_parts, shifted, to_float};
use dashu::base::{SquareRoot, UnsignedAbs};
use dashu::integer::IBig;
use std::cell::OnceCell;
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::f64::consts::TAU;
use std::ops::Range;
use std::rc::Rc;
use std::sync::{LazyLock, OnceLock};

/// How many times as big a bud is as the next one up, and the golden turn between them (its cosine and sine; a part of a
/// whole turn). The numbers are exact, as they stand: what they make is the same on every machine.
pub const GROWTH: f64 = 1.047;
const GOLDEN: [f64; 2] = [-0.7373688780783199, 0.6754902942615236];
pub const GOLDEN_PART: f64 = 0.38196601125010515;
/// The cone the buds sit on, from its axis (38 degrees), and how far a bud's axis is leaned up from straight out (22)
pub const CONE: [f64; 2] = [0.7880107536067219, 0.6156614753256583];
const LEAN: [f64; 2] = [0.9271838545667874, 0.374606593415912];
/// How wide the first bud's cone is where it sits, and the share of a bud's height that's sunk below there
const BUD: f64 = 0.31;
const SUNK: f64 = 0.45;
/// The cone that holds a whole with all its buds (50.47 degrees from its axis), and where it ends, out and down
pub const HULL: [f64; 2] = [0.6364821547541607, 0.7712914278529878];
pub const RIM: f64 = 0.86;
pub const LOW: f64 = -0.95;
/// A point further than this from a bud's cone (the bud is 1) is told by the cone alone, and so is a bud no bigger than
/// this many pixels
pub const START: f64 = 0.3;
pub const SMALL: f64 = 1.43;

/// How many times as far as it's clear a ray steps ([`crate::surface::RELAX`]). Further takes no fewer steps, and by 5 to 10
/// times as many of the tips no bigger than a pixel.
pub const RELAX: f64 = 1.0;

/// Its color: how far round the palette a level's height adds (up a bud's side from its foot to its tip), and the height
/// that adds nothing
pub const ROUND: f64 = 0.7;
pub const MIDDLE: f64 = 0.68;
/// (its foot and its inside, seen from the hollow within, as from so high up at least: each of their levels would add as
/// little, and they'd go round the colors on the way in)
pub const LEAST: f64 = 0.5;
pub const FIRST_TONE: f64 = 0.3;

/// The buds a zoom leaves out: a whole without its first ZOOM buds is the whole again, so many steps smaller
pub const ZOOM: usize = 34;
/// Each ball's buds: one is small enough to start at once the ball is more than this share of how far its tip is (of the
/// whole bud at most)
const ROOM: f64 = 0.03;
/// A point off the cone the buds sit on, to either side, is nearest to one further down: by this share of how far it's off
pub const HIGHER: f64 = 0.6;
/// How many steps up and down from a point's own height its nearest bud may be
const REACH: i64 = 14;
/// The nearest wall is looked for among so many of a whole's buds up and down from there at once, and after them among the
/// next so many, if those may come as near
const AT_ONCE: usize = 14;
/// The most nodes of a view, and the most levels a point goes down from its ball's
pub const MOST_NODES: usize = 48;
pub const MOST_LEVELS: usize = 24;
/// How far a whole's first buds stick out of its cone (where it's cut off itself, but not within a larger one): by its foot
/// and by its rim
const STICKS: [f64; 2] = [0.28, 0.061];
/// A ball this big holds a whole, its tip on it and its axis through its middle (by hull())
const ACROSS: f64 = 0.87;
/// How many times as large the balls are of a view for a flight with no wall in its own
const WIDER: f64 = 64.0;
/// The nearest wall is looked for down to buds of this share of how far it is
const NEAREST: f64 = 0.01;
/// In the middle of a hollow a thousand buds are as near as the nearest, give or take a little: it's given up once it
/// has looked at so many since one that was nearer by more than a two hundredth
const PATIENCE: usize = 80;
const LITTLE: f64 = 1.1;
const MOST_PATIENCE: usize = 1000;

/// What a step up is as a turn and a stretch in the plane across the axis, 0 to 255 steps of it: 16 by ones, 16 by
/// sixteens (the shader's)
pub type Turns = [[f64; 2]; 16];

/// The steps' numbers, worked out once from those above by sums, products and roots alone (the same on every machine)
struct Steps {
    /// So many steps up undone: a turn and a stretch across the axis (a complex number), and the stretch
    back: [[f64; 2]; ZOOM + 1],
    grown: [f64; ZOOM + 1],
    /// A point in the first bud's own numbers: by x + to. How big the bud is
    by: [V3; 3],
    to: V3,
    bud: f64,
    /// How far its cone is from the whole's tip
    off: f64,
}

fn times([a, b]: [f64; 2], [c, d]: [f64; 2]) -> [f64; 2] {
    [a * c - b * d, a * d + b * c]
}

static STEPS: LazyLock<Steps> = LazyLock::new(|| {
    let (mut back, mut grown) = ([[1.0, 0.0]; ZOOM + 1], [1.0; ZOOM + 1]);
    for k in 1..=ZOOM {
        back[k] = times(back[k - 1], [GROWTH * GOLDEN[0], -GROWTH * GOLDEN[1]]);
        grown[k] = grown[k - 1] * GROWTH;
    }
    let bud = BUD / CONE[1];
    // (straight out of the cone's side, and up along it)
    let (out, up) = ([CONE[0], 0.0, CONE[1]], [-CONE[1], 0.0, CONE[0]]);
    let axis = [0, 1, 2].map(|k| out[k] * LEAN[0] + up[k] * LEAN[1]);
    let over = [0, 1, 2].map(|k| up[k] * LEAN[0] - out[k] * LEAN[1]);
    let side = [
        axis[1] * over[2] - axis[2] * over[1],
        axis[2] * over[0] - axis[0] * over[2],
        axis[0] * over[1] - axis[1] * over[0],
    ];
    let high = bud * CONE[0] * (1.0 - SUNK);
    let tip = [CONE[1] + high * axis[0], high * axis[1], -CONE[0] + high * axis[2]];
    let by = [over, side, axis].map(|row| row.map(|x| x / bud));
    let to = by.map(|row| -dot(row, tip));
    Steps { back, grown, by, to, bud, off: bud * most(hull(to)) }
});

/// How far a point is from the cone that holds a whole, by its side, its foot and its rim: as far as the most of them
pub fn hull(p: V3) -> V3 {
    let out = (p[0] * p[0] + p[1] * p[1]).sqrt();
    [out * HULL[0] + p[2] * HULL[1], LOW - p[2], out - RIM]
}

fn most(hull: V3) -> f64 {
    hull[0].max(hull[1]).max(hull[2])
}

/// A bud about the camera, its tip at 0, its axis up: the camera's place in its numbers, exactly, how the view's axes lie
/// in it, and how many view units it is big
#[derive(Clone, Debug)]
struct Spot {
    at: [IBig; 3],
    bits: i64,
    turn: [V3; 3],
    size: Wide,
    /// The color of the buds it lies in, at the camera and how it changes from there
    tone: f64,
    tones: V3,
}

/// x by f, 2^-drop as big
fn part(x: &IBig, f: f64, drop: i64) -> IBig {
    let (mantissa, power) = float_parts(f);
    shifted(&(x * mantissa), power - drop)
}

fn whole(f: f64, bits: i64) -> IBig {
    let (mantissa, power) = float_parts(f);
    shifted(&mantissa, power + bits)
}

/// The fewest bits a spot's numbers keep
const FEWEST: i64 = 96;

impl Spot {
    fn floats(&self) -> V3 {
        self.at.each_ref().map(|x| to_float(x, self.bits))
    }

    /// The bits no longer needed in numbers so many times as big
    fn spare(&self, grown: f64) -> i64 {
        (grown.log2().floor() as i64).min(self.bits - FEWEST).max(0)
    }

    /// Without its first ZOOM buds, as the whole again
    fn zoomed(&self) -> Spot {
        let ([c, s], grown) = (STEPS.back[ZOOM], STEPS.grown[ZOOM]);
        let drop = self.spare(grown);
        let [x, y, z] = &self.at;
        let at = [part(x, c, drop) - part(y, s, drop), part(x, s, drop) + part(y, c, drop), part(z, grown, drop)];
        let [a, b] = [c / grown, s / grown];
        let [tx, ty, tz] = self.turn;
        let turn = [plus(tx.map(|t| a * t), ty.map(|t| -b * t)), plus(tx.map(|t| b * t), ty.map(|t| a * t)), tz];
        Spot { at, bits: self.bits - drop, turn, size: self.size.times(1.0 / grown), ..*self }
    }

    /// Its k-th bud
    fn bud(&self, k: usize) -> Spot {
        if k >= ZOOM {
            return self.zoomed().bud(k - ZOOM);
        }
        let ([c, s], grown) = (STEPS.back[k], STEPS.grown[k]);
        let by = STEPS.by.map(|[x, y, z]| [x * c + y * s, y * c - x * s, z * grown]);
        let size = STEPS.bud / grown;
        let drop = self.spare(1.0 / size);
        let bits = self.bits - drop;
        let at = std::array::from_fn(|row| {
            (0..3).map(|k| part(&self.at[k], by[row][k], drop)).sum::<IBig>() + whole(STEPS.to[row], bits)
        });
        let turn: [V3; 3] = std::array::from_fn(|row| {
            std::array::from_fn(|k| (0..3).map(|j| size * by[row][j] * self.turn[j][k]).sum())
        });
        let own = self.size.times(size);
        // (told by how high up its side a point lies: the same at every pixel, as far as it's from the camera)
        let high = (to_float(&at[2], bits) + CONE[0]) / CONE[0];
        let tone = self.tone + ROUND * (high.max(LEAST) - MIDDLE);
        let over = if high > LEAST { Wide::new(ROUND / CONE[0] / own.value, -own.exponent).float() } else { 0.0 };
        let tones = plus(self.tones, turn[2].map(|t| over * t));
        Spot { at, bits, turn, size: own, tone: tone.rem_euclid(2.0), tones }
    }

    /// hull(), exactly
    fn hull(&self) -> [IBig; 3] {
        let [x, y, z] = &self.at;
        let out = IBig::from((x * x + y * y).unsigned_abs().sqrt());
        let side = part(&out, HULL[0], 0) + part(z, HULL[1], 0);
        [side, whole(LOW, self.bits) - z, out - whole(RIM, self.bits)]
    }
}

/// What a ball of a view has of it: one bud (and whether it's the branch's own, not one of its buds' that it leads to
/// alone); or the buds it lies between, each with how far the camera is from its cone (view units, by side, foot and rim)
/// more than from the nearest one's, and that one's own; or what's in a bud whose cone the ball crosses
#[derive(Clone, Debug)]
enum Tree {
    Bud(Box<Spot>, bool),
    Fork(Vec<Branch>, f64),
    Within(V3, Box<Spot>, Box<Tree>),
}

#[derive(Clone, Debug)]
struct Branch {
    hull: V3,
    bud: Spot,
    tree: Tree,
}

/// How many steps up a whole's side a point is
fn steps_up(p: V3) -> f64 {
    let out = (p[0] * p[0] + p[1] * p[1]).sqrt();
    let (off, along) = (out * CONE[0] + p[2] * CONE[1], out * CONE[1] - p[2] * CONE[0]);
    -(along + HIGHER * off.abs()).max(0.02 * length(p) + 1e-300).ln() / GROWTH.ln()
}

/// A whole's buds, those that are told quickly: a point in the k-th one's numbers is by x + to; and how big it is
static BUDS: LazyLock<Vec<([V3; 3], f64)>> = LazyLock::new(|| (0..256).map(bud_by).collect());

fn bud_by(k: usize) -> ([V3; 3], f64) {
    let (mut by, mut grown) = (STEPS.back[k % ZOOM], STEPS.grown[k % ZOOM]);
    for _ in 0..k / ZOOM {
        (by, grown) = (times(by, STEPS.back[ZOOM]), grown * STEPS.grown[ZOOM]);
    }
    let [c, s] = by;
    (STEPS.by.map(|[x, y, z]| [x * c + y * s, y * c - x * s, z * grown]), STEPS.bud / grown)
}

fn bud_told(k: usize) -> ([V3; 3], f64) {
    BUDS.get(k).copied().unwrap_or_else(|| bud_by(k))
}

/// A point in the numbers of a whole's k-th bud, and how big that is
fn in_bud(p: V3, k: usize) -> (V3, f64) {
    let (by, size) = bud_told(k);
    (plus(by.map(|row| dot(row, p)), STEPS.to), size)
}

/// The buds that may be the nearest to a point
fn about(p: V3) -> std::ops::RangeInclusive<usize> {
    let up = steps_up(p).min(1e6).floor() as i64;
    (up - REACH).max(0) as usize..=(up + REACH).max(REACH) as usize
}

/// How far the camera is from a bud's cone, in view units
fn off(spot: &Spot, hull: [IBig; 3]) -> V3 {
    hull.map(|x| spot.size.times(to_float(&x, spot.bits)).float())
}

impl Tree {
    /// The bud as a ball of this radius about the camera has it. branch: its own cone is told already
    fn of(mut spot: Spot, radius: f64, branch: bool) -> Tree {
        let mut own = true;
        let mut crossed: Vec<(V3, Box<Spot>)> = Vec::new();
        let tree = loop {
            let p = spot.floats();
            let ball = Wide::new(radius, 0).over(spot.size).float();
            let away = length(p);
            let cone = most(hull(p));
            if cone - ball > START {
                break Tree::Bud(Box::new(spot), own);
            }
            // (one zoom less than it takes: the buds left out are none of the ball's)
            if -away.max(ball).ln() / GROWTH.ln() >= (2 * ZOOM) as f64 {
                spot = spot.zoomed();
                continue;
            }
            if ball >= ROOM * away.min(1.0) {
                break Tree::Bud(Box::new(spot), own);
            }
            if cone + 2.0 * ball > -1e-12 && !(own && branch) {
                let cone = off(&spot, spot.hull());
                if most(cone) > -2.0 * radius {
                    crossed.push((cone, Box::new(spot.clone())));
                }
            }
            let told = about(p).map(|k| (k, in_bud(p, k))).map(|(k, (q, size))| (k, size * most(hull(q))));
            let told: Vec<(usize, f64)> = told.collect();
            let nearest = told.iter().map(|x| x.1).fold(f64::INFINITY, f64::min);
            let near = told.iter().filter(|x| x.1 <= nearest + 4.0 * ball + 1e-12).map(|x| x.0);
            let buds = near.map(|k| (spot.bud(k), in_bud(p, k).1));
            // (each cone's distance in the one bud's numbers they're compared in)
            let told = |(bud, size): (Spot, f64)| {
                let hull = bud.hull().map(|x| part(&x, size, bud.bits - spot.bits));
                (bud, hull)
            };
            let mut buds: Vec<(Spot, [IBig; 3])> = buds.map(told).collect();
            let deepest = buds.iter().map(|(_, hull)| hull.iter().max().unwrap()).min().unwrap().clone();
            buds.retain(|(_, hull)| most(off(&spot, hull.each_ref().map(|x| x - &deepest))) <= 4.0 * radius);
            own = false;
            if buds.len() == 1 {
                spot = buds.swap_remove(0).0;
                continue;
            }
            let branch = |(bud, hull): (Spot, [IBig; 3])| Branch {
                hull: off(&spot, hull.map(|x| x - &deepest)),
                tree: Tree::of(bud.clone(), radius, true),
                bud,
            };
            let branches = buds.into_iter().map(branch).collect();
            break Tree::Fork(branches, spot.size.times(to_float(&deepest, spot.bits)).float());
        };
        crossed.into_iter().rev().fold(tree, |tree, (cone, bud)| Tree::Within(cone, bud, Box::new(tree)))
    }

    /// As a smaller ball has it
    fn closer(&self, radius: f64) -> Tree {
        match self {
            // (its cone: told by its branch, or among those crossed)
            Tree::Bud(spot, own) => match Tree::of((**spot).clone(), radius, *own) {
                Tree::Bud(spot, still) => Tree::Bud(spot, *own && still),
                tree => tree,
            },
            Tree::Fork(branches, off) => {
                let near: Vec<&Branch> = branches.iter().filter(|b| most(b.hull) <= 4.0 * radius).collect();
                if let [one] = near[..] {
                    let tree = match one.tree.closer(radius) {
                        Tree::Bud(spot, _) => Tree::Bud(spot, false),
                        tree => tree,
                    };
                    return Tree::within(one.hull.map(|x| x + off), &one.bud, tree, radius);
                }
                let closer = |b: &Branch| Branch { tree: b.tree.closer(radius), ..b.clone() };
                Tree::Fork(near.into_iter().map(closer).collect(), *off)
            }
            Tree::Within(cone, bud, tree) => {
                let tree = match tree.closer(radius) {
                    Tree::Bud(spot, _) => Tree::Bud(spot, false),
                    tree => tree,
                };
                Tree::within(*cone, bud, tree, radius)
            }
        }
    }

    /// What's in a bud, by its cone too if the ball crosses that
    fn within(cone: V3, bud: &Spot, tree: Tree, radius: f64) -> Tree {
        if most(cone) > -2.0 * radius { Tree::Within(cone, Box::new(bud.clone()), Box::new(tree)) } else { tree }
    }

    /// How many nodes it takes
    fn nodes(&self) -> usize {
        match self {
            Tree::Bud(..) => 1,
            Tree::Fork(branches, _) => branches.iter().map(|b| if b.alone() { 1 } else { 1 + b.tree.nodes() }).sum(),
            Tree::Within(_, _, tree) => 1 + tree.nodes(),
        }
    }
}

impl Branch {
    /// Whether it's a bud a point starts from itself
    fn alone(&self) -> bool {
        matches!(self.tree, Tree::Bud(_, true))
    }
}

/// Buds side by side: which nodes of the view's, and how far the camera is from the cone theirs are told from
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Group {
    pub first: usize,
    pub count: usize,
    pub off: f64,
}

/// A bud's cone about the camera: the way out from its axis through the camera, the way round it and the way up it, in
/// the view's axes; how far out the camera is; and how far it's from the cone by side, foot and rim, off its group's (view
/// units)
#[derive(Clone, Debug)]
pub struct Node {
    pub ways: [V3; 3],
    pub out: f64,
    pub hull: V3,
    pub inside: Inside,
}

#[derive(Clone, Debug)]
pub enum Inside {
    /// Where a point starts from: how big the bud is (view units), which way out of its axis the camera is, in its own
    /// numbers, and the color so far, at the camera and how it changes from there
    Bud {
        size: f64,
        angle: [f64; 2],
        tone: f64,
        tones: V3,
    },
    Buds(Group),
}

#[derive(Clone, Copy, Debug)]
pub struct Shell {
    pub radius: f64,
    pub group: Group,
    /// No point of the ball is told as clear for further than this from the camera: a bud it has none of may come there
    pub sure: f64,
}

/// The Romanesco about a camera, in the view's units
#[derive(Clone, Debug)]
pub struct View {
    pub shells: Vec<Shell>,
    pub nodes: Vec<Node>,
    /// The whole about the camera, and the view as it is with larger balls, for a flight with no wall in these
    root: Spot,
    wider: OnceLock<Box<View>>,
}

/// What a point is told: how far a line may go from it, how far it is from the bud it ended in, and its color
#[derive(Clone, Copy, Debug)]
pub struct Told<T> {
    pub clear: T,
    pub own: T,
    pub tone: T,
}

/// Where a point's told from, going down: a group's buds, a node (and its group's off), or a bud, by the point in its
/// numbers and how big it is
#[derive(Clone, Copy)]
enum From<T> {
    Buds(Group),
    Node(usize, f64),
    Bud([T; 3], T),
}

fn real<T: Real>(v: V3) -> [T; 3] {
    v.map(T::of)
}

impl Node {
    fn new(spot: &Spot, hull: V3, inside: Inside) -> Node {
        let [x, y, _] = spot.floats();
        let out = (x * x + y * y).sqrt();
        let [c, s] = angle(spot);
        let [tx, ty, tz] = spot.turn;
        let ways = [plus(tx.map(|t| c * t), ty.map(|t| s * t)), plus(tx.map(|t| -s * t), ty.map(|t| c * t)), tz];
        // (at most so far that its square is a float: a cone so wide is flat here)
        Node { ways, out: spot.size.times(out).float().min(1e100), hull, inside }
    }

    /// Where a point lies from the camera: out from the axis, round it and up it, and how much further out than it
    fn off<T: Real>(&self, p: [T; 3]) -> ([T; 3], T) {
        let [a, b, c] = self.ways.map(|way| dot(real(way), p));
        let out = T::of(self.out);
        let far = ((out + a) * (out + a) + b * b).sqrt();
        ([a, b, c], (a * (out + out + a) + b * b).over(out + far + T::of(1e-30)))
    }

    /// How far a point is from the cone, off its group's
    fn told<T: Real>(&self, p: [T; 3]) -> T {
        let ([_, _, c], out) = self.off(p);
        let [side, foot, rim]: [T; 3] = real(self.hull);
        (side + T::of(HULL[0]) * out + T::of(HULL[1]) * c).most(foot - c).most(rim + out)
    }

    /// A point in the bud's own numbers
    fn own<T: Real>(&self, off: f64, p: [T; 3]) -> Option<([T; 3], T)> {
        let Inside::Bud { size, angle: [ex, ey], .. } = self.inside else { return None };
        let ([a, b, c], _) = self.off(p);
        let (size, far) = (T::of(size), T::of(self.out) + a);
        let up = (T::of(off) + T::of(self.hull[0]) - T::of(HULL[0]) * T::of(self.out)).over(T::of(HULL[1]));
        let (ex, ey) = (T::of(ex), T::of(ey));
        Some(([ex * far - ey * b, ey * far + ex * b, up + c].map(|x| x.over(size)), size))
    }
}

/// Which way out of a bud's axis the camera is
fn angle(spot: &Spot) -> [f64; 2] {
    let [x, y, _] = spot.floats();
    let out = (x * x + y * y).sqrt();
    if out > 0.0 { [x / out, y / out] } else { [1.0, 0.0] }
}

fn hull_of<T: Real>(q: [T; 3]) -> T {
    let out = (q[0] * q[0] + q[1] * q[1]).sqrt();
    let side = out * T::of(HULL[0]) + q[2] * T::of(HULL[1]);
    side.most(T::of(LOW) - q[2]).most(out - T::of(RIM))
}

/// So many steps up undone, 0 to 255 of them, for the shader: by ones and by sixteens
pub fn turns() -> [Turns; 2] {
    let power = |k: usize| (0..k).fold([1.0, 0.0], |z, _| times(z, STEPS.back[1]));
    [std::array::from_fn(power), std::array::from_fn(|k| power(16 * k))]
}

/// A whole's first bud, for the shader: a point in its numbers is by x + to, the rows of by; and how big it is
pub fn first_bud() -> ([V3; 3], V3, f64) {
    (STEPS.by, STEPS.to, STEPS.bud)
}

/// A bud of a whole's by a point: how far the point is from its cone (the whole is 1), the point in its numbers, and how
/// big it is
#[derive(Clone, Copy)]
struct By<T> {
    far: T,
    q: [T; 3],
    size: T,
}

/// The bud of a whole nearest to a point, by its cone, and the next one. They're of the four about the point in the lattice
/// the 5 spirals and the 8 make of them.
fn nearest<T: Real>(p: [T; 3]) -> [By<T>; 2] {
    let of = |x: f64| T::of(x);
    let out = (p[0] * p[0] + p[1] * p[1]).sqrt();
    let (off, along) = (out * of(CONE[0]) + p[2] * of(CONE[1]), out * of(CONE[1]) - p[2] * of(CONE[0]));
    let least = of(0.02) * dot(p, p).sqrt() + of(1e-30);
    let along = (along + of(HIGHER) * off.abs()).most(least);
    let up = of(-along.float().ln() / GROWTH.ln());
    let round = of(p[1].float().atan2(p[0].float()) / TAU);
    let fives = (up * of(8.0 * GOLDEN_PART - 3.0) - of(8.0) * round).floor().float() as i64;
    let eights = (up * of(2.0 - 5.0 * GOLDEN_PART) + of(5.0) * round).floor().float() as i64;
    let none = By { far: of(1e9), q: p, size: of(1.0) };
    let (mut best, mut next, mut which) = (none, none, -1);
    for corner in 0..4 {
        let k = 5 * (fives + (corner & 1)) + 8 * (eights + (corner >> 1));
        // (under the first bud: one of the first 13 beside it, that none of the others is)
        let k = match k {
            0.. => k.min(255),
            -3..0 => k + 3,
            -8..-3 if corner == 0 => k + 10,
            -5..-3 => k + 5,
            _ => k + 13 * ((12 - k) / 13),
        };
        let (q, size) = bud_of(p, k as usize);
        let it = By { far: size * hull_of(q), q, size };
        if k == which {
            continue;
        }
        if it.far < best.far {
            (next, best, which) = (best, it, k);
        } else if it.far < next.far {
            next = it;
        }
    }
    [best, next]
}

static TURNS: LazyLock<[Turns; 2]> = LazyLock::new(turns);

/// in_bud(), by the shader's numbers
fn bud_of<T: Real>(p: [T; 3], k: usize) -> ([T; 3], T) {
    let [[a, b], [c, d]] = [TURNS[0][k & 15], TURNS[1][k >> 4]].map(|z| z.map(T::of));
    let [x, y] = [a * c - b * d, a * d + b * c];
    let grown = (x * x + y * y).sqrt();
    let turned = [x * p[0] - y * p[1], x * p[1] + y * p[0], grown * p[2]];
    let q = plus(STEPS.by.map(|row| dot(real(row), turned)), real(STEPS.to));
    (q, T::of(STEPS.bud).over(grown))
}

impl View {
    /// The Romanesco about the map point eye, a view unit being size map units, as far as reach view units
    pub fn new(place: &Place, eye: V3, size: f64, reach: f64) -> View {
        let scale = place.unit.times(size);
        let root = Spot {
            at: place.at(eye),
            bits: place.bits,
            turn: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            size: Wide::new(1.0 / scale.value, -scale.exponent),
            tone: FIRST_TONE,
            tones: [0.0; 3],
        };
        View::about(root, reach)
    }

    fn about(root: Spot, reach: f64) -> View {
        let mut tree = Tree::of(root.clone(), reach, false);
        let mut view = View { shells: Vec::new(), nodes: Vec::new(), root, wider: OnceLock::new() };
        let mut radius = reach;
        let first = view.put(&tree);
        view.shells.push(Shell { radius: reach, group: first, sure: 2.0 * reach });
        for k in 1..SHELLS {
            let shell = reach / SHELL_STEP.powi(k as i32);
            // (nothing of it is nearer than this: a ball about the camera so big has all that any smaller one has)
            let clear = view.told([0.0; 3], 1e-3 * shell).clear;
            let to = shell.max(clear);
            let mut now = view.shells[k - 1];
            if to < radius {
                let closer = tree.closer(to);
                if view.nodes.len() + closer.nodes() <= MOST_NODES {
                    (tree, radius) = (closer, to);
                    now = Shell { radius: 0.0, group: view.put(&tree), sure: 2.0 * to };
                }
            }
            view.shells.push(Shell { radius: shell, ..now });
        }
        view
    }

    fn put(&mut self, tree: &Tree) -> Group {
        let first = self.nodes.len();
        let bud = |spot: &Spot| Inside::Bud {
            size: spot.size.float(),
            angle: angle(spot),
            tone: spot.tone,
            tones: spot.tones,
        };
        match tree {
            Tree::Bud(spot, _) => {
                self.nodes.push(Node::new(spot, off(spot, spot.hull()), bud(spot)));
                Group { first, count: 1, off: 0.0 }
            }
            Tree::Fork(branches, off) => {
                for b in branches {
                    self.nodes.push(match &b.tree {
                        Tree::Bud(spot, true) => Node::new(spot, b.hull, bud(spot)),
                        _ => Node::new(&b.bud, b.hull, Inside::Buds(Group::default())),
                    });
                }
                for (k, b) in branches.iter().enumerate() {
                    if !b.alone() {
                        self.nodes[first + k].inside = Inside::Buds(self.put(&b.tree));
                    }
                }
                Group { first, count: branches.len(), off: *off }
            }
            Tree::Within(cone, spot, tree) => {
                self.nodes.push(Node::new(spot, *cone, Inside::Buds(Group::default())));
                self.nodes[first].inside = Inside::Buds(self.put(tree));
                Group { first, count: 1, off: 0.0 }
            }
        }
    }

    fn shell<T: Real>(&self, p: [T; 3]) -> usize {
        shell_of(self.shells[0].radius, length(p.map(T::float))).min(self.shells.len() - 1)
    }

    /// What's known of a point by its ball, down to buds finest across
    pub fn told<T: Real>(&self, p: [T; 3], finest: f64) -> Told<T> {
        self.told_in(self.shell(p), p, finest)
    }

    pub fn told_in<T: Real>(&self, shell: usize, p: [T; 3], finest: f64) -> Told<T> {
        let of = |x: f64| T::of(x);
        let (half, fine, endless) = (of(0.5), of(finest), of(f64::INFINITY));
        let Shell { group, sure, .. } = self.shells[shell];
        let mut clear = of(sure) - dot(p, p).sqrt();
        let (mut first, mut tone) = (None, of(0.0));
        // Where it's gone down from: the ball's buds, then the one beside them on the way that the line may come to the
        // soonest; that's from the plane where it's the nearest on, and no nearer than the cones it lies in. Two a line
        // would creep over such a plane for long, in the open too.
        let (mut from, mut soonest, mut own) = (From::Buds(group), -endless, -endless);
        let (mut beside, mut later) = ((endless, own, from), endless);
        for _ in 0..2 {
            let mut other = |bound: T, own: T, from: From<T>| {
                if bound < beside.0 && first.is_none() {
                    later = later.least(beside.0);
                    beside = (bound, own, from);
                } else {
                    later = later.least(bound);
                }
            };
            let (mut q, mut size) = loop {
                from = match from {
                    From::Bud(q, size) => break (q, size),
                    From::Node(at, off) => match &self.nodes[at].inside {
                        Inside::Buds(inner) => From::Buds(*inner),
                        Inside::Bud { tone: its, tones, .. } => {
                            if first.is_none() {
                                tone = of(*its) + dot(real(*tones), p);
                            }
                            let Some((q, size)) = self.nodes[at].own(off, p) else { unreachable!() };
                            From::Bud(q, size)
                        }
                    },
                    From::Buds(group) => {
                        let (mut best, mut next) = ((endless, group.first), (endless, group.first));
                        for k in group.first..group.first + group.count {
                            let far = self.nodes[k].told(p);
                            if far < best.0 {
                                (next, best) = (best, (far, k));
                            } else if far < next.0 {
                                next = (far, k);
                            }
                        }
                        let off = of(group.off);
                        if group.count > 1 {
                            let its = own.most(off + next.0);
                            let bound = soonest.most(its.most(half * (next.0 - best.0)));
                            other(bound, its, From::Node(next.1, group.off));
                        }
                        // (nothing of a bud is out of its cone: those at a whole's foot would be)
                        own = own.most(off + best.0);
                        From::Node(best.1, group.off)
                    }
                };
            };
            for _ in 0..MOST_LEVELS {
                if own > of(START) * size || size < of(SMALL) * fine {
                    break;
                }
                let [best, next] = nearest(q);
                let its = own.most(size * next.far);
                let bound = soonest.most(its.most(half * size * (next.far - best.far)));
                other(bound, its, From::Bud(next.q, size * next.size));
                (q, own, size) = (best.q, own.most(size * best.far), size * best.size);
                if first.is_none() {
                    let seen = of(1.0 - smooth(0.1, 1.0, finest / size.float()));
                    let high = ((q[2] + of(CONE[0])).over(of(CONE[0]))).most(of(LEAST));
                    tone = tone + seen * of(ROUND) * (high - of(MIDDLE));
                }
            }
            clear = clear.least(own.most(soonest + fine));
            first = first.or(Some(own));
            if beside.0 + fine >= clear {
                break;
            }
            (soonest, own, from) = beside;
        }
        Told { clear: clear.least(later + fine), own: first.unwrap_or(own), tone }
    }

    /// No more than the distance from the view point p to the Romanesco (view units), told down to buds finest across
    pub fn distance<T: Real>(&self, p: [T; 3], finest: f64) -> T {
        self.told(p, finest).clear
    }

    /// The same for a flight: a ray's steps get ever smaller where it goes over from one bud to the next, in the open
    /// too, which a drone would take for a wall
    pub fn clear(&self, p: V3, finest: f64) -> f64 {
        let told = self.told(p, finest);
        if told.own > finest { told.clear.max(self.nearest(p, finest).sure) } else { told.clear }
    }

    /// How far the view point p is from the Romanesco and the way there (view units; None: it's in it)
    pub fn measure(&self, p: V3, finest: f64) -> Option<(f64, V3)> {
        if self.told(p, finest).own <= 0.0 {
            return None;
        }
        let Wall { far, to, .. } = self.nearest(p, finest);
        (far > 0.0 && far.is_finite()).then(|| (far, to.map(|x| x / far)))
    }

    fn nearest(&self, p: V3, finest: f64) -> Wall<'_> {
        let mut shell = self.shell(p);
        loop {
            let mut wall = Wall {
                view: self,
                p,
                finest,
                far: f64::INFINITY,
                to: [0.0; 3],
                sure: f64::INFINITY,
                looked: 0,
                gained: 0,
                left: BinaryHeap::new(),
            };
            wall.look(self.shells[shell].group, 0.0, &[]);
            while let Some(look) = wall.left.pop() {
                wall.look_at(look);
            }
            // (one further off than the ball is sure of: as the next bigger one has it)
            if wall.far > self.shells[shell].sure - length(p) {
                if shell > 0 {
                    shell -= 1;
                    continue;
                }
                let reach = WIDER * self.shells[0].radius;
                if reach < 1e200 {
                    return self
                        .wider
                        .get_or_init(|| Box::new(View::about(self.root.clone(), reach)))
                        .nearest(p, finest);
                }
            }
            wall.sure = wall.sure.min(wall.far);
            return wall;
        }
    }
}

fn smooth(low: f64, high: f64, x: f64) -> f64 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A bud's cone in the view: its tip, its axis and how big it is
#[derive(Clone, Copy, Debug)]
struct Cone {
    tip: V3,
    axis: V3,
    size: f64,
}

impl Cone {
    /// How far a point is from it, as hull() tells
    fn off(&self, p: V3) -> f64 {
        let from = plus(p, self.tip.map(|x| -x));
        let up = dot(from, self.axis);
        let out = (dot(from, from) - up * up).max(0.0).sqrt();
        (out * HULL[0] + up * HULL[1]).max(LOW * self.size - up).max(out - RIM * self.size)
    }
}

/// Where a bud's not drawn: where the next one's cone is nearer, and out of the one's it lies in (a view's nodes, or buds)
#[derive(Clone, Copy, Debug)]
enum Cut {
    Beside(usize, usize),
    Out(usize, f64),
    BudBeside(Cone, Cone),
    BudOut(Cone),
}

/// The nearest wall to a point, looked for bud by bud, the nearest cones first: a bud's tip is of the Romanesco where the
/// bud is drawn
struct Wall<'a> {
    view: &'a View,
    p: V3,
    finest: f64,
    far: f64,
    to: V3,
    /// Nothing is nearer than this: no cone that wasn't looked into
    sure: f64,
    looked: usize,
    gained: usize,
    left: BinaryHeap<Look>,
}

impl Wall<'_> {
    /// How far into where it's not drawn a point is (under 0: not in it), and how many times as fast as a point moves
    /// that changes at most
    fn past(&self, cut: &Cut, p: V3) -> (f64, f64) {
        let nodes = &self.view.nodes;
        match cut {
            Cut::Beside(own, next) => (nodes[*own].told(p) - nodes[*next].told(p), 2.0),
            Cut::Out(node, off) => (off + nodes[*node].told(p), 1.0),
            Cut::BudBeside(own, next) => (own.off(p) - next.off(p), 2.0),
            Cut::BudOut(cone) => (cone.off(p), 1.0),
        }
    }

    fn look(&mut self, group: Group, outer: f64, cuts: &[Cut]) {
        let range = group.first..group.first + group.count;
        let told: Vec<f64> = self.view.nodes[range.clone()].iter().map(|node| node.told(self.p)).collect();
        for (k, bound) in in_order(&told, group.off, outer, self.far) {
            if self.enough(bound) {
                return;
            }
            let at = group.first + k;
            let beside = range.clone().filter(|next| *next != at).map(|next| Cut::Beside(at, next));
            let mut cuts: Vec<Cut> = cuts.iter().copied().chain(beside).collect();
            let node = &self.view.nodes[at];
            match node.inside {
                Inside::Buds(inner) => {
                    cuts.push(Cut::Out(at, group.off));
                    self.look(inner, bound, &cuts);
                }
                Inside::Bud { size, angle: [c, s], .. } => {
                    let Some((q, _)) = node.own(group.off, self.p) else { continue };
                    let [out, round, up] = node.ways;
                    let turn = [
                        plus(out.map(|t| c * t), round.map(|t| -s * t)),
                        plus(out.map(|t| s * t), round.map(|t| c * t)),
                        up,
                    ];
                    let member = Member::new(usize::MAX, q, size);
                    let cone = Cone { tip: plus(self.p, back(q, size, turn)), axis: turn[2], size };
                    let _ = member.lies.set((turn, cone));
                    let whole = Rc::new(Whole { q, turn, own: cone, cuts });
                    let family = Rc::new(Family { whole, buds: vec![member] });
                    self.left.push(Look { bound, size, what: What::Bud(0, family) });
                }
            }
        }
    }

    /// Whether what's no nearer than bound needs no look
    fn enough(&self, bound: f64) -> bool {
        bound >= self.far
    }

    fn look_at(&mut self, look: Look) {
        let (outer, size) = (look.bound, look.size);
        if self.enough(outer) {
            return;
        }
        self.looked += 1;
        let waited = self.looked - self.gained;
        let gone_on = waited > MOST_PATIENCE;
        if gone_on || waited > PATIENCE && LITTLE * outer > self.far {
            self.sure = self.left.drain().map(|left| left.bound).fold(self.sure.min(outer), f64::min);
            // (nothing drawn found among as many: as near as the nearest it hasn't ruled out)
            if gone_on {
                let cone = match &look.what {
                    What::Bud(bud, family) => family.lies(*bud, self.p).1,
                    What::Higher(_, whole) | What::Lower(_, whole) => whole.own,
                };
                let to = plus(plus(cone.tip, cone.axis.map(|t| -ACROSS * cone.size * t)), self.p.map(|x| -x));
                (self.far, self.to) = (outer, to.map(|x| x * outer / length(to)));
            }
            return;
        }
        match look.what {
            What::Bud(bud, family) => self.bud(outer, size, bud, &family),
            What::Higher(from, whole) => {
                self.buds(&whole, outer, from..from + AT_ONCE);
                self.higher(whole, outer, from + AT_ONCE);
            }
            What::Lower(to, whole) => {
                let from = to.saturating_sub(AT_ONCE);
                self.buds(&whole, outer, from..to);
                self.lower(whole, outer, from);
            }
        }
    }

    /// A bud looked at: whether its tip is the nearest so far, and its buds put with those to look at
    fn bud(&mut self, outer: f64, size: f64, bud: usize, family: &Family) {
        let (turn, Cone { tip: at, .. }) = *family.lies(bud, self.p);
        let q = family.buds[bud].q;
        let to = plus(at, self.p.map(|x| -x));
        // (all of it is in a ball about its middle)
        let middle = plus(at, turn[2].map(|t| -ACROSS * size * t));
        let (mut drawn, mut near) = (true, Vec::with_capacity(family.whole.cuts.len() + 9));
        for cut in family.cuts(bud, self.p) {
            let (into, by) = self.past(&cut, middle);
            if into > by * ACROSS * size {
                return;
            }
            if into > -by * ACROSS * size {
                drawn = drawn && self.past(&cut, at).0 <= 1e-9 * size;
                near.push(cut);
            }
        }
        let tip = length(to);
        if drawn && tip < self.far {
            if tip < 0.995 * self.far {
                self.gained = self.looked;
            }
            (self.far, self.to) = (tip, to);
        }
        if size < (NEAREST * self.far.min(tip)).max(self.finest) {
            self.sure = self.sure.min(outer);
            return;
        }
        let up = steps_up(q).clamp(0.0, 1e6) as usize;
        let (from, to) = (up.saturating_sub(AT_ONCE), up + AT_ONCE + 1);
        let whole = Rc::new(Whole { q, turn, own: Cone { tip: at, axis: turn[2], size }, cuts: near });
        self.buds(&whole, outer, from..to);
        self.lower(whole.clone(), outer, from);
        self.higher(whole, outer, to);
    }

    /// Some of a whole's buds put with those to look at
    fn buds(&mut self, whole: &Rc<Whole>, outer: f64, some: Range<usize>) {
        // (and those beside them, which may cut them off)
        let first = some.start.saturating_sub(BESIDE[7] as usize);
        let size = whole.own.size;
        let of = |k: usize| {
            let (q, by) = in_bud(whole.q, k);
            Member::new(k, q, size * by)
        };
        let buds: Vec<Member> = (first..some.end + BESIDE[7] as usize).map(of).collect();
        let told: Vec<f64> = buds.iter().map(|bud| bud.size * most(hull(bud.q))).collect();
        let family = Rc::new(Family { whole: whole.clone(), buds });
        for (bud, bound) in in_order(&told, 0.0, outer, self.far).into_iter().filter(|x| some.contains(&(first + x.0)))
        {
            self.left.push(Look { bound, size: family.buds[bud].size, what: What::Bud(bud, family.clone()) });
        }
    }

    /// Those from so many steps up on: they're in the whole as it is again there
    fn higher(&mut self, whole: Rc<Whole>, outer: f64, from: usize) {
        let (size, by) = (whole.own.size, GROWTH.powi(-(from.min(100_000) as i32)));
        let [side, foot, rim] = hull(whole.q);
        let (foot, rim) = (foot - LOW + (LOW - STICKS[0]) * by, rim + RIM - (RIM + STICKS[1]) * by);
        let bound = outer.max(size * side.max(foot).max(rim));
        if size * by < self.finest {
            self.sure = self.sure.min(bound);
        } else if bound < self.far {
            self.left.push(Look { bound, size: size * by, what: What::Higher(from, whole) });
        }
    }

    /// Those under so many steps up: each as many times as far from the whole's tip as the first as it's as big
    fn lower(&mut self, whole: Rc<Whole>, outer: f64, to: usize) {
        if to == 0 {
            return;
        }
        let (size, by) = (whole.own.size, GROWTH.powi(1 - to.min(100_000) as i32));
        let bound = outer.max(size * (by * STEPS.off - length(whole.q)));
        if bound < self.far {
            self.left.push(Look { bound, size: size * by, what: What::Lower(to, whole) });
        }
    }
}

/// A bud of a whole's: which one, the point looked from in its numbers, and how big it is; how the view's axes lie in it
/// and its cone once they're asked for
struct Member {
    k: usize,
    q: V3,
    size: f64,
    lies: OnceCell<([V3; 3], Cone)>,
}

impl Member {
    fn new(k: usize, q: V3, size: f64) -> Member {
        Member { k, q, size, lies: OnceCell::new() }
    }
}

/// A whole: the point looked from in its numbers, how the view's axes lie in it, its cone, and where it's not drawn
struct Whole {
    q: V3,
    turn: [V3; 3],
    own: Cone,
    cuts: Vec<Cut>,
}

/// Some of a whole's buds, one after another
struct Family {
    whole: Rc<Whole>,
    buds: Vec<Member>,
}

impl Family {
    /// How the view's axes lie in one of its buds, and the bud's cone
    fn lies(&self, bud: usize, p: V3) -> &([V3; 3], Cone) {
        let Member { k, q, size, lies } = &self.buds[bud];
        lies.get_or_init(|| {
            let turn = buds_turn(*k, self.whole.turn);
            (turn, Cone { tip: plus(p, back(*q, *size, turn)), axis: turn[2], size: *size })
        })
    }

    /// Where one of its buds isn't drawn
    fn cuts(&self, bud: usize, p: V3) -> impl Iterator<Item = Cut> {
        let cone = self.lies(bud, p).1;
        let beside = BESIDE.iter().filter_map(move |by| bud.checked_add_signed(*by).filter(|j| *j < self.buds.len()));
        let beside = beside.map(move |j| Cut::BudBeside(cone, self.lies(j, p).1));
        // (only those at its foot stick out)
        let out = (self.buds[bud].k < BESIDE[7] as usize).then_some(Cut::BudOut(self.whole.own));
        self.whole.cuts.iter().copied().chain(beside).chain(out)
    }
}

/// What's to look at, and how far it is at least and how big
struct Look {
    bound: f64,
    size: f64,
    what: What,
}

/// A bud, or a whole's buds from so many steps up on, or those under so many
enum What {
    Bud(usize, Rc<Family>),
    Higher(usize, Rc<Whole>),
    Lower(usize, Rc<Whole>),
}

impl Look {
    /// How far off what's drawn of it may be: inside of its cone by some of how big it is
    fn likely(&self) -> f64 {
        self.bound + 0.15 * self.size.min(self.bound)
    }
}

/// (the likely nearest first)
impl Ord for Look {
    fn cmp(&self, other: &Look) -> Ordering {
        other.likely().total_cmp(&self.likely())
    }
}

impl PartialOrd for Look {
    fn partial_cmp(&self, other: &Look) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Look {
    fn eq(&self, other: &Look) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Look {}

/// How many steps up or down the buds round one are
const BESIDE: [isize; 8] = [-13, -8, -5, -3, 3, 5, 8, 13];

/// The way to a bud's tip from the point that lies at q in it
fn back(q: V3, size: f64, turn: [V3; 3]) -> V3 {
    std::array::from_fn(|k| -size * (0..3).map(|row| q[row] * turn[row][k]).sum::<f64>())
}

/// How the view's axes lie in a whole's k-th bud, by how they do in the whole
fn buds_turn(k: usize, turn: [V3; 3]) -> [V3; 3] {
    let (by, size) = bud_told(k);
    by.map(|row| std::array::from_fn(|j| (0..3).map(|i| size * row[i] * turn[i][j]).sum()))
}

/// Buds by how far a line has to go at least to what's drawn of each: to its cone (the one's they lie in too: outer),
/// and to where it's the nearest. Those nearer than far, the nearest first.
fn in_order(told: &[f64], off: f64, outer: f64, far: f64) -> Vec<(usize, f64)> {
    let nearest = told.iter().copied().fold(f64::INFINITY, f64::min);
    let bound = |&x: &f64| outer.max(off + x).max(0.5 * (x - nearest));
    let mut order: Vec<(usize, f64)> = told.iter().map(bound).enumerate().filter(|x| x.1 < far).collect();
    order.sort_by(|a, b| a.1.total_cmp(&b.1));
    order
}
