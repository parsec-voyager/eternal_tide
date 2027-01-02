//! A tube that fills a cube, folded from a thinner tube that's folded from a thinner one, without end: Hilbert's curve
//! of space (D. Hilbert, "Ueber die stetige Abbildung einer Linie auf ein Flächenstück", 1891, a dimension up) as a
//! solid. The cube is gone through in [`LANES`] lanes a side, two of the curve's orders at a time; the lanes are cubes
//! with a narrow gap between, and a plate across the gap where the tube goes on from one to the next. Every one of
//! those cubes and plates is again a tube folded from a thinner one, which comes in and leaves where the pieces before
//! and after it have theirs, and touches itself nowhere else. So it's one solid with canyons of every width between its
//! folds: a smaller canyon is there all along, and only too narrow to see from afar.
//!
//! What a piece is made of goes by where its tube comes in and leaves, and that's one of some hundred states
//! ([`Rules`]): a state's table says what's in each of its cells, a cell across each lane and each gap a side
//! ([`CELLS`]; a cell in two gaps at once is always open). That's all that's drawn and flown by, so any other such
//! table is another solid cut from cubes.
//!
//! A plate is as thick as a gap, which is as wide as a gap, a lane and a gap of its own tube: the second layer of a
//! cube's cells with the gaps on both sides. So it's told as a cube too, of which only that much is there ([`Cell`]).
//!
//! The cells of a level are all between the same planes, whatever's in them, as far as any is divided: so along each
//! axis a place is in a cell of its own ([`Axis`]), and a ball about the camera is given the planes next to it and
//! what's in the 8 cells that meet there ([`Ball`]), worked out from the whole numbers of the camera's place. A ray
//! goes from there through the open cells one by one ([`View::along`]).

use super::{NOTHING, Place, Real, SHELLS, Wide, shell_of};
use crate::chart::V3;
use crate::mandelbrot::to_float;
use crate::surface;
use dashu::integer::IBig;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Lanes a side of a cube; a lane and a gap are so many of a cube's [`PARTS`] across, the gap one of them
pub const LANES: i64 = 4;
pub const PARTS: i64 = LANES * LANES - 1;
/// How many times smaller each tube is than the last
pub const SMALLER: i64 = LANES + 1;
/// Cells a side: lanes and the gaps between them
pub const CELLS: usize = 2 * LANES as usize - 1;
/// What an open cell is cut by: nothing (it's outside), or a level, told by which of four colors it has
pub const OUTSIDE: i32 = -1;
/// The most pieces a cube is made of
const MOST_PIECES: usize = 127;
/// A gap is told apart from twice the finest thing's size on
const FINEST_GAP: f64 = 2.0;
/// The nearest point is told down to gaps this share of how far it is
const ENOUGH: f64 = 1.0e-3;
/// How much of a pixel past a cell's side a ray's next step starts
const OVER: f64 = 0.01;

type Spot = [i64; 3];

/// A piece of a tube by where its thinner one comes in and leaves: a cube, or a plate across the axis it goes along.
/// Each end: the face (twice its axis, one more on the far side), the lane there, and the lane of every finer tube in
/// that
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Piece {
    plate: bool,
    ends: [(usize, Spot, Spot); 2],
}

/// What each state's cells hold: another state, or none
pub struct Rules {
    pub cells: Vec<[Option<u16>; CELLS * CELLS * CELLS]>,
}

/// The corners of a unit cube, or of its square across an axis, one beside the other from one to another beside it
fn round(from: Spot, to: Spot, flat: Option<usize>) -> Vec<Spot> {
    let along = (0..3).find(|k| from[*k] != to[*k]).expect("two corners");
    let over: Vec<usize> = [1, 2].map(|k| (along + k) % 3).into_iter().filter(|k| Some(*k) != flat).collect();
    let mut all = vec![from];
    let steps = if flat.is_none() {
        vec![over[0], over[1], over[0], along, over[0], over[1], over[0]]
    } else {
        vec![over[0], along, over[0]]
    };
    for k in steps {
        let mut next = *all.last().unwrap();
        next[k] = 1 - next[k];
        all.push(next);
    }
    all
}

/// Hilbert's curve through the lanes of a cube, or of a plate across an axis, from a corner to one beside it
fn curve(from: Spot, to: Spot, flat: Option<usize>) -> Vec<Spot> {
    let corner = |p: Spot| p.map(|x| x / (LANES - 1));
    let blocks = round(corner(from), corner(to), flat);
    // Each block of two lanes a side has a corner to come in by, and one beside it to leave by, next to the next
    // block's
    fn ways(blocks: &[Spot], enter: Spot, to: Spot, flat: Option<usize>, found: &mut Vec<[Spot; 2]>) -> bool {
        for k in (0..3).filter(|k| Some(*k) != flat) {
            let mut leave = enter;
            leave[k] = 1 - leave[k];
            found.push([enter, leave]);
            let Some(next) = blocks.get(1) else {
                if leave == to {
                    return true;
                }
                found.pop();
                continue;
            };
            let step = (0..3).find(|k| blocks[0][*k] != next[*k]).unwrap();
            if leave[step] == next[step] {
                let mut enter = leave;
                enter[step] = 1 - enter[step];
                if ways(&blocks[1..], enter, to, flat, found) {
                    return true;
                }
            }
            found.pop();
        }
        false
    }
    let mut found = Vec::new();
    assert!(ways(&blocks, corner(from), corner(to), flat, &mut found), "no way from {from:?} to {to:?}");
    let through = |(block, [enter, leave]): (&Spot, &[Spot; 2])| {
        round(*enter, *leave, flat)
            .into_iter()
            .map(|p| std::array::from_fn(|k| 2 * block[k] + p[k]))
            .collect::<Vec<_>>()
    };
    blocks.iter().zip(&found).flat_map(through).collect()
}

impl Piece {
    /// The lane its tube comes in by or leaves by
    fn lane(&self, end: usize) -> Spot {
        let (face, mut lane, _) = self.ends[end];
        lane[face / 2] = if self.plate || face % 2 == 0 { 0 } else { LANES - 1 };
        lane
    }

    fn flat(&self) -> Option<usize> {
        self.plate.then_some(self.ends[0].0 / 2)
    }

    /// Whether there's such a one: the curve goes from a corner to one beside it, and, as each step along it changes
    /// the sum of a lane's numbers by one, so the finer tubes' ends have to fit too
    fn can_be(&self) -> bool {
        let (from, to) = (self.lane(0), self.lane(1));
        let odd = |(face, _, finer): (usize, Spot, Spot)| (finer.iter().sum::<i64>() + face as i64) % 2;
        (0..3).filter(|k| from[*k] != to[*k]).count() == 1 && odd(self.ends[0]) == odd(self.ends[1])
    }

    /// The pieces it's made of, in order along the tube, each by its cell
    fn pieces(&self) -> Vec<(Spot, Piece)> {
        let flat = self.flat();
        let lanes = curve(self.lane(0), self.lane(1), flat);
        let face = |from: Spot, to: Spot| {
            (0..3).find(|k| from[*k] != to[*k]).map(|k| 2 * k + (to[k] > from[k]) as usize).unwrap()
        };
        // (a plate's only layer is the second)
        let cell = |lane: Spot| -> Spot { std::array::from_fn(|k| 2 * (lane[k] + (Some(k) == flat) as i64)) };
        let across = |lane: Spot, face: usize| {
            let mut at = cell(lane);
            at[face / 2] += if face % 2 == 1 { 1 } else { -1 };
            at
        };
        // Every piece's cell, whether it's a plate, and the faces it's gone through by
        let mut all: Vec<(Spot, bool, [usize; 2])> = Vec::new();
        let (first, last) = (self.ends[0].0, self.ends[1].0);
        if self.plate {
            all.push((across(lanes[0], first), true, [first, first ^ 1]));
        }
        for (i, lane) in lanes.iter().enumerate() {
            let enter = if i == 0 { first } else { face(*lane, lanes[i - 1]) };
            let leave = lanes.get(i + 1).map_or(last, |next| face(*lane, *next));
            all.push((cell(*lane), false, [enter, leave]));
            if i + 1 < lanes.len() || self.plate {
                all.push((across(*lane, leave), true, [leave ^ 1, leave]));
            }
        }
        // Where the tube goes from each to the next: its ends are given, between them it's by lanes in the corners,
        // those the finer tubes keep to as far as can be
        let corners = |axis: usize| {
            [0, 1, 2, 3].map(|k| {
                let mut lane = [0; 3];
                lane[(axis + 1) % 3] = (LANES - 1) * (k & 1);
                lane[(axis + 2) % 3] = (LANES - 1) * (k >> 1);
                lane
            })
        };
        type Way = (Spot, Spot);
        let ends = self.ends.map(|(_, _, finer)| (finer, finer));
        let mut reached: Vec<BTreeMap<Way, (usize, Way)>> = vec![BTreeMap::from([(ends[0], (0, ends[0]))])];
        for (i, (_, plate, faces)) in all.iter().enumerate() {
            let to: Vec<Way> = if i + 1 == all.len() {
                vec![ends[1]]
            } else {
                let corners = corners(faces[1] / 2);
                corners.iter().flat_map(|a| corners.map(|b| (*a, b))).collect()
            };
            let mut next: BTreeMap<Way, (usize, Way)> = BTreeMap::new();
            for (from, (cost, _)) in &reached[i] {
                for to in &to {
                    let piece = Piece { plate: *plate, ends: [(faces[0], from.0, from.1), (faces[1], to.0, to.1)] };
                    let cost = cost + (to.0 != to.1) as usize;
                    if piece.can_be() && next.get(to).is_none_or(|found| cost < found.0) {
                        next.insert(*to, (cost, *from));
                    }
                }
            }
            reached.push(next);
        }
        let mut way = ends[1];
        let mut made: Vec<(Spot, Piece)> = Vec::new();
        for (i, (cell, plate, faces)) in all.iter().enumerate().rev() {
            let from = reached[i + 1].get(&way).expect("a way through").1;
            made.push((*cell, Piece { plate: *plate, ends: [(faces[0], from.0, from.1), (faces[1], way.0, way.1)] }));
            way = from;
        }
        made.reverse();
        made
    }
}

/// A cell's place in a state's table
pub fn place_of(cell: Spot) -> usize {
    cell.iter().rev().fold(0, |sum, x| sum * CELLS + *x as usize)
}

impl Rules {
    /// Hilbert's curve, from one corner of the whole to one beside it: the whole is state 0
    pub fn hilbert() -> &'static Rules {
        static RULES: OnceLock<Rules> = OnceLock::new();
        RULES.get_or_init(|| {
            let whole = Piece { plate: false, ends: [(0, [0; 3], [0; 3]), (1, [0; 3], [0, LANES - 1, 0])] };
            let mut states = vec![whole];
            let mut known = BTreeMap::from([(whole, 0)]);
            let mut cells = Vec::new();
            while cells.len() < states.len() {
                let mut table = [None; CELLS * CELLS * CELLS];
                for (cell, piece) in states[cells.len()].pieces() {
                    let state = *known.entry(piece).or_insert_with(|| {
                        states.push(piece);
                        states.len() as u16 - 1
                    });
                    table[place_of(cell)] = Some(state);
                }
                cells.push(table);
            }
            Rules { cells }
        })
    }
}

/// What a place's cell along an axis is: a lane, a gap, or the outside of it all below or above
#[derive(Clone, Copy, PartialEq, Debug)]
enum Cell {
    Lane,
    Gap,
    Below,
    Above,
}

impl Cell {
    /// The first and last of its own cells: a gap is the second lane of a cube and the gaps on both sides
    fn own(self) -> Option<(i64, i64)> {
        match self {
            Cell::Lane => Some((0, CELLS as i64 - 1)),
            Cell::Gap => Some((1, 3)),
            Cell::Below | Cell::Above => None,
        }
    }

    /// Where it starts and ends, in parts of the cube it's told as
    fn parts(self) -> (f64, f64) {
        match self {
            Cell::Lane => (0.0, PARTS as f64),
            Cell::Gap => ((LANES - 1) as f64, 2.0 * LANES as f64),
            Cell::Below => (f64::NEG_INFINITY, 0.0),
            Cell::Above => (0.0, f64::INFINITY),
        }
    }
}

/// Where a camera is along an axis among the cells of a level: in the middle one of three
#[derive(Clone, Debug)]
struct Axis {
    /// How far from the start of the cube that the middle cell is told as, in parts
    at: IBig,
    cells: [Cell; 3],
}

impl Axis {
    /// Among the whole's, at being from its start
    fn new(at: IBig, bits: usize) -> Axis {
        let cells = if at < IBig::ZERO {
            [Cell::Below, Cell::Below, Cell::Lane]
        } else if at >= IBig::from(PARTS) << bits {
            return Axis { at: at - (IBig::from(PARTS) << bits), cells: [Cell::Lane, Cell::Above, Cell::Above] };
        } else {
            [Cell::Below, Cell::Lane, Cell::Above]
        };
        Axis { at, cells }
    }

    /// How far down and up the middle cell ends, in parts
    fn ends(&self, bits: i64) -> [f64; 2] {
        let (from, to) = self.cells[1].parts();
        let off = |end: f64| &self.at - (IBig::from(end as i64) << bits as usize);
        [
            if from.is_finite() { to_float(&off(from), bits) } else { f64::INFINITY },
            if to.is_finite() { -to_float(&off(to), bits) } else { f64::INFINITY },
        ]
    }

    /// Down to the next level's cells: which of the three each was in, and which of its own it is
    fn deeper(&mut self, bits: usize) -> [(usize, Option<i64>); 3] {
        let middle = self.cells[1];
        let of = |k: usize, last: bool| (k, self.cells[k].own().map(|(from, to)| if last { to } else { from }));
        let Some((first, last)) = middle.own() else {
            self.at *= IBig::from(SMALLER);
            return self.told([of(0, true), (1, None), of(2, false)]);
        };
        let part = i64::try_from(&self.at >> bits).expect("within a cube");
        let (lane, gap) = (part / LANES, (part % LANES == LANES - 1) as i64);
        let cell = 2 * lane + gap;
        let start = SMALLER * LANES * lane + gap * LANES * (LANES - 1);
        self.at = &self.at * IBig::from(SMALLER) - (IBig::from(start) << bits);
        let below = if cell > first { (1, Some(cell - 1)) } else { of(0, true) };
        let above = if cell < last { (1, Some(cell + 1)) } else { of(2, false) };
        self.told([below, (1, Some(cell)), above])
    }

    fn told(&mut self, from: [(usize, Option<i64>); 3]) -> [(usize, Option<i64>); 3] {
        self.cells = from.map(|(of, cell)| match cell {
            None => self.cells[of],
            Some(cell) if cell % 2 == 1 => Cell::Gap,
            Some(_) => Cell::Lane,
        });
        from
    }
}

/// A view's ball: the 8 cells about the corner nearest the camera of those of the first level that's small enough,
/// which hold all of it
#[derive(Clone, Debug)]
pub struct Ball {
    pub radius: f64,
    /// How big that level's cubes are (view units), and the level
    pub side: f64,
    pub level: i64,
    /// Along each axis, from the camera: where the lower cell starts, where it ends and the upper one starts, and where
    /// that ends
    pub low: V3,
    pub between: V3,
    pub high: V3,
    /// Where the cubes that the lower and the upper cells are told as start, and which are gaps
    pub starts: [V3; 2],
    pub gaps: [[bool; 3]; 2],
    /// Each cell's state, by x, then y, then z: one of the rules', or what cut it ([`OUTSIDE`], else -2 less its color)
    pub states: [i32; 8],
    /// It holds the whole instead, far smaller than itself maybe: from low to high, its state the first
    pub whole: bool,
}

impl Ball {
    /// Of a level's cells about the camera: their cubes' side (view units), how far down and up the camera's ends
    fn new(radius: f64, side: f64, level: i64, axes: &[Axis; 3], ends: [[f64; 2]; 3], states: &[i32; 27]) -> Ball {
        let part = side / PARTS as f64;
        // (the whole among the outside: a ball may hold all of it)
        let whole = level == 0 && side < 2.0 * radius;
        let mut ball = Ball {
            radius,
            side,
            level,
            low: [0.0; 3],
            between: [0.0; 3],
            high: [0.0; 3],
            starts: [[0.0; 3]; 2],
            gaps: [[false; 3]; 2],
            states: [if whole { 0 } else { OUTSIDE }; 8],
            whole,
        };
        let mut first = [0; 3];
        for a in 0..3 {
            let [down, up] = ends[a];
            if whole {
                let lane = axes[a].cells.iter().position(|cell| *cell == Cell::Lane).unwrap();
                ball.low[a] = [up, -down, -down - side][2 - lane];
                ball.high[a] = ball.low[a] + side;
                (ball.between[a], ball.starts[0][a], ball.starts[1][a]) = (ball.high[a], ball.low[a], ball.low[a]);
                continue;
            }
            first[a] = (up < down) as usize;
            ball.between[a] = if first[a] == 1 { up } else { -down };
            let cells = [axes[a].cells[first[a]], axes[a].cells[first[a] + 1]];
            let parts = cells.map(Cell::parts);
            ball.low[a] = ball.between[a] - (parts[0].1 - parts[0].0) * part;
            ball.high[a] = ball.between[a] + (parts[1].1 - parts[1].0) * part;
            (ball.starts[0][a], ball.starts[1][a]) =
                (ball.between[a] - parts[0].1 * part, ball.between[a] - parts[1].0 * part);
            ball.gaps =
                [0, 1].map(|k| std::array::from_fn(|b| if a == b { cells[k] == Cell::Gap } else { ball.gaps[k][b] }));
        }
        if !whole {
            ball.states = std::array::from_fn(|k| {
                let [x, y, z] = std::array::from_fn(|a| first[a] + (k >> (2 - a) & 1));
                states[9 * x + 3 * y + z]
            });
        }
        ball
    }

    /// One of its cells, the upper one or the lower along each axis
    fn room<T: Real>(&self, upper: [bool; 3], state: i32) -> Room<T> {
        let pick = |below: &V3, above: &V3| std::array::from_fn(|a| T::of(if upper[a] { above[a] } else { below[a] }));
        Room {
            low: pick(&self.low, &self.between),
            high: pick(&self.between, &self.high),
            start: pick(&self.starts[0], &self.starts[1]),
            gap: std::array::from_fn(|a| self.gaps[upper[a] as usize][a]),
            side: T::of(self.side),
            state,
            level: self.level,
        }
    }
}

/// The tube about a camera, in the view's units
#[derive(Clone, Debug)]
pub struct View {
    pub balls: Vec<Ball>,
}

/// Which color the walls have that a level's cells are cut from a cube of it by
fn cut_by(level: i64) -> i32 {
    -2 - level.rem_euclid(4) as i32
}

/// A box on its way down: the cell a point is in
struct Room<T> {
    low: [T; 3],
    high: [T; 3],
    start: [T; 3],
    gap: [bool; 3],
    side: T,
    state: i32,
    level: i64,
}

impl View {
    /// The tube about the map point eye, a view unit being size map units, as far as reach view units
    pub fn new(place: &Place, eye: V3, size: f64, reach: f64) -> View {
        let rules = Rules::hilbert();
        let bits = place.bits as usize;
        let one = IBig::ONE << bits;
        // (the whole is from -1 to 1)
        let mut axes = place.at(eye).map(|x| Axis::new(((x + &one) * IBig::from(PARTS)) >> 1, bits));
        let mut side = Wide::new(2.0, 0).over(place.unit.times(size));
        let inside = |k: usize, axes: &[Axis; 3]| (0..3).all(|a| axes[a].cells[beside(k)[a]] == Cell::Lane);
        let mut states: [i32; 27] = std::array::from_fn(|k| if inside(k, &axes) { 0 } else { OUTSIDE });
        let mut balls: Vec<Ball> = Vec::new();
        for level in 0.. {
            let now = side.float();
            let part = now / PARTS as f64;
            let ends = axes.each_ref().map(|axis| axis.ends(place.bits).map(|x| x * part));
            while balls.len() < SHELLS {
                let radius = reach / super::SHELL_STEP.powi(balls.len() as i32);
                let ball = Ball::new(radius, now, level, &axes, ends, &states);
                let open = (0..8).all(|k| {
                    let met = (0..3).all(|a| {
                        let upper = k >> (2 - a) & 1 == 1;
                        ball.between[a].abs() < radius || (ball.between[a] > 0.0) != upper
                    });
                    !met || ball.states[k] < 0
                });
                if !ball.whole && !open && part >= 2.0 * radius {
                    break;
                }
                balls.push(ball);
            }
            if balls.len() == SHELLS {
                break;
            }
            let from = axes.each_mut().map(|axis| axis.deeper(bits));
            states = std::array::from_fn(|k| {
                let [x, y, z] = std::array::from_fn(|a| from[a][beside(k)[a]]);
                let was = states[9 * x.0 + 3 * y.0 + z.0];
                let (Some(x), Some(y), Some(z)) = (x.1, y.1, z.1) else { return OUTSIDE };
                if was < 0 {
                    was
                } else {
                    rules.cells[was as usize][place_of([x, y, z])].map_or(cut_by(level), i32::from)
                }
            });
            side = side.times(1.0 / SMALLER as f64);
        }
        View { balls }
    }

    /// The view in numbers a shader's float32 holds: what's cut down is still further off than the view reaches
    pub fn drawn(&self) -> View {
        let held = |v: V3| v.map(|x| x.clamp(-1.0e15, 1.0e15));
        let mut view = self.clone();
        for ball in &mut view.balls {
            (ball.low, ball.between, ball.high) = (held(ball.low), held(ball.between), held(ball.high));
            ball.starts = ball.starts.map(held);
        }
        view
    }

    /// The cell of its ball's that a point is in, and that ball
    fn first<T: Real>(&self, p: [T; 3]) -> (Room<T>, &Ball) {
        let ball = &self.balls[shell_of(self.balls[0].radius, super::length(p.map(T::float)))];
        let upper: [bool; 3] = std::array::from_fn(|a| !ball.whole && !(p[a] < T::of(ball.between[a])));
        (ball.room(upper, ball.states[upper.iter().fold(0, |sum, x| 2 * sum + *x as usize)]), ball)
    }

    /// How far a ray goes on from its point far along it before it may meet the tube (None: that's in it), told down to
    /// gaps twice finest wide
    pub fn along<T: Real>(&self, from: [T; 3], way: [T; 3], far: T, finest: f64) -> Option<T> {
        let p: [T; 3] = std::array::from_fn(|a| from[a] + way[a] * far);
        let (mut cell, ball) = self.first(p);
        let finest = finest.max(NOTHING * ball.radius);
        let (zero, never) = (T::of(0.0), T::of(1.0e30));
        // How far on it crosses a plane (never: not ahead)
        let cross = |a: usize, plane: T| if way[a] == zero { never } else { (plane - p[a]).over(way[a]) };
        if ball.whole && (0..3).any(|a| p[a] < cell.low[a] || p[a] > cell.high[a]) {
            // On to the whole's near side, if that's ahead
            let (mut enter, mut leave) = (zero, never);
            for a in 0..3 {
                let (one, other) = (cross(a, cell.low[a]), cross(a, cell.high[a]));
                if way[a] == zero {
                    if p[a] < cell.low[a] || p[a] > cell.high[a] {
                        return Some(never);
                    }
                } else {
                    (enter, leave) = (enter.most(one.least(other)), leave.least(one.most(other)));
                }
            }
            return Some(if enter < leave { enter } else { never });
        }
        while cell.state >= 0 {
            if cell.side.float() / (PARTS as f64) < FINEST_GAP * finest {
                return None;
            }
            cell = cell.deeper(p);
        }
        Some((0..3).fold(never, |on, a| {
            let ahead = if way[a] > zero { cell.high[a] } else { cell.low[a] };
            on.least(cross(a, ahead).most(zero))
        }))
    }
}

/// Which of each axis's three cells the k-th of 27 is in
fn beside(k: usize) -> [usize; 3] {
    [k / 9, k / 3 % 3, k % 3]
}

impl<T: Real> Room<T> {
    /// The cell of its own that a point in it is in
    fn deeper(&self, p: [T; 3]) -> Room<T> {
        let part = self.side.over(T::of(PARTS as f64));
        self.own(std::array::from_fn(|a| {
            let (first, last) = if self.gap[a] { (1, 3) } else { (0, CELLS as i64 - 1) };
            let parts = ((p[a] - self.start[a]).over(part)).float();
            let lane = (parts / LANES as f64).floor();
            let gap = parts - LANES as f64 * lane >= (LANES - 1) as f64;
            // (a rounding past the box's own side is in it still)
            (2 * lane as i64 + gap as i64).clamp(first, last)
        }))
    }

    /// One of its own cells
    fn own(&self, cell: Spot) -> Room<T> {
        let part = self.side.over(T::of(PARTS as f64));
        let side = self.side.over(T::of(SMALLER as f64));
        let parts = |count: i64| T::of(count as f64) * part;
        let gap = cell.map(|x| x % 2 == 1);
        let low: [T; 3] =
            std::array::from_fn(|a| self.start[a] + parts(LANES * (cell[a] / 2) + if gap[a] { LANES - 1 } else { 0 }));
        let before = T::of((LANES - 1) as f64 / PARTS as f64) * side;
        Room {
            low,
            high: std::array::from_fn(|a| low[a] + parts(if gap[a] { 1 } else { LANES - 1 })),
            start: std::array::from_fn(|a| if gap[a] { low[a] - before } else { low[a] }),
            gap,
            side,
            state: Rules::hilbert().cells[self.state as usize][place_of(cell)].map_or(cut_by(self.level), i32::from),
            level: self.level + 1,
        }
    }
}

impl View {
    /// How far the view point p is from the tube and where it's nearest, told down to gaps twice finest wide, or some
    /// thousandth as wide as it's far (0: in it)
    fn nearest(&self, p: V3, finest: f64) -> (f64, V3) {
        let away = super::length(p);
        let mut last = (f64::INFINITY, p);
        for ball in self.balls[..=shell_of(self.balls[0].radius, away)].iter().rev() {
            let mut best = (f64::INFINITY, p);
            for (k, state) in ball.states.iter().enumerate().take(if ball.whole { 1 } else { 8 }) {
                let upper: [bool; 3] = std::array::from_fn(|a| k >> (2 - a) & 1 == 1);
                let room = ball.room(upper, *state);
                if *state >= 0 {
                    room.nearest(p, finest, &mut best);
                }
            }
            last = (best.0.sqrt(), best.1);
            // (what's nearer than the ball's side is in it)
            if last.0 <= ball.radius - away {
                break;
            }
        }
        last
    }

    /// No more than the distance from the view point p to the tube (view units; 0: in it)
    pub fn distance(&self, p: V3, finest: f64) -> f64 {
        self.nearest(p, finest).0
    }

    /// How far the view point p is from the tube and the way there (None: in it)
    pub fn measure(&self, p: V3, finest: f64) -> Option<(f64, V3)> {
        let (far, at) = self.nearest(p, finest);
        (far > 0.0).then(|| (far, std::array::from_fn(|k| (at[k] - p[k]) / far)))
    }

    /// Where a ray meets the tube, within far, a pixel being so many radians; and in how many steps
    pub fn met<T: Real>(&self, from: [T; 3], way: [T; 3], pixel: f64, far: f64) -> (Option<f64>, usize) {
        let mut along = T::of(0.0);
        for step in 1..=surface::MOST_STEPS {
            let fine = pixel * along.float();
            let Some(on) = self.along(from, way, along, surface::FINE * fine) else {
                return (Some(along.float()), step);
            };
            along = along + on + T::of(OVER * fine);
            if along.float() > far {
                return (None, step);
            }
        }
        (Some(along.float()), surface::MOST_STEPS)
    }
}

impl Room<f64> {
    /// The square of how far p is from the nearest of the tube in it and where that is, if it's nearer than the best so
    /// far
    fn nearest(&self, p: V3, finest: f64, best: &mut (f64, V3)) {
        let at: V3 = std::array::from_fn(|a| p[a].clamp(self.low[a], self.high[a]));
        let far = (0..3).map(|a| (p[a] - at[a]).powi(2)).sum::<f64>();
        if far >= best.0 {
            return;
        }
        let part = self.side / PARTS as f64;
        if part < (FINEST_GAP * finest).max(ENOUGH * far.sqrt()) {
            *best = (far, at);
            return;
        }
        // Its cells, the nearest first
        let mut cells: [(f64, Spot); MOST_PIECES] = [(0.0, [0; 3]); MOST_PIECES];
        let mut count = 0;
        let squares: [[f64; CELLS]; 3] = std::array::from_fn(|a| {
            let (first, last) = if self.gap[a] { (1, 3) } else { (0, CELLS as i64 - 1) };
            std::array::from_fn(|cell| {
                let cell = cell as i64;
                if cell < first || cell > last {
                    return f64::INFINITY;
                }
                let from = self.start[a] + part * (LANES * (cell / 2) + (cell % 2) * (LANES - 1)) as f64;
                let to = from + part * if cell % 2 == 1 { 1.0 } else { (LANES - 1) as f64 };
                (from - p[a]).max(p[a] - to).max(0.0).powi(2)
            })
        });
        let table = &Rules::hilbert().cells[self.state as usize];
        for (z, far_z) in squares[2].iter().enumerate().filter(|(_, far)| **far < best.0) {
            for (y, far_y) in squares[1].iter().enumerate().filter(|(_, far)| *far + far_z < best.0) {
                for (x, far_x) in squares[0].iter().enumerate().filter(|(_, far)| *far + far_y + far_z < best.0) {
                    let cell = [x as i64, y as i64, z as i64];
                    if table[place_of(cell)].is_some() {
                        cells[count] = (far_x + far_y + far_z, cell);
                        count += 1;
                    }
                }
            }
        }
        cells[..count].sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for (far, cell) in &cells[..count] {
            if *far >= best.0 {
                break;
            }
            self.own(*cell).nearest(p, finest, best);
        }
    }
}
