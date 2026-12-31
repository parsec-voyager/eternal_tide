//! A floor level's bars: each tile's share of its motif, as polygons of map points for the host to draw.
//!
//! [`level_bars`] draws a level: a plain one, within a window round the drone, or a coarse one (its tiles bigger
//! than the view: `View::boxed`), every bar that comes within the box of half side `window` round the center cut to
//! it, and whether one of them holds the whole view (`Plain::cover`). The tiles whose bars can stay
//! whole: each one's place and frame on the surface (its chart's expansion about it, to its second terms) times its
//! prototile's bars, the corners of a kind's bars one product for all its tiles. The rest (a bar too long for how
//! the surface bends there, a tile across its face's side, an expansion that strays from the surface) a polygon at
//! a time: cut to its face, cut across its long way into pieces short enough for their distance from the camera,
//! each piece's corners put on the surface, and a piece that still stands off it halved until it doesn't.

// (Comparisons are written as numpy's: `!(a <= b)` takes a number that isn't one as not within, where `a > b`
// would take it as within.)
#![allow(clippy::neg_cmp_op_on_partial_ord)]

pub use crate::chart::Chart;
use crate::chart::V3;
use crate::keep::{fixes_corners, onto_face};
use crate::numbers::Small;
use crate::smooth::Stop;

/// A level's tiles, each with what its face gives it: its kind, turn and mirroring, its place from its face's root in
/// level units (`rel`), the root's map place and (u, v) (`place`, `ur`, `vr`; `rest`: what it's past those floats, see
/// [`Smooth::step`], or none given: nothing), the face's frame (`ev_x`, `ev_y`: its
/// second side's direction), the most a step of its parameters moves its point (`sigma_hi`) and how much it bends
/// (`twist`; `sigma`: how far such a step moves it where the drone is), whether it's by a corner of a subdivision's
/// surface toward which it bends without end (`uneven`: its bars are measured, whatever its frame says; none told of on
/// another surface), and, on a mesh whose tiles are cut to their faces, the face's sides as half planes in level units from
/// its root (`sides`: four outward unit normals and four offsets a tile).
pub struct Tiles<'a> {
    pub face: &'a [i64],
    pub kind: &'a [i64],
    pub rot: &'a [i64],
    pub mirror: &'a [u8],
    pub rel: &'a [f64],
    pub place: &'a [f64],
    pub ur: &'a [f64],
    pub vr: &'a [f64],
    pub rest: &'a [[f64; 2]],
    pub ev_x: &'a [f64],
    pub ev_y: &'a [f64],
    pub sigma: &'a [f64],
    pub sigma_hi: &'a [f64],
    pub twist: &'a [f64],
    pub uneven: &'a [bool],
    pub sides: Option<(&'a [f64], &'a [f64])>,
}

/// A rule's tables: its kinds in order, each turn and mirroring's matrix (`orient`: four numbers for each of `rots`
/// turns times two mirrorings), and each kind's middle and how far its corners reach from it (level units).
pub struct Tables<'a> {
    pub kinds: &'a [i64],
    pub rots: usize,
    pub orient: &'a [f64],
    pub middles: &'a [f64],
    pub radii: &'a [f64],
}

/// The level: a level unit in map units (`scale`) and in its faces' parameters (`small`), and the world's unit in
/// those parameters (`unit`: see [`Smooth::step`]).
pub struct Level {
    pub scale: f64,
    pub small: Small,
    pub unit: Option<f64>,
}

/// A motif's bars for a kind and mirroring: `counts.len()` polygons of `width` corners (two numbers each, level
/// units in the prototile; past a polygon's count, padding), each one's color code, the longest any is (`span`), and
/// the prototile's outermost corners (`probe`: which of all the corners, padding counted), where an expansion is
/// held against the surface.
pub struct Bars<'a> {
    pub kind: i64,
    pub mirror: bool,
    pub polygons: &'a [f64],
    pub counts: &'a [i64],
    pub codes: &'a [i8],
    pub width: usize,
    pub span: f64,
    pub probe: &'a [usize],
}

/// Where the level is drawn: within `window` of `center` (`boxed`: in the box of that half side, every bar cut to
/// it; with `cover_reach`, a bar that holds the disk of that radius round the center is looked for); for the
/// drone's camera (if any), its tiles within `outline_within` of it outlined; cut for a drone `height` high.
pub struct View {
    pub center: V3,
    pub window: f64,
    pub boxed: bool,
    pub cover_reach: Option<f64>,
    pub camera: Option<V3>,
    pub outline_within: f64,
    pub height: f64,
    /// The build made to hold as the drone dives on (None: as it is, the add-on's): its pieces may be halved that
    /// much further ([`Job::halve_off`]), those that sag away from the camera among them, and its tiles are
    /// outlined all along the drone's way down to the camera
    pub held: Option<Hold>,
}

/// A build made to hold as the drone dives on (cell_floor's BuildAsk::held()): its camera is put down the drone's
/// course, `times` nearer the surface than the drone will be, from the camera where the drone is when the build
/// lands (`from`)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hold {
    pub times: f64,
    pub from: V3,
}

/// The host's measures: how far a bar may stray from the surface (a share of its distance), and the layers' push. A
/// push_share of 0: the host doesn't push its levels apart in depth (Godot's, which orders them by the stencil), so a
/// bar needn't stand within a push's room toward the camera: it's cut by its stray from the surface alone, and its
/// build holds however low the drone comes for that (its lift -inf).
pub struct Measures {
    pub bar_flatness: f64,
    pub push_share: f64,
    pub push_step: f64,
    pub push_least_height: f64,
    pub push_least_sin: f64,
    pub split_ahead: f64,
}

impl Measures {
    /// Whether the host pushes its levels apart in depth (a push_share over 0: the add-on's)
    fn pushed(&self) -> bool {
        self.push_share > 0.0
    }
}

/// What [`level_bars`] drew: polygons as corners in a row (three numbers each), how many corners each has, each
/// one's code; how far the camera may come down before a bar stands off toward it by more than the layer over it
/// has room for (`lift`: -inf where none was measured); whether any bar was cut into pieces (its geometry then
/// holds for a camera this near); and the tiles left undrawn, for the caller (`left`: rows of the level's tiles;
/// none as it is).
pub struct Plain {
    pub corners: Vec<f64>,
    pub sizes: Vec<i64>,
    pub codes: Vec<i8>,
    pub lift: f64,
    pub split: bool,
    /// (a coarse level's: the code of a bar that holds the view, as cut to the box before it's cut into pieces)
    pub cover: Option<i8>,
    pub left: Vec<usize>,
}

/// A polygon left where a bar's side lies along a face's side is dropped under this area (level units squared).
const SLIVER: f64 = 1e-9;
/// Cutting a bar along its length: at most this many pieces a band, and bands.
const MAX_PIECES: f64 = 64.0;
const MAX_BANDS: usize = 8;
/// Points put on the surface at most this many at a time (Job::map(), Job::place()): each batch's working arrays,
/// the chart's steps among them, are some 140 bytes a point, and a level's 2 million corners placed at once were some
/// 250 MB of a build. Two or three of those at once, at a dive's bottom on the smooth Darb torus, swung the process
/// by a gigabyte in a second, and the 8 GB Mac's memory compressor took the renderer's turn to 50 to 95 ms (20
/// December 2026).
const PLACE_BATCH: usize = 1 << 16;
/// A bar, or a piece of one, whose middle is out of a plain level's window is drawn if it comes nearer the middle than
/// this share of it: by a big tile, or a stretched one, a bar is as long as the window, and with its middle just out of
/// it, it ended a third to nine tenths of the way out (till 25 December 2026). One that only just comes in is left out as
/// ever, a few hundredths of the way out: every short bar at a fine level's edge would be one more to draw.
const IN_WINDOW: f64 = 0.96;
/// Halving pieces that stand off the surface: at most this many rounds, and this many times the pieces given
/// (HALVED_LEAST at least).
const HALVINGS: usize = 16;
const HALVED_MOST: usize = 4;
const HALVED_LEAST: usize = 64;
/// ... and for a build held for a lower drone (View::held) this many more: what's cut finer for it is the pieces within
/// the drone's height of its foot, a number that doesn't grow with the build. A coarse level of cells many sights
/// across is a few pieces to begin with, and under HALVED_MOST times those the piece under the foot was left whole, a
/// drone's height and more off the surface (tests/held_builds.rs)
const HELD_MORE: usize = 8192;

fn bad<T>(message: impl Into<String>) -> Result<T, Stop> {
    Err(Stop::Bad(message.into()))
}

/// numpy's maximum and minimum: not a number if either is.
fn most(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

fn least(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}

fn norm(a: V3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn away(a: V3, b: V3) -> f64 {
    norm([a[0] - b[0], a[1] - b[1], a[2] - b[2]])
}

/// How far a point is from the straight way between two others
pub fn away_from_way(p: V3, from: V3, to: V3) -> f64 {
    let way = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let long = way[0] * way[0] + way[1] * way[1] + way[2] * way[2];
    let along = (p[0] - from[0]) * way[0] + (p[1] - from[1]) * way[1] + (p[2] - from[2]) * way[2];
    let share = if long > 0.0 { (along / long).clamp(0.0, 1.0) } else { 0.0 };
    away(p, [from[0] + share * way[0], from[1] + share * way[1], from[2] + share * way[2]])
}

/// Whether a bar, or a piece of one, is drawn in a plain level (its corners' places, all but in a plane and convex): its
/// middle is within the window of the level's, or some of it is well within ([`IN_WINDOW`])
fn in_window(corners: &[V3], middle: V3, center: V3, window: f64) -> bool {
    if away(middle, center) <= window {
        return true;
    }
    let near = IN_WINDOW * window;
    let sides = || (0..corners.len()).map(|k| (corners[k], corners[(k + 1) % corners.len()]));
    if sides().any(|(from, to)| away_from_way(center, from, to) <= near) {
        return true;
    }
    // (a bar so wide that the window is all inside it: the way straight down onto it)
    let less = |a: V3, b: V3| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let across = |a: V3, b: V3| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let up = sides().fold([0.0; 3], |up, (from, to)| {
        let part = across(less(from, middle), less(to, middle));
        [up[0] + part[0], up[1] + part[1], up[2] + part[2]]
    });
    let long = norm(up);
    long > 0.0
        && dot(less(center, middle), up).abs() <= near * long
        && sides().all(|(from, to)| dot(across(less(to, from), less(center, from)), up) >= 0.0)
}

/// A tile's frame on the surface: the point p of its prototile is at `place + g0 p0 + g1 p1`, and further, with
/// (du, dv) = b p its (u, v) parts, `bent`'s rows times (du^2, du dv, dv^2).
#[derive(Clone, Copy)]
struct Frame {
    place: V3,
    g: [V3; 2],
    bent: [V3; 3],
    b: [[f64; 2]; 2],
}

impl Frame {
    /// The longest of the tile's second derivatives in its face's parameters (map units), as a face's bend is told
    fn bend(&self) -> f64 {
        (2.0 * norm(self.bent[0])).max(norm(self.bent[1])).max(2.0 * norm(self.bent[2]))
    }

    fn point(&self, p: [f64; 2], second: u8) -> V3 {
        let mut out = [0.0; 3];
        for k in 0..3 {
            out[k] = self.place[k] + (p[0] * self.g[0][k] + p[1] * self.g[1][k]);
        }
        if second > 0 {
            let (du, dv) = (p[0] * self.b[0][0] + p[1] * self.b[0][1], p[0] * self.b[1][0] + p[1] * self.b[1][1]);
            for k in 0..3 {
                out[k] += (du * dv) * self.bent[1][k];
            }
            if second > 1 {
                for k in 0..3 {
                    out[k] += (du * du) * self.bent[0][k];
                    out[k] += (dv * dv) * self.bent[2][k];
                }
            }
        }
        out
    }
}

/// A group's tiles' frames, with each one's allowance, rise and the camera's height over it in layers.
/// A level's tiles as measured for the camera: their frames, the room their bars are allowed, how fast a straight piece
/// across each rises toward the camera, and the camera's height over each along its normal (map units)
type Measured = (Vec<Frame>, Vec<f64>, Vec<f64>, Vec<f64>);

/// A convex polygon of level units cut to `normal . p <= offset` (tiling::clip_half_planes's arithmetic), its corners
/// `out`'s.
fn clip(polygon: &[[f64; 2]], normal: [f64; 2], offset: f64, out: &mut Vec<[f64; 2]>) {
    let past = |p: &[f64; 2]| 0.0 + p[0] * normal[0] + p[1] * normal[1] - offset;
    out.clear();
    for k in 0..polygon.len() {
        let (corner, previous) = (&polygon[k], &polygon[(k + polygon.len() - 1) % polygon.len()]);
        let (f, g) = (past(corner), past(previous));
        if (f <= 0.0) != (g <= 0.0) {
            let t = g / (g - f);
            out.push([previous[0] + t * (corner[0] - previous[0]), previous[1] + t * (corner[1] - previous[1])]);
        }
        if f <= 0.0 {
            out.push(*corner);
        }
    }
}

fn area(polygon: &[[f64; 2]]) -> f64 {
    let mut sum = 0.0;
    for k in 0..polygon.len() {
        let (a, b) = (polygon[k], polygon[if k + 1 < polygon.len() { k + 1 } else { 0 }]);
        sum += a[0] * b[1] - b[0] * a[1];
    }
    0.5 * sum
}

/// A polygon's longest side's direction (the first of the longest), a unit vector.
fn long_way(polygon: &[[f64; 2]]) -> [f64; 2] {
    let mut best = ([0.0, 0.0], f64::NEG_INFINITY);
    for k in 0..polygon.len() {
        let (a, b) = (polygon[k], polygon[(k + 1) % polygon.len()]);
        let edge = [b[0] - a[0], b[1] - a[1]];
        let length = edge[0].hypot(edge[1]);
        // (numpy's argmax: the first that isn't a number, else the first of the greatest)
        if !best.1.is_nan() && (length.is_nan() || length > best.1) {
            best = (edge, length);
        }
    }
    let length = most(best.0[0].hypot(best.0[1]), 1e-300);
    [best.0[0] / length, best.0[1] / length]
}

/// How far a polygon reaches along a direction, from and to (numpy's nanmin and nanmax: a corner that isn't a
/// number is passed over).
fn along(polygon: &[[f64; 2]], direction: [f64; 2]) -> (f64, f64) {
    let mut reach = (f64::NAN, f64::NAN);
    for p in polygon {
        let at = p[0] * direction[0] + p[1] * direction[1];
        if !at.is_nan() {
            reach = if reach.0.is_nan() { (at, at) } else { (reach.0.min(at), reach.1.max(at)) };
        }
    }
    reach
}

/// How near a bar's end a cut may come, as a share of the bar's length: nearer, what it takes off is rounding alone.
/// (Bars start at their tiles' corners, where every band has a cut: a piece 1e-16 of a tile long was drawn there or
/// not by the last digit of a hypot, and its normal, no more than rounding, gave the whole level its lift.)
const END: f64 = 1e-9;

/// A convex polygon cut across its long way into pieces `spacing` long where the camera is nearest (`seen`, its
/// point in level units, taken onto that way), each band further out twice as long: band j reaches 4^j `step` from
/// there. The cuts are whole multiples of each band's length along the way, so a bar's core and its strips are cut
/// in the same places, but none within a billionth of its length of its end (END). Each piece as `of` says (its tile
/// and code), its corners put in `all` and itself in `pieces`; one that isn't cut, whole.
#[allow(clippy::too_many_arguments)]
fn split_along(
    polygon: &[[f64; 2]],
    spacing: f64,
    seen: [f64; 2],
    step: f64,
    span: f64,
    of: &Piece,
    all: &mut Corners,
    pieces: &mut Vec<Piece>,
    spare: &mut Spare,
) {
    let Spare { cuts, past, piece } = spare;
    cuts_along(polygon, spacing, seen, step, span, cuts);
    if cuts.is_empty() {
        pieces.push(all.add(of, polygon.iter().copied()));
        return;
    }
    let direction = way_along(polygon);
    for p in 0..=cuts.len() {
        let low = if p == 0 { f64::NEG_INFINITY } else { cuts[p - 1] };
        let high = if p == cuts.len() { f64::INFINITY } else { cuts[p] };
        clip(polygon, [-direction[0], -direction[1]], -low, past);
        clip(past, direction, high, piece);
        if piece.len() >= 3 {
            pieces.push(all.add(of, piece.iter().copied()));
        }
    }
}

/// split_along()'s lists, kept from bar to bar: its cuts, a polygon cut once, a piece
#[derive(Default)]
struct Spare {
    cuts: Vec<f64>,
    past: Vec<[f64; 2]>,
    piece: Vec<[f64; 2]>,
}

/// A polygon's long way, the same for both of its ends
fn way_along(polygon: &[[f64; 2]]) -> [f64; 2] {
    let direction = long_way(polygon);
    if direction[0] < 0.0 || (direction[0] == 0.0 && direction[1] < 0.0) {
        [-direction[0], -direction[1]]
    } else {
        direction
    }
}

/// Where split_along() cuts a polygon, along its way (none: it stays whole)
fn cuts_along(polygon: &[[f64; 2]], spacing: f64, seen: [f64; 2], step: f64, span: f64, cuts: &mut Vec<f64>) {
    cuts.clear();
    if !(spacing.is_finite() && spacing > 0.0 && spacing < span && step.is_finite()) || polygon.is_empty() {
        return;
    }
    let direction = way_along(polygon);
    let (lo, hi) = along(polygon, direction);
    let mid = seen[0] * direction[0] + seen[1] * direction[1];
    if !(spacing < hi - lo) {
        return;
    }
    let spacing = most(spacing, (hi - lo) / MAX_PIECES);
    let end = END * (hi - lo);
    for j in 0..MAX_BANDS {
        let s = spacing * 2.0f64.powi(j as i32);
        let inner = if j == 0 { 0.0 } else { step * 4.0f64.powi(j as i32 - 1) };
        let outer = if j < MAX_BANDS - 1 { step * 4.0f64.powi(j as i32) } else { f64::INFINITY };
        for (a, b) in [(mid + inner, mid + outer), (mid - outer, mid - inner)] {
            let (a, b) = (most(a, lo), least(b, hi));
            let (first, last) = ((a / s).ceil(), (b / s).floor());
            let n = if b > a && first.is_finite() && last.is_finite() { last - first + 1.0 } else { 0.0 };
            let n = if n.is_nan() { 0 } else { n.clamp(0.0, MAX_PIECES) as usize };
            for index in 0..n {
                let at = (first + index as f64) * s;
                if at > lo + end && at < hi - end {
                    cuts.push(at);
                }
            }
        }
    }
    cuts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    cuts.dedup();
}

/// A bar this many times the view's box wide (the box's half width) or more is cut down to it by halves
/// (`Job::cut_to_box`): one narrower is cut to the box at once
pub(crate) const BOX_WIDE: f64 = 4.0;
/// A bar is cut to the view's box as the flat polygon through its corners where the surface stands off that by no more
/// than this share of the box's half width
const FLAT_ENOUGH: f64 = 0.02;
/// This many times the window's width off its middle a cell or a bar is far longer than the window is wide
/// ([`crate::cells::cells`])
pub(crate) const LONG: f64 = 16.0;
/// A bar that stands off the flat polygon through its corners by more than this share of its width goes so far round a
/// bend that it's halved before it's cut to the view's box
pub(crate) const ROUND: f64 = 0.1;
/// ... and it's cut and halved so many times at most (a bar a million boxes wide takes some 20): then what's left of it
/// is taken as it is
const MOST_CUTS: usize = 256;

/// A polygon of map points from a center with its level units carried along (five numbers a corner), cut to
/// `sign x[axis] <= window` on each side of each axis (a box's six): cut in place, `spare` a buffer for it.
pub(crate) fn clip_to_box(polygon: &mut Vec<[f64; 5]>, window: f64, spare: &mut Vec<[f64; 5]>) {
    for axis in 0..3 {
        for sign in [1.0, -1.0] {
            clip5(polygon, axis, sign, window, spare);
            std::mem::swap(polygon, spare);
        }
    }
}

/// One of clip_to_box()'s cuts, its corners `out`'s
fn clip5(polygon: &[[f64; 5]], axis: usize, sign: f64, window: f64, out: &mut Vec<[f64; 5]>) {
    let past = |p: &[f64; 5]| sign * p[axis] - window;
    out.clear();
    for k in 0..polygon.len() {
        let (corner, previous) = (&polygon[k], &polygon[(k + polygon.len() - 1) % polygon.len()]);
        let (f, g) = (past(corner), past(previous));
        if (f <= 0.0) != (g <= 0.0) {
            let t = g / (g - f);
            out.push([0, 1, 2, 3, 4].map(|i| previous[i] + t * (corner[i] - previous[i])));
        }
        if f <= 0.0 {
            out.push(*corner);
        }
    }
}

/// Whether one of the polygons (map points, each with its code) holds the disk of radius `reach` round `center`
/// (in its plane): which, as its code. Those with the fewest corners first, in their order.
fn covering(polygons: &[(Vec<V3>, i8)], center: V3, reach: f64) -> Option<i8> {
    let mut sizes: Vec<usize> = polygons.iter().map(|(corners, _)| corners.len()).collect();
    sizes.sort_unstable();
    sizes.dedup();
    for size in sizes {
        for (corners, code) in polygons.iter().filter(|(corners, _)| corners.len() == size) {
            let c: Vec<V3> = corners.iter().map(|p| [p[0] - center[0], p[1] - center[1], p[2] - center[2]]).collect();
            let cross =
                |a: V3, b: V3| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
            let mut normal = [0.0; 3];
            for k in 0..size {
                let x = cross(c[k], c[(k + 1) % size]);
                normal = [normal[0] + x[0], normal[1] + x[1], normal[2] + x[2]];
            }
            let length = norm(normal);
            if !(length > 0.0) {
                continue;
            }
            let over = most(length, 1e-300);
            let normal = normal.map(|x| x / over);
            // The center's distance inside each side's line (the center is at 0)
            let holds = (0..size).all(|k| {
                let next = c[(k + 1) % size];
                let mut inward = cross(normal, [next[0] - c[k][0], next[1] - c[k][1], next[2] - c[k][2]]);
                let long = most(norm(inward), 1e-300);
                inward = inward.map(|x| x / long);
                -(c[k][0] * inward[0] + c[k][1] * inward[1] + c[k][2] * inward[2]) >= reach
            });
            if holds {
                return Some(*code);
            }
        }
    }
    None
}

/// A bar's piece: its tile (its row among the level's, and its place in its group), its code, and its corners among
/// the build's [`Corners`] (from which, and how many).
#[derive(Clone, Copy)]
struct Piece {
    tile: usize,
    j: usize,
    code: i8,
    at: usize,
    corners: usize,
}

/// The corners of a build's pieces, end to end: in level units, and on the surface as far as they're placed
/// (Job::place()). A piece cut in two leaves its own where they are and adds its halves'. (A build has 50,000 to
/// 150,000 pieces: a list of its own for each one's corners was memory asked for and given back as many times.)
#[derive(Default)]
struct Corners {
    ideal: Vec<[f64; 2]>,
    places: Vec<V3>,
}

impl Corners {
    fn ideal(&self, piece: &Piece) -> &[[f64; 2]] {
        &self.ideal[piece.at..piece.at + piece.corners]
    }

    fn places(&self, piece: &Piece) -> &[V3] {
        &self.places[piece.at..piece.at + piece.corners]
    }

    /// A piece as `of` says, its corners (level units) put after the rest
    fn add(&mut self, of: &Piece, ideal: impl IntoIterator<Item = [f64; 2]>) -> Piece {
        let at = self.ideal.len();
        self.ideal.extend(ideal);
        Piece { at, corners: self.ideal.len() - at, ..*of }
    }
}

/// A number, or 0 for what isn't one (numpy's nan_to_num, of numbers that aren't infinite).
fn number(x: f64) -> f64 {
    if x.is_nan() { 0.0 } else { x }
}

struct Job<'a> {
    chart: &'a Chart<'a>,
    tiles: &'a Tiles<'a>,
    tables: &'a Tables<'a>,
    level: &'a Level,
    /// Points put on the surface at most this many at a time (PLACE_BATCH)
    batch: usize,
}

impl Job<'_> {
    /// Whether a tile is by an uneven corner ([`Tiles::uneven`])
    fn uneven(&self, t: usize) -> bool {
        self.tiles.uneven.get(t).is_some_and(|&by| by)
    }

    fn turn(&self, t: usize) -> [[f64; 2]; 2] {
        let at = (self.tiles.rot[t] as usize * 2 + (self.tiles.mirror[t] != 0) as usize) * 4;
        let m = &self.tables.orient[at..at + 4];
        [[m[0], m[1]], [m[2], m[3]]]
    }

    /// Tiles' map points at `per` ideal points each (level units from their faces' roots), the tiles of `batch`
    /// points at a time.
    fn map(&self, rows: &[usize], ideal: &[[f64; 2]], per: usize) -> Result<Vec<V3>, Stop> {
        let mut out = Vec::with_capacity(ideal.len());
        self.map_onto(rows, ideal, per, &mut out)?;
        Ok(out)
    }

    /// map(), its points put after `out`'s
    fn map_onto(&self, rows: &[usize], ideal: &[[f64; 2]], per: usize, out: &mut Vec<V3>) -> Result<(), Stop> {
        let tiles = self.tiles;
        let batch = (self.batch / per.max(1)).max(1);
        for (b, rows) in rows.chunks(batch).enumerate() {
            let ideal = &ideal[b * batch * per..(b * batch + rows.len()) * per];
            let face: Vec<i64> = rows.iter().map(|&t| tiles.face[t]).collect();
            let ur: Vec<f64> = rows.iter().map(|&t| tiles.ur[t]).collect();
            let vr: Vec<f64> = rows.iter().map(|&t| tiles.vr[t]).collect();
            let rest: Vec<[f64; 2]> =
                if tiles.rest.is_empty() { Vec::new() } else { rows.iter().map(|&t| tiles.rest[t]).collect() };
            let (mut du, mut dv) = (Vec::with_capacity(ideal.len()), Vec::with_capacity(ideal.len()));
            for (i, &t) in rows.iter().enumerate() {
                for p in &ideal[i * per..(i + 1) * per] {
                    let y = p[1] / tiles.ev_y[t];
                    dv.push(y);
                    du.push(p[0] - y * tiles.ev_x[t]);
                }
            }
            let steps = self.chart.steps(&face, &ur, &vr, &rest, &du, &dv, per, self.level.small, self.level.unit)?;
            for (i, &t) in rows.iter().enumerate() {
                for q in i * per..(i + 1) * per {
                    out.push([0, 1, 2].map(|k| tiles.place[3 * t + k] + self.level.scale * steps[3 * q + k]));
                }
            }
        }
        Ok(())
    }

    /// How far the surface stands off the flat polygon through a bar's corners (their `places` from the box's middle), at
    /// its middle and its sides'
    fn bulge(&self, tile: usize, places: &[V3], polygon: &[[f64; 2]], center: V3) -> Result<f64, Stop> {
        let n = polygon.len();
        let share = 1.0 / most(n as f64, 1.0);
        let mut ideal = vec![[0.0; 2]; n + 1];
        let mut flat = vec![[0.0; 3]; n + 1];
        for k in 0..n {
            let next = (k + 1) % n;
            for i in 0..2 {
                ideal[k][i] = number((polygon[k][i] + polygon[next][i]) / 2.0);
                ideal[n][i] += share * number(polygon[k][i]);
            }
            for i in 0..3 {
                flat[k][i] = (places[k][i] + places[next][i]) / 2.0;
                flat[n][i] += share * places[k][i];
            }
        }
        let on = self.map(&[tile], &ideal, n + 1)?;
        let off = |(p, q): (&V3, &V3)| away([p[0] - center[0], p[1] - center[1], p[2] - center[2]], *q);
        Ok(number(on.iter().zip(&flat).map(off).fold(0.0, most)))
    }

    /// A bar cut to the view's box (its corners `places` from the box's middle, map units; `polygon` in level units;
    /// whether its tile `bends` by enough to ask): as the flat polygon through its corners, and where the surface bulges
    /// off that by more than FLAT_ENOUGH, to a box twice the bulge wider. A bar far wider than the box is cut to a box a
    /// quarter of its own width first, what's left put back on the surface, and again until it's within BOX_WIDE boxes.
    /// One that goes far round a bend (ROUND) is halved first, and what's drawn is all of it from the first to the last
    /// of what's in the box. None if nothing of it is in the box.
    fn cut_to_box(
        &self,
        tile: usize,
        places: &[V3],
        polygon: &[[f64; 2]],
        bends: bool,
        view: &View,
    ) -> Result<Option<Vec<[f64; 2]>>, Stop> {
        let mut spare = Vec::new();
        // (each with how wide it was before its last cut)
        let mut parts: Vec<(Vec<[f64; 5]>, f64)> =
            vec![(places.iter().zip(polygon).map(|(p, q)| [p[0], p[1], p[2], q[0], q[1]]).collect(), f64::INFINITY)];
        let (mut cuts, mut halved, mut kept): (usize, bool, Vec<Vec<[f64; 2]>>) = (0, false, Vec::new());
        let ideal = |part: &[[f64; 5]]| -> Vec<[f64; 2]> { part.iter().map(|p| [p[3], p[4]]).collect() };
        // Level units put on the surface, from the box's middle
        let on = |flat: &[[f64; 2]]| -> Result<Vec<[f64; 5]>, Stop> {
            let flat: Vec<[f64; 2]> = flat.iter().map(|p| p.map(number)).collect();
            let mapped = self.map(&[tile], &flat, flat.len())?;
            let c = view.center;
            Ok(mapped.iter().zip(&flat).map(|(p, q)| [p[0] - c[0], p[1] - c[1], p[2] - c[2], q[0], q[1]]).collect())
        };
        while let Some((mut part, before)) = parts.pop() {
            let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
            for p in &part {
                for k in 0..3 {
                    lo[k] = least(lo[k], p[k]);
                    hi[k] = most(hi[k], p[k]);
                }
            }
            let wide = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, most);
            let bulge = if bends {
                let places: Vec<V3> = part.iter().map(|p| [p[0], p[1], p[2]]).collect();
                self.bulge(tile, &places, &ideal(&part), view.center)?
            } else {
                0.0
            };
            let more = if bulge > FLAT_ENOUGH * view.window { 2.0 * bulge } else { 0.0 };
            let reach = view.window + more;
            if !(0..3).all(|k| hi[k] >= -reach && lo[k] <= reach) {
                continue;
            }
            cuts += 1;
            let enough = cuts >= MOST_CUTS;
            if bulge > ROUND * wide && !enough {
                halved = true;
                let flat = ideal(&part);
                let way = way_along(&flat);
                let (from, to) = along(&flat, way);
                let middle = (from + to) / 2.0;
                for (way, middle) in [(way, middle), ([-way[0], -way[1]], -middle)] {
                    let mut half = Vec::new();
                    clip(&flat, way, middle, &mut half);
                    if half.len() >= 3 {
                        parts.push((on(&half)?, f64::INFINITY));
                    }
                }
                continue;
            }
            // (one that bends is cut again while that makes it narrower: it bulges less, the box less wide)
            let near = !(wide > BOX_WIDE * view.window);
            let last = enough || near && !(more > 0.0 && wide < 0.9 * before);
            clip_to_box(&mut part, if near || last { reach } else { wide / BOX_WIDE + more }, &mut spare);
            if part.len() < 3 {
                continue;
            }
            if last {
                kept.push(ideal(&part));
            } else {
                parts.push((on(&ideal(&part))?, wide));
            }
        }
        if !halved {
            return Ok(kept.pop());
        }
        // The bar from the first to the last of what's in the box, along it and across
        let way = way_along(polygon);
        let mut cut = polygon.to_vec();
        for way in [way, [-way[0], -way[1]], [-way[1], way[0]], [way[1], -way[0]]] {
            let end = kept.iter().map(|part| along(part, way).1).fold(f64::NEG_INFINITY, most);
            let mut inner = Vec::new();
            clip(&cut, way, end, &mut inner);
            cut = inner;
        }
        Ok((!kept.is_empty() && cut.len() >= 3).then_some(cut))
    }

    /// Pieces' corners put on the surface, `batch` of them at a time (a piece's all in one batch). The pieces are those
    /// last added to `all`, in order: the ones before them are placed.
    fn place(&self, all: &mut Corners, pieces: &[Piece]) -> Result<(), Stop> {
        let (mut tiles, mut ideal) = (Vec::new(), Vec::new());
        all.places.reserve(all.ideal.len() - all.places.len());
        let mut start = 0;
        while start < pieces.len() {
            let mut end = start;
            tiles.clear();
            ideal.clear();
            while end < pieces.len() && (end == start || ideal.len() + pieces[end].corners <= self.batch) {
                let piece = &pieces[end];
                debug_assert_eq!(piece.at, all.places.len() + ideal.len());
                tiles.extend(std::iter::repeat_n(piece.tile, piece.corners));
                ideal.extend(all.ideal(piece).iter().map(|p| [number(p[0]), number(p[1])]));
                end += 1;
            }
            self.map_onto(&tiles, &ideal, 1, &mut all.places)?;
            start = end;
        }
        Ok(())
    }

    /// Bar pieces (on the surface at their corners, flat between) halved across their long way, again and again,
    /// while a piece's middle stands off the surface toward the camera by more than the layer over it has room for
    /// there, or strays either way by more than `bar_flatness` of its distance (its nearest point's): the pieces
    /// as measured. Only those `check` says are measured; each round, only the halves it made. Returns them,
    /// whether any was halved, and the lift (see [`Plain`]).
    fn halve_off(
        &self,
        all: &mut Corners,
        pieces: Vec<Piece>,
        check: &[bool],
        camera: V3,
        view: &View,
        m: &Measures,
    ) -> Result<(Vec<Piece>, bool, f64), Stop> {
        let (height, held) = (view.height, view.held.map_or(1.0, |hold| hold.times));
        let given = pieces.len();
        let (mut done, mut now) = (Vec::with_capacity(given), Vec::new());
        for (piece, &checked) in pieces.into_iter().zip(check) {
            if checked {
                now.push(piece);
            } else {
                done.push(piece);
            }
        }
        let (mut halved, mut lift) = (false, f64::NEG_INFINITY);
        if now.is_empty() {
            return Ok((done, halved, lift));
        }
        // (a build held for a drone so many times lower: a piece under it is that many times smaller each way, two
        // rounds a halving of both, and the pieces by the foot are HELD_MORE more at most)
        let (rounds, more) =
            if held > 1.0 { (HALVINGS + 2 * held.log2().ceil().min(64.0) as usize, HELD_MORE) } else { (HALVINGS, 0) };
        // (and those by an uneven corner come whole: up to as many more as they'd have been cut into ahead, and four
        // times that for one far longer than the window is wide, halved ten times and more before it's as short as that)
        let far = |p: &V3| away(*p, view.center) > LONG * view.window;
        let whole = now.iter().filter(|piece| self.uneven(piece.tile));
        let ahead = whole.map(|piece| if all.places(piece).iter().any(far) { 4 } else { 1 }).sum::<usize>();
        let more = more + (ahead * MAX_PIECES as usize).min(HELD_MORE);
        // (a piece's corners from their middle, and a half's)
        let (mut c, mut half): (Vec<V3>, Vec<[f64; 2]>) = (Vec::new(), Vec::new());
        for _ in 0..rounds {
            let middles: Vec<[f64; 2]> = now
                .iter()
                .map(|piece| {
                    let weight = 1.0 / most(piece.corners as f64, 1.0);
                    all.ideal(piece)
                        .iter()
                        .fold([0.0, 0.0], |sum, p| [sum[0] + weight * number(p[0]), sum[1] + weight * number(p[1])])
                })
                .collect();
            let truth = self.map(&now.iter().map(|piece| piece.tile).collect::<Vec<_>>(), &middles, 1)?;
            let mut bad = vec![false; now.len()];
            let (mut up, mut room) = (vec![0.0; now.len()], vec![0.0; now.len()]);
            let (mut towards, mut distances) = (vec![0.0; now.len()], vec![0.0; now.len()]);
            // (how many times its stray a piece is off: what puts the worst first where there's no push room)
            let mut strays = vec![0.0; now.len()];
            for (i, piece) in now.iter().enumerate() {
                let (n, places) = (piece.corners, all.places(piece));
                let weight = 1.0 / most(n as f64, 1.0);
                let mut flat = [0.0; 3];
                for p in places {
                    for k in 0..3 {
                        flat[k] += weight * number(p[k]);
                    }
                }
                c.clear();
                c.extend(places.iter().map(|p| [0, 1, 2].map(|k| number(p[k]) - flat[k])));
                // The piece's normal (Newell's), toward the camera
                let mut normal = [0.0; 3];
                for k in 0..n {
                    let (a, b) = (c[k], c[(k + 1) % n]);
                    normal = [
                        normal[0] + (a[1] * b[2] - a[2] * b[1]),
                        normal[1] + (a[2] * b[0] - a[0] * b[2]),
                        normal[2] + (a[0] * b[1] - a[1] * b[0]),
                    ];
                }
                let length = most(norm(normal), 1e-300);
                normal = normal.map(|x| x / length);
                let toward = dot(normal, [camera[0] - truth[i][0], camera[1] - truth[i][1], camera[2] - truth[i][2]]);
                let off = [flat[0] - truth[i][0], flat[1] - truth[i][1], flat[2] - truth[i][2]];
                up[i] = dot(off, normal) * if toward < 0.0 { -1.0 } else { 1.0 };
                // A piece's distance is its nearest point's (its middle's less its reach), not its middle's
                let reach = c.iter().map(|p| dot(*p, *p)).fold(f64::NEG_INFINITY, most).sqrt();
                let distance = most(away(truth[i], camera) - reach, height);
                room[i] = push_room(m, toward.abs(), distance, height);
                (towards[i], distances[i]) = (toward.abs(), distance);
                strays[i] = norm(off) / (m.bar_flatness * distance);
                // Cut for the drone come down to height, measured for it as it is
                let ahead =
                    push_room(m, most(toward.abs() - height * (1.0 / m.split_ahead - 1.0), 0.0), distance, height);
                bad[i] = (up[i] > ahead || norm(off) > m.bar_flatness * distance) && n >= 3;
            }
            // By an uneven corner a piece can bend one way and back, on the surface at its middle and off it at its
            // sides' (by up to nine times what it may, of pieces hundreds of the drone's heights long): theirs too
            let sides: Vec<(usize, usize)> = (0..now.len())
                .filter(|&i| !bad[i] && now[i].corners >= 3 && self.uneven(now[i].tile))
                .flat_map(|i| (0..now[i].corners).map(move |k| (i, k)))
                .collect();
            let halfway: Vec<[f64; 2]> = sides
                .iter()
                .map(|&(i, k)| {
                    let ideal = all.ideal(&now[i]);
                    let (a, b) = (ideal[k], ideal[(k + 1) % ideal.len()]);
                    [(number(a[0]) + number(b[0])) / 2.0, (number(a[1]) + number(b[1])) / 2.0]
                })
                .collect();
            let there = self.map(&sides.iter().map(|&(i, _)| now[i].tile).collect::<Vec<_>>(), &halfway, 1)?;
            for (&(i, k), truth) in sides.iter().zip(there) {
                let places = all.places(&now[i]);
                let (a, b) = (places[k], places[(k + 1) % places.len()]);
                let off = away([0, 1, 2].map(|x| (a[x] + b[x]) / 2.0), truth);
                strays[i] = most(strays[i], off / (m.bar_flatness * distances[i]));
                bad[i] |= off > m.bar_flatness * distances[i];
            }
            // At most HALVED_MOST times the pieces it was given (HALVED_LEAST at least), the worst halved first
            let room_for = ((HALVED_MOST * given).max(HALVED_LEAST) + more).saturating_sub(done.len() + now.len());
            let mut worst: Vec<usize> = (0..now.len()).filter(|&i| bad[i]).collect();
            if worst.len() > room_for {
                let share = |i: usize| if m.pushed() { up[i] / room[i] } else { strays[i] };
                worst.sort_by(|&a, &b| (-share(a)).partial_cmp(&-share(b)).unwrap_or(std::cmp::Ordering::Equal));
                worst.truncate(room_for);
                bad = vec![false; now.len()];
                for &i in &worst {
                    bad[i] = true;
                }
            }
            let mut margin = f64::NEG_INFINITY;
            let mut kept = false;
            for i in (0..now.len()).filter(|&i| !bad[i]) {
                margin = most(margin, -descent_room(m, towards[i], distances[i], camera_height(m, height), up[i]));
                kept = true;
            }
            if kept && margin > lift {
                lift = margin;
            }
            // Across its longest side's direction, at the middle of its reach along it: the halves before it, then
            // those past it
            let (mut halves, mut ways) = (Vec::new(), Vec::new());
            for (piece, &is_bad) in now.iter().zip(&bad) {
                if !is_bad {
                    done.push(*piece);
                    continue;
                }
                let direction = long_way(all.ideal(piece));
                let (lo, hi) = along(all.ideal(piece), direction);
                let at = (lo + hi) / 2.0;
                ways.push((*piece, direction, at));
                clip(all.ideal(piece), direction, at, &mut half);
                if half.len() >= 3 {
                    halves.push(all.add(piece, half.iter().copied()));
                }
            }
            if ways.is_empty() {
                return Ok((done, halved, lift));
            }
            halved = true;
            for (piece, direction, at) in &ways {
                clip(all.ideal(piece), [-direction[0], -direction[1]], -at, &mut half);
                if half.len() >= 3 {
                    halves.push(all.add(piece, half.iter().copied()));
                }
            }
            now = halves;
            self.place(all, &now)?;
        }
        // Still off after HALVINGS rounds: kept as they are
        done.extend(now);
        Ok((done, halved, lift))
    }

    /// The tiles' frames (the chart's expansion about each, to its second terms).
    fn frames(&self, rows: &[usize]) -> Result<Vec<Frame>, Stop> {
        let (tiles, level, small) = (self.tiles, self.level, self.level.small.float());
        let face: Vec<i64> = rows.iter().map(|&t| tiles.face[t]).collect();
        let (mut at_u, mut at_v, mut rel) =
            (Vec::with_capacity(rows.len()), Vec::with_capacity(rows.len()), Vec::with_capacity(rows.len()));
        for &t in rows {
            let (sin, cos) = (tiles.ev_y[t], tiles.ev_x[t]);
            let dv0 = tiles.rel[2 * t + 1] / sin;
            let du0 = tiles.rel[2 * t] - dv0 * cos;
            at_u.push(tiles.ur[t] + small * du0);
            at_v.push(tiles.vr[t] + small * dv0);
            rel.push([tiles.rel[2 * t], tiles.rel[2 * t + 1]]);
        }
        let d = self.chart.derivatives(&face, &at_u, &at_v)?;
        let places = self.map(rows, &rel, 1)?;
        let vector = |k: usize, i: usize| -> V3 { [d[k][3 * i], d[k][3 * i + 1], d[k][3 * i + 2]] };
        let second = level.scale * small;
        let mut out = Vec::with_capacity(rows.len());
        for (i, &t) in rows.iter().enumerate() {
            let (sin, cos) = (tiles.ev_y[t], tiles.ev_x[t]);
            let turn = self.turn(t);
            let (a, c) = (-cos / sin, 1.0 / sin);
            // (du, dv) = to_uv turn p, to_uv the ideal (x, y) as (du, dv): dv = y / sin, du = x - dv cos
            let b = [[turn[0][0] + a * turn[1][0], turn[0][1] + a * turn[1][1]], [c * turn[1][0], c * turn[1][1]]];
            let (ju, jv) = (vector(0, i), vector(1, i));
            let g = [0, 1].map(|j| [0, 1, 2].map(|k| level.scale * (ju[k] * b[0][j] + jv[k] * b[1][j])));
            let (uu, uv, vv) = (vector(2, i), vector(3, i), vector(4, i));
            let bent = [uu.map(|x| second * (x / 2.0)), uv.map(|x| second * x), vv.map(|x| second * (x / 2.0))];
            out.push(Frame { place: places[i], g, bent, b });
        }
        Ok(out)
    }
}

/// How far a flat piece of a layer may stand off the surface toward the camera and keep under the layer over it.
fn push_room(m: &Measures, height_over: f64, distance: f64, near: f64) -> f64 {
    if !m.pushed() {
        return f64::INFINITY;
    }
    let low = most(m.push_least_height * near, m.push_least_sin * distance);
    m.push_share * m.push_step * most(least(height_over, distance), low)
}

/// How far the camera may come down (map units) before a bar standing `up` off the surface toward it, `toward` the
/// camera along the surface's normal and `distance` from it, has more than its room (push_room()). Each of the
/// room's three terms falls as the camera comes down, at its own rate: the camera's height over the bar and its
/// distance by as much as it comes down at most, the floor of a share of the drone's height (push_least_height) by
/// that share of it, the floor of a share of the distance (push_least_sin) by that share; the room is the most of
/// them. (It was taken as the room less the bar's rise, as if each term fell as fast as the camera: on a bent face,
/// where a bar's room is a floor's, a build was due again a sixth of the way down instead of the whole way, and the
/// smooth triangles' monkey's top levels were built again every tick of a slow dive, 11 December 2026.)
fn descent_room(m: &Measures, toward: f64, distance: f64, height: f64, up: f64) -> f64 {
    if !m.pushed() {
        return f64::INFINITY;
    }
    let r = up / (m.push_share * m.push_step);
    let mut down = least(toward, distance) - r;
    if m.push_least_height > 0.0 {
        down = most(down, height - r / m.push_least_height);
    }
    if m.push_least_sin > 0.0 {
        down = most(down, distance - r / m.push_least_sin);
    }
    down
}

/// The camera's height now, for a level cut for it come down to `height` (split_ahead of it: the bars are cut for the
/// drone that low, and measured as it is, `height (1 / split_ahead - 1)` higher)
fn camera_height(m: &Measures, height: f64) -> f64 {
    if m.split_ahead > 0.0 { height / m.split_ahead } else { height }
}

/// For a tile's frame: the room its bars have toward the camera (come down by `drop`), how fast a straight piece
/// across it rises off the surface toward the camera at most, the camera's height over it as it is, in layers, and
/// along the surface's normal (map units).
fn push_rooms(m: &Measures, frame: &Frame, camera: V3, distance: f64, height: f64, drop: f64) -> (f64, f64, f64, f64) {
    let (g0, g1) = (frame.g[0], frame.g[1]);
    let mut normal = [g0[1] * g1[2] - g0[2] * g1[1], g0[2] * g1[0] - g0[0] * g1[2], g0[0] * g1[1] - g0[1] * g1[0]];
    let length = most(norm(normal), 1e-300);
    normal = normal.map(|x| x / length);
    let toward = dot(normal, [camera[0] - frame.place[0], camera[1] - frame.place[1], camera[2] - frame.place[2]]);
    if toward < 0.0 {
        normal = normal.map(|x| -x);
    }
    let q = [dot(normal, frame.bent[0]), dot(normal, frame.bent[1]), dot(normal, frame.bent[2])];
    let form = [[q[0], q[1] / 2.0], [q[1] / 2.0, q[2]]];
    let b = frame.b;
    // B^T form B
    let fb = [
        [form[0][0] * b[0][0] + form[0][1] * b[1][0], form[0][0] * b[0][1] + form[0][1] * b[1][1]],
        [form[1][0] * b[0][0] + form[1][1] * b[1][0], form[1][0] * b[0][1] + form[1][1] * b[1][1]],
    ];
    let (a, bb, c) = (
        b[0][0] * fb[0][0] + b[1][0] * fb[1][0],
        b[0][0] * fb[0][1] + b[1][0] * fb[1][1],
        b[0][1] * fb[0][1] + b[1][1] * fb[1][1],
    );
    let rise = most((a + c) / 2.0 + (((a - c) / 2.0) * ((a - c) / 2.0) + bb * bb).sqrt(), 0.0);
    let room = push_room(m, most(toward.abs() - drop, 0.0), distance, height);
    let over = if m.pushed() {
        push_room(m, toward.abs(), distance, height) / (m.push_share * m.push_step)
    } else {
        f64::INFINITY
    };
    (room, rise, over, toward.abs())
}

/// The level's bars (see the module's notes), within `view.window` of its center or cut to the box of that half
/// side: `outlined` for the tiles within `view.outline_within` of the camera and `cores` for the rest (None:
/// `outlined` for all).
#[allow(clippy::too_many_arguments)]
pub fn level_bars(
    chart: &Chart,
    tiles: &Tiles,
    tables: &Tables,
    level: &Level,
    outlined: &[Bars],
    cores: Option<&[Bars]>,
    view: &View,
    m: &Measures,
) -> Result<Plain, Stop> {
    let n = tiles.face.len();
    let fits = [
        tiles.kind.len(),
        tiles.rot.len(),
        tiles.mirror.len(),
        tiles.ur.len(),
        tiles.vr.len(),
        tiles.ev_x.len(),
        tiles.ev_y.len(),
        tiles.sigma.len(),
        tiles.sigma_hi.len(),
        tiles.twist.len(),
    ]
    .iter()
    .all(|&len| len == n);
    if !fits
        || !(tiles.rest.is_empty() || tiles.rest.len() == n)
        || tiles.rel.len() != 2 * n
        || tiles.place.len() != 3 * n
        || !(tiles.uneven.is_empty() || tiles.uneven.len() == n)
        || tiles.sides.is_some_and(|(normals, offsets)| normals.len() != 8 * n || offsets.len() != 4 * n)
    {
        return bad("a level's tiles whose arrays don't fit");
    }
    if tables.orient.len() != tables.rots * 8 || tables.middles.len() != 2 * tables.radii.len() {
        return bad("a rule's tables that don't fit");
    }
    let kinds = tables.radii.len() as i64;
    if (0..n).any(|t| {
        tiles.kind[t] < 0 || tiles.kind[t] >= kinds || tiles.rot[t] < 0 || tiles.rot[t] as usize >= tables.rots
    }) {
        return bad("a tile of a kind or turn the rule hasn't");
    }
    for bars in outlined.iter().chain(cores.unwrap_or(&[])) {
        let corners = bars.counts.len() * bars.width;
        if bars.polygons.len() != 2 * corners
            || bars.codes.len() != bars.counts.len()
            || bars.counts.iter().any(|&c| c < 0 || c as usize > bars.width)
            || bars.probe.iter().any(|&q| q >= corners)
        {
            return bad("a motif's bars that don't fit");
        }
    }
    let job = Job { chart, tiles, tables, level, batch: PLACE_BATCH };
    let mut out = Plain {
        corners: Vec::new(),
        sizes: Vec::new(),
        codes: Vec::new(),
        lift: f64::NEG_INFINITY,
        split: false,
        cover: None,
        left: Vec::new(),
    };
    let bars_of = |motif: &'_ [Bars<'_>], kind: i64, mirror: bool| {
        motif.iter().position(|b| b.kind == kind && b.mirror == mirror)
    };
    for &kind in tables.kinds {
        if kind < 0 || kind >= kinds {
            return bad("a kind the rule's tables haven't");
        }
        for mirror in [false, true] {
            let every: Vec<usize> =
                (0..n).filter(|&t| tiles.kind[t] == kind && (tiles.mirror[t] != 0) == mirror).collect();
            if every.is_empty() {
                continue;
            }
            // Each tile's middle, and how far its corners can be from it (map units): only those that can reach
            // the window go on
            let middle = [tables.middles[2 * kind as usize], tables.middles[2 * kind as usize + 1]];
            let radius = tables.radii[kind as usize];
            let cents: Vec<[f64; 2]> = every
                .iter()
                .map(|&t| {
                    let turn = job.turn(t);
                    [
                        tiles.rel[2 * t] + (turn[0][0] * middle[0] + turn[0][1] * middle[1]),
                        tiles.rel[2 * t + 1] + (turn[1][0] * middle[0] + turn[1][1] * middle[1]),
                    ]
                })
                .collect();
            // (where it is on the map: on a smooth map of a tile cut to its face whose middle is off that by the face's
            // own point nearest it, no further from what's drawn of the tile: past a face's sides its surface may go
            // anywhere)
            let told_by: Vec<[f64; 2]> = match tiles.sides.filter(|_| fixes_corners(chart)) {
                None => cents.clone(),
                Some((normals, offsets)) => (every.iter().zip(&cents))
                    .map(|(&t, &cent)| {
                        let normals = std::array::from_fn(|s| [normals[8 * t + 2 * s], normals[8 * t + 2 * s + 1]]);
                        onto_face(&normals, &std::array::from_fn(|s| offsets[4 * t + s]), cent)
                    })
                    .collect(),
            };
            let places = job.map(&every, &told_by, 1)?;
            // (rows of `every` kept, with what each carries)
            let mut rows = Vec::new();
            let mut crossing = Vec::new();
            for (i, &t) in every.iter().enumerate() {
                let reach = radius * level.scale * tiles.sigma_hi[t];
                let within = if view.boxed {
                    (0..3).all(|k| (places[i][k] - view.center[k]).abs() - reach <= view.window)
                } else {
                    away(places[i], view.center) - reach <= view.window
                };
                if !within {
                    continue;
                }
                let mut across = false;
                if let Some((normals, offsets)) = tiles.sides {
                    // Tiles cut to their faces: those across a side of theirs are left, those past it dropped
                    let mut past = f64::NEG_INFINITY;
                    for s in 0..4 {
                        past = most(
                            past,
                            normals[8 * t + 2 * s] * cents[i][0] + normals[8 * t + 2 * s + 1] * cents[i][1]
                                - offsets[4 * t + s],
                        );
                    }
                    if !(past <= radius) {
                        continue;
                    }
                    across = past > -radius;
                }
                rows.push((i, reach));
                crossing.push(across);
            }
            if rows.is_empty() {
                continue;
            }
            let count = rows.len();
            let which: Vec<usize> = rows.iter().map(|&(i, _)| every[i]).collect();
            // Each tile's distance from the camera, for its outlines and its bars' room
            let mut distance = vec![f64::INFINITY; count];
            let mut close = vec![true; count];
            if let Some(camera) = view.camera {
                for (j, &(i, reach)) in rows.iter().enumerate() {
                    let far = away(places[i], camera);
                    // (a build made to hold: outlined wherever the drone comes that near on its way down)
                    let near = view.held.map_or(far, |hold| away_from_way(places[i], hold.from, camera));
                    close[j] = near <= view.outline_within;
                    distance[j] = most(far - reach, view.height);
                }
            }
            let two = view.camera.is_some() && cores.is_some();
            // Each tile's frame, where a camera measures it by it
            let small = level.small.float();
            let bends = which.iter().any(|&t| tiles.twist[t] * level.scale * small > 0.0);
            let frames = if view.camera.is_some() && bends { Some(job.frames(&which)?) } else { None };
            // How much it bends: as its face does at most, or on a subdivision's surface, where a face's bound is told
            // off its corners and the surface bends without end toward an uneven one, as it does itself if that's more
            let bend: Vec<f64> = (0..count)
                .map(|j| {
                    let face = tiles.twist[which[j]] * level.scale * small;
                    match &frames {
                        Some(frames) if !tiles.uneven.is_empty() => face.max(frames[j].bend()),
                        _ => face,
                    }
                })
                .collect();
            // The longest piece where the camera is nearest (level units): by how the tile bends, and by the room
            // the layer over this one leaves toward the camera (each tile's frame's). By an uneven corner nothing is
            // said ahead, not by its frame either (one whose root is a rounding off the corner had a tile rise 1e11
            // times its size, asked for pieces under a millionth of it, and got none): its bars are cut as they're
            // measured (Job::halve_off())
            let mut longest: Vec<f64> = (0..count)
                .map(|j| {
                    if bend[j] > 0.0 && !job.uneven(which[j]) {
                        (m.bar_flatness * distance[j] / bend[j]).sqrt()
                    } else {
                        f64::INFINITY
                    }
                })
                .collect();
            // ... and how far along a bar the camera's distance has surely grown fourfold (its bands, split_along())
            let mut step: Vec<f64> =
                (0..count).map(|j| 4.0 * distance[j] / (level.scale * most(tiles.sigma[which[j]], 1e-300))).collect();
            let mut measured: Option<Measured> = None;
            if let (Some(camera), Some(frames)) = (view.camera, frames) {
                let (mut allowed, mut rise, mut over) =
                    (Vec::with_capacity(count), Vec::with_capacity(count), Vec::with_capacity(count));
                for j in 0..count {
                    let (room, up, layers, toward) = push_rooms(
                        m,
                        &frames[j],
                        camera,
                        distance[j],
                        view.height,
                        view.height * (1.0 / m.split_ahead - 1.0),
                    );
                    let by_push =
                        if up > 0.0 && !job.uneven(which[j]) { (4.0 * room / up).sqrt() } else { f64::INFINITY };
                    if by_push < longest[j] {
                        longest[j] = by_push;
                        // Out along a bar the room grows with the camera's height over the surface: room for
                        // pieces twice as long once the surface's rise is three times the height here
                        step[j] = least(step[j], (3.0 * layers / if up > 0.0 { up } else { 1.0 }).sqrt());
                    }
                    allowed.push(least(m.bar_flatness * distance[j], room));
                    rise.push(up);
                    over.push(toward);
                }
                measured = Some((frames, allowed, rise, over));
            }
            // Where any bar is cut: each tile's camera point in its level units (its blend taken as affine there)
            let span = [Some(outlined), if two { cores } else { None }]
                .iter()
                .flatten()
                .filter_map(|motif| bars_of(motif, kind, mirror).map(|found| motif[found].span))
                .fold(f64::NEG_INFINITY, f64::max);
            let mut seen = vec![[0.0, 0.0]; count];
            if let Some(camera) = view.camera
                && longest.iter().any(|&long| long < span)
            {
                let corners: Vec<[f64; 2]> = which
                    .iter()
                    .flat_map(|&t| {
                        let (x, y) = (tiles.rel[2 * t], tiles.rel[2 * t + 1]);
                        [[x + 0.0, y + 0.0], [x + 1.0, y + 0.0], [x + 0.0, y + 1.0]]
                    })
                    .collect();
                let p = job.map(&which, &corners, 3)?;
                for (j, &t) in which.iter().enumerate() {
                    let (o, e0, e1) = (p[3 * j], p[3 * j + 1], p[3 * j + 2]);
                    let axes = [[0, 1, 2].map(|k| e0[k] - o[k]), [0, 1, 2].map(|k| e1[k] - o[k])];
                    let to = [0, 1, 2].map(|k| camera[k] - o[k]);
                    let gram = [dot(axes[0], axes[0]), dot(axes[0], axes[1]), dot(axes[1], axes[1])];
                    let rhs = [dot(axes[0], to), dot(axes[1], to)];
                    let det = gram[0] * gram[2] - gram[1] * gram[1];
                    let (a, b) =
                        ((gram[2] * rhs[0] - gram[1] * rhs[1]) / det, (gram[0] * rhs[1] - gram[1] * rhs[0]) / det);
                    // (numpy's nan_to_num: what isn't a number 0, the infinite the greatest float)
                    let finite = |x: f64| if x.is_nan() { 0.0 } else { x.clamp(f64::MIN, f64::MAX) };
                    seen[j] = [tiles.rel[2 * t] + finite(a), tiles.rel[2 * t + 1] + finite(b)];
                }
            }
            for group in 0..if two { 2 } else { 1 } {
                let motif = if group == 1 { cores.unwrap() } else { outlined };
                let picked: Vec<usize> = (0..count).filter(|&j| !two || close[j] == (group == 0)).collect();
                let Some(found) = bars_of(motif, kind, mirror) else { continue };
                let bars = &motif[found];
                if picked.is_empty() || bars.counts.is_empty() {
                    continue;
                }
                // The tiles whose bars are all short enough to stay whole, and not across a side of their face
                // (cut to a box, none stays whole)
                let (whole, mut rest): (Vec<usize>, Vec<usize>) = picked
                    .iter()
                    .partition(|&&j| !view.boxed && !(longest[j] < bars.span) && !crossing[j] && !job.uneven(which[j]));
                let corner = |p: usize| [bars.polygons[2 * p], bars.polygons[2 * p + 1]];
                let polygons = bars.counts.len();
                if !whole.is_empty() {
                    let frames: Vec<Frame> = match &measured {
                        Some((frames, _allowed, rise, over)) => {
                            // A whole tile's longest bar rises rise span^2 / 4 off the surface toward the camera at most:
                            // the lift is the least way down before one of them has more than its room (descent_room())
                            let mut top = f64::NEG_INFINITY;
                            for &j in &whole {
                                top = most(
                                    top,
                                    -descent_room(
                                        m,
                                        over[j],
                                        distance[j],
                                        camera_height(m, view.height),
                                        rise[j] * (bars.span * bars.span) / 4.0,
                                    ),
                                );
                            }
                            if top > out.lift {
                                out.lift = top;
                            }
                            whole.iter().map(|&j| frames[j]).collect()
                        }
                        None => job.frames(&whole.iter().map(|&j| which[j]).collect::<Vec<_>>())?,
                    };
                    // The patch's bend within a tile, unless it's under a float32 step of the tile by far (deep down)
                    let size_of = |pick: &dyn Fn(&Frame) -> f64| frames.iter().map(pick).fold(f64::NEG_INFINITY, most);
                    let bent_most =
                        size_of(&|f: &Frame| f.bent.iter().flatten().fold(0.0f64, |a, &x| most(a, x.abs())));
                    let g_most = size_of(&|f: &Frame| f.g.iter().flatten().fold(0.0f64, |a, &x| most(a, x.abs())));
                    let second = if bent_most > 1e-12 * g_most {
                        if frames.iter().any(|f| f.bent[0].iter().chain(&f.bent[2]).any(|&x| x != 0.0)) { 2 } else { 1 }
                    } else {
                        0
                    };
                    let mut good = vec![true; whole.len()];
                    if !chart.flat() && !bars.probe.is_empty() {
                        // A curved patch's expansion held against the surface at the prototile's outermost corners: a
                        // tile it strays from by more than its bars may is left for a polygon at a time
                        let per = bars.probe.len();
                        let mut ideal = Vec::with_capacity(whole.len() * per);
                        for &j in &whole {
                            let t = which[j];
                            let turn = job.turn(t);
                            for &q in bars.probe {
                                let p = corner(q);
                                ideal.push([
                                    tiles.rel[2 * t] + (p[0] * turn[0][0] + p[1] * turn[0][1]),
                                    tiles.rel[2 * t + 1] + (p[0] * turn[1][0] + p[1] * turn[1][1]),
                                ]);
                            }
                        }
                        let whole_rows: Vec<usize> = whole.iter().map(|&j| which[j]).collect();
                        let truth = job.map(&whole_rows, &ideal, per)?;
                        for (w, &j) in whole.iter().enumerate() {
                            let mut off = f64::NEG_INFINITY;
                            for (k, &q) in bars.probe.iter().enumerate() {
                                off = most(off, away(truth[w * per + k], frames[w].point(corner(q), second)));
                            }
                            let may = match &measured {
                                Some((_frames, allowed, _rise, _over)) => allowed[j],
                                None => m.bar_flatness * distance[j],
                            };
                            good[w] = off <= may;
                            if !good[w] {
                                rest.push(j);
                            }
                        }
                    }
                    // Each polygon's middle (of its own corners), and whether it's in the window
                    let middles: Vec<[f64; 2]> = (0..polygons)
                        .map(|p| {
                            let own = bars.counts[p] as usize;
                            let mut sum = [0.0, 0.0];
                            for k in 0..own {
                                let c = corner(p * bars.width + k);
                                sum = [sum[0] + c[0], sum[1] + c[1]];
                            }
                            [sum[0] / most(own as f64, 1.0), sum[1] / most(own as f64, 1.0)]
                        })
                        .collect();
                    let mut sizes: Vec<i64> = bars.counts.to_vec();
                    sizes.sort_unstable();
                    sizes.dedup();
                    let mut places = Vec::new();
                    for size in sizes {
                        for (w, frame) in frames.iter().enumerate() {
                            if !good[w] {
                                continue;
                            }
                            for p in (0..polygons).filter(|&p| bars.counts[p] == size) {
                                let place = |k: usize| frame.point(corner(p * bars.width + k), second);
                                let middle = frame.point(middles[p], second);
                                if !(away(middle, view.center) <= view.window) {
                                    places.clear();
                                    places.extend((0..size as usize).map(place));
                                    if !in_window(&places, middle, view.center, view.window) {
                                        continue;
                                    }
                                }
                                for k in 0..size as usize {
                                    out.corners.extend_from_slice(&place(k));
                                }
                                out.sizes.push(size);
                                out.codes.push(bars.codes[p]);
                            }
                        }
                    }
                }
                if rest.is_empty() {
                    continue;
                }
                // The rest a polygon at a time: cut to its face, and across into pieces
                rest.sort_unstable();
                // (cut to a box, each bar whole first: `rows`, their corners in `uncut`)
                let (mut uncut, mut rows) = (Corners::default(), Vec::new());
                let (mut all, mut pieces) = (Corners::default(), Vec::new());
                let mut bars_split = 0;
                let mut spare = Spare::default();
                let mut split = |of: &Piece, polygon: &[[f64; 2]], all: &mut Corners, pieces: &mut Vec<Piece>| {
                    bars_split += 1;
                    let j = of.j;
                    split_along(polygon, longest[j], seen[j], step[j], span, of, all, pieces, &mut spare);
                };
                let (mut turned, mut inner) = (Vec::new(), Vec::new());
                for &j in &rest {
                    let t = which[j];
                    let turn = job.turn(t);
                    for p in 0..polygons {
                        turned.clear();
                        turned.extend((0..bars.counts[p] as usize).map(|k| {
                            let c = corner(p * bars.width + k);
                            [
                                turn[0][0] * c[0] + turn[0][1] * c[1] + tiles.rel[2 * t],
                                turn[1][0] * c[0] + turn[1][1] * c[1] + tiles.rel[2 * t + 1],
                            ]
                        }));
                        if let Some((normals, offsets)) = tiles.sides {
                            for s in 0..4 {
                                let normal = [normals[8 * t + 2 * s], normals[8 * t + 2 * s + 1]];
                                clip(&turned, normal, offsets[4 * t + s], &mut inner);
                                std::mem::swap(&mut turned, &mut inner);
                            }
                            // Slivers left where a bar's side lies along a face's side dropped
                            if !(turned.len() >= 3 && area(&turned).abs() > SLIVER) {
                                continue;
                            }
                        }
                        let of = Piece { tile: t, j, code: bars.codes[p], at: 0, corners: 0 };
                        if view.boxed {
                            rows.push(uncut.add(&of, turned.iter().copied()));
                        } else {
                            split(&of, &turned, &mut all, &mut pieces);
                        }
                    }
                }
                if view.boxed {
                    // Cut to the box first, in map units with the level units carried along (a cut's new corner is
                    // the same mix of the corners in both, so it's put back on the face), then split what's left: a
                    // coarse level's bars are long, and split whole, most of the pieces were cut away after
                    job.place(&mut uncut, &rows)?;
                    let (mut inside, mut across) = (Vec::new(), Vec::new());
                    let (mut places, mut mixed, mut inner): (Vec<V3>, Vec<[f64; 5]>, _) =
                        (Vec::new(), Vec::new(), Vec::new());
                    for piece in &rows {
                        let polygon = uncut.ideal(piece);
                        places.clear();
                        places.extend(
                            uncut
                                .places(piece)
                                .iter()
                                .map(|p| [p[0] - view.center[0], p[1] - view.center[1], p[2] - view.center[2]]),
                        );
                        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
                        for p in &places {
                            for k in 0..3 {
                                lo[k] = least(lo[k], p[k]);
                                hi[k] = most(hi[k], p[k]);
                            }
                        }
                        // (a bar far wider than the box is cut down to it by halves, its corners put back on the
                        // surface each time: between its corners the surface bulges away from the flat polygon
                        // through them, by more than the box is wide where the bar is hundreds of boxes across, and
                        // the bar the drone stood in was cut away whole. The smooth Penrose monkey's slow dive,
                        // 22 December 2026: a coarse level's bar holding the view gone for 3 loops, 15 to 16% of the
                        // picture at once. And of one less wide that bends within the box
                        // a part of its width went, or all of it)
                        let wide = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, most);
                        let mut size = 0.0;
                        for (k, p) in polygon.iter().enumerate() {
                            for q in &polygon[..k] {
                                size = most(size, (p[0] - q[0]) * (p[0] - q[0]) + (p[1] - q[1]) * (p[1] - q[1]));
                            }
                        }
                        let bends = job.uneven(piece.tile) || bend[piece.j] * size / 2.0 > FLAT_ENOUGH * view.window;
                        if !(bends || (0..3).all(|k| hi[k] >= -view.window && lo[k] <= view.window)) {
                            continue;
                        }
                        if (0..3).all(|k| lo[k] >= -view.window && hi[k] <= view.window) {
                            inside.push(*piece);
                            continue;
                        }
                        if bends || wide > BOX_WIDE * view.window {
                            if let Some(cut) = job.cut_to_box(piece.tile, &places, polygon, bends, view)? {
                                across.push(uncut.add(piece, cut));
                            }
                            continue;
                        }
                        mixed.clear();
                        mixed.extend(places.iter().zip(polygon).map(|(p, q)| [p[0], p[1], p[2], q[0], q[1]]));
                        clip_to_box(&mut mixed, view.window, &mut inner);
                        if mixed.len() >= 3 {
                            across.push(uncut.add(piece, mixed.iter().map(|p| [p[3], p[4]])));
                        }
                    }
                    inside.extend(across);
                    rows = inside;
                    if let (Some(reach), None) = (view.cover_reach, out.cover) {
                        // Only a bar at least the disk's width across (in level units, at its face's greatest
                        // stretch) can hold it: the rest aren't placed for it
                        let (mut held, mut wide) = (Corners::default(), Vec::new());
                        for piece in &rows {
                            let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
                            for p in uncut.ideal(piece) {
                                for k in 0..2 {
                                    lo[k] = least(lo[k], p[k]);
                                    hi[k] = most(hi[k], p[k]);
                                }
                            }
                            if least(hi[0] - lo[0], hi[1] - lo[1])
                                >= 2.0 * reach / (level.scale * most(tiles.sigma_hi[piece.tile], 1e-300))
                            {
                                wide.push(held.add(piece, uncut.ideal(piece).iter().copied()));
                            }
                        }
                        if !wide.is_empty() {
                            job.place(&mut held, &wide)?;
                            let cut: Vec<(Vec<V3>, i8)> =
                                wide.iter().map(|piece| (held.places(piece).to_vec(), piece.code)).collect();
                            out.cover = covering(&cut, view.center, reach);
                        }
                    }
                }
                for row in &rows {
                    split(row, uncut.ideal(row), &mut all, &mut pieces);
                }
                out.split |= pieces.len() > bars_split;
                job.place(&mut all, &pieces)?;
                if let (Some((_frames, allowed, rise, _over)), Some(camera)) = (&measured, view.camera) {
                    // Measured: a piece where its tile curves up toward the camera (elsewhere they sag away), unless
                    // the face's bound on its bend already holds it to half its room either way. A build held for a
                    // lower drone (View::held) measures those that sag away too: a bar is cut along its length for
                    // the camera's distance, not across, and a wide one's piece by the lower drone's foot was left
                    // as far under the surface as that drone is over it, behind the map's own surface (the
                    // triangles monkey's levels 0 and 1 built plain 8 to 10 worlds down, a slow dive's builds held
                    // 1024 times: the parts by the foot 4 to 19% of their distance off as built and 84 to 92% 64
                    // times lower, in three dives of three; measured, 0.17% at most all the way, 22 December 2026).
                    // And one by an uneven corner always
                    let check: Vec<bool> = pieces
                        .iter()
                        .map(|piece| {
                            let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
                            for p in all.ideal(piece) {
                                for k in 0..2 {
                                    lo[k] = least(lo[k], p[k]);
                                    hi[k] = most(hi[k], p[k]);
                                }
                            }
                            let size = (hi[0] - lo[0]) * (hi[0] - lo[0]) + (hi[1] - lo[1]) * (hi[1] - lo[1]);
                            job.uneven(piece.tile)
                                || (view.boxed || view.held.is_some() || rise[piece.j] > 0.0)
                                    && !(bend[piece.j] * size <= 0.5 * allowed[piece.j])
                        })
                        .collect();
                    let (kept, halved, piece_lift) = job.halve_off(&mut all, pieces, &check, camera, view, m)?;
                    pieces = kept;
                    out.split |= halved;
                    if piece_lift > out.lift {
                        out.lift = piece_lift;
                    }
                }
                let mut sizes: Vec<usize> = pieces.iter().map(|piece| piece.corners).collect();
                sizes.sort_unstable();
                sizes.dedup();
                for size in sizes {
                    for piece in pieces.iter().filter(|piece| piece.corners == size) {
                        let mut middle = [0.0; 3];
                        for p in all.places(piece) {
                            middle = [middle[0] + p[0], middle[1] + p[1], middle[2] + p[2]];
                        }
                        middle = middle.map(|x| x / size as f64);
                        if !view.boxed && !in_window(all.places(piece), middle, view.center, view.window) {
                            continue;
                        }
                        // (By an uneven corner bars are cut to the box only as they're halved: a piece that goes far
                        // past it is cut now, or left out. By an open edge's corner of one quad a tile is 1e18 times
                        // longer than the window 120 halvings down, and its bars' pieces out to its ends were split
                        // into shells after, to 60 times what's in view)
                        let far = BOX_WIDE * view.window;
                        let from = |p: &V3| [0, 1, 2].map(|k| p[k] - view.center[k]);
                        if job.uneven(piece.tile)
                            && all.places(piece).iter().any(|p| from(p).iter().any(|x| x.abs() > far))
                        {
                            let mut cut: Vec<[f64; 5]> =
                                all.places(piece).iter().map(from).map(|[x, y, z]| [x, y, z, 0.0, 0.0]).collect();
                            clip_to_box(&mut cut, if view.boxed { view.window } else { far }, &mut Vec::new());
                            if cut.len() >= 3 {
                                out.corners.extend(cut.iter().flat_map(|p| [0, 1, 2].map(|k| p[k] + view.center[k])));
                                out.sizes.push(cut.len() as i64);
                                out.codes.push(piece.code);
                            }
                            continue;
                        }
                        for p in all.places(piece) {
                            out.corners.extend_from_slice(p);
                        }
                        out.sizes.push(size as i64);
                        out.codes.push(piece.code);
                    }
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_is_as_far_from_a_way_as_from_its_nearest_point() {
        let (from, to) = ([0.0, 0.0, 4.0], [3.0, 0.0, 0.0]);
        // (beside its middle, past either end, and a way of no length)
        assert!((away_from_way([1.5 + 0.8, 0.0, 2.0 + 0.6], from, to) - 1.0).abs() < 1e-12);
        assert!((away_from_way([0.0, 2.0, 5.0], from, to) - 5f64.sqrt()).abs() < 1e-12);
        assert!((away_from_way([4.0, 0.0, -1.0], from, to) - 2f64.sqrt()).abs() < 1e-12);
        assert_eq!(away_from_way([1.0, 2.0, 2.0], from, from), 3.0);
    }
    use crate::chart::Bilinear;

    #[test]
    fn a_bar_is_not_cut_within_rounding_of_its_end() {
        let split = |bar: &[[f64; 2]]| {
            let (mut all, mut pieces) = (Corners::default(), Vec::new());
            let of = Piece { tile: 0, j: 0, code: 0, at: 0, corners: 0 };
            split_along(bar, 0.2, [0.0, 0.0], 10.0, 0.4, &of, &mut all, &mut pieces, &mut Spare::default());
            (all, pieces)
        };
        // A bar from a tile's corner along x, a cut due at its end (0) and one at 0.2: the end off by rounding either
        // way, it's the same two pieces, none of them a sliver
        for off in [-3e-15, -1e-16, 0.0, 1e-16, 3e-15] {
            let bar = [[off, 0.0], [0.3, 0.0], [0.3, 0.02], [off, 0.02]];
            for flip in [1.0, -1.0] {
                let bar = bar.map(|p| [flip * p[0], p[1]]);
                let (all, pieces) = split(&bar);
                assert_eq!(pieces.len(), 2, "end off by {off}, way {flip}");
                for piece in &pieces {
                    let (lo, hi) = along(all.ideal(piece), [1.0, 0.0]);
                    assert!(hi - lo > 0.09, "end off by {off}, way {flip}: a piece {} long", hi - lo);
                }
            }
        }
        // ... and a cut short of the end by more than that is still made
        let bar = [[-1e-6, 0.0], [0.3, 0.0], [0.3, 0.02], [-1e-6, 0.02]];
        assert_eq!(split(&bar).1.len(), 3);
    }

    /// One flat unit square in the xy plane, its frame the square's own; a level of unit tiles, one map unit each.
    fn drawn(rel: [f64; 2], sides: Option<(&[f64], &[f64])>, window: f64) -> Plain {
        let chart =
            Bilinear::new(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]], &[vec![0, 1, 2, 3]])
                .unwrap();
        let tiles = Tiles {
            face: &[0],
            kind: &[0],
            rot: &[0],
            mirror: &[0],
            rel: &rel,
            place: &[0.0, 0.0, 0.0],
            ur: &[0.0],
            vr: &[0.0],
            rest: &[],
            ev_x: &[0.0],
            ev_y: &[1.0],
            sigma: &[1.0],
            sigma_hi: &[1.0],
            twist: &[0.0],
            uneven: &[],
            sides,
        };
        let tables = Tables {
            kinds: &[0],
            rots: 1,
            orient: &[1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, -1.0],
            middles: &[0.5, 0.5],
            radii: &[0.75],
        };
        // A square bar and a triangle, in the prototile's units
        let polygons = [0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.25, 0.25, 0.75, 0.25, 0.5, 0.75, f64::NAN, f64::NAN];
        let bars = [Bars {
            kind: 0,
            mirror: false,
            polygons: &polygons,
            counts: &[4, 3],
            codes: &[0, 4],
            width: 4,
            span: 2.0f64.sqrt(),
            probe: &[0, 2],
        }];
        let view = View {
            center: [0.0; 3],
            window,
            boxed: false,
            cover_reach: None,
            camera: Some([0.5, 0.5, 5.0]),
            outline_within: 0.0,
            height: 2.5,
            held: None,
        };
        let measures = Measures {
            bar_flatness: 2e-3,
            push_share: 0.5,
            push_step: 100000.0 / 16777216.0,
            push_least_height: 0.25,
            push_least_sin: 0.017,
            split_ahead: 0.5,
        };
        level_bars(
            &Chart::Flat(&chart),
            &tiles,
            &tables,
            &Level { scale: 0.125, small: 0.125.into(), unit: None },
            &bars,
            None,
            &view,
            &measures,
        )
        .unwrap()
    }

    #[test]
    fn a_tile_on_a_flat_face_is_its_place_and_frame_times_its_bars() {
        // The tile two level units along x: its bars an eighth of a map unit a level unit, the triangle first (sizes
        // in order)
        let out = drawn([2.0, 0.0], None, 10.0);
        assert_eq!((out.sizes.clone(), out.codes.clone(), out.left.clone()), (vec![3, 4], vec![4, 0], vec![]));
        let wanted = [
            0.28125, 0.03125, 0.0, 0.34375, 0.03125, 0.0, 0.3125, 0.09375, 0.0, 0.25, 0.0, 0.0, 0.375, 0.0, 0.0, 0.375,
            0.125, 0.0, 0.25, 0.125, 0.0,
        ];
        assert_eq!(out.corners.len(), wanted.len());
        assert!(out.corners.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-15), "{:?}", out.corners);
        assert_eq!(out.lift, f64::NEG_INFINITY);
        // Out of the window: nothing, and nothing left
        let out = drawn([2.0, 0.0], None, 0.1);
        assert!(out.sizes.is_empty() && out.left.is_empty());
    }

    /// What's drawn in a box round a saddle's middle, `window` its half width: a unit wide, its corners `high` over and
    /// under its middle by turns, one tile over all of it, its bar along the diagonal that rises to both ends
    fn over_a_saddle(high: f64, window: f64) -> Plain {
        let corners = [[0.0, 0.0, high], [1.0, 0.0, -high], [1.0, 1.0, high], [0.0, 1.0, -high]];
        let chart = Bilinear::new(&corners, &[vec![0, 1, 2, 3]]).unwrap();
        let tiles = Tiles {
            face: &[0],
            kind: &[0],
            rot: &[0],
            mirror: &[0],
            rel: &[0.0, 0.0],
            place: &[0.0, 0.0, high],
            ur: &[0.0],
            vr: &[0.0],
            rest: &[],
            ev_x: &[0.0],
            ev_y: &[1.0],
            sigma: &[1.0],
            sigma_hi: &[1.0f64.hypot(2.0 * high)],
            twist: &[4.0 * high],
            uneven: &[],
            sides: None,
        };
        let tables = Tables {
            kinds: &[0],
            rots: 1,
            orient: &[1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, -1.0],
            middles: &[0.5, 0.5],
            radii: &[0.75],
        };
        let polygons = [0.0, 0.0, 0.2, 0.0, 1.0, 0.8, 1.0, 1.0, 0.8, 1.0, 0.0, 0.2];
        let bars = [Bars {
            kind: 0,
            mirror: false,
            polygons: &polygons,
            counts: &[6],
            codes: &[3],
            width: 6,
            span: 2.0f64.sqrt(),
            probe: &[0, 2],
        }];
        let view = View {
            center: [0.5, 0.5, 0.0],
            window,
            boxed: true,
            cover_reach: Some(0.04),
            camera: Some([0.5, 0.5, 0.005]),
            outline_within: 0.0,
            height: 0.005,
            held: None,
        };
        let measures = Measures {
            bar_flatness: 2e-3,
            push_share: 0.5,
            push_step: 100000.0 / 16777216.0,
            push_least_height: 0.25,
            push_least_sin: 0.017,
            split_ahead: 0.5,
        };
        let level = Level { scale: 1.0, small: 1.0.into(), unit: None };
        let out = level_bars(&Chart::Flat(&chart), &tiles, &tables, &level, &bars, None, &view, &measures).unwrap();
        // (every corner on the surface)
        for p in out.corners.chunks(3) {
            assert!((p[2] - high * (2.0 * p[0] - 1.0) * (2.0 * p[1] - 1.0)).abs() < 1e-12, "{p:?}");
        }
        out
    }

    #[test]
    fn a_bar_far_wider_than_the_box_that_the_surface_bulges_through_holds_it() {
        // Every corner of the bar 0.12 or more over the saddle's middle, and a box a twentieth of a unit round that
        // middle: the flat polygon through the bar's corners passes over it
        let out = over_a_saddle(0.2, 0.05);
        // The bar is drawn in the box, and holds it
        assert!(!out.sizes.is_empty(), "nothing of the bar in the box");
        assert_eq!(out.cover, Some(3));
        // ... every corner of it in the box, or by it (cut square to the bar, which lies from corner to corner of it)
        for p in out.corners.chunks(3) {
            let out = (0..3).map(|k| (p[k] - [0.5, 0.5, 0.0][k]).abs()).fold(0.0, f64::max);
            assert!(out <= 0.05 * 2.25, "{p:?}");
        }
    }

    #[test]
    fn a_bar_that_bends_within_the_box_is_drawn_to_its_sides() {
        // A saddle as steep as it's wide, and a box a quarter of the bar's length round its middle: the flat polygon
        // through the bar's corners passes over all of the box, and nothing was drawn. The bar is in the box within
        // 0.25 of the middle along both x and y
        let out = over_a_saddle(1.0, 0.26);
        for (k, name) in ["x", "y"].iter().enumerate() {
            let ways = || out.corners.iter().skip(k).step_by(3);
            let (low, high) = (ways().copied().fold(f64::MAX, f64::min), ways().copied().fold(f64::MIN, f64::max));
            assert!(low <= 0.25 && high >= 0.75, "along {name} the bar is drawn from {low} to {high}");
            // (and no more than it has to be)
            assert!(low > 0.05 && high < 0.95, "along {name} the bar is drawn from {low} to {high}");
        }
    }

    #[test]
    fn a_bar_that_comes_into_the_window_is_in_it() {
        // Bars ten windows long and two wide, their middles five windows off to the side and less and less near the
        // window's middle
        let bar = |x: f64, y: f64, z: f64| {
            let corners = [[x - 5.0, y - 1.0, z], [x + 5.0, y - 1.0, z], [x + 5.0, y + 1.0, z], [x - 5.0, y + 1.0, z]];
            in_window(&corners, [x, y, z], [0.0; 3], 1.0)
        };
        // Its middle in the window; its end; its side; none but its inside
        assert!(bar(0.5, 0.0, 0.0) && bar(5.5, 0.0, 0.0) && bar(4.0, 1.9, 0.0) && bar(4.0, 0.0, 0.9));
        // A bar that only just comes in is out, by its end, its side or its inside, and so is one that doesn't
        assert!(!bar(5.97, 0.0, 0.0) && !bar(4.0, 1.97, 0.0) && !bar(4.0, 0.0, 0.97) && !bar(7.0, 0.0, 0.0));
        // (its middle within the window, it's drawn as ever, however little of it is)
        assert!(in_window(
            &[[0.99, -0.01, 0.0], [1.01, 0.0, 0.0], [0.99, 0.01, 0.0]],
            [0.997, 0.0, 0.0],
            [0.0; 3],
            1.0
        ));
    }

    #[test]
    fn points_placed_in_batches_are_those_placed_at_once() {
        // A bent face (a corner off the others' plane), a dozen tiles on it with their own roots, places and lattices
        let chart =
            Bilinear::new(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.5], [0.0, 1.0, 0.0]], &[vec![0, 1, 2, 3]])
                .unwrap();
        let n = 12;
        let at = |t: usize, k: f64| k * t as f64;
        let (face, kind, rot, mirror) = (vec![0i64; n], vec![0i64; n], vec![0i64; n], vec![0u8; n]);
        let rel: Vec<f64> = (0..n).flat_map(|t| [at(t, 1.0), at(t, 0.5)]).collect();
        let place: Vec<f64> = (0..n).flat_map(|t| [at(t, 0.01), 0.0, at(t, -0.02)]).collect();
        let (ur, vr): (Vec<f64>, Vec<f64>) = (0..n).map(|t| (at(t, 0.05), 0.9 - at(t, 0.07))).unzip();
        let (ev_x, ev_y): (Vec<f64>, Vec<f64>) = (0..n).map(|t| (at(t, 0.03), 1.0 - at(t, 0.01))).unzip();
        let ones = vec![1.0; n];
        let tiles = Tiles {
            face: &face,
            kind: &kind,
            rot: &rot,
            mirror: &mirror,
            rel: &rel,
            place: &place,
            ur: &ur,
            vr: &vr,
            rest: &[],
            ev_x: &ev_x,
            ev_y: &ev_y,
            sigma: &ones,
            sigma_hi: &ones,
            twist: &ones,
            uneven: &[],
            sides: None,
        };
        let tables = Tables {
            kinds: &[0],
            rots: 1,
            orient: &[1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, -1.0],
            middles: &[0.5, 0.5],
            radii: &[0.75],
        };
        let level = Level { scale: 0.125, small: 0.125.into(), unit: None };
        let chart = Chart::Flat(&chart);
        let job = |batch: usize| Job { chart: &chart, tiles: &tiles, tables: &tables, level: &level, batch };
        // Three points a tile (a batch of 7 is two tiles' and some over), the rows out of order and one twice
        let rows: Vec<usize> = vec![3, 0, 11, 5, 5, 7, 1, 2, 10];
        let ideal: Vec<[f64; 2]> = (0..3 * rows.len()).map(|q| [0.1 * q as f64, 0.3 - 0.05 * q as f64]).collect();
        let whole = job(usize::MAX).map(&rows, &ideal, 3).unwrap();
        assert_eq!(whole.len(), ideal.len());
        for batch in [1, 3, 7] {
            assert_eq!(job(batch).map(&rows, &ideal, 3).unwrap(), whole, "batch {batch}");
        }
        // Pieces of 3 to 5 corners, never split across batches
        let placed = |batch: usize| {
            let (mut all, mut pieces) = (Corners::default(), Vec::new());
            for i in 0..9 {
                let of = Piece { tile: rows[i], j: i, code: i as i8, at: 0, corners: 0 };
                pieces.push(all.add(&of, ideal[i..i + 3 + i % 3].iter().copied()));
            }
            // (the last two placed after the rest)
            job(batch).place(&mut all, &pieces[..7]).unwrap();
            job(batch).place(&mut all, &pieces[7..]).unwrap();
            assert_eq!(all.places.len(), all.ideal.len());
            all.places
        };
        let at_once = placed(usize::MAX);
        for batch in [1, 4, 8] {
            assert_eq!(placed(batch), at_once, "batch {batch}");
        }
    }

    #[test]
    fn a_tile_across_its_faces_side_is_cut_to_it() {
        // The face's side x <= 2.25 level units: the tile's middle is 2.5, a quarter past it, within its reach.
        // Its square bar is cut to a quarter of its width, its triangle (from 2.25 on) to nothing
        let normals = [1.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, -1.0];
        let out = drawn([2.0, 0.0], Some((&normals, &[2.25, 0.0, 8.0, 0.0])), 10.0);
        assert_eq!(
            (out.sizes.clone(), out.codes.clone(), out.left.clone(), out.split),
            (vec![4], vec![0], vec![], false)
        );
        let (xs, ys): (Vec<f64>, Vec<f64>) = out.corners.chunks_exact(3).map(|c| (c[0], c[1])).unzip();
        let reach = |v: &[f64]| {
            (v.iter().cloned().fold(f64::INFINITY, f64::min), v.iter().cloned().fold(f64::NEG_INFINITY, f64::max))
        };
        assert_eq!((reach(&xs), reach(&ys)), ((0.25, 0.28125), (0.0, 0.125)));
        // Far past it (more than its reach): not the level's to draw at all
        let out = drawn([2.0, 0.0], Some((&normals, &[1.0, 0.0, 8.0, 0.0])), 10.0);
        assert!(out.sizes.is_empty() && out.left.is_empty());
    }
}
