//! A floor's tick, measured, up to the giant levels' edge: where the drone is in the floor's levels. The tile edge
//! under it (blended across the face below from its corners', so it changes smoothly over the mesh), the level the
//! others are measured from (0, or deep down the coarsest whose tiles are about e^LOG_ROOM), the finest level drawn
//! (its bars min_bar_px wide under the drone), the plainest (radius of its tiles fit in the sight), the coarsest
//! drawable (short of GIANT sights), where the drone and camera will be when a build asked for now is drawn, the sight
//! climbing ahead, and each level's size, outline reach and fade.

use crate::chart::V3;
use crate::mesh::Mesh;
use crate::numbers::{int_float, log_int, log_sum, quotient};
use crate::own_reach::Seen;
use crate::rule::Rule;
use crate::settle::{AHEAD_LEVELS, fade, py_max, py_min};
use dashu::integer::IBig;

/// Tiles past this (map units) are measured from a deeper level: a float's range runs out
pub const BIG_TILE: f64 = 1e150;
/// That deeper level's tiles are about e^LOG_ROOM
pub const LOG_ROOM: f64 = 300.0;
/// A level whose tiles are GIANT sights is a giant level (not drawn: tinted)
pub const GIANT: f64 = 1e6;
/// On a face whose tiles are far smaller than those under the drone a level is drawn out to so many times `radius` of its
/// own: no map whose faces are much alike has any left out, and a monkey on a wide ground has what it has by itself, and
/// a level more. (Out to where the finest bars could be seen, six times `radius`, a smooth one was 14 million faces and
/// 6.8 GB, half a minute in the making, and so many thin bars that its pattern was lost in them.)
pub const OWN_TILES: f64 = 2.0;
/// A level's outlines are drawn where they're at least this wide on screen (px)
pub const OUTLINE_PX: f64 = 2.0;
/// Climbing, a coarse level is built out to the sight this many seconds on
pub const CLIMB_AHEAD: f64 = 0.5;

/// How a floor's levels shrink: a cells map's faces split k x k a level, or a substitution rule's
#[derive(Debug, Clone, Copy)]
pub enum Shrink<'a> {
    Cells(i64),
    Rule(&'a Rule),
}

impl Shrink<'_> {
    /// The log of the factor a level shrinks by
    pub fn log_loop(&self) -> f64 {
        match self {
            Shrink::Cells(k) => (*k as f64).ln(),
            Shrink::Rule(rule) => rule.log_loop,
        }
    }

    /// Level d's tile size in level 0's, times the factor^shift, as a float to the last bit (a cells map's k^(shift -
    /// d) correctly rounded, saturating past a float's range)
    pub fn shrink_float(&self, d: i64, shift: i64) -> f64 {
        match self {
            Shrink::Cells(k) => {
                let e = shift - d;
                let log = e as f64 * self.log_loop();
                if log > 709.78 {
                    f64::INFINITY
                } else if log < -745.2 {
                    0.0
                } else if e >= 0 {
                    int_float(&IBig::from(*k).pow(e as usize))
                } else {
                    quotient(&IBig::ONE, &IBig::from(*k).pow(e.unsigned_abs() as usize))
                }
            }
            Shrink::Rule(rule) => rule.shrink_float(d, shift),
        }
    }

    /// The log of shrink_float(d, shift), past a float's range too
    pub fn log_shrink(&self, d: i64, shift: i64) -> f64 {
        match self {
            Shrink::Cells(_) => (shift - d) as f64 * self.log_loop(),
            Shrink::Rule(rule) => rule.log_shrink(d, shift),
        }
    }
}

/// The point below the drone as the world's lattice has it (below::Below's): its face, its base (I, J) of the
/// world's level, its offset from it in level steps, its height over the surface and its foot (the mesh's units)
#[derive(Debug, Clone)]
pub struct Under<'a> {
    pub face: usize,
    pub base: (&'a IBig, &'a IBig),
    pub d: [f64; 2],
    pub height: f64,
    pub foot: V3,
}

/// The floor's settings this measures by: px per unit on screen (focal), bars' width (twice half_width), the outline
/// strip (in bars), tiles to a level's window (radius), the finest bars drawn (px), the sight (map units), the fade
/// band (px; empty for none) and its grain and steps
#[derive(Debug, Clone)]
pub struct Settings {
    pub focal: f64,
    pub bar: f64,
    pub outline: f64,
    pub radius: f64,
    pub min_bar_px: f64,
    pub sight: f64,
    /// How near the view draws anything (map units: the camera's clip start; 0: as near as the drone's height): the
    /// finest level wanted is the one whose bars are min_bar_px there or at the height, whichever is further. Lens clip
    /// pushed out (its start and end together), every level finer was cut away by the clip start, and drawn: the
    /// user's smooth knot flight of 12 December, clip start 460,000 units over a floor 8 under the drone, 36 levels of
    /// patches and 57 million triangles a frame, 7.5 frames a second.
    pub near: f64,
    pub fade: Vec<f64>,
    pub fade_grain: f64,
    pub fade_steps: f64,
}

/// A tick measured (measure()): see the module's doc
#[derive(Debug, Clone)]
pub struct Measured<'a> {
    shrink: Shrink<'a>,
    pub r: i64,
    pub tile0: f64,
    pub px0: f64,
    pub height: f64,
    pub foot: V3,
    pub speed: f64,
    pub foot_soon: V3,
    pub camera_soon: V3,
    /// Where the point below comes to if the drone dives on as it does (its speed in heights and its descent held,
    /// the rest of its way e^(descent t) shorter each moment: velocity / -descent in all); None level or climbing
    pub landing: Option<V3>,
    pub sight: f64,
    pub sight_ahead: f64,
    pub finest: i64,
    pub plain: i64,
    pub drawable: i64,
    strip: f64,
    settings: Settings,
    /// How far levels reach (from the first of these on) where their tiles get smaller on the way ([`Measured::across`])
    own: (i64, Vec<f64>),
}

impl Measured<'_> {
    /// How far off `radius` (the settings') of level d's tiles reach (map units), however far the sight is: by a tile's
    /// size where the drone is, or by a corner of many faces, where tiles get smaller on the way out, by theirs so far
    /// out: as many of them as elsewhere. (By their size at the corner a level is of ever more tiles, the coarser it is
    /// the more: 30 halvings down over a corner of eight triangles the game took 1.5 GB in a try, where it takes 0.4,
    /// and over one of thirteen more than there was, 13.)
    pub fn across(&self, d: i64) -> f64 {
        let told = self.settings.radius * self.tile0 * self.shrink(d);
        let own = usize::try_from(d - self.own.0).ok().and_then(|at| self.own.1.get(at));
        own.map_or(told, |&own| py_min(told, own))
    }

    /// How far off they reach beside how far they would by their size where the drone is: 1 but by a corner of many faces
    pub fn across_share(&self, d: i64) -> f64 {
        let told = self.settings.radius * self.tile0 * self.shrink(d);
        if told.is_finite() && told > 0.0 { py_min(self.across(d) / told, 1.0) } else { 1.0 }
    }

    /// How far off a level is wanted where its cells are far smaller than under the drone: out to so many of them
    /// ([`OWN_TILES`]), and as far as a bar of it is min_bar_px wide, or as many off if they're more. None: all of them,
    /// however far
    pub fn seen(&self) -> Option<Seen> {
        let round = OWN_TILES * self.settings.radius;
        let cells = py_max(self.settings.focal * self.settings.bar / self.settings.min_bar_px, round);
        let seen = Seen { eye: self.camera_soon, foot: self.foot_soon, cells, round };
        (cells.is_finite() && cells > 0.0).then_some(seen)
    }

    /// Level d's tile size in level r's
    pub fn shrink(&self, d: i64) -> f64 {
        self.shrink.shrink_float(d - self.r, 0)
    }

    /// How far off level d's outlines are drawn (map units)
    pub fn outline_within(&self, d: i64) -> f64 {
        self.settings.focal * self.strip * self.tile0 * self.shrink(d) / OUTLINE_PX
    }

    /// How much of its colors level d shows, in fade steps
    pub fn fade_steps(&self, d: i64) -> f64 {
        fade(&self.settings.fade, self.px0 * self.shrink(d), self.settings.fade_grain) * self.settings.fade_steps
    }
}

/// Level `level`'s tile edge where the drone is (map units): the faces' edges blended across the face below from its
/// corners' (corner_edges: each mesh vertex's, the mean of its faces' sizes: the host's, a map's constant), as
/// pinched as the surface is there ([`pinch`]), on a world of n cells across a face (levels of them), its map's rho
#[allow(clippy::too_many_arguments)]
pub fn surface_tile(
    mesh: &Mesh,
    corner_edges: &[f64],
    n: &IBig,
    levels: i64,
    rho: f64,
    under: &Under,
    shrink: &Shrink,
    level: i64,
) -> f64 {
    rho * surface_unit(mesh, corner_edges, n, levels, under, shrink) * shrink.shrink_float(level, levels)
}

/// The edge of a tile as long as a face where the drone is (the mesh's units): what a level's share of one
/// ([`Shrink::shrink_float`]) is a share of ([`surface_tile`])
pub fn surface_unit(mesh: &Mesh, corner_edges: &[f64], n: &IBig, levels: i64, under: &Under, shrink: &Shrink) -> f64 {
    edge(mesh, corner_edges, n, under) * pinch(mesh, corner_edges, n, levels, under, shrink, 0.0)
}

/// The faces' edges blended across the face below from its corners' (the mesh's units)
fn edge(mesh: &Mesh, corner_edges: &[f64], n: &IBig, under: &Under) -> f64 {
    let corners = mesh.face_corners(under.face);
    let inv_n = quotient(&IBig::ONE, n);
    let u = py_min(py_max(quotient(under.base.0, n) + under.d[0] * inv_n, 0.0), 1.0);
    let v = py_min(py_max(quotient(under.base.1, n) + under.d[1] * inv_n, 0.0), 1.0);
    let c = |k: usize| corner_edges[corners[k]];
    if corners.len() == 4 {
        (1.0 - u) * (1.0 - v) * c(0) + u * (1.0 - v) * c(1) + u * v * c(2) + (1.0 - u) * v * c(3)
    } else {
        (1.0 - u - v) * c(0) + u * c(1) + v * c(2)
    }
}

/// How far the point below is from either end of each of its face's two ways (its parameters: u and 1 - u, v and
/// 1 - v), each to its own last digit
pub fn ends(n: &IBig, under: &Under) -> [[f64; 2]; 2] {
    let step = quotient(&IBig::ONE, n);
    [(under.base.0, under.d[0]), (under.base.1, under.d[1])]
        .map(|(base, d)| [quotient(base, n) + d * step, quotient(&(n - base), n) - d * step])
}

/// Their logs ([`ends`]): past a float's range deep down, right over a corner
fn log_ends(n: &IBig, under: &Under) -> [[f64; 2]; 2] {
    let across = log_int(n);
    let log = |whole: &IBig, d: f64| {
        let near = int_float(whole) + d;
        (if near.is_finite() { near.max(0.0).ln() } else { log_int(whole) }) - across
    };
    [(under.base.0, under.d[0]), (under.base.1, under.d[1])].map(|(base, d)| [log(base, d), log(&(n - base), -d)])
}

/// How long a step of the face's parameters is where the drone is, beside how long the face's sides say
/// ([`Mesh::pinched`]): 1 but by a smooth surface's uneven corners, less by one of few faces and more by one of many.
/// As far out, that is, as the drone's height off the point below (from high up the surface about such a corner is
/// what's in view, not the point's own) and `out` (map units over rho, the world's)
pub fn pinch(
    mesh: &Mesh,
    corner_edges: &[f64],
    n: &IBig,
    levels: i64,
    under: &Under,
    shrink: &Shrink,
    out: f64,
) -> f64 {
    if !mesh.is_subdivided() {
        return 1.0;
    }
    // (of a side of the face's)
    let far = (under.height.abs() + out) / edge(mesh, corner_edges, n, under);
    let ends = log_ends(n, under);
    mesh.pinched(under.face, far.ln() - shrink.log_shrink(0, levels), |k| mesh.log_off_corner(under.face, k, ends))
}

/// How pinched the surface is where the drone is ([`pinch`]) as a level's own tiles have it: one far bigger than the
/// drone's height reaches out to where the surface is less so
#[derive(Debug, Clone, Copy)]
pub struct Pinched {
    face: usize,
    /// The logs, past a float's range deep down, of how far the point below is from each of its face's corners
    /// ([`Mesh::log_off_corner`]), of the drone's height (a share of the face's side), and of that side (map units)
    off: [f64; 4],
    height: f64,
    side: f64,
}

/// No more rounds than this for a tile's own size ([`Pinched::size`]: each has the last's error, its log, times the
/// share a power is of itself and 1, half by a corner of three faces), and none once it's this near
const SIZE_ROUNDS: usize = 24;
const SIZE_NEAR: f64 = 1e-3;

impl Pinched {
    /// Where the drone is, on a world of n cells across a face (levels of them), its map's rho
    pub fn at(mesh: &Mesh, corner_edges: &[f64], n: &IBig, levels: i64, rho: f64, under: &Under) -> Pinched {
        let (edge, ends) = (edge(mesh, corner_edges, n, under), log_ends(n, under));
        Pinched::on(mesh, under, ends, (rho, edge), levels as f64 * std::f64::consts::LN_2)
    }

    /// ... the face's sides `edge` long (the mesh's units) and `across` (its log) times as long in the world's
    fn on(mesh: &Mesh, under: &Under, ends: [[f64; 2]; 2], (rho, edge): (f64, f64), across: f64) -> Pinched {
        let mut off = [0.0; 4];
        (0..mesh.sides(under.face)).for_each(|k| off[k] = mesh.log_off_corner(under.face, k, ends));
        let height = (under.height.abs() / edge).ln() - across;
        Pinched { face: under.face, off, height, side: (rho * edge).ln() + across }
    }

    /// How big a tile is there that would be `size` by its face's (map units)
    pub fn size(&self, mesh: &Mesh, size: f64) -> f64 {
        self.size_across(mesh, size, 1.0)
    }

    /// How big one is, so many of them out
    fn size_across(&self, mesh: &Mesh, size: f64, many: f64) -> f64 {
        let mut own = size;
        for _ in 0..SIZE_ROUNDS {
            let next = size * self.within(mesh, many * own);
            let last = std::mem::replace(&mut own, next);
            // (Not ">": a size that isn't a number is what it is)
            #[allow(clippy::neg_cmp_op_on_partial_ord)]
            if !((own / last - 1.0).abs() > SIZE_NEAR) {
                break;
            }
        }
        own
    }

    /// How pinched the surface is within `out` (map units) and the drone's height of the point below
    fn within(&self, mesh: &Mesh, out: f64) -> f64 {
        mesh.pinched(self.face, log_sum(self.height, out.ln() - self.side), |k| self.off[k])
    }
}

/// The drone's height over the surface and its foot (map units: rho times the mesh's), the height at least 1e-300
pub fn drone(under: &Under, rho: f64) -> (f64, V3) {
    (py_max(under.height.abs() * rho, 1e-300), [rho * under.foot[0], rho * under.foot[1], rho * under.foot[2]])
}

/// The tick measured: the drone under (its point below), its camera, velocity (map units a second), how far it flies
/// in a build's wait (flown, in seconds of velocity) and the map's descent rate (a second, in log scale), on a world
/// of n cells across a face (levels of them), its map's rho
#[allow(clippy::too_many_arguments)]
pub fn measure<'a>(
    mesh: &Mesh,
    corner_edges: &[f64],
    n: &IBig,
    levels: i64,
    rho: f64,
    shrink: Shrink<'a>,
    under: &Under,
    camera: V3,
    velocity: V3,
    flown: f64,
    descent: f64,
    settings: Settings,
) -> Measured<'a> {
    let (height, foot) = drone(under, rho);
    let mut r = 0;
    let mut tile0 = surface_tile(mesh, corner_edges, n, levels, rho, under, &shrink, 0);
    if tile0 >= BIG_TILE || tile0.is_nan() {
        r = 0.max(((shrink.log_shrink(0, levels) - LOG_ROOM) / shrink.log_loop()).ceil() as i64);
        tile0 = surface_tile(mesh, corner_edges, n, levels, rho, under, &shrink, r);
    }
    let px0 = settings.focal * settings.bar * tile0 / height;
    let strip = settings.outline * settings.bar;
    let log_level = |x: f64| py_max(x, 1e-300).ln() / shrink.log_loop();
    let near_px = px0 * height / height.max(settings.near);
    let finest = 0.max(r + log_level(near_px / settings.min_bar_px).ceil() as i64);
    // (by a corner of many faces a level's tiles are smaller out at the sight: by those it's told whether it's plain, or
    // a giant one)
    let pinched = mesh.is_subdivided().then(|| {
        let (edge, across) = (edge(mesh, corner_edges, n, under), shrink.log_shrink(0, levels));
        Pinched::on(mesh, under, log_ends(n, under), (rho, edge), across)
    });
    let smaller = pinched.map_or(1.0, |p| py_min(p.within(mesh, settings.sight) / p.within(mesh, 0.0), 1.0));
    let far_tile = tile0 * smaller;
    let plain = finest.min(0.max(r + log_level(settings.radius * far_tile / settings.sight).ceil() as i64));
    let drawable = plain.min(0.max(r + log_level(far_tile / (GIANT * settings.sight)).ceil() as i64));
    let own = pinched.filter(|_| smaller < 1.0).map_or(vec![], |p| {
        let side = tile0 / p.within(mesh, 0.0);
        let own = |d: i64| p.size_across(mesh, side * shrink.shrink_float(d - r, 0), settings.radius);
        (drawable..=finest + AHEAD_LEVELS).map(|d| settings.radius * own(d)).collect()
    });
    let speed = (velocity[0] * velocity[0] + velocity[1] * velocity[1] + velocity[2] * velocity[2]).sqrt();
    let ahead = [velocity[0] * flown, velocity[1] * flown, velocity[2] * flown];
    let foot_soon = [foot[0] + ahead[0], foot[1] + ahead[1], foot[2] + ahead[2]];
    let camera_soon = [camera[0] + ahead[0], camera[1] + ahead[1], camera[2] + ahead[2]];
    let landing = (descent < 0.0).then(|| [0, 1, 2].map(|k| foot[k] - velocity[k] / descent));
    let sight_ahead = settings.sight * py_min(py_max(descent, 0.0) * CLIMB_AHEAD, 30.0).exp();
    Measured {
        shrink,
        r,
        tile0,
        px0,
        height,
        foot,
        speed,
        foot_soon,
        camera_soon,
        landing,
        sight: settings.sight,
        sight_ahead,
        finest,
        plain,
        drawable,
        strip,
        settings,
        own: (drawable, own),
    }
}
