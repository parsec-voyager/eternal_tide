//! A surface map's giant frames levels, those whose cells are past exact_from drone heights: drawn not as instances but
//! each as the faces of its pieces that reach a window round the camera, worked out exactly and cut to it. For each
//! level: which pieces might reach the window ([`level_keys`]: with the window under a share of a cell, those on the
//! corners and sides of the cell the drone is over; else the level laid out in float64 round the vertex nearest the
//! drone, each piece against the camera; and the same about the nearest point of each of the mesh's other parts); then
//! the level's pieces worked out together exactly and cut to its window ([`giant_level`]), their faces split at cubes
//! round the camera from the view's window up so that a face's part near the camera has its corners near it
//! ([`split_shells`]). Every face comes out in map units from the camera.

use crate::below::{Below, Search, World, cell_place, feet, nearest_point_exact};
use crate::chart::{Chart, V3};
use crate::giant::{Asked, FLOAT_ERROR, giant_level};
use crate::layout::Solids;
use crate::mesh::{Key, Mesh, Whole};
use crate::mesh_pieces::{self, Pieces};
use crate::numbers::{ldexp, quotient};
use crate::pieces::{Prism, Shape, split_shells};
use crate::smooth::{Stop, of_float};
use dashu::integer::IBig;
use dashu::rational::RBig;
use std::ops::RangeInclusive;

/// A level's window under this many of its cells: the pieces on the drone's cell's corners and sides (surface.py's)
pub const QUICK_LIMIT: f64 = 0.45;
/// The mesh's other parts are looked for in the world itself for the levels of over so many bits across a face, and in
/// one of COARSE_BITS for the rest, which tells their places to 2^-16 of a cell and finer (other_feet())
const FINE_BITS: f64 = 44.0;
const COARSE_BITS: f64 = 60.0;
/// How far off a window (its half side) and a piece (as high as it stands over the surface) reach each other, over both:
/// a piece may be longer than its cell; and how far off a level's edges a curved surface may be, of a cell, times the
/// cells across a face (a face is taken to turn right round within an eighth of its side), half a cell at most
const WINDOW_ROOM: f64 = 1.1;
const PIECE_ROOM: f64 = 1.25;
const BOW: f64 = 8.0;
/// A giant level's pieces are laid out so many cells round a vertex at most
const LAID_MOST: f64 = 64.0;
/// ... and further out so many times at most, where pieces in its window stand past them
const WIDENED_MOST: usize = 3;
/// A fold's half angle's tangent is taken to be this at least (28 degrees between its faces): how many times further from
/// a sharper one the drone may be and have what stands on its other face over it
const SHARPEST: f64 = 0.25;
/// How much a face's Jacobian is taken to bend from where the drone is across the cells laid out (surface.py's)
pub const LOCAL_BEND: f64 = 0.1;

/// The pieces' solids as the giant levels take them: the core's shape (each kind's faces, the piece each is of, its
/// prisms), the lay-out's measures, each kind's reach in plan (a post's from its vertex, a beam's across its edge) and
/// lowest point, how far past its ends a beam reaches, a post's core (the biggest upright cylinder round its vertex
/// inside it: radius, bottom, top), and whether there are posts and beams
pub struct GiantShape {
    pub shape: Shape,
    pub solids: Solids,
    pub plan: [f64; 2],
    pub floor: [f64; 2],
    /// How far any corner of each kind is from where its distance is measured (a post's vertex, a beam's middle)
    pub reach: [f64; 2],
    pub past: f64,
    pub core: Option<(f64, f64, f64)>,
    pub posts: bool,
    pub beams: bool,
}

impl GiantShape {
    /// The map's pieces' (crate::solids)
    pub fn of(pieces: &[crate::solids::Piece]) -> GiantShape {
        let measures = crate::solids::Measures::of(pieces);
        GiantShape {
            shape: crate::solids::shape(pieces, &measures),
            solids: measures.solids(),
            plan: measures.plan,
            floor: measures.floors,
            reach: measures.reach,
            past: measures.past,
            core: measures.core,
            posts: pieces.iter().any(|p| p.kind == 0),
            beams: pieces.iter().any(|p| p.kind == 1),
        }
    }

    /// How far a piece reaches from the line between the points it stands on (its own point, a post), whichever way its
    /// floor is turned: over its size there
    fn tall(&self) -> f64 {
        let (top, low) = (self.solids.vertex_top.max(self.solids.edge_top), self.floor[0].min(self.floor[1]));
        PIECE_ROOM * top.max(-low).max(self.plan[0]).max(self.plan[1]).max(self.past)
    }
}

/// A giant level as built for a window: its level, the window's half side (map units), its faces (corners from the
/// camera in map units, three numbers each, how many each face has, the piece each is of), none if nothing of it
/// reaches the window, and its cells' size where the drone was (map units)
#[derive(Debug, Clone)]
pub struct Level {
    pub level: i64,
    pub reach: f64,
    pub faces: Option<(Vec<f64>, Vec<i64>, Vec<i64>)>,
    pub size: f64,
}

/// What a window build takes of the map: its mesh and chart (with a search, its other parts' pieces are built too, not
/// those alone of the part the drone is over), the world (its levels, k x k a level), the point below the drone, the
/// camera (map units), the drone's height over the surface (map units) and the view's window (map units: the innermost
/// cube faces are split at)
pub struct Here<'a> {
    pub mesh: &'a Mesh,
    pub chart: &'a Chart<'a>,
    pub search: Option<&'a Search>,
    pub world: &'a World,
    pub levels: i64,
    pub k: i64,
    pub below: &'a Below,
    pub camera: V3,
    pub h: f64,
    pub view: f64,
}

/// A point of the surface a level's pieces near the camera are looked for round: its face, its place there (as Below's,
/// in a world of so many levels), how far the camera is from it (that world's map units: in the drone's, the mesh's other
/// parts are past a float's range a thousand halvings down), the Jacobian's least and most stretch there (None where
/// it's degenerate)
struct Foot {
    face: usize,
    base: (IBig, IBig),
    d: [f64; 2],
    levels: i64,
    off: f64,
    stretch: Option<(f64, f64)>,
}

/// A foot where the mesh comes near the camera elsewhere than under the drone, how big the drone's map units are in its
/// world's, and the levels it's for
struct Other {
    foot: Foot,
    share: f64,
    of: RangeInclusive<i64>,
}

impl Other {
    /// Whether pieces of a level by this foot may come in the level's window
    fn in_reach(&self, here: &Here, giant: &GiantShape, level: i64, window: f64) -> bool {
        let [window, cells] = furthest(here, giant, level, window, self.foot.levels);
        self.of.contains(&level) && self.foot.off <= self.share * window + cells * here.mesh.longest(self.foot.face)
    }
}

/// How far from the camera a face can be and a piece of a level on it still come to its window: so far (map units), and
/// as many times the face's longest step ([`Mesh::longest`]), as high as the pieces stand on its biggest cells, and as
/// the surface bows over one of them (the map units of a world of so many `levels`)
fn furthest(here: &Here, giant: &GiantShape, level: i64, window: f64, levels: i64) -> [f64; 2] {
    let step = here.world.rho * (here.k as f64).powf((levels - level) as f64);
    let (top, low) = (giant.solids.vertex_top.max(giant.solids.edge_top), giant.floor[0].min(giant.floor[1]));
    let bow = (BOW * (here.k as f64).powf(-level as f64)).min(0.5);
    [WINDOW_ROOM * window, (PIECE_ROOM * top.max(-low) + bow) * step]
}

/// The points where the mesh comes nearest the camera elsewhere than under the drone ([`feet`]), as far off as the
/// windows' levels' pieces reach: a post of a coarse level on one of the monkey's eyes stands over the head beside it, one
/// on the far side of a narrow gap over this
fn other_feet(here: &Here, giant: &GiantShape, windows: &[(i64, f64, f64)]) -> Result<Vec<Other>, Stop> {
    let mut found = Vec::new();
    let Some(search) = here.search else { return Ok(found) };
    let foot = here.below.foot.map(|x| here.world.rho * x);
    let mut look = |world: &World, levels: i64, origin: V3, share: f64, of: RangeInclusive<i64>| -> Result<(), Stop> {
        let wanted = windows.iter().filter(|(level, ..)| of.contains(level));
        let reach = wanted.map(|&(level, window, _)| furthest(here, giant, level, window, levels));
        let reach = reach.reduce(|a, b| [a[0].max(b[0]), a[1].max(b[1])]);
        if let Some([window, cells]) = reach {
            let [camera, foot] = [here.camera, foot].map(|at| [0, 1, 2].map(|k| origin[k] + share * at[k]));
            let reach = |face: usize| share * window + cells * here.mesh.longest(face);
            for there in feet(here.mesh, here.chart, search, world, camera, &reach, (here.below.face, foot))? {
                let stretch = stretch_at(here, &there.at, levels, &world.n)?;
                let Below { face, base, d, .. } = there.at;
                found.push(Other {
                    foot: Foot { face, base, d, levels, off: there.off, stretch },
                    share,
                    of: of.clone(),
                });
            }
        }
        Ok(())
    };
    let bits = (here.k as f64).log2();
    let coarse = (COARSE_BITS / bits).ceil() as i64;
    if here.levels <= coarse {
        look(here.world, here.levels, [0.0; 3], 1.0, i64::MIN..=i64::MAX)?;
        return Ok(found);
    }
    // Deep down the coarse levels' pieces come from as far off as the mesh is wide, where a foot in the world itself is a
    // long walk of long numbers: a world of few levels tells them. A finer level's come from next to the camera or not at
    // all, which the search says before it walks.
    let last = (FINE_BITS / bits).floor() as i64;
    if windows.iter().any(|&(level, ..)| level <= last) {
        let (world, share, origin) = here.world.coarser(here.chart, IBig::from(here.k).pow(coarse as usize))?;
        look(&world, coarse, origin, share, i64::MIN..=last)?;
    }
    look(here.world, here.levels, [0.0; 3], 1.0, last + 1..=i64::MAX)?;
    Ok(found)
}

/// A Jacobian's least and most stretch, or None where it's degenerate
fn stretches(a: V3, b: V3) -> Option<(f64, f64)> {
    // (in a power of 2 of their own size: squared as they are, by a corner of three faces a thousand halvings down they're
    // under a float's range)
    let most = a.iter().chain(&b).fold(0.0f64, |most, x| most.max(x.abs()));
    let power = if most > 0.0 && most.is_finite() { most.log2().floor() as i64 } else { 0 };
    let (a, b) = (a.map(|x| ldexp(x, -power)), b.map(|x| ldexp(x, -power)));
    let dot = |x: V3, y: V3| x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
    let (aa, ab, bb) = (dot(a, a), dot(a, b), dot(b, b));
    let (mean, gap) = ((aa + bb) / 2.0, ((aa - bb) / 2.0).hypot(ab));
    (mean - gap > 0.0 && (mean + gap).is_finite())
        .then(|| (ldexp((mean - gap).sqrt(), power), ldexp((mean + gap).sqrt(), power)))
}

/// How many cells round a vertex a giant level's pieces are laid out for a window and pieces reaching reach cells
fn laid_out(reach: f64) -> f64 {
    (1.5 + 1.25 * reach + 1.0).min(LAID_MOST).ceil()
}

/// The cell of a face of k sides' lattice of M cells across that (u, v) (cells, exactly) is in, with how far (u, v) is
/// from each of its corners and sides in cells of its parameters, or None off the face's cells
#[allow(clippy::type_complexity)]
fn cell_at(
    k: usize,
    u: &RBig,
    v: &RBig,
    m: &IBig,
) -> Option<(Vec<((IBig, IBig), f64)>, Vec<((IBig, IBig), (IBig, IBig), f64)>)> {
    let last = m - IBig::ONE;
    let clamp = |x: IBig| x.max(IBig::ZERO).min(last.clone());
    let (i0, j0) = (clamp(u.floor()), clamp(v.floor()));
    let gap = |x: &RBig, at: &IBig| {
        let d = x - RBig::from(at.clone());
        quotient(d.numerator(), &IBig::from(d.denominator().clone()))
    };
    let (fa, fb) = (gap(u, &i0), gap(v, &j0));
    if !((0.0..=1.0).contains(&fa) && (0.0..=1.0).contains(&fb)) {
        return None;
    }
    let at = |x: i64, y: i64| (&i0 + IBig::from(x), &j0 + IBig::from(y));
    if k == 4 {
        let corners = [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(x, y)| (at(x, y), (fa - x as f64).hypot(fb - y as f64)));
        let sides = vec![
            (at(0, 0), at(1, 0), fb),
            (at(1, 0), at(1, 1), 1.0 - fa),
            (at(0, 1), at(1, 1), 1.0 - fb),
            (at(0, 0), at(0, 1), fa),
        ];
        return Some((corners.to_vec(), sides));
    }
    // A triangle's: pointing out from (I0, J0), or back, past its diagonal (none past the long side)
    let root2 = 2f64.sqrt();
    if fa + fb <= 1.0 || &i0 + &j0 + IBig::from(2) > *m {
        if &i0 + &j0 + IBig::ONE > *m || fa + fb > 1.0 + 1e-9 {
            return None;
        }
        let (a, b, c) = (at(0, 0), at(1, 0), at(0, 1));
        let corners =
            vec![(a.clone(), fa.hypot(fb)), (b.clone(), (fa - 1.0).hypot(fb)), (c.clone(), fa.hypot(fb - 1.0))];
        let sides = vec![(a.clone(), b.clone(), fb), (b, c.clone(), (1.0 - fa - fb) / root2), (c, a, fa)];
        return Some((corners, sides));
    }
    let (a, b, c) = (at(1, 0), at(1, 1), at(0, 1));
    let corners = vec![
        (a.clone(), (fa - 1.0).hypot(fb)),
        (b.clone(), (fa - 1.0).hypot(fb - 1.0)),
        (c.clone(), fa.hypot(fb - 1.0)),
    ];
    let sides = vec![(a.clone(), b.clone(), 1.0 - fa), (b, c.clone(), 1.0 - fb), (c, a, (fa + fb - 1.0) / root2)];
    Some((corners, sides))
}

/// How far a point (u, v) of a face of k sides' lattice of M cells across is from each of its sides, in cells of its
/// parameters (0 past one), with the two points of that side it's between
fn off_sides(k: usize, u: &RBig, v: &RBig, m: &IBig) -> Vec<(f64, [(IBig, IBig); 2])> {
    let (zero, last) = (IBig::ZERO, m - IBig::ONE);
    let float = |x: RBig| quotient(x.numerator(), &IBig::from(x.denominator().clone())).max(0.0);
    let two = |x: &RBig| {
        let from = x.floor().max(zero.clone()).min(last.clone());
        [from.clone(), from + IBig::ONE]
    };
    let whole = RBig::from(m.clone());
    let (along, up) = (two(u), two(v));
    let mut sides = vec![
        (float(v.clone()), along.clone().map(|i| (i, zero.clone()))),
        (float(u.clone()), up.clone().map(|j| (zero.clone(), j))),
    ];
    if k == 4 {
        sides.push((float(&whole - v), along.map(|i| (i, m.clone()))));
        sides.push((float(&whole - u), up.map(|j| (m.clone(), j))));
    } else {
        let middle = (&whole + u - v) / RBig::from(2);
        sides.push((float(&whole - u - v) / 2f64.sqrt(), two(&middle).map(|i| (i.clone(), m - i))));
    }
    sides
}

/// The camera's offset from a lattice point (face f's (I, J) of M across) in the level's own units, exactly worked out
/// and rounded once: the camera in map units over rho, from the anchor's point
fn camera_from(here: &Here, f: usize, i: &IBig, j: &IBig, m: &IBig) -> Result<V3, Stop> {
    let anchor = here.world.anchor_rational(here.chart)?;
    let point = World::point_rational(here.chart, f, i, j, m)?;
    let n = RBig::from(here.world.n.clone());
    let mut out = [0.0; 3];
    for k in 0..3 {
        let gap = (&anchor[k] + of_float(here.camera[k] / here.world.rho)? / &n - &point[k]) * RBig::from(m.clone());
        out[k] = quotient(gap.numerator(), &IBig::from(gap.denominator().clone()));
    }
    Ok(out)
}

/// How far float64's rounding could take a piece's distance from the camera, in the level's own units: a piece's place
/// and size and the camera local (all from the vertex laid out round), FLOAT_ERROR of how far each is
pub(crate) fn window_tolerance(place: V3, size: f64, local: V3) -> f64 {
    let norm = |v: V3| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    FLOAT_ERROR * (norm(place) + size + norm(local))
}

/// How far the camera (local: the level's own units from the point laid out round) is outside laid-out piece n, negative
/// inside, in those units and never more than it is: in the piece's own units, through its frame's inverse (a beam's
/// needn't be a rotation), against its kind's solids, less how far those are bent, times its size and as much less as
/// it may stand smaller than its own units ([`Shape::least_stretch`]); infinite for a frame that is singular
#[allow(clippy::neg_cmp_op_on_partial_ord)]
pub(crate) fn piece_distance(shape: &Shape, pieces: &Pieces, n: usize, local: V3) -> f64 {
    let (f, size, place) = (pieces.frames[n], pieces.sizes[n], pieces.places[n]);
    let d = [local[0] - place[0], local[1] - place[1], local[2] - place[2]];
    let det =
        f[0] * (f[4] * f[8] - f[5] * f[7]) - f[1] * (f[3] * f[8] - f[5] * f[6]) + f[2] * (f[3] * f[7] - f[4] * f[6]);
    if !(det.abs() > 1e-12) {
        return f64::INFINITY;
    }
    let solve = |col: usize| {
        let mut g = f;
        for r in 0..3 {
            g[3 * r + col] = d[r];
        }
        (g[0] * (g[4] * g[8] - g[5] * g[7]) - g[1] * (g[3] * g[8] - g[5] * g[6]) + g[2] * (g[3] * g[7] - g[4] * g[6]))
            / det
            / size
    };
    let x = [solve(0), solve(1), solve(2)];
    let prisms = &shape.kinds[pieces.kinds[n] as usize].prisms;
    let straight = prisms.iter().map(|p: &Prism| p.distance(x)).fold(f64::INFINITY, f64::min);
    let bend = shape.bend.map_or(0.0, |_| pieces.bends[n].abs());
    let own = straight.signum() * (straight.abs() - bend).max(0.0);
    own * size * shape.least_stretch(&[0, 1, 2].map(|c| [f[c], f[3 + c], f[6 + c]]))
}

/// Which of a level's laid-out pieces are within window (map units) of the camera: the camera local (the level's own
/// units from the point laid out round) against each piece's solids, in its own units
pub(crate) fn window_rows(shape: &Shape, pieces: &Pieces, local: V3, window: f64) -> Vec<usize> {
    let mut rows = Vec::new();
    for n in 0..pieces.kinds.len() {
        let distance = piece_distance(shape, pieces, n, local);
        let tolerance = window_tolerance(pieces.places[n], pieces.sizes[n], local);
        if distance.abs() <= window / pieces.scale + tolerance {
            rows.push(n);
        }
    }
    rows
}

/// The pieces of a giant level that might reach its window (map units) round the camera, each its kind and the keys it
/// stands on (a post's vertex then its neighbors, a beam's two ends, the smaller first), in the order the add-on finds
/// them; stretch is the drone's face's Jacobian's least and most stretch under it, whole the level's whole lattice if
/// it's kept whole. The part's alone that the drone is over.
pub fn level_keys(
    here: &Here,
    giant: &GiantShape,
    level: i64,
    window: f64,
    stretch: Option<(f64, f64)>,
    whole: Option<&Whole>,
) -> Result<Vec<(i64, Vec<Key>)>, Stop> {
    let Below { face, base, d, .. } = here.below;
    let foot = Foot { face: *face, base: base.clone(), d: *d, levels: here.levels, off: here.h, stretch };
    let mut found = Vec::new();
    keys_round(here, giant, &foot, false, level, window, whole, &mut found)?;
    Ok(found)
}

/// [`level_keys`] round a foot, added to those found: the drone's own, or one on another part (other), which the camera
/// needn't be straight over (at the part's rim, or with the drone a cell off, over the crease), so what's looked for
/// there reaches as much further as the camera is off
#[allow(clippy::too_many_arguments)]
fn keys_round(
    here: &Here,
    giant: &GiantShape,
    foot: &Foot,
    other: bool,
    level: i64,
    window: f64,
    whole: Option<&Whole>,
    found: &mut Vec<(i64, Vec<Key>)>,
) -> Result<(), Stop> {
    let (mesh, world) = (here.mesh, here.world);
    let f = foot.face;
    let (lo, hi) = (mesh.sigma_lo(f), mesh.sigma_hi(f));
    let spread = if lo > 0.0 { hi / lo } else { f64::INFINITY };
    let m = IBig::from(here.k).pow(level.max(0) as usize);
    let per_cell =
        if lo > 0.0 { (here.k as f64).powf((level - here.levels) as f64) / (world.rho * lo) } else { f64::INFINITY };
    let its_cell =
        if lo > 0.0 { (here.k as f64).powf((level - foot.levels) as f64) / (world.rho * lo) } else { f64::INFINITY };
    let (w, hh) = (window * per_cell, foot.off * its_cell);
    let aside = if other { hh } else { 0.0 };
    let furthest = giant.plan[0].max(giant.plan[1]).max(giant.past);
    let reach = w + aside + furthest * spread;
    let (u, v) = cell_place(foot.levels, here.k, (&foot.base.0, &foot.base.1), foot.d, level)
        .ok_or_else(|| Stop::Bad("the point below's place isn't finite".into()))?;
    let mut add = |kind: i64, keys: Vec<Key>| {
        if !found.iter().any(|(k, x)| *k == kind && *x == keys) {
            found.push((kind, keys));
        }
    };
    let sorted = |a: Key, b: Key| if b < a { vec![b, a] } else { vec![a, b] };
    let unit = |levels: i64| world.rho * (here.k as f64).powf((levels - level) as f64);
    let out = window / unit(here.levels) + if other { foot.off / unit(foot.levels) } else { 0.0 };
    let cell = if reach <= QUICK_LIMIT { cell_at(mesh.sides(f), &u, &v, &m) } else { None };
    // (the drone's own cell's pieces alone, but where the window comes over the face's side among cells much narrower, or
    // the pieces of wider ones, by the steps there; or where the surface folds at that side and what stands on it or past
    // it, leaning over the drone's face, comes in the window)
    let alone = || -> Result<bool, Stop> {
        if giant.shape.as_recorded {
            return Ok(true);
        }
        let widest = mesh.face_corners(f).iter().flat_map(|&corner| mesh.faces_at(corner)).map(|g| mesh.sigma_hi(g));
        let widest = widest.fold(hi, f64::max);
        let (over, leaning) = (w + aside + furthest * widest / lo, w + aside + giant.tall() * widest / lo);
        for (d, ends) in off_sides(mesh.sides(f), &u, &v, &m) {
            if d > over.max(leaning / SHARPEST) {
                continue;
            }
            for (i, j) in ends {
                let key = mesh.key(f, &i, &j, &m);
                if mesh.fold_at(here.chart, &m, &key, f)?.is_some_and(|fold| d * fold.clamp(SHARPEST, 1.0) <= leaning) {
                    return Ok(false);
                }
                if d <= over {
                    let (mean, narrow) = mesh.widths_at(here.chart, &m, &key)?;
                    if !(mean <= hi && out + furthest * mean <= QUICK_LIMIT * narrow) {
                        return Ok(false);
                    }
                }
            }
        }
        Ok(true)
    };
    let cell = match cell {
        Some(cell) if alone()? => Some(cell),
        _ => None,
    };
    if let Some((corners, sides)) = cell {
        // Edge pieces start above the floor (an arch's springing): a drone lower than that by the window, none (not
        // "<=": a NaN height keeps them, as the add-on's "not >")
        #[allow(clippy::neg_cmp_op_on_partial_ord)]
        let edges = giant.beams && !(giant.floor[1] > hh + w);
        for ((i, j), d) in corners {
            if d > reach {
                continue;
            }
            let key = mesh.key(f, &i, &j, &m);
            let deep = giant.core.is_some_and(|(radius, bottom, top)| {
                (d + aside) * spread + w < radius && bottom + w < 0.0 && hh + w < top
            });
            let around: Vec<Key> = mesh.neighbors(&key, &m).into_iter().map(|(nb, ..)| nb).collect();
            if giant.posts && !deep {
                add(0, std::iter::once(key.clone()).chain(around.iter().cloned()).collect());
            }
            if edges {
                for nb in &around {
                    add(1, sorted(key.clone(), nb.clone()));
                }
            }
        }
        if edges {
            for ((i0, j0), (i1, j1), d) in sides {
                if d <= w + aside + giant.plan[1] * spread {
                    add(1, sorted(mesh.key(f, &i0, &j0, &m), mesh.key(f, &i1, &j1, &m)));
                }
            }
        }
        return Ok(());
    }
    // The window a fair share of a cell (or the point below off its face's cells): every piece near the vertex nearest
    // it, laid out in float64 (first as far as the Jacobian where the drone is says the window reaches, and as far as
    // the face's bounds say only if a piece in the window is by the edge of that), against the camera
    let (i, j) = nearest_point_exact(mesh.sides(f), &u, &v, &m);
    let center = (f, i, j, m);
    let radius = laid_out(reach);
    let nearer = match foot.stretch {
        Some((least, most)) => {
            let (lo, hi) = (least * (1.0 - LOCAL_BEND), most * (1.0 + LOCAL_BEND));
            laid_out((out + furthest * hi) / lo).min(radius)
        }
        None => radius,
    };
    let local = camera_from(here, center.0, &center.1, &center.2, &center.3)?;
    let lay = |cells: f64| {
        mesh_pieces::laid(
            mesh,
            here.chart,
            world,
            here.levels,
            here.k,
            level,
            &center,
            cells,
            &giant.solids,
            giant.posts,
            giant.beams,
            whole,
            None,
            &mut |_| Ok(None),
        )
    };
    let (mut cells, mut widened) = (nearer, 0);
    let (pieces, laid, rows) = loop {
        let (pieces, laid) = lay(cells)?;
        let rows = window_rows(&giant.shape, &pieces, local, window);
        if cells < radius && reaches_edge(&pieces, &laid, &rows, cells) {
            cells = radius;
            continue;
        }
        // (and as far as the pieces in the window that stand on a point past those laid out: beside narrow cells, the
        // long beams of a wider face)
        let past = stands_past(&laid, giant, local, out);
        if past > 0.0 && cells < LAID_MOST && widened < WIDENED_MOST {
            let own = mesh.cell_at(here.chart, &center.3, &mesh.key(f, &center.1, &center.2, &center.3))?;
            cells = (past / own + 1.0).max(cells + 1.0).min(LAID_MOST).floor();
            widened += 1;
            continue;
        }
        break (pieces, laid, rows);
    };
    for row in rows {
        let mut keys: Vec<Key> = laid.piece_rows(row).into_iter().map(|r| laid.near.key(r)).collect();
        let kind = pieces.kinds[row] as i64;
        if kind == 1 {
            keys.sort();
        }
        add(kind, keys);
    }
    Ok(())
}

/// How far from the vertex they're laid out round the points are that a piece in the window (`out`, round the camera
/// local: the level's own units) stands on though they're past those laid out ([`mesh_pieces::Laid::inner`]): a beam with
/// one end past them, a post on it. 0 where there's none.
fn stands_past(laid: &mesh_pieces::Laid, giant: &GiantShape, local: V3, out: f64) -> f64 {
    let near = &laid.near;
    let norm = |v: V3| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let less = |a: V3, b: V3| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let tall = giant.tall();
    let mut past = 0.0f64;
    for &r in &laid.inner {
        for &n in near.neighbors[r * near.width..(r + 1) * near.width].iter().filter(|&&n| n >= 0) {
            if near.inner[n as usize] {
                continue;
            }
            let (from, to) = (near.places[r], near.places[n as usize]);
            let (along, gap) = (less(to, from), less(local, from));
            let square = along[0] * along[0] + along[1] * along[1] + along[2] * along[2];
            let t = (along[0] * gap[0] + along[1] * gap[1] + along[2] * gap[2]) / square;
            let off = norm(less(gap, along.map(|x| x * t.clamp(0.0, 1.0))));
            if off <= out + tall * square.sqrt() {
                past = past.max(norm(to));
            }
        }
    }
    past
}

/// Whether any of rows, pieces laid out round a vertex out to radius cells, is within a cell and a half of the edge of
/// what's laid out (its lattice's inner points): the window may go on past them
fn reaches_edge(pieces: &Pieces, laid: &mesh_pieces::Laid, rows: &[usize], radius: f64) -> bool {
    if rows.is_empty() {
        return false;
    }
    let norm = |v: V3| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let edge = laid.inner.iter().map(|&r| norm(laid.near.places[r])).fold(f64::NEG_INFINITY, f64::max);
    if laid.inner.is_empty() {
        return true;
    }
    let out = rows.iter().map(|&r| norm(pieces.places[r]) + pieces.sizes[r]).fold(f64::NEG_INFINITY, f64::max);
    out > edge - 1.5 * edge / radius.max(1.0)
}

/// The least and most stretch of the drone's face's Jacobian under it (at its place in the mesh's own parameters), None
/// where it's degenerate
pub fn stretch_under(here: &Here) -> Result<Option<(f64, f64)>, Stop> {
    stretch_at(here, here.below, here.levels, &here.world.n)
}

/// The same at a point below in a world of so many levels, n cells across
fn stretch_at(here: &Here, below: &Below, levels: i64, n: &IBig) -> Result<Option<(f64, f64)>, Stop> {
    let place = cell_place(levels, here.k, (&below.base.0, &below.base.1), below.d, 0);
    let Some((u, v)) = place else { return Ok(None) };
    let step = RBig::ONE / RBig::from(n.clone());
    let found = here.chart.derivatives_at(below.face, (&u, &v), &step)?;
    let column = |k: usize| [found[k][0], found[k][1], found[k][2]];
    Ok(stretches(column(0), column(1)))
}

/// Giant levels built for the camera, each in its window ((level, window, cells' size): map units), as the add-on's
/// add_levels() and exact_build() build them: wholes gives a level's whole lattice if it's kept whole
pub fn build(
    here: &Here,
    giant: &GiantShape,
    windows: &[(i64, f64, f64)],
    wholes: &dyn Fn(i64) -> Option<std::sync::Arc<Whole>>,
) -> Result<Vec<Level>, Stop> {
    let stretch = stretch_under(here)?;
    let others = other_feet(here, giant, windows)?;
    let foot = Solids { edge_top: 0.0, meet: 0.0, ..giant.solids };
    let mut out = Vec::with_capacity(windows.len());
    for &(level, window, size) in windows.iter().rev() {
        let whole = wholes(level);
        let mut pieces = level_keys(here, giant, level, window, stretch, whole.as_deref())?;
        for other in others.iter().filter(|other| other.in_reach(here, giant, level, window)) {
            keys_round(here, giant, &other.foot, true, level, window, whole.as_deref(), &mut pieces)?;
        }
        let mut faces = None;
        if !pieces.is_empty() {
            let m = IBig::from(here.k).pow(level.max(0) as usize);
            let camera = here.camera.map(|x| x / here.world.rho);
            let asked = Asked { m: &m, pieces: &pieces, camera, foot: &foot, window, float_within: 0.0 };
            let found = giant_level(here.mesh, here.chart, here.world, &giant.shape, &asked)?;
            if !found.sizes.is_empty() {
                // Split at the cubes from the view's window up, so a face's part near the camera has its corners near
                faces = Some(if here.view < window {
                    let (corners, sizes, of) =
                        split_shells(&found.corners, &found.sizes, here.view, window).map_err(|e| Stop::Bad(e.0))?;
                    let index = of.iter().map(|&o| found.index[o as usize]).collect();
                    (corners, sizes, index)
                } else {
                    (found.corners, found.sizes, found.index)
                });
            }
        }
        out.push(Level { level, reach: window, faces, size });
    }
    out.reverse();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart::Bilinear;
    use crate::solids::Piece;

    #[test]
    fn a_mesh_s_other_part_is_as_far_off_however_deep_the_drone() {
        // Two unit cubes, a quarter of their side between them, the drone over the first one's top
        let side = |x: f64| -> Vec<V3> {
            (0..8).map(|n| [x + (n & 1) as f64, (n >> 1 & 1) as f64, (n >> 2) as f64]).collect()
        };
        let cube = [[4, 5, 7, 6], [0, 2, 3, 1], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
        let positions = [side(0.0), side(1.25)].concat();
        let faces: Vec<Vec<usize>> = [0, 8].iter().flat_map(|by| cube.map(|f| f.map(|v| v + by).to_vec())).collect();
        let bilinear = Bilinear::new(&positions, &faces).unwrap();
        let chart = Chart::Flat(&bilinear);
        let mesh = Mesh::new(faces.clone(), vec![1.0; 12], vec![1.0; 12], vec![0.0; 12]).unwrap();
        let middle = |f: &Vec<usize>| [0, 1, 2].map(|k| f.iter().map(|&v| positions[v][k]).sum::<f64>() / 4.0);
        let search = Search {
            middle: faces.iter().map(middle).collect(),
            radius: vec![0.5f64.sqrt(); 12],
            order: 0,
            patches: None,
            far: Default::default(),
            bent: Default::default(),
        };
        let square = |low: f64, high: f64| vec![[low, -0.03], [high, -0.03], [high, 0.03], [low, 0.03]];
        let piece = |kind, polygon, low, high| Piece { kind, a: 0, b: 1, polygon, low, high, open: Vec::new() };
        let giant = GiantShape::of(&[piece(0, square(-0.03, 0.03), 0.0, 0.38), piece(1, square(0.0, 1.0), 0.31, 0.35)]);
        // The levels the other cube's pieces are looked for of, asked for level by level
        let in_reach = |levels: i64, asked: &[i64]| -> Vec<i64> {
            let n = IBig::ONE << levels as usize;
            let world = World::new(n.clone(), 1.0, 0, &n * IBig::from(3) / IBig::from(4), &n >> 1);
            let camera = [0.0, 0.0, 2.0];
            let below = crate::below::below(&mesh, &chart, &search, &world, camera, None).unwrap();
            let here = Here {
                mesh: &mesh,
                chart: &chart,
                search: Some(&search),
                world: &world,
                levels,
                k: 2,
                below: &below,
                camera,
                h: below.height.abs(),
                view: 100.0,
            };
            let near = |level: &i64| {
                let others = other_feet(&here, &giant, &[(*level, 200.0, 1.0)]).unwrap();
                others.iter().any(|other| other.in_reach(&here, &giant, *level, 200.0))
            };
            asked.iter().copied().filter(near).collect()
        };
        let asked = [0, 1, 2, 3, 5, 19, 44, 45, 80, 200, 290];
        let near = in_reach(300, &asked);
        assert_eq!(near, [0], "a level's cells as big as the cubes, and no other's, reach over");
        for levels in [850, 1000, 1060, 1100, 1900, 2700] {
            assert_eq!(in_reach(levels, &asked), near, "{levels} halvings down");
            let deeper: Vec<i64> = [1100, 1030, 990, 700, 300, 70, 20].iter().map(|up| levels - up).collect();
            assert_eq!(in_reach(levels, &deeper), deeper.iter().copied().filter(|&l| l <= 0).collect::<Vec<_>>());
        }
    }
}
