//! A floor's tick, measured (the add-on's surface_substitution FloorTick._take(), up to the giant levels' edge):
//! where the drone is in the floor's levels. The tile edge under it (blended across the face below from its corners',
//! so it changes smoothly over the mesh), the level the others are measured from (0, or deep down the coarsest whose
//! tiles are about e^LOG_ROOM), the finest level drawn (its bars min_bar_px wide under the drone), the plainest
//! (radius of its tiles fit in the sight), the coarsest drawable (short of GIANT sights), where the drone and camera
//! will be when a build asked for now is drawn, the sight climbing ahead, and each level's size, outline reach and
//! fade.

use crate::chart::V3;
use crate::mesh::Mesh;
use crate::numbers::{int_float, log_int, log_sum, quotient};
use crate::rule::Rule;
use crate::settle::{fade, py_max, py_min};
use dashu::integer::IBig;

/// Tiles past this (map units) are measured from a deeper level: a float's range runs out
pub const BIG_TILE: f64 = 1e150;
/// That deeper level's tiles are about e^LOG_ROOM
pub const LOG_ROOM: f64 = 300.0;
/// A level whose tiles are GIANT sights is a giant level (not drawn: tinted)
pub const GIANT: f64 = 1e6;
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

    /// Level d's tile size in level 0's, times the factor^shift, as a float to the last bit (a cells map's k^(shift - d)
    /// correctly rounded, saturating past a float's range: the add-on's surface_cells.CellsRule.shrink_float())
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
}

impl Measured<'_> {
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
    let pinch = pinch(mesh, corner_edges, n, levels, under, shrink, 0.0);
    rho * edge(mesh, corner_edges, n, under) * pinch * shrink.shrink_float(level, levels)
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
/// ([`Mesh::pinched`]): 1 but by a smooth surface's corners of few faces. At most, that is, within the drone's height
/// of the point below (from high up the surface about such a corner is what's in view, not the point's own) and
/// `out` (map units over rho, the world's)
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
        let across = levels as f64 * std::f64::consts::LN_2;
        let mut off = [0.0; 4];
        (0..mesh.sides(under.face)).for_each(|k| off[k] = mesh.log_off_corner(under.face, k, ends));
        let height = (under.height.abs() / edge).ln() - across;
        Pinched { face: under.face, off, height, side: (rho * edge).ln() + across }
    }

    /// How big a tile is there that would be `size` by its face's (map units)
    pub fn size(&self, mesh: &Mesh, size: f64) -> f64 {
        let mut own = size;
        for _ in 0..SIZE_ROUNDS {
            let out = log_sum(self.height, own.ln() - self.side);
            let last = std::mem::replace(&mut own, size * mesh.pinched(self.face, out, |k| self.off[k]));
            // (Not ">": a size that isn't a number is what it is)
            #[allow(clippy::neg_cmp_op_on_partial_ord)]
            if !((own / last - 1.0).abs() > SIZE_NEAR) {
                break;
            }
        }
        own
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
    let plain = finest.min(0.max(r + log_level(settings.radius * tile0 / settings.sight).ceil() as i64));
    let drawable = plain.min(0.max(r + log_level(tile0 / (GIANT * settings.sight)).ceil() as i64));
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
    }
}
