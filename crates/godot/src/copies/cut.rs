//! How a copies map's solids are cut into triangles: the levels of detail there are ([`CUTS`]), and which of them a
//! solid takes as it's seen ([`cone_level()`], [`disk_level()`], [`block_level()`], [`bend_level()`]). It's their number
//! a headset has no time for: 4 to 6 thousandths of a second a frame for a million of them, however little each one's
//! corners take to work out (The Forest, 25 December 2026). So a solid has those its size asks for, only where something
//! of it shows.
//!
//! A flat piece of a solid is off the round it stands for by half a pixel or less, and by a pixel where only what goes
//! through it shows that ([`CONE`], [`BALL`]): how it faces is worked out at each pixel for the round itself
//! (copies_twig.gdshader), so neither its pieces nor a change of level are seen.

use eternal_tide_engine::chart::V3;
use eternal_tide_engine::copies::Shown;
use eternal_tide_engine::copies::bend::Arc;
#[cfg(test)]
use eternal_tide_engine::copies::{Form, WHOLLY};
use std::array::from_fn;
use std::f64::consts::PI;
#[cfg(test)]
use std::f64::consts::TAU;
use std::sync::LazyLock;

/// A round cut in steps of some angle is off by its radius times that angle squared over 12 at the most, its corners
/// moved out so that it's as big as the round
const OFF: f64 = 12.0;
/// The most pixels it's off, as above
const CONE: f64 = 0.5 * OFF;
const BALL: f64 = 1.0 * OFF;
/// A cone's side is less off if it's wider than so many pixels, half of it, by up to a quarter of that: where the two
/// halves of a bent branch meet, their sides cross so flatly that the line between them would show their pieces
const FINER: f64 = 30.0;
/// What sticks out of the side by less than so many pixels isn't drawn, nor what's less than twice that wide where it
/// comes out of the solids about it
const LEAST: f64 = 0.5;
/// A twig up to so many pixels wide, half of it, is from outline to outline in one piece
pub(super) const THIN: f64 = 1.5;
/// A box up to so many pixels wide is two triangles square to the eye
const CHIP: f64 = 3.0;
/// One over so many pixels wide has all its sides: picked late, in a fast flight, the eye is past where it was thought to
/// get to, and sees through a big one that lacks a side
const SIDES: f64 = 20.0;
/// Past so many pixels, half of its width, or going on past the eye by more than so many times how far off it is, a
/// cone is told by copies.gdshaderinc's numbers: a GPU's float32 and its own sines would show in the others
const LARGE: f64 = 600.0;
const LONG: f64 = 1000.0;

/// A level of detail
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Cut {
    /// A twig a few pixels wide, in two triangles (copies_line.gdshader). In one, as big, it's out by most of a pixel at
    /// its foot and its point, and twice as many of a tree's pixels see past an edge
    Line,
    /// What shows of a cone: its side in so many strips, and of the balls at its ends so many rows of as many, the two
    /// ends' together (copies_twig.gdshader)
    Small { ways: usize, rows: usize },
    /// A big cone's (copies.gdshader): its side in so many strips, each in so many rows (they add nothing to the shape:
    /// they keep a wall's corners by the eye near it, for float32's sake), and what's seen of the ball at either end,
    /// if that's drawn, in so many wedges, each in so many rings
    Large { strips: usize, rows: usize, ends: [bool; 2], wedges: usize, rings: usize },
    /// The same for a cone of up to so many pixels that the eye may be inside of, all the way round
    /// (copies_inside.gdshader). It's seen from as near as its radius, however big it is: the last is cut for a view
    /// some 2,800 pixels across
    Inside { pixels: f64, strips: usize, rows: usize, wedges: usize, rings: usize },
    /// A disk of up to so many pixels thinner than one: its outline alone, of so many corners
    Leaf { pixels: f64, sides: usize },
    /// A disk of up to so many pixels: into how many ways round from under the eye its face is cut, each in how many
    /// rows, and its round edge, each in how many bands ([`EDGE`]: a thick one takes a level with more)
    Disk { pixels: f64, ways: usize, rows: usize, bands: usize },
    /// The same for one the eye may be inside of: with its other face
    InsideDisk { ways: usize, rows: usize, bands: usize },
    /// A box a few pixels wide, in two triangles (copies_chip.gdshader)
    Chip,
    /// A box of so many sides to be seen, each in so many rows both ways (for a wall's corners, as a big cone's)
    Block { sides: usize, rows: usize },
    /// One the eye may be inside of: all of it
    InsideBlock { rows: usize },
    /// A bend a few pixels wide, in so many pieces along, each two triangles from outline to outline (copies_bow.gdshader)
    Bow { pieces: usize },
    /// A bend (copies_bend.gdshader) in so many pieces along, each as far round as it's seen in so many ways
    Bend { pieces: usize, ways: usize },
    /// The same all the way round, for one the eye may be inside of or looks at the point of
    RoundBend { pieces: usize, ways: usize },
}

use Cut::*;
const FOREVER: f64 = f64::INFINITY;
/// The levels, each kind's from the fewest triangles to the most. (What shows of a cone: with these ways and rows The
/// Forest's views have fewest triangles, for so many levels.)
pub(super) const CUTS: [Cut; LEVELS] = [
    Line,
    Leaf { pixels: 1.5, sides: 5 },
    Leaf { pixels: 2.2, sides: 6 },
    Leaf { pixels: 4.0, sides: 8 },
    Leaf { pixels: 9.0, sides: 12 },
    Leaf { pixels: 16.0, sides: 16 },
    Leaf { pixels: 35.0, sides: 24 },
    Leaf { pixels: 60.0, sides: 32 },
    Small { ways: 2, rows: 0 },
    Small { ways: 3, rows: 0 },
    Small { ways: 2, rows: 1 },
    Small { ways: 2, rows: 2 },
    Small { ways: 3, rows: 1 },
    Small { ways: 3, rows: 2 },
    Small { ways: 4, rows: 1 },
    Small { ways: 5, rows: 1 },
    Small { ways: 4, rows: 2 },
    Small { ways: 4, rows: 3 },
    Small { ways: 6, rows: 2 },
    Small { ways: 5, rows: 3 },
    Small { ways: 8, rows: 2 },
    Small { ways: 6, rows: 4 },
    Small { ways: 8, rows: 4 },
    Small { ways: 12, rows: 4 },
    Small { ways: 30, rows: 1 },
    Small { ways: 14, rows: 5 },
    Small { ways: 20, rows: 6 },
    Small { ways: 16, rows: 10 },
    Small { ways: 24, rows: 10 },
    Small { ways: 30, rows: 8 },
    Small { ways: 40, rows: 10 },
    Small { ways: 40, rows: 24 },
    Large { strips: 40, rows: 8, ends: [false, false], wedges: 96, rings: 16 },
    Large { strips: 40, rows: 8, ends: [true, false], wedges: 96, rings: 16 },
    Large { strips: 40, rows: 8, ends: [false, true], wedges: 96, rings: 16 },
    Large { strips: 40, rows: 8, ends: [true, true], wedges: 96, rings: 16 },
    Inside { pixels: 40.0, strips: 16, rows: 1, wedges: 20, rings: 8 },
    Inside { pixels: 250.0, strips: 40, rows: 1, wedges: 48, rings: 16 },
    Inside { pixels: FOREVER, strips: 160, rows: 8, wedges: 112, rings: 52 },
    Disk { pixels: 10.0, ways: 12, rows: 1, bands: 2 },
    Disk { pixels: 30.0, ways: 20, rows: 1, bands: 2 },
    Disk { pixels: 100.0, ways: 32, rows: 1, bands: 4 },
    Disk { pixels: 230.0, ways: 48, rows: 1, bands: 6 },
    Disk { pixels: 400.0, ways: 64, rows: 1, bands: 8 },
    Disk { pixels: 2000.0, ways: 96, rows: 2, bands: 16 },
    Disk { pixels: FOREVER, ways: 96, rows: 8, bands: 20 },
    InsideDisk { ways: 128, rows: 8, bands: 48 },
    Chip,
    Block { sides: 1, rows: 1 },
    Block { sides: 2, rows: 1 },
    Block { sides: 3, rows: 1 },
    Block { sides: 3, rows: 8 },
    InsideBlock { rows: 8 },
    Bow { pieces: 2 },
    Bow { pieces: 3 },
    Bow { pieces: 4 },
    Bow { pieces: 6 },
    Bow { pieces: 8 },
    Bow { pieces: 12 },
    Bow { pieces: 17 },
    Bow { pieces: 24 },
    Bow { pieces: 40 },
    Bow { pieces: 80 },
    Bend { pieces: 8, ways: 3 },
    Bend { pieces: 11, ways: 4 },
    Bend { pieces: 16, ways: 5 },
    Bend { pieces: 20, ways: 7 },
    Bend { pieces: 40, ways: 4 },
    Bend { pieces: 28, ways: 10 },
    Bend { pieces: 72, ways: 6 },
    Bend { pieces: 40, ways: 20 },
    Bend { pieces: 120, ways: 10 },
    Bend { pieces: 120, ways: 24 },
    Bend { pieces: 160, ways: 48 },
    RoundBend { pieces: 8, ways: 6 },
    RoundBend { pieces: 11, ways: 8 },
    RoundBend { pieces: 14, ways: 14 },
    RoundBend { pieces: 20, ways: 12 },
    RoundBend { pieces: 48, ways: 32 },
    RoundBend { pieces: 120, ways: 14 },
    RoundBend { pieces: 160, ways: 112 },
];
pub(super) const LEVELS: usize = 81;
/// How thick (pixels) the round edge of a disk may be for each of its bands squared: half a pixel off where half of the
/// way round it is seen
const EDGE: f64 = 0.8;

impl Cut {
    pub fn triangles(&self) -> usize {
        match *self {
            Line | Chip => 2,
            Small { ways, rows } => 2 * ways + 2 * (ways - 1) * rows,
            Large { strips, rows, ends, wedges, rings } => {
                2 * strips * rows + ends.iter().filter(|&&end| end).count() * wedges * (2 * rings - 1)
            }
            Inside { strips, rows, wedges, rings, .. } => 2 * strips * rows + 2 * wedges * (2 * rings - 1),
            Leaf { sides, .. } => sides - 2,
            Disk { ways, rows, bands, .. } => 2 * ways * (rows + bands),
            InsideDisk { ways, rows, bands } => 2 * ways * (2 * rows + bands),
            Block { sides, rows } => 2 * sides * rows * rows,
            InsideBlock { rows } => 12 * rows * rows,
            Bow { pieces } => 2 * pieces,
            Bend { pieces, ways } | RoundBend { pieces, ways } => 2 * pieces * ways,
        }
    }
}

/// How a solid's seen: how far off it is as it's picked (map units), how many pixels a map unit is there, how far round
/// it the eye may go while the pick is drawn (rad), whether that may be inside of it, and whether it may be inside of
/// any (what's in another solid is seen from there)
pub(super) struct Seen {
    pub far: f64,
    pub pixels: f64,
    pub turn: f64,
    pub inside: bool,
    pub inside_any: bool,
}

/// The first level that fits (one does: the last of a kind takes all there is)
fn first(fits: impl Fn(&Cut) -> bool) -> usize {
    CUTS.iter().position(fits).unwrap_or(0)
}

/// The level of detail for a disk
pub(super) fn disk_level(shown: &Shown, seen: &Seen) -> usize {
    let [radius, half] = shown.radii.map(|radius| radius * seen.pixels);
    let thick = 2.0 * half;
    first(|cut| match *cut {
        InsideDisk { .. } => seen.inside,
        Leaf { pixels, .. } => !seen.inside && thick <= 1.0 && radius <= pixels,
        Disk { pixels, bands, .. } => {
            !seen.inside && radius <= pixels && (thick <= EDGE * (bands * bands) as f64 || pixels == FOREVER)
        }
        _ => false,
    })
}

/// The level of detail for a box half so long, the eye going so far at the most while the pick is drawn, and which of its
/// three ways the shader begins from: so that those with no side to be seen come last, and aren't drawn
pub(super) fn block_level(shown: &Shown, half: V3, nearer: f64, seen: &Seen) -> (usize, usize) {
    if seen.inside {
        return (first(|cut| matches!(cut, InsideBlock { .. })), 0);
    }
    let [a, b, c] = half;
    let wide = 2.0 * a.min(b).max(a.max(b).min(c)) * seen.pixels;
    let above = [shown.away, shown.along[0], shown.along[1]];
    // (one that the eye isn't above, or that lies in another solid)
    let shows = from_fn(|way| {
        let sides = [above[way], -above[way] - 2.0 * half[way]];
        let seen_from = |side: usize| wide > SIDES || sides[side] > -nearer;
        let shows = |side: usize| seen_from(side) && (seen.inside_any || shown.shows[way][side] > 0);
        shows(0) || shows(1)
    });
    let (sides, from) = match shows {
        [true, true, true] | [false, false, false] => (3, 0),
        [true, true, false] => (2, 0),
        [false, true, true] => (2, 1),
        [true, false, true] => (2, 2),
        [true, false, false] => (1, 0),
        [false, true, false] => (1, 1),
        [false, false, true] => (1, 2),
    };
    if sides > 1 && wide <= CHIP {
        return (first(|cut| *cut == Chip), 0);
    }
    let longest = half.into_iter().fold(0.0, f64::max);
    let wall = longest * seen.pixels > LARGE;
    (first(|cut| matches!(*cut, Block { sides: own, rows } if if wall { rows > 1 } else { own == sides })), from)
}

/// How far off its arc a bend's outline is at the most (pixels), cut in straight pieces; and how far off its round skin it
/// is besides, cut in flat strips: that's seen only where it goes into another solid, as the outline is right and the
/// shading round. (A pixel all in all)
const ARC: f64 = 0.35;
const SKIN: f64 = 0.6;
/// A bend up to so many pixels wide, half of it, is a flat band
const FLAT: f64 = 2.5;
/// So much smaller than it is, in pixels and at the most of its radius, a ball is drawn at a bend's end: in the seam there
/// it's seen all the same, but doesn't come out of the flat pieces to either side
const SUNK: f64 = 1.0;
const SUNK_MOST: f64 = 0.125;
/// But not one that stands out by this much of its radius or more (ends.rs has a tenth on top of what it finds)
pub(super) const RIM: f64 = 0.25;
/// A bend that's seen this much of the way round or more somewhere, from over its thin end, is drawn all the way round
const ROUND: f64 = 0.8;
/// At how many places of it that's looked for, and of a flat band, which has no ways round
const PLACES: usize = 24;
const FEW_PLACES: usize = 5;
/// A flat band is told from its circle's middle, if that's no farther off than so many times as far as it is: a GPU's
/// float32 is off by a hundredth of a pixel there
const BOW: f64 = 50.0;

/// By how much smaller (map units) a ball at a bend's end is drawn
pub(super) fn sunk(radius: f64, seen: &Seen) -> f64 {
    (SUNK / seen.pixels).min(SUNK_MOST * radius)
}

/// Whether a bend's thin enough to be a flat band
fn flat(arc: &Arc, seen: &Seen) -> bool {
    let most = arc.ends.map(|end| arc.thick + arc.lean * end).into_iter().fold(0.0, f64::max) * arc.circle;
    !seen.inside && most * seen.pixels <= FLAT && arc.circle <= BOW * seen.far
}

/// Into how many pieces along it and how many ways round, as far as it's seen, a bend is to be cut, and whether all the way
/// round, the eye going so far at the most while the pick is drawn
fn bend_cut(arc: &Arc, nearer: f64, seen: &Seen) -> ([f64; 2], bool) {
    let off = nearer / arc.circle;
    let turn = arc.ends[1] - arc.ends[0];
    let straight = (1.0 - arc.lean * arc.lean).sqrt();
    // (a pixel's angle, and that a piece or a strip so long is off by as much: its square over 8 of its radius)
    let fine = |off: f64| (seen.pixels * seen.far / (8.0 * off)).sqrt();
    // The shader's pieces are 2 near (1 + x) long by a place so far on from where the eye's near it: near x (2 + x)
    let near = (arc.above.hypot(arc.along) - off).max(seen.far / arc.circle - off).max(1e-12);
    let steps = arc.ends.map(|end| (1.0 + end.abs() / near).sqrt() - 1.0);
    let steps = if arc.ends[0] < 0.0 && arc.ends[1] > 0.0 { steps[0] + steps[1] } else { (steps[0] - steps[1]).abs() };
    let (mut longest, mut ways, mut round) = (0.0f64, 0.0f64, seen.inside);
    let places = if flat(arc, seen) { FEW_PLACES } else { PLACES };
    for k in 0..=places + 2 {
        let at = match k.checked_sub(places + 1) {
            None => arc.ends[0] + turn * k as f64 / places as f64,
            Some(0) => near.min(arc.ends[1]),
            Some(_) => (-near).max(arc.ends[0]),
        };
        let [above, far, along] = arc.seen(at);
        let away = (above.hypot(along) - off).max(near);
        let thick = arc.thick + arc.lean * at;
        let long = 2.0 * (near * (near + at.abs())).sqrt();
        longest = longest.max(long * ((1.0 + thick) / away).sqrt());
        if above <= -off {
            continue;
        }
        // (the cosine of how far round that is seen)
        let shows = (1.0 - (above + off) / (straight * (far - off).max(1e-30))).max(-1.0).acos();
        round |= shows > ROUND * PI;
        ways = ways.max(2.0 * shows * (thick / away).sqrt());
    }
    ([steps * longest * fine(ARC), ways * fine(SKIN)], round)
}

/// The level of detail for a bend, the eye going so far at the most while the pick is drawn: a flat band if it's thin
/// enough, and else, of those that are as fine as it takes, or of the finest, the one with the fewest triangles
pub(super) fn bend_level(arc: &Arc, nearer: f64, seen: &Seen) -> usize {
    let ([pieces, ways], round) = bend_cut(arc, nearer, seen);
    if flat(arc, seen) {
        let bow = |cut: &Cut| matches!(*cut, Bow { pieces: own } if own as f64 >= pieces);
        if let Some(level) = CUTS.iter().position(bow) {
            return level;
        }
    }
    first(|cut| match *cut {
        Bend { pieces: own, ways: there } => !round && (own == 160 || own as f64 >= pieces && there as f64 >= ways),
        RoundBend { pieces: own, ways: there } => {
            round && (own == 160 || !seen.inside && own as f64 >= pieces && there as f64 >= ways)
        }
        _ => false,
    })
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// What an eye sees of the ball at a cone's end: how far round it, from where the side ends to its outline straight on
/// from there, and how far round that outline, all in all (rad)
fn end_seen(shown: &Shown, cosine: f64, (middle, radius): (V3, f64), first: bool) -> [f64; 2] {
    // (in the plane of the axis and the eye: along the axis, and out from it toward the eye)
    let sign = if first { -1.0 } else { 1.0 };
    let long = dot(middle, middle).sqrt();
    let (up, out) = (-dot(middle, shown.axis) / long, -dot(middle, shown.out) / long);
    // straight out past the end, square to the way to the eye
    let (beyond_up, beyond_out) = if -out * sign < 0.0 { (out, -up) } else { (-out, up) };
    let low = (radius / long).min(1.0);
    let high = (1.0 - low * low).sqrt();
    let (end_up, end_out) = (low * up + high * beyond_up, low * out + high * beyond_out);
    let shows = (cosine * end_out + shown.sine * end_up).clamp(-1.0, 1.0).acos();
    // (where the outline comes to the side's end)
    let ends = sign * shown.sine;
    let round = ((ends - low * up * sign) / (high * beyond_up * sign).max(1e-30)).clamp(-1.0, 1.0).acos();
    [shows, 2.0 * round]
}

/// By the rows and the ways a small cone needs, up to as many as the finest has, the level with the fewest triangles
/// that has as many (a hundred thousand of a tree's solids are looked up here for a batch)
static SMALL: LazyLock<[[Option<usize>; WAYS + 1]; ROWS + 1]> = LazyLock::new(|| {
    let level = |least: [usize; 2]| {
        CUTS.iter().position(|cut| matches!(*cut, Small { ways, rows } if ways >= least[0] && rows >= least[1]))
    };
    from_fn(|rows| from_fn(|ways| level([ways, rows])))
});
const WAYS: usize = 40;
const ROWS: usize = 24;

/// The level of detail for a cone what's between these two balls and them, and how many of its rows are its first end's
pub(super) fn cone_level(shown: &Shown, balls: &[(V3, f64); 2], seen: &Seen) -> (usize, usize) {
    let radii = shown.radii.map(|radius| radius * seen.pixels);
    let most = radii[0].max(radii[1]);
    if seen.inside {
        // (the finest for a bend's end, as the bend itself has then: where they meet sky would show between coarser pieces)
        let most = if shown.is_end() { FOREVER } else { most };
        return (first(|cut| matches!(cut, Inside { pixels, .. } if most <= *pixels)), 0);
    }
    let long = shown.along.iter().any(|along| along.abs() > LONG * seen.far);
    let cosine = (1.0 - shown.sine * shown.sine).max(0.0).sqrt();
    let ball = shown.along[0] + shown.along[1] <= 0.0;
    // How far the eye is out of the side as if that went on for ever, and how wide that is where it's nearest (under 0:
    // the eye's past the point it narrows to), both of how far the eye is from the axis
    let away = shown.away * shown.curve;
    let wide = 1.0 - away * cosine;
    if most <= THIN && !long && !ball && away > 0.0 && wide >= 0.0 {
        return (first(|cut| *cut == Line), 0);
    }
    // How far round the side is seen: all round from right past its point, and none of it from behind its wider end
    let side = match (away > 0.0, wide > 0.0) {
        (true, _) => 2.0 * (1.0 - away / cosine).max(-1.0).acos(),
        (false, true) => 0.0,
        (false, false) => 2.0 * PI,
    };
    let mut ways = side * (most / CONE * (most / FINER).clamp(1.0, 4.0)).sqrt();
    let mut rows = [0; 2];
    for end in 0..2 {
        let radius = radii[end];
        let bare = if seen.inside_any || ball { FOREVER } else { shown.bare[end] * seen.pixels };
        if radius * bare < 0.5 * LEAST * LEAST {
            continue;
        }
        let [shows, round] = if ball { [0.5 * PI, PI] } else { end_seen(shown, cosine, balls[end], end == 0) };
        let shows = (shows + seen.turn).min(PI);
        if radius * (1.0 - shows.cos()) < LEAST {
            continue;
        }
        rows[end] = (shows * (radius / BALL).sqrt()).ceil().max(1.0) as usize;
        ways = ways.max(round * (radius / CONE).sqrt());
    }
    let ways = ((ways - 1e-6).ceil() as usize).min(WAYS);
    let small = SMALL.get(rows[0] + rows[1]).and_then(|levels| levels[ways]);
    if let Some(level) = small.filter(|_| !long && most <= LARGE) {
        // (rows to spare go to an end that has some)
        let firsts = match CUTS[level] {
            Small { rows: there, .. } if rows[1] == 0 => there,
            _ => rows[0],
        };
        return (level, firsts);
    }
    // (one ball holds the other: the first is all there is)
    let ends = if ball { [true, false] } else { rows.map(|rows| rows > 0) };
    (first(|cut| matches!(cut, Large { ends: own, .. } if *own == ends)), 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cone across the view, its middle straight ahead, so many pixels wide at its ends (half of it) and long
    fn level(radii: [f64; 2], long: f64, bare: [f64; 2]) -> (Cut, usize) {
        let far = 1000.0;
        let sine = (radii[0] - radii[1]) / long;
        let cosine = (1.0 - sine * sine).sqrt();
        let (out, axis) = ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        let balls = [([far, 0.0, -0.5 * long], radii[0]), ([far, 0.0, 0.5 * long], radii[1])];
        // (the eye's as far along the side as it's out of the axis and along that)
        let along = 0.5 * long * cosine - far * sine;
        let shown = Shown {
            form: Form::Cone,
            out,
            axis,
            away: far * cosine + 0.5 * long * sine - radii[0],
            curve: 1.0 / far,
            sine,
            along: [along, long * cosine - along],
            radii,
            bare,
            shows: [[WHOLLY; 2]; 3],
            color: 0,
            mark: 0,
        };
        let seen = Seen { far, pixels: 1.0, turn: 0.0, inside: false, inside_any: false };
        let (level, rows) = cone_level(&shown, &balls, &seen);
        (CUTS[level], rows)
    }

    /// The pieces a bend's level has are where copies_bend.gdshader puts them: none strays from the arc by twice what it
    /// may or more, from however near or far the bend's seen, and each level is some bend's
    #[test]
    fn a_bend_is_cut_as_finely_as_it_takes() {
        const PIXELS: f64 = 1000.0;
        let mut state = 5u64;
        let mut next = move |from: f64, to: f64| {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            from + (to - from) * (state >> 11) as f64 / (1u64 << 53) as f64
        };
        let mut met = [0; LEVELS];
        for k in 0..60_000 {
            let thick = 0.5 * 10f64.powf(next(-3.0, 0.0));
            // (the eye over its place, or past an end of it)
            let (turn, high) = (next(0.05, TAU), if k % 2 == 0 { next(-5.0, 0.0) } else { next(0.0, 4.0) });
            let above = 10f64.powf(high);
            let (back, along) = if k % 3 > 0 { (next(0.0, turn), 0.0) } else { (0.0, -above * next(0.0, 3.0)) };
            // (one in four a ring; no thinner than a point at its ends)
            let ring = k % 4 == 1;
            let ends = if ring { [-PI, PI] } else { [-back, turn - back] };
            let lean = 0.99 * next((-thick / (turn - back)).max(-0.9), (thick / back.max(1e-9)).min(0.9));
            let lean = if ring { 0.0 } else { lean };
            let arc = Arc {
                out: [1.0, 0.0, 0.0],
                axis: [0.0, 0.0, 1.0],
                circle: 1.0,
                thick,
                lean,
                above,
                along,
                way: next(-PI, PI),
                ends,
                ring,
            };
            // (a bend's told from its nearest place)
            let far = arc.distance();
            if far < 0.9 * above.hypot(along) {
                continue;
            }
            let inside = k % 5 == 0;
            let seen = Seen { far, pixels: PIXELS / far, turn: 0.0, inside, inside_any: inside };
            // (or it comes nearer before the next pick)
            let level = bend_level(&arc, if k % 4 == 1 { 0.1 * far } else { 0.0 }, &seen);
            met[level] += 1;
            let (Bow { pieces } | Bend { pieces, .. } | RoundBend { pieces, .. }) = CUTS[level] else {
                panic!("not a bend's")
            };
            let most = thick + (lean * (turn - back)).max(-lean * back);
            assert!(!matches!(CUTS[level], Bow { .. }) || most * PIXELS / far <= FLAT, "a band: {arc:?}");
            let near = above.hypot(along);
            let steps = arc.ends.map(|end| end / (near * ((1.0 + end.abs() / near).sqrt() + 1.0)));
            let at = |piece: f64| {
                let x = steps[0] + (steps[1] - steps[0]) * piece / pieces as f64;
                near * x * (2.0 + x.abs())
            };
            for piece in 0..pieces {
                let [from, middle, to] = [0.0, 0.5, 1.0].map(|part| at(piece as f64 + part));
                // (it strays the most in its middle)
                let [above, _, along] = arc.seen(middle);
                let away = above.hypot(along).max(far);
                let off = (1.0 + thick + lean * middle) * (1.0 - (0.5 * (to - from)).cos()) / away * PIXELS;
                // (the finest level has the other end of a horn that's all but closed, right by the eye, in coarser ones)
                assert!(
                    off < if pieces == 160 { 8.0 } else { 2.0 * ARC },
                    "{off} pixels off: {arc:?}, {:?}",
                    CUTS[level]
                );
            }
        }
        let bends = |k: &usize| matches!(CUTS[*k], Bow { .. } | Bend { .. } | RoundBend { .. });
        // (the last of all is for an eye inside of one)
        assert!((0..LEVELS - 1).filter(bends).all(|k| met[k] > 0), "{met:?}");
    }

    #[test]
    fn a_box_is_drawn_by_the_sides_that_show() {
        let box_at = |above: V3, hidden: [[bool; 2]; 3]| Shown {
            form: Form::Block([1.0; 3]),
            out: [1.0, 0.0, 0.0],
            axis: [0.0, 1.0, 0.0],
            away: above[0],
            curve: 0.0,
            sine: 0.0,
            along: [above[1], above[2]],
            radii: [3f64.sqrt(); 2],
            bare: [0.0; 2],
            shows: hidden.map(|sides| sides.map(|hidden| if hidden { 0 } else { WHOLLY })),
            color: 0,
            mark: 0,
        };
        let level_at = |pixels: f64, above: V3, hidden, inside_any| {
            let seen = Seen { far: 100.0, pixels, turn: 0.0, inside: false, inside_any };
            let (level, from) = block_level(&box_at(above, hidden), [1.0; 3], 0.1, &seen);
            let Block { sides, .. } = CUTS[level] else { panic!("a box drawn as another solid") };
            // (the ways drawn, whichever it begins from)
            (0..sides).map(|k| (from + k) % 3).fold([false; 3], |mut ways, way| {
                ways[way] = true;
                ways
            })
        };
        let level = |above, hidden, inside_any| level_at(10.0, above, hidden, inside_any);
        // (the third side here is the one at the far end, and the eye's between the two across the second way)
        let (above, none) = ([5.0, -1.0, -9.0], [[false; 2]; 3]);
        assert_eq!(level(above, none, false), [true, false, true]);
        assert_eq!(level([5.0, -0.05, -9.0], none, false), [true; 3]);
        assert_eq!(level(above, [[false; 2], [false; 2], [false, true]], false), [true, false, false]);
        assert_eq!(level(above, [[false; 2], [false; 2], [true, false]], false), [true, false, true]);
        assert_eq!(level([-1.0, -1.0, 7.0], [[true; 2], [true; 2], [false; 2]], false), [false, false, true]);
        assert_eq!(level(above, [[true; 2]; 3], true), [true, false, true]);
        // A big one has them all but those in another solid, for an eye that's farther on by the time it's drawn
        assert_eq!(level_at(10.1, above, none, false), [true; 3]);
        assert_eq!(level_at(10.1, above, [[false; 2], [true; 2], [false; 2]], false), [true, false, true]);
        // One a few pixels wide is two triangles, whatever shows of it
        let wide = |pixels: f64| {
            let seen = Seen { far: 100.0, pixels: 0.5 * pixels, turn: 0.0, inside: false, inside_any: false };
            let (level, _) = block_level(&box_at([5.0, 5.0, 5.0], none), [1.0; 3], 0.1, &seen);
            CUTS[level].triangles()
        };
        assert_eq!([2.9, 3.1].map(wide), [2, 6]);
    }

    #[test]
    fn a_solid_takes_the_fewest_triangles_its_size_asks_for() {
        let small = || CUTS.iter().filter(|cut| matches!(cut, Small { .. }));
        assert!(small().zip(small().skip(1)).all(|(a, b)| a.triangles() <= b.triangles()));
        for rows in 0..=ROWS {
            for ways in 0..=WAYS {
                let level = CUTS[SMALL[rows][ways].unwrap()];
                assert!(matches!(level, Small { ways: own, rows: there } if own >= ways && there >= rows));
            }
        }
        // A twig is two triangles; a branch has rows for the ends that show and no others
        let bare = [100.0; 2];
        assert!(level([1.0, 0.9], 30.0, bare) == (Line, 0));
        assert!(level([5.0, 4.0], 60.0, [0.0; 2]) == (Small { ways: 3, rows: 0 }, 0));
        let ends = |bare| match level([5.0, 4.0], 60.0, bare) {
            (Small { rows, .. }, first) => [first, rows - first].map(|rows| rows > 0),
            _ => panic!("a small branch's no level of theirs"),
        };
        assert_eq!([[100.0, 0.0], [0.0, 100.0], bare].map(ends), [[true, false], [false, true], [true, true]]);
        assert!(matches!(level([700.0; 2], 900.0, [0.0, 1e4]), (Large { ends: [false, true], .. }, _)));
    }
}
