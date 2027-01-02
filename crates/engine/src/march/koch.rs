//! A land of pyramids with pyramids on every face, without end: Koch's curve (H. von Koch, "Sur une courbe continue
//! sans tangente, obtenue par une construction géométrique élémentaire", 1904) a dimension up. Three sorts of face make
//! one another ([`Face`]), each in the whole numbers of one cube's axes:
//!
//! - a triangle with sides alike ([`Face::Triangle`], a cube's corner cut off): three half as big at its corners, and
//!   on its middle a cube's corner stands, three half squares;
//! - a half square ([`Face::Half`]): a square in its middle, and five of its own sort a third as big about that, all
//!   flat;
//! - a square ([`Face::Square`]): twelve of its own sort a quarter as big round its edge, and on its middle stands half
//!   an octahedron, four triangles.
//!
//! The ground is a plane tiled with triangles. So the smaller pyramids are there all along, and only too small to see
//! from afar.
//!
//! Everything that stands on a face is under the lowest pyramid that holds its biggest one's tip and its own sides
//! ([`over`]): that's the least convex shape round it all, as low as 26 to 35 degrees at its sides, and no two of a
//! face's own overlap, as they meet at 125 degrees or more. So which of them a point is under is told at once
//! ([`Face::own_at`]), a ray goes from one to the next, and only what's under the last one is looked at closer
//! ([`View::along`]).
//!
//! A ball about the camera starts from the smallest faces that hold all of the land it meets ([`Ball`]), each with the
//! camera's place among its own numbers, worked out in whole numbers all the way down.

use super::{NOTHING, Place, Real, SHELL_STEP, SHELLS, Wide, dot, length, plus, real3, shell_of, turned};
use crate::chart::V3;
use crate::mandelbrot::to_float;
use crate::surface;
use dashu::base::SquareRoot;
use dashu::integer::{IBig, UBig};
use std::sync::OnceLock;

/// A sort of face, in numbers of its own (x, y, z), always the same way round
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Face {
    /// The plane x + y + z = 1, all of it, tiled with triangles a whole number apart
    Ground,
    /// The same plane where x, y and z are 0 or more
    Triangle,
    /// z = 0 where x and y are 0 or more and come to 1 or less
    Half,
    /// z = 0 where |x| + |y| is 1 or less
    Square,
}

/// One of a face's own faces: its sort, how many times smaller it is, and its own numbers by the bigger one's: each one
/// of them as many times as big, or that less than nothing, and a whole number more; and whether it stands on the face
#[derive(Clone, Copy, Debug)]
pub struct Own {
    pub face: Face,
    pub smaller: i64,
    pub axes: [usize; 3],
    pub signs: [i64; 3],
    pub more: [i64; 3],
    pub stands: bool,
    /// Turned half about the way the ground faces first: every other of its triangles
    pub about: bool,
}

/// A ball starts from the faces that meet it, each of them split into its own while it's over BIGGEST times the ball's
/// radius (so that a float32 still holds where it is), or while it's over SMALLEST times that and no more than FEW of
/// its own meet the ball
const BIGGEST: f64 = 200.0;
const SMALLEST: f64 = 1.0;
const FEW: usize = 1;
/// A face is told apart from what it's on while one of its numbers is this many times the finest thing's size
pub const FINEST: f64 = 1.0;
/// The most faces all of a view's balls start from together (the shader's): over corners of the land, where the most
/// meet, it's 8 a ball
pub const MOST_FIRST: usize = 64;
/// How much of a pixel past where it goes over to another face a ray's next step starts
const OVER: f64 = 0.005;
/// The nearest point is told down to faces this share of how far it is
const ENOUGH: f64 = 1.0e-3;
/// How far a float32's roundings may put a point behind a face that its ray came to, in the face's numbers
const ROUNDED: f64 = 4.0e-7;
/// From higher up than so many of its own numbers the ground's are taken bigger, so that a float32 still tells how high
/// that is. Its triangles are far under a pixel from there, so how big they are doesn't matter
const HIGHEST: f64 = 3.0e5;

impl Face {
    /// Its own faces (the ground's are without end: [`tiles_about`])
    pub fn own(self) -> &'static [Own] {
        static ALL: OnceLock<[Vec<Own>; 3]> = OnceLock::new();
        let all = ALL.get_or_init(|| {
            let flat = |face, smaller, signs, more| Own {
                face,
                smaller,
                axes: [0, 1, 2],
                signs,
                more,
                stands: false,
                about: false,
            };
            let mut triangle = Vec::new();
            for k in 0..3 {
                let more = std::array::from_fn(|a| -((a == k) as i64));
                triangle.push(flat(Face::Triangle, 2, [1; 3], more));
            }
            for k in 0..3 {
                let axes = [(k + 1) % 3, (k + 2) % 3, k];
                triangle.push(Own {
                    face: Face::Half,
                    smaller: 2,
                    axes,
                    signs: [-1, -1, 1],
                    more: [1, 1, -1],
                    stands: true,
                    about: false,
                });
            }
            let half = vec![
                flat(Face::Square, 3, [1; 3], [-1, -1, 0]),
                flat(Face::Half, 3, [1; 3], [0; 3]),
                flat(Face::Half, 3, [1; 3], [-2, 0, 0]),
                flat(Face::Half, 3, [-1, 1, 1], [2, 0, 0]),
                flat(Face::Half, 3, [1; 3], [0, -2, 0]),
                flat(Face::Half, 3, [1, -1, 1], [0, 2, 0]),
            ];
            // (by x + y and x - y it's a grid, 4 a side)
            let mut square = Vec::new();
            for k in 0..16 {
                let (i, j) = (k / 4, k % 4);
                square.push(if [1, 2].contains(&i) && [1, 2].contains(&j) {
                    let signs = [if i == 2 { 1 } else { -1 }, if j == 2 { 1 } else { -1 }, 1];
                    Own {
                        face: Face::Triangle,
                        smaller: 2,
                        axes: [0, 1, 2],
                        signs,
                        more: [0; 3],
                        stands: true,
                        about: false,
                    }
                } else {
                    flat(Face::Square, 4, [1; 3], [3 - i - j, j - i, 0])
                });
            }
            [triangle, half, square]
        });
        match self {
            Face::Ground => &[],
            Face::Triangle => &all[0],
            Face::Half => &all[1],
            Face::Square => &all[2],
        }
    }

    /// The flat shapes that hold all that's on it: each over 0 where that is, by the point's numbers (one each, and how
    /// much more)
    pub fn over(self) -> &'static [(V3, f64)] {
        // (the ground's highest tips, half way up a cube's corner's way out)
        const GROUND: [(V3, f64); 2] = [([1.0, 1.0, 1.0], -1.0), ([-1.0, -1.0, -1.0], 1.5)];
        const TRIANGLE: [(V3, f64); 4] =
            [([1.0, 1.0, 1.0], -1.0), ([0.0, -1.0, -1.0], 1.0), ([-1.0, 0.0, -1.0], 1.0), ([-1.0, -1.0, 0.0], 1.0)];
        const HALF: [(V3, f64); 4] =
            [([0.0, 0.0, 1.0], 0.0), ([1.0, 0.0, -2.0], 0.0), ([0.0, 1.0, -2.0], 0.0), ([-1.0, -1.0, -2.0], 1.0)];
        const SQUARE: [(V3, f64); 5] = [
            ([0.0, 0.0, 1.0], 0.0),
            ([-1.0, -1.0, -2.0], 1.0),
            ([-1.0, 1.0, -2.0], 1.0),
            ([1.0, -1.0, -2.0], 1.0),
            ([1.0, 1.0, -2.0], 1.0),
        ];
        match self {
            Face::Ground => &GROUND,
            Face::Triangle => &TRIANGLE,
            Face::Half => &HALF,
            Face::Square => &SQUARE,
        }
    }

    /// The walls about all the space that only it has, of its own numbers alike: straight up from the sides of a flat
    /// one, and half way to the next of those that stand
    pub fn walls(self, stands: bool) -> &'static [(V3, f64)] {
        const THIRD: f64 = 1.0 / 3.0;
        const TRIANGLE: [(V3, f64); 3] = [
            ([2.0 * THIRD, -THIRD, -THIRD], THIRD),
            ([-THIRD, 2.0 * THIRD, -THIRD], THIRD),
            ([-THIRD, -THIRD, 2.0 * THIRD], THIRD),
        ];
        const HALF: [(V3, f64); 3] = [([1.0, 0.0, 0.0], 0.0), ([0.0, 1.0, 0.0], 0.0), ([-1.0, -1.0, 0.0], 1.0)];
        const SQUARE: [(V3, f64); 4] =
            [([-1.0, -1.0, 0.0], 1.0), ([-1.0, 1.0, 0.0], 1.0), ([1.0, -1.0, 0.0], 1.0), ([1.0, 1.0, 0.0], 1.0)];
        const STANDING_TRIANGLE: [(V3, f64); 3] =
            [([1.0, 0.0, 0.0], 0.0), ([0.0, 1.0, 0.0], 0.0), ([-1.0, -1.0, 0.0], 1.0)];
        const STANDING_HALF: [(V3, f64); 3] =
            [([1.0, 0.0, 1.0], 0.0), ([0.0, 1.0, 1.0], 0.0), ([-1.0, -1.0, -2.0], 1.0)];
        match (self, stands) {
            (Face::Ground, _) => &[],
            (Face::Triangle, false) => &TRIANGLE,
            (Face::Triangle, true) => &STANDING_TRIANGLE,
            (Face::Half, false) => &HALF,
            (Face::Half, true) => &STANDING_HALF,
            (Face::Square, _) => &SQUARE,
        }
    }

    /// Its corners
    fn corners(self) -> &'static [V3] {
        const TRIANGLE: [V3; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        const HALF: [V3; 3] = [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        const SQUARE: [V3; 4] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]];
        match self {
            Face::Ground => &[],
            Face::Triangle => &TRIANGLE,
            Face::Half => &HALF,
            Face::Square => &SQUARE,
        }
    }

    /// The middle and the radius of the ball about its corners
    fn round(self) -> (V3, f64) {
        match self {
            Face::Ground => ([0.0; 3], f64::INFINITY),
            Face::Triangle => ([1.0 / 3.0; 3], 0.8165),
            Face::Half => ([0.5, 0.5, 0.0], 0.7072),
            Face::Square => ([0.0; 3], 1.0),
        }
    }

    /// The one of its own that a point over it, or in what stands on it, has to do with
    pub fn own_at<T: Real>(self, p: [T; 3]) -> Own {
        let of = T::of;
        let [x, y, z] = p;
        let own = match self {
            Face::Ground => {
                let up = (x + y + z - of(1.0)).over(of(3.0)).float();
                // (they come to 0 or -1, or a rounding's to blame, right by a corner)
                let [x, y, z] = p.map(|x| (x.float() - up).floor() as i64);
                return tile([x, y, z.clamp(-1 - x - y, -x - y)]);
            }
            Face::Triangle => {
                let up = (x + y + z - of(1.0)).over(of(3.0));
                let most = if x >= y && x >= z { 0 } else { 1 + (z > y) as usize };
                most + if p[most] - up > of(0.5) { 0 } else { 3 }
            }
            Face::Half => {
                let (x, y) = (of(3.0) * x, of(3.0) * y);
                // (one line at a time: a point on a line of two has to be on one side of it for both)
                if x + y < of(1.0) {
                    1
                } else if (x - y).abs() < of(1.0) {
                    0
                } else if x > y {
                    if x < of(2.0) { 3 } else { 2 }
                } else if y < of(2.0) {
                    5
                } else {
                    4
                }
            }
            Face::Square => {
                let along = |x: T| (((x + of(1.0)) * of(2.0)).float().floor().clamp(0.0, 3.0)) as usize;
                let (i, j) = (along(x + y), along(x - y));
                if [1, 2].contains(&i) && [1, 2].contains(&j) {
                    // (by the sides x and y are on: at a corner of two the sums may say either)
                    match (x < of(0.0), y < of(0.0)) {
                        (true, true) => 5,
                        (true, false) => 6,
                        (false, true) => 9,
                        (false, false) => 10,
                    }
                } else {
                    4 * i + j
                }
            }
        };
        self.own()[own]
    }
}

/// The ground's triangle by the whole numbers under a point of it
fn tile(under: [i64; 3]) -> Own {
    let about = under.iter().sum::<i64>() < 0;
    let more = if about { under.map(|x| x + 1) } else { under.map(|x| -x) };
    let signs = [if about { -1 } else { 1 }; 3];
    Own { face: Face::Triangle, smaller: 1, axes: [0, 1, 2], signs, more, stands: false, about }
}

impl Own {
    /// A way in the bigger one's numbers, in its own
    fn way<T: Real>(&self, way: [T; 3]) -> [T; 3] {
        // (half about the way n: 2 (way . n) n - way)
        let up = if self.about { T::of(2.0 / 3.0) * (way[0] + way[1] + way[2]) } else { T::of(0.0) };
        std::array::from_fn(|k| T::of((self.signs[k] * self.smaller) as f64) * way[self.axes[k]] + up)
    }

    /// A place
    pub fn at<T: Real>(&self, p: [T; 3]) -> [T; 3] {
        let up = T::of(if self.about { -2.0 / 3.0 } else { 0.0 });
        let p = self.way(p);
        std::array::from_fn(|k| p[k] + (T::of(self.more[k] as f64) + up))
    }

    /// The camera's place, exactly
    pub fn exactly(&self, p: &[IBig; 3], bits: usize) -> [IBig; 3] {
        let up = if self.about { (&p[0] + &p[1] + &p[2] - (IBig::ONE << bits)) * 2 / 3 } else { IBig::ZERO };
        std::array::from_fn(|k| {
            &p[self.axes[k]] * IBig::from(self.signs[k] * self.smaller) + (IBig::from(self.more[k]) << bits) + &up
        })
    }
}

/// A flat shape's sides as a ray goes through: whether a point is within them all, how far on it has crossed all it's
/// outside of (never: it goes away from one), and how far on it leaves the first
struct Crossed<T> {
    within: bool,
    enter: T,
    leave: T,
}

const NEVER: f64 = 1.0e30;

fn crossed<T: Real>(sides: &[(V3, f64)], p: [T; 3], way: [T; 3]) -> Crossed<T> {
    let (zero, never) = (T::of(0.0), T::of(NEVER));
    let mut all = Crossed { within: true, enter: zero, leave: never };
    for (n, more) in sides {
        let (over, rate) = (dot(real3(*n), p) + T::of(*more), dot(real3(*n), way));
        if over < zero {
            all.within = false;
            all.enter = all.enter.most(if rate > zero { -over.over(rate) } else { never });
        }
        if rate < zero {
            all.leave = all.leave.least(-over.over(rate));
        }
    }
    all
}

impl Face {
    /// How far a ray goes on from a point under what holds all that's on this face, which it leaves that far on, before
    /// it may meet the land (None: that's in it); one of its own numbers is size view units
    fn along<T: Real>(self, mut p: [T; 3], mut way: [T; 3], mut size: f64, mut leave: T, finest: f64) -> Option<T> {
        let mut face = self;
        while size >= FINEST * finest {
            let own = face.own_at(p);
            (p, way) = (own.at(p), own.way(way));
            let sides = own.face.over();
            // (the first is the face itself. Under a flat one, by a rounding, it's in the land as well)
            if dot(real3(sides[0].0), p) + T::of(sides[0].1) < T::of(0.0) {
                return None;
            }
            let over = crossed(sides, p, way);
            if !over.within {
                let out = crossed(own.face.walls(own.stands), p, way).leave.most(T::of(0.0));
                let on = out.least(leave);
                return Some(if over.enter < over.leave { on.least(over.enter) } else { on });
            }
            (face, size, leave) = (own.face, size / own.smaller as f64, over.leave);
        }
        None
    }
}

/// A face that a ball starts from: a view point p is at turned p + at in its own numbers
#[derive(Clone, Debug)]
pub struct First {
    pub face: Face,
    pub turned: [V3; 3],
    pub at: V3,
    /// How many faces down it is, and how many down the last that stands is, itself or one it's on (0: none, it's
    /// ground)
    pub level: i64,
    pub stood: i64,
}

#[derive(Clone, Debug)]
pub struct Ball {
    pub radius: f64,
    /// Its faces, among the view's: from which on, and how many
    pub first: usize,
    pub count: usize,
}

/// The land about a camera, in the view's units
#[derive(Clone, Debug)]
pub struct View {
    pub firsts: Vec<First>,
    pub balls: Vec<Ball>,
}

/// A face on the way down to a ball's first ones, with the camera's place among its numbers
#[derive(Clone)]
struct Exact {
    face: Face,
    at: [IBig; 3],
    near: V3,
    turned: [V3; 3],
    /// One of its own numbers, in view units
    size: Wide,
    level: i64,
    stood: i64,
}

impl Exact {
    /// Whether what's on it may be in the ball of that radius about the camera
    fn meets(&self, radius: f64) -> bool {
        over_meets(self.face, self.near, radius / self.size.float())
    }

    /// Its own that may be in the ball of that radius
    fn own(&self, bits: usize, radius: f64) -> Vec<Exact> {
        let about = radius / self.size.float();
        let tiles = if self.face == Face::Ground { tiles(self.near, about) } else { Vec::new() };
        let own = if self.face == Face::Ground { &tiles[..] } else { self.face.own() };
        let meets = |own: &&Own| over_meets(own.face, own.at(self.near), about * own.smaller as f64 + 1.0e-9);
        let down = |own: &Own| {
            let at = own.exactly(&self.at, bits);
            let level = self.level + (self.face != Face::Ground) as i64;
            let [x, y, z]: [V3; 3] = std::array::from_fn(|a| own.way(self.turned.map(|row| row[a])));
            let share = 1.0 / own.smaller as f64;
            Exact {
                face: own.face,
                near: at.each_ref().map(|x| to_float(x, bits as i64)),
                at,
                turned: std::array::from_fn(|k| [x[k], y[k], z[k]].map(|x| x * share)),
                size: self.size.times(share),
                level,
                stood: if own.stands { level } else { self.stood },
            }
        };
        own.iter().filter(meets).map(down).filter(|own| own.meets(radius)).collect()
    }
}

/// Whether what's on a face may be within about of a point
fn over_meets(face: Face, p: V3, about: f64) -> bool {
    face.over().iter().all(|(n, more)| dot(*n, p) + more >= -about * length(*n))
}

/// The ground's triangles that may have something within about of a point
pub fn tiles(p: V3, about: f64) -> Vec<Own> {
    let up = (p[0] + p[1] + p[2] - 1.0) / 3.0;
    let ends = |k: usize| ((p[k] - up - about).floor() as i64, (p[k] - up + about).floor() as i64);
    let (x, y) = (ends(0), ends(1));
    let mut all = Vec::new();
    for x in x.0..=x.1 {
        for y in y.0..=y.1 {
            all.extend([tile([x, y, -x - y]), tile([x, y, -1 - x - y])]);
        }
    }
    all
}

/// Where a map point is in the ground's own numbers, exactly: x along (1, -1, 0) of the cube's axes, y along
/// (1, 1, -2) / 3^0.5, up along (1, 1, 1) (2 / 3)^0.5
pub fn on_ground(place: &Place, p: V3) -> [IBig; 3] {
    let bits = place.bits as usize;
    let root = |of: u32| IBig::from(((UBig::from(of) << (2 * bits)) / UBig::from(3u32)).sqrt());
    let [x, y, z] = place.at(p);
    let (y, up) = ((y * root(1)) >> bits, (z * root(2)) >> bits);
    let middle = (IBig::ONE << bits) / 3 + up;
    [&middle + &x + &y, &middle - &x + &y, middle - 2 * y]
}

impl View {
    /// The land about the map point eye, a view unit being size map units, as far as reach view units. The ground is at
    /// z = 0, its triangles' sides a map unit long, one's middle at the map's own origin
    pub fn new(place: &Place, eye: V3, size: f64, reach: f64) -> View {
        let bits = place.bits as usize;
        let at = on_ground(place, eye);
        let height = (&at[0] + &at[1] + &at[2] - (IBig::ONE << bits)) / 3;
        // (by the triangle under it: the ground's the same a whole number along it each way)
        let [x, y] = [0, 1].map(|k| (&at[k] - &height) >> bits << bits);
        let at = [&at[0] - &x, &at[1] - &y, &at[2] + &x + &y];
        let times = (to_float(&height, place.bits).abs() / HIGHEST).max(1.0);
        let [half, sixth, third] = [2.0, 6.0, 3.0].map(|over: f64| (1.0 / over).sqrt());
        let ground = Exact {
            face: Face::Ground,
            near: at.each_ref().map(|x| 1.0 / 3.0 + (to_float(x, place.bits) - 1.0 / 3.0) / times),
            at,
            turned: [[half, sixth, third], [-half, sixth, third], [0.0, -2.0 * sixth, third]],
            size: Wide::new(half * times, 0).over(place.unit.times(size)),
            level: 0,
            stood: 0,
        };
        let mut faces = vec![ground.clone()];
        let mut view = View { firsts: Vec::new(), balls: Vec::new() };
        for k in 0..SHELLS {
            let radius = reach / SHELL_STEP.powi(k as i32);
            let mut kept = Vec::new();
            let mut left = faces;
            left.reverse();
            while let Some(face) = left.pop() {
                let across = face.size.float() / radius;
                if !face.meets(radius) {
                    continue;
                }
                if across < SMALLEST {
                    kept.push(face);
                    continue;
                }
                let own = face.own(bits, radius);
                if across > BIGGEST || own.len() <= FEW {
                    left.extend(own.into_iter().rev());
                } else {
                    kept.push(face);
                }
            }
            // (further off than the view reaches the land is measured to all the same)
            faces = if k == 0 && kept.is_empty() { vec![ground.clone()] } else { kept };
            view.balls.push(Ball { radius, first: view.firsts.len(), count: faces.len() });
            view.firsts.extend(faces.iter().map(|face| {
                let turned = face.turned.map(|row| row.map(|x| x / face.size.float()));
                First { face: face.face, turned, at: face.near, level: face.level, stood: face.stood }
            }));
        }
        view
    }

    fn ball<T: Real>(&self, p: [T; 3]) -> (&Ball, &[First]) {
        let ball = &self.balls[shell_of(self.balls[0].radius, length(p.map(T::float)))];
        (ball, &self.firsts[ball.first..ball.first + ball.count])
    }

    /// How far a ray goes on from its point far along it before it may meet the land (None: that's in it), what's under
    /// finest not told apart
    pub fn along<T: Real>(&self, from: [T; 3], way: [T; 3], far: T, finest: f64) -> Option<T> {
        let p: [T; 3] = std::array::from_fn(|a| from[a] + way[a] * far);
        let (ball, firsts) = self.ball(p);
        let finest = finest.max(NOTHING * ball.radius);
        let (along, left) = (dot(p, way), T::of(ball.radius * ball.radius) - dot(p, p));
        let mut on = (along * along + left.most(T::of(0.0))).sqrt() - along;
        for first in firsts {
            let (p, way) = (plus(turned(first.turned, p), real3(first.at)), turned(first.turned, way));
            let over = crossed(first.face.over(), p, way);
            if over.within {
                let size = 1.0 / length(first.turned[2]);
                return first.face.along(p, way, size, over.leave, finest);
            }
            // (the step before may have gone past the face itself, by its edge, where nothing on it is over it far
            // enough)
            let (n, more) = first.face.over()[0];
            let (up, climb) = (dot(real3(n), p) + T::of(more), dot(real3(n), way));
            let hair = 2.0 * OVER * finest + ROUNDED / length(first.turned[2]);
            let past = up < T::of(0.0) && climb < T::of(0.0) && up.over(climb) < T::of(hair);
            if past && crossed(first.face.walls(false), p, way).within {
                return None;
            }
            // (what's under the ground is land: a ray that's over what stands there as its rounding has it is in that)
            if over.enter < over.leave || first.face == Face::Ground {
                on = on.least(over.enter);
            }
        }
        Some(on)
    }
}

/// The nearest of the land to a point so far: how far that is, whether the point's behind it, by how much of that it's
/// straight behind or before it, the way there, and how big one of the numbers is of the face it's on
#[derive(Clone, Copy)]
struct Nearest {
    far: f64,
    inside: bool,
    straight: f64,
    way: V3,
    size: f64,
}

/// A face on the way down to what's nearest to a point
#[derive(Clone, Copy)]
struct Near {
    face: Face,
    p: V3,
    turned: [V3; 3],
    size: f64,
}

impl Near {
    /// How far it is at least to all that's on it (view units)
    fn least(&self) -> f64 {
        // (to the sides of what holds it all, or to the ball about the face: that holds it all too)
        let (middle, round) = self.face.round();
        let far = length(std::array::from_fn(|k| self.p[k] - middle[k])) - round;
        let over = |(n, more): &(V3, f64)| -(dot(*n, self.p) + more) / length(*n);
        self.size * self.face.over().iter().map(over).fold(far.max(0.0), f64::max)
    }

    fn own(&self, own: &Own) -> Near {
        let share = 1.0 / own.smaller as f64;
        let [x, y, z]: [V3; 3] = std::array::from_fn(|a| own.way(self.turned.map(|row| row[a])));
        let turned = std::array::from_fn(|k| [x[k], y[k], z[k]].map(|x| x * share));
        Near { face: own.face, p: own.at(self.p), turned, size: self.size * share }
    }

    fn nearest(&self, finest: f64, best: &mut Nearest) {
        if self.size < (FINEST * finest).max(ENOUGH * self.least()) {
            return self.flat(best);
        }
        let mut tiles = Vec::new();
        if self.face == Face::Ground {
            // (first the one under it, which leaves few others that could be nearer)
            let under = self.face.own_at(self.p);
            self.own(&under).nearest(finest, best);
            tiles = self.tiles(best.far);
            tiles.retain(|tile| (tile.more, tile.about) != (under.more, under.about));
        }
        let own = if self.face == Face::Ground { &tiles[..] } else { self.face.own() };
        let mut all: Vec<(f64, Near)> = (own.iter().map(|own| self.own(own))).map(|own| (own.least(), own)).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (least, own) in &all {
            if *least > best.far {
                break;
            }
            own.nearest(finest, best);
        }
    }

    /// The ground's triangles that may have something as near as the ground itself under the point, or as far
    fn tiles(&self, far: f64) -> Vec<Own> {
        let up = self.size * (dot([1.0; 3], self.p) - 1.0).abs() / 3.0f64.sqrt();
        let (far, tip) = (far.min(up), self.size * (0.5 / 3.0f64.sqrt()));
        tiles(self.p, (far * far - (up - tip).max(0.0).powi(2)).max(0.0).sqrt() / self.size + 1.0e-9)
    }

    /// The same of the face alone, as flat
    fn flat(&self, best: &mut Nearest) {
        let (n, more) = self.face.over()[0];
        let up = (dot(n, self.p) + more) / dot(n, n);
        let down = plus(self.p, n.map(|x| -up * x));
        let mut at = down;
        if self.face.walls(false).iter().any(|(n, more)| dot(*n, down) + more < 0.0) {
            let corners = self.face.corners();
            let mut least = f64::INFINITY;
            for (k, a) in corners.iter().enumerate() {
                let b = corners[(k + 1) % corners.len()];
                let along: V3 = std::array::from_fn(|k| b[k] - a[k]);
                let from: V3 = std::array::from_fn(|k| down[k] - a[k]);
                let share = (dot(from, along) / dot(along, along)).clamp(0.0, 1.0);
                let on: V3 = std::array::from_fn(|k| a[k] + share * along[k]);
                let off = length(std::array::from_fn(|k| down[k] - on[k]));
                if off < least {
                    (least, at) = (off, on);
                }
            }
        }
        let to: V3 = std::array::from_fn(|k| at[k] - self.p[k]);
        let off = length(to);
        let straight = if off > 0.0 { up.abs() * length(n) / off } else { 1.0 };
        let far = self.size * off;
        // (on an edge or a corner of two, the one that it's straighter off tells which side it's on)
        if far < best.far * (1.0 - 1.0e-9) || far <= best.far * (1.0 + 1.0e-9) && straight > best.straight {
            let way =
                std::array::from_fn(|a| (0..3).map(|k| self.turned[k][a] * to[k]).sum::<f64>() / off.max(1.0e-300));
            *best = Nearest { far, inside: up < 0.0, straight, way, size: self.size };
        }
    }
}

impl View {
    /// What's nearest to the view point p, told down to faces as small as finest, or some thousandth of how far it is
    fn nearest(&self, p: V3, finest: f64) -> Nearest {
        let away = length(p);
        let mut best = Nearest { far: f64::INFINITY, inside: false, straight: 0.0, way: [0.0; 3], size: 0.0 };
        for ball in self.balls[..=shell_of(self.balls[0].radius, away)].iter().rev() {
            let firsts = &self.firsts[ball.first..ball.first + ball.count];
            let mut all: Vec<(f64, Near)> = (firsts.iter())
                .map(|first| {
                    let size = 1.0 / length(first.turned[2]);
                    let p = plus(turned(first.turned, p), first.at);
                    let near =
                        Near { face: first.face, p, turned: first.turned.map(|row| row.map(|x| x * size)), size };
                    (near.least(), near)
                })
                .collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (least, near) in &all {
                if *least > best.far {
                    break;
                }
                near.nearest(finest, &mut best);
            }
            // (what's nearer than the ball's side is in it)
            if best.far <= ball.radius - away {
                break;
            }
        }
        best
    }

    /// No more than the distance from the view point p to the land (view units; 0: in it)
    pub fn distance(&self, p: V3, finest: f64) -> f64 {
        let best = self.nearest(p, finest);
        // (what stands on the face it's nearest to may be nearer yet, by no more than half a number of its own)
        if best.inside { 0.0 } else { (best.far - 0.5 * best.size).max(0.0) }
    }

    /// How far the view point p is from the land and the way there (None: in it)
    pub fn measure(&self, p: V3, finest: f64) -> Option<(f64, V3)> {
        let best = self.nearest(p, finest);
        (!best.inside && best.far > 0.0).then_some((best.far, best.way))
    }

    /// Where a ray meets the land, within far, a pixel being so many radians; and in how many steps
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
