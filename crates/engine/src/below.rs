//! The point of a mesh's surface nearest a point: its face, a lattice point of the world's level there (the base: (I,
//! J), whole numbers of any size) and the point's offset from it in level steps, the point's place (foot) and the
//! base's from the anchor's point in units (the mesh's times N), the surface's normal there and the point's height over
//! it. Found by a walk over the faces: from the anchor's point (or a start given, or past a reach, the face the search
//! of every face near it finds), down to the nearest point of the dip it starts in, crossing the side a face's nearest
//! point is past.
//!
//! A tick asks a dozen of these (the drone's, the 3D frames' points ahead, auto scale's): in Python each was a walk of
//! exact points and a chart search a step, some 100 to 500 us. Here the anchor's exact point and every base's offset
//! from it are kept with the world (they come up again tick after tick), and the rest is floats.

use crate::chart::{Chart, Nearest, V3};
use crate::hash::Map;
use crate::mesh::{Key, Mesh};
use crate::numbers::{ExactPoint, int_float, ldexp, quotient};
use crate::patch;
use crate::smooth::{self, Smooth, Stop};
use dashu::base::{BitTest, Gcd, UnsignedAbs};
use dashu::integer::IBig;
use dashu::rational::{RBig, Relaxed};
use std::sync::{Mutex, OnceLock};

mod places;
mod surface_about;
pub use places::Places;
use places::loops_between;
pub use surface_about::Reached;

/// The walk crosses at most this many faces
pub const WALK_HOPS: usize = 12;
/// From the anchor's point, a walk starts from the search of every face instead when the point is further than this
/// many units, or this share of the anchor's face's least stretch times N
pub const WALK_REACH: f64 = 2.0;
pub const WALK_SHARE: f64 = 0.25;
/// ... and never on a level of 2^40 cells across or more
pub const GLOBAL_BITS: usize = 40;
/// In a world of more bits than this the mesh's other parts are looked for exactly ([`elsewhere`])
const FLOAT_PARTS_BITS: usize = 24;
/// The floats' search for them is this share of a face's ball's radius off at most (a smooth face's search polynomial is
/// fitted to it where no polynomial is its own)
const PARTS_ROOM: f64 = 0.05;
/// ... and the exact one goes down from there so many bits of the world's size at a time: a walk from further off ends
/// short of the point where a face's surface is told leaf by leaf
const PARTS_BITS: usize = 64;
/// At each it walks on from the lattice point nearest what it found so many times at most ...
const PARTS_PASSES: usize = 8;
/// ... till it's no more than so many cells from there, or this share of the way to the point looked from (a float's
/// digits hold a thousandth of that)
const PARTS_NEAR: f64 = 1024.0;
const PARTS_TOLD: f64 = 1e-12;
/// On a flat chart, a face beside the point below's is looked at only if the side or the corner they share is within so
/// many heights of the point: past that the two would have to lie all but on each other for it to be nearer
const BESIDE: f64 = 1000.0;
/// ... and taken, in a walk from the last foot, if it's nearer by this share of the height (the surface crate's STICK)
const DIP: f64 = 0.05;
/// Gauss-Newton steps of the search for the face below
const SEARCH_STEPS: usize = 4;
/// A walk told to start further from the point than this many of the start's face's ball's radii starts from the
/// search of every face instead (below())
const FAR_START: f64 = 1.0;
/// With the vertex fix, past 2^CORNER_BITS cells: a point found from more than this many cells off, or this many units,
/// is searched for again from the level's point nearest it (a float holds a place to 2e-10 this far out), at most
/// REBASE_PASSES times (a foot told from so far that its cells weren't whole numbers any more is a step nearer each
/// time)
const REBASE_CELLS: f64 = 1_048_576.0;
const REBASE_UNITS: f64 = 1_048_576.0;
/// ... and never from one within so many units of it
const REBASE_NEAR: f64 = 1e-3;
const REBASE_PASSES: usize = 3;
/// On a level the floats' search goes on, a nearest point this near a face's corner (its parameters) is taken for the
/// corner's own: the other faces round it are looked at too
const BY_VERTEX: f64 = 1e-6;
/// A point of a level of more bits than this is told by the rings of the corner it's by, if it's by an extraordinary
/// one (World::offset_by_corner()): on coarser ones the walk to it is short
const CORNER_WALK_BITS: usize = 64;
/// ... unless its offset is under this share of its way to the corner, or the anchor's: as many of its digits are lost
/// between the two
const CORNER_TOLD: f64 = 1.0 / 65536.0;
/// How many bases' offsets a world keeps before it lets them all go (a few hundred bytes each deep down; a face's walk
/// over a corner of three triangles asks for some 5,000: with 4,096 kept it found none of them when it was made again)
const OFFSETS_KEPT: usize = 16384;

/// The map's own surface about the camera (World::face_about()) is a face's lattice cells no more than this share of the
/// reach across: a bent face (a quad whose corners aren't in one plane) is that much nearer its cells' flat quads
/// (a cell's bend goes as its size squared), and its corners' floats, near the camera, round to nothing
const CELL_SHARE: f64 = 0.25;
/// ... and no further off the face itself than this share of how far it is from the base: the levels' design
/// lies on the face's own lattice, and a face's corners' flat polygon that is further off it, small as it is beside
/// the reach, stands over the design or under it there (a Penrose sphere's quads, 3 to 13 levels down, are some
/// thousand drone meters across and meters off their two triangles: a black plane over the design, the drone between
/// the two). The surface is drawn ten times this share of its distance behind the design at least (the host's
/// PLAIN_BEHIND: a cell this far off the face stands several times as far in front of it seen along the surface).
const FLAT: f64 = 0.002;
/// A cell the base lies on (in its box and on its plane) counts as this share of how far its middle is away, at least:
/// it would be split without end. (A 32nd till 25 December 2026, for the one under a camera over it too: a cell 10^7
/// units wide, of a far reach, lay off the surface by as much as 1,250 units, a camera 6 over it. The near surface hid
/// it, but for a view that begins further off than the ground, through which it was seen.)
const ON_IT: f64 = 1.0 / 16384.0;
/// A cell is never split for a bend under this share of its size (a float's rounding of its corners)
const BEND_LEAST: f64 = 1e-9;
/// A smooth chart's cells are its float points while a face is no more than 2^FLOAT_BITS cells across at the world's
/// level: a float's rounding of a point, times that many units a mesh unit, is still thousands of times under a drone's
/// meter there (1e-15 x 2^34 = 2e-5 units), and deeper its exact points are asked for: the cells are fewer, the surface
/// all but flat across one of a quarter of the reach (its curve's rise goes as 2^-levels)
const FLOAT_BITS: usize = 34;
/// A smooth cell's side may curve off its straight line by this share of FLAT only: beside a finer cell the gap
/// between the two is that wide (a flat chart's sides are straight: none)
const SIDE_SHARE: f64 = 0.5;
/// ... and a cell no bigger than this share of its distance from the base isn't split for its bend (a smooth
/// surface's cell that small is flat to FLAT unless it curves tighter than a sixteenth of the distance; where a chart
/// isn't smooth, by a border between quads and triangles, the split would never end)
const CELL_LEAST: f64 = 1.0 / 32.0;
/// How many cells a face's split looks at, at most (a guard: about the camera a few a level are split)
const CELLS_MOST: usize = 100_000;
/// A smooth chart's float cells are split no finer than 2^CELL_BITS across a face: a float's (u, v) tells no finer
/// apart (its 52 bits less a few for the corner's own size), and a finer split gives the same points again. Where the
/// float points jump (by an extraordinary vertex, their stand-in's last steps differ from one libm to another), a cell
/// over the jump stayed as wide at every split, and the split went on depth first, its corners' whole numbers growing
/// a bit a level, till memory ran out: the smooth Darb torus's face 594 by its vertex in the headset and on CI's Linux,
/// 10 December 2026 (the headset rebooted; the Mac's floats happened to meet)
const CELL_BITS: usize = 48;

/// A smooth chart's points in floats, as near its exact ones as floats look (by a border between quads and triangles
/// to the default depth, not the bulk points' shallow one: the design lies on the exact ones)
fn smooth_points(chart: &Chart, face: &[i64], u: &[f64], v: &[f64]) -> Result<Vec<V3>, Stop> {
    match chart {
        Chart::Smooth(smooth) => {
            let found = smooth.evaluate(face, u, v, &[(0, 0)], None)?;
            Ok(found[0].chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect())
        }
        Chart::Flat(_) => chart.points(face, u, v),
    }
}

/// What the search for the face below a far point needs of a mesh: a ball round each face (middle, radius) and each
/// face's polynomial for the search (a smooth chart's: a regular face's own, an irregular one's fitted to it, order x
/// order x 3 each; a flat chart searches its own patches)
#[derive(Debug, Clone)]
pub struct Search {
    pub middle: Vec<V3>,
    pub radius: Vec<f64>,
    pub order: usize,
    pub patches: Option<Vec<f64>>,
}

/// An exact point as either chart has it: a flat one's whole numbers over one denominator, a smooth one's fractions
#[derive(Debug, Clone)]
enum Exact {
    Ints(ExactPoint),
    Fractions([RBig; 3]),
}

/// A world: N cells across a face at its level, rho map units a unit, and its anchor, a point of the level (face, U,
/// V); its anchor's exact point and the bases' offsets from it in units, kept as the walks work them out.
#[derive(Debug)]
pub struct World {
    pub n: IBig,
    pub rho: f64,
    pub face: usize,
    pub u: IBig,
    pub v: IBig,
    anchor: OnceLock<Exact>,
    /// A smooth chart's anchor point as floats (the chart's units: cells_about()'s, the same for every face)
    float_anchor: OnceLock<V3>,
    offsets: Mutex<Map<(usize, IBig, IBig, IBig), V3>>,
}

/// A point below, as [`below`] finds it (the fields of the add-on's Below)
#[derive(Debug, Clone)]
pub struct Below {
    pub face: usize,
    pub base: (IBig, IBig),
    pub d: [f64; 2],
    pub base_offset: V3,
    pub foot: V3,
    /// None by a border between quads and triangles: there the host takes the normal itself (its depth there differs)
    pub normal: Option<V3>,
    pub height: f64,
}

impl Below {
    /// Where the first search in the world after this point's starts (a loop or a recenter), for a base on a corner of
    /// its face: the same corner there. None anywhere else, where the anchor does: only by a corner of a chart with the
    /// vertex fix, past 2^CORNER_BITS cells, does it matter. The walk from the anchor crosses the faces round the
    /// vertex a side at a time, each a search of exact leaves new to the level: diving at a vertex of fourteen faces of
    /// the smooth Darb torus that was some 100 ms every loop (22 December 2026).
    pub fn corner_in(&self, chart: &Chart, was: &World, world: &World) -> Option<(usize, IBig, IBig)> {
        if !(matches!(chart, Chart::Smooth(smooth) if smooth.vertex_fix) && world.n.bit_len() > smooth::CORNER_BITS) {
            return None;
        }
        let end = |x: &IBig| {
            if *x == IBig::ZERO { Some(IBig::ZERO) } else { (*x == was.n).then(|| world.n.clone()) }
        };
        Some((self.face, end(&self.base.0)?, end(&self.base.1)?))
    }
}

fn norm(a: V3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn bad<T>(text: impl Into<String>) -> Result<T, Stop> {
    Err(Stop::Bad(text.into()))
}

/// The nearest point of a face a walk looked at: how far it is (squared), the face, its base, the offset from it in
/// steps, the base's offset from the anchor, the point's place from the base and whether the camera is straight over it
struct Looked {
    square: f64,
    face: usize,
    base: (IBig, IBig),
    d: [f64; 2],
    base_offset: V3,
    place: V3,
    straight: bool,
}

/// A float rounded as Python's round() does: halves to even
fn round_even(x: f64) -> f64 {
    x.round_ties_even()
}

/// The same as a whole number, of any size (0 for one that isn't finite)
fn round_whole(x: f64) -> IBig {
    IBig::try_from(round_even(x)).unwrap_or(IBig::ZERO)
}

impl World {
    pub fn new(n: IBig, rho: f64, face: usize, u: IBig, v: IBig) -> World {
        World {
            n,
            rho,
            face,
            u,
            v,
            anchor: OnceLock::new(),
            float_anchor: OnceLock::new(),
            offsets: Mutex::new(Map::default()),
        }
    }

    /// The same world, its anchor's exact point with it if it's been worked out (the walks' offsets not)
    pub fn copied(&self) -> World {
        let anchor = self.anchor.get().cloned().map(OnceLock::from).unwrap_or_default();
        let float_anchor = self.float_anchor.get().copied().map(OnceLock::from).unwrap_or_default();
        World {
            n: self.n.clone(),
            rho: self.rho,
            face: self.face,
            u: self.u.clone(),
            v: self.v.clone(),
            anchor,
            float_anchor,
            offsets: Mutex::new(Map::default()),
        }
    }

    /// A world from its text (the add-on's World.text(), what a map and every record keep: its levels n, then its
    /// anchor's key (kind, a, b, c: Mesh::key()'s, the kind 0 a vertex, 1 an edge, 2 a point inside a face) in hex), on
    /// a mesh whose faces split k x k a level, its map's rho: its levels and the world, its anchor's place the first
    /// of the key's (Mesh::params()). None for a text that isn't a world's.
    pub fn from_text(text: &str, rho: f64, k: i64, mesh: &Mesh) -> Option<(i64, World)> {
        let mut words = text.split_whitespace();
        let levels: i64 = words.next()?.parse().ok()?;
        let parts: Vec<IBig> = words.map(|word| IBig::from_str_radix(word, 16).ok()).collect::<Option<_>>()?;
        if levels < 0 || k < 2 || parts.len() != 4 {
            return None;
        }
        let a = usize::try_from(parts[1].clone()).ok()?;
        let key = match i64::try_from(parts[0].clone()).ok()? {
            0 => Key::Vertex(a),
            1 => Key::Edge(a, parts[2].clone()),
            2 => Key::Face(a, parts[2].clone(), parts[3].clone()),
            _ => return None,
        };
        let n = IBig::from(k).pow(usize::try_from(levels).ok()?);
        // (a text kept from before its mesh was edited can name a corner or a place the mesh no longer has)
        if !mesh.has(&key, &n) {
            return None;
        }
        let (face, u, v) = mesh.params(&key, &n).into_iter().next()?;
        Some((levels, World::new(n, rho, face, u, v)))
    }

    /// Face f's point (I, J) of the world's level, exactly
    fn exact(chart: &Chart, f: usize, i: &IBig, j: &IBig, n: &IBig) -> Result<Exact, Stop> {
        Ok(match chart {
            Chart::Flat(flat) => Exact::Ints(flat.exact_point(f, i, j, n)),
            Chart::Smooth(smooth) => {
                let (u, v) =
                    (RBig::from(i.clone()) / RBig::from(n.clone()), RBig::from(j.clone()) / RBig::from(n.clone()));
                Exact::Fractions(smooth.exact_point(f, &u, &v)?)
            }
        })
    }

    fn anchor(&self, chart: &Chart) -> Result<&Exact, Stop> {
        if let Some(found) = self.anchor.get() {
            return Ok(found);
        }
        let found = Self::exact(chart, self.face, &self.u, &self.v, &self.n)?;
        Ok(self.anchor.get_or_init(|| found))
    }

    /// The world about the same place n cells across a face, fewer than this one's: its anchor the lattice point by this
    /// one's, map units as many of its own units. With how big this one's map units are in its, and where this one's
    /// anchor's point is (its map units).
    pub(crate) fn coarser(&self, chart: &Chart, n: IBig) -> Result<(World, f64, V3), Stop> {
        let [i, j] = [&self.u, &self.v].map(|x| x * &n / &self.n);
        let share = quotient(&n, &self.n);
        let own = World::new(n, self.rho, self.face, i, j);
        let here = own.offset_at(chart, self.face, &self.u, &self.v, &self.n)?.map(|x| self.rho * x);
        Ok((own, share, here))
    }

    /// How many levels finer this world is than `was`, if it is the same anchor's point at another level (a loop, or
    /// several; under 0 coarser; 0 the same world), on faces that split k x k a level. A world's place in this one
    /// is then its place in `was` times k to that, as is its scale (see [`Places`]).
    pub fn loops_from(&self, was: &World, k: i64) -> Option<i32> {
        loops_between(
            &(was.face, was.n.clone(), was.u.clone(), was.v.clone()),
            &(self.face, self.n.clone(), self.u.clone(), self.v.clone()),
            k,
        )
    }

    /// Where another world's map is in this one's: its origin, the other world's anchor's point, in this one's map
    /// units (rho times its offset from this anchor's point in units, each coordinate rounded once), and how much
    /// bigger map units are here, k^(levels here - levels there) (the platform's pow, as the add-on's float power is:
    /// inf past a float's range, 0 under it). k and each world's levels (its n, not N) are the host's: the world keeps
    /// N only.
    pub fn place_of(
        &self,
        chart: &Chart,
        other: &World,
        k: i64,
        levels: i64,
        other_levels: i64,
    ) -> Result<(V3, f64), Stop> {
        // (the other's anchor: its own point, kept with it, as offset_at() would work it out)
        let units = self.offset_of(other.anchor(chart)?, self.anchor(chart)?, 0)?;
        let offset = [self.rho * units[0], self.rho * units[1], self.rho * units[2]];
        Ok((offset, (k as f64).powf((levels - other_levels) as f64)))
    }

    /// The mesh's origin (a torus's center) in map units from the anchor's point, as the add-on's center_vector()
    /// works it out (rho World.units() of it): what zoom and orbit scale and turn the drone about, the map's object's
    /// origin being the anchor's point. Each coordinate rounded once, infinite past a float's range.
    pub fn origin(&self, chart: &Chart) -> Result<V3, Stop> {
        let a = self.anchor_rational(chart)?;
        let n = RBig::from(self.n.clone());
        Ok([0, 1, 2].map(|k| {
            let x = &a[k] * &n;
            -self.rho * quotient(x.numerator(), &IBig::from(x.denominator().clone()))
        }))
    }

    /// The anchor's point in the mesh's own units as whole numbers over one denominator (the add-on's
    /// World.anchor_point(); a smooth chart's fractions over their least common one: the same point)
    pub fn anchor_point(&self, chart: &Chart) -> Result<ExactPoint, Stop> {
        Ok(match self.anchor(chart)? {
            Exact::Ints(point) => point.clone(),
            Exact::Fractions(point) => {
                let d = point.iter().fold(IBig::ONE, |d, x| {
                    let den = IBig::from(x.denominator().clone());
                    let shared = IBig::from((&d).gcd(&den));
                    d / shared * den
                });
                ExactPoint {
                    x: point.iter().map(|x| x.numerator() * (&d / IBig::from(x.denominator().clone()))).collect(),
                    d,
                }
            }
        })
    }

    /// The anchor's point in the mesh's own units, exactly (three rationals)
    pub(crate) fn anchor_rational(&self, chart: &Chart) -> Result<[RBig; 3], Stop> {
        Ok(rational_of(self.anchor(chart)?))
    }

    /// Face f's point (I, J) of a level of M cells across in the mesh's own units, exactly (three rationals)
    pub(crate) fn point_rational(chart: &Chart, f: usize, i: &IBig, j: &IBig, m: &IBig) -> Result<[RBig; 3], Stop> {
        Ok(rational_of(&Self::exact(chart, f, i, j, m)?))
    }

    /// The same point in fractions never brought to lowest terms (dashu's Relaxed), for what wants only floats of
    /// its differences from other points (a giant level's pieces: giant.rs): a smooth chart's worked out in them,
    /// as the plain surface's corners are (Smooth::exact_point_kept()), each coordinate's last division and every
    /// difference after it spared its greatest common divisor
    pub(crate) fn point_relaxed(chart: &Chart, f: usize, i: &IBig, j: &IBig, m: &IBig) -> Result<[Relaxed; 3], Stop> {
        match chart {
            Chart::Smooth(smooth) if !m.is_zero() => {
                let den = m.unsigned_abs();
                let (u, v) = (
                    Relaxed::from_parts(i.clone() * m.signum(), den.clone()),
                    Relaxed::from_parts(j.clone() * m.signum(), den),
                );
                smooth.exact_point(f, &u, &v)
            }
            _ => Ok(Self::point_rational(chart, f, i, j, m)?.map(RBig::relax)),
        }
    }

    /// The anchor's point in the mesh's own units, in floats (each coordinate rounded once)
    pub(crate) fn anchor_float(&self, chart: &Chart) -> Result<V3, Stop> {
        Ok(match self.anchor(chart)? {
            Exact::Ints(point) => {
                let x = point.float(&IBig::ONE);
                [x[0], x[1], x[2]]
            }
            Exact::Fractions(point) => {
                point.clone().map(|x| quotient(x.numerator(), &IBig::from(x.denominator().clone())))
            }
        })
    }

    /// Face f's point (I, J)'s offset from the anchor's point in units (the mesh's times N), each coordinate rounded
    /// once: kept
    pub fn offset(&self, chart: &Chart, f: usize, i: &IBig, j: &IBig) -> Result<V3, Stop> {
        self.offset_at(chart, f, i, j, &self.n)
    }

    /// Face f's point (I, J) of a level of M cells across's offset from the anchor's point in units (the mesh's times
    /// N), each coordinate rounded once: kept, by the point in lowest terms. A cell's corners are its parent's asked a
    /// level finer (k times the place and the size), and kept by the terms they were asked in each was worked out
    /// again, exactly, at every level of a split (World::face_about() deep down: most of the map's own surface's
    /// builds, the plain surface's two threads 87% in it in a dive, 21 December 2026); in lowest terms it's one key a
    /// point, its numbers smaller to work it out with, the same point rounded the same.
    pub fn offset_at(&self, chart: &Chart, f: usize, i: &IBig, j: &IBig, m: &IBig) -> Result<V3, Stop> {
        // (from the size, never 0: dashu has no divisor of two zeros, and a corner of the face is 0 one way or both)
        let shared = IBig::from(
            [i, j].into_iter().filter(|x| !x.is_zero()).fold(m.unsigned_abs(), |g, x| g.gcd(&x.unsigned_abs())),
        );
        let lowest;
        let (i, j, m) = if shared > IBig::ONE {
            lowest = (i / &shared, j / &shared, m / &shared);
            (&lowest.0, &lowest.1, &lowest.2)
        } else {
            (i, j, m)
        };
        let key = (f, i.clone(), j.clone(), m.clone());
        if let Some(found) = self.offsets.lock().unwrap().get(&key) {
            return Ok(*found);
        }
        let found = self.offset_in(chart, f, i, j, m, 0)?;
        let mut offsets = self.offsets.lock().unwrap();
        if offsets.len() >= OFFSETS_KEPT {
            offsets.clear();
        }
        offsets.insert(key, found);
        Ok(found)
    }

    /// World::offset_at() in units 2^low times the world's, for a point in lowest terms, not kept (a smooth chart
    /// keeps the point itself)
    fn offset_in(&self, chart: &Chart, f: usize, i: &IBig, j: &IBig, m: &IBig, low: usize) -> Result<V3, Stop> {
        match chart {
            // (in fractions never brought to lowest terms: only the float of its difference from the anchor's is
            // wanted, and lowest terms were most of a surface build deep down: smooth.rs's Relaxed)
            Chart::Smooth(smooth) => {
                let Exact::Fractions(anchor) = self.anchor(chart)? else { return bad("an anchor of another chart") };
                if let Some(found) = self.offset_by_corner(smooth, anchor, (f, i, j, m), low)? {
                    return Ok(found);
                }
                let point = smooth.exact_point_kept(f, i, j, m)?;
                let n = Relaxed::from_parts(self.n.clone(), dashu::integer::UBig::ONE);
                Ok([0, 1, 2].map(|k| {
                    let x = (&point[k] - anchor[k].clone().relax()) * &n;
                    quotient(x.numerator(), &(IBig::from(x.denominator().clone()) << low))
                }))
            }
            _ => {
                let point = Self::exact(chart, f, i, j, m)?;
                self.offset_of(&point, self.anchor(chart)?, low)
            }
        }
    }
}

impl World {
    /// World::offset_in() for a point deep down by an extraordinary corner, told by the corner's rings (smooth/rings.rs),
    /// on a chart with the vertex fix: none of the splits down to it worked out, hundreds of them where the drone is over
    /// the corner. None for any other point, and one too near the anchor's beside the way to the corner to be told in
    /// floats
    fn offset_by_corner(
        &self,
        smooth: &Smooth,
        anchor: &[RBig; 3],
        (f, i, j, m): (usize, &IBig, &IBig, &IBig),
        low: usize,
    ) -> Result<Option<V3>, Stop> {
        if !smooth.vertex_fix || m.bit_len() <= CORNER_WALK_BITS {
            return Ok(None);
        }
        let of = |x: &IBig, under: &IBig| RBig::from(x.clone()) / RBig::from(under.clone());
        let (u, v, h) = (of(i, m), of(j, m), of(&(IBig::ONE << low), &self.n));
        let Some((point, corner)) = smooth.off_corner_of(f, (&u, &v, &h))? else { return Ok(None) };
        let from = [0, 1, 2].map(|k| {
            let x = (&anchor[k] - &corner[k]) / &h;
            quotient(x.numerator(), &IBig::from(x.denominator().clone()))
        });
        let offset = [0, 1, 2].map(|k| point[k] - from[k]);
        let most = |x: V3| x.iter().fold(0.0f64, |most, x| most.max(x.abs()));
        Ok((most(offset) >= CORNER_TOLD * most(point).max(most(from))).then_some(offset))
    }

    /// An exact point's offset from the anchor's point (anchor(): passed in) in units 2^low times the world's (the
    /// mesh's times N), each coordinate rounded once (N's last `low` bits dropped: far under a rounding of a coordinate
    /// where any are asked for, N being past a float's range)
    fn offset_of(&self, point: &Exact, anchor: &Exact, low: usize) -> Result<V3, Stop> {
        let coarser;
        let n = if low == 0 {
            &self.n
        } else {
            coarser = &self.n >> low;
            &coarser
        };
        Ok(match (point, anchor) {
            (Exact::Ints(p), Exact::Ints(a)) => {
                let x = p.sub(a).float(n);
                [x[0], x[1], x[2]]
            }
            (Exact::Fractions(p), Exact::Fractions(a)) => {
                let n = RBig::from(n.clone());
                [0, 1, 2].map(|k| {
                    let x = (&p[k] - &a[k]) * &n;
                    quotient(x.numerator(), &IBig::from(x.denominator().clone()))
                })
            }
            _ => return bad("an anchor of another chart"),
        })
    }
}

/// An exact point as three rationals, whichever chart's it is
fn rational_of(point: &Exact) -> [RBig; 3] {
    match point {
        Exact::Ints(p) => {
            let d = RBig::from(p.d.clone());
            [0, 1, 2].map(|k| RBig::from(p.x[k].clone()) / &d)
        }
        Exact::Fractions(p) => p.clone(),
    }
}

/// Where a point (the world's base (I, J) plus d level steps) is in a level's cells of its face, exactly ((u, v) in
/// cells), in a world of so many levels, k x k a level. None for a d that isn't finite.
pub fn cell_place(levels: i64, k: i64, base: (&IBig, &IBig), d: [f64; 2], level: i64) -> Option<(RBig, RBig)> {
    let (d0, d1) = (crate::numbers::float_rational(d[0])?, crate::numbers::float_rational(d[1])?);
    let shift = levels - level;
    let k = IBig::from(k);
    let place = |b: &IBig, d: RBig| -> RBig {
        let u = RBig::from(b.clone()) + d;
        if shift >= 0 {
            u / RBig::from(k.pow(shift as usize))
        } else {
            u * RBig::from(k.pow(shift.unsigned_abs() as usize))
        }
    };
    Some((place(base.0, d0), place(base.1, d1)))
}

/// Python's round() of a rational: to the nearest whole number, a half to the even one
fn round_half_even(x: &RBig) -> IBig {
    let floor = x.floor();
    let rest = x - RBig::from(floor.clone());
    let half = RBig::from_parts(IBig::ONE, dashu::integer::UBig::from(2u8));
    let odd = &floor % IBig::from(2) != IBig::ZERO;
    if rest > half || (rest == half && odd) { floor + IBig::ONE } else { floor }
}

/// The point of a face of k sides' lattice of m cells across nearest (u, v) in its parameters (in cells), exactly:
/// rounded, kept in the face, and past a triangle's long side backed off along whichever was rounded up the more
pub fn nearest_point_exact(k: usize, u: &RBig, v: &RBig, m: &IBig) -> (IBig, IBig) {
    let clamp = |x: IBig| x.max(IBig::ZERO).min(m.clone());
    let (mut i, mut j) = (clamp(round_half_even(u)), clamp(round_half_even(v)));
    while k == 3 && &i + &j > *m {
        let (up_i, up_j) = (RBig::from(i.clone()) - u, RBig::from(j.clone()) - v);
        if (up_i >= up_j && i > IBig::ZERO) || j == IBig::ZERO {
            i -= IBig::ONE;
        } else {
            j -= IBig::ONE;
        }
    }
    (i, j)
}

fn nearest_point(k: usize, u: f64, v: f64, m: f64) -> (f64, f64) {
    let (mut i, mut j) = (round_even(u).max(0.0).min(m), round_even(v).max(0.0).min(m));
    while k == 3 && i + j > m {
        // Past the long side: back off along whichever was rounded up the more
        if (i - u >= j - v && i > 0.0) || j == 0.0 {
            i -= 1.0;
        } else {
            j -= 1.0;
        }
    }
    (i, j)
}

/// Faces' points and Jacobians for the search: a smooth chart's from the search polynomials, a flat one's own
fn search_frame(chart: &Chart, search: &Search, f: usize, u: f64, v: f64) -> Result<(V3, V3, V3), Stop> {
    match (chart, &search.patches) {
        (Chart::Flat(flat), _) => {
            let (ju, jv) = flat.jacobian(f, u, v);
            Ok((flat.point(f, u, v), ju, jv))
        }
        (Chart::Smooth(_), Some(patches)) => {
            let n = search.order;
            let c = &patches[f * n * n * 3..(f + 1) * n * n * 3];
            let at = |a, b| patch::value(c, n, u, v, a, b);
            Ok((at(0, 0), at(1, 0), at(0, 1)))
        }
        (Chart::Smooth(_), None) => bad("a smooth chart's search without its polynomials"),
    }
}

/// The faces whose surface may come within the cube reach map units each way of base (map units from the anchor's
/// point): those whose ball (Search: each face's control points' hull, or its sampled points and their gaps) comes that
/// near, in the mesh's own units, give or take a float's rounding of the anchor's point there. Only these are worth a
/// World::face_about(): the rest give no cells, and on a smooth chart deeper than its floats each one's first cell
/// asked for exact points, and the supplier for its trees' nodes: some 2,000 faces of the smooth Darb torus once a
/// dive passed 2^34 cells across a face, a 4.4 s surface build while the drone was held at the last one drawn
/// (10 December 2026).
pub fn faces_within(search: &Search, world: &World, chart: &Chart, base: V3, reach: f64) -> Result<Vec<usize>, Stop> {
    let a = world.anchor_float(chart)?;
    let to_mesh = 1.0 / (world.rho * int_float(&world.n));
    let s = [a[0] + base[0] * to_mesh, a[1] + base[1] * to_mesh, a[2] + base[2] * to_mesh];
    let room = reach * 3f64.sqrt() * to_mesh + 1e-12 * (1.0 + norm(a));
    Ok((0..search.middle.len())
        .filter(|&f| {
            let m = search.middle[f];
            !(norm([m[0] - s[0], m[1] - s[1], m[2] - s[2]]) - search.radius[f] > room)
        })
        .collect())
}

/// The face nearest q (units from the anchor's point) among them all, in the mesh's own coordinates in floats, and the
/// level point of it nearest there: only the faces whose balls reach nearer than the nearest middle, each searched by a
/// few Gauss-Newton steps from its middle
fn global_face(mesh: &Mesh, chart: &Chart, search: &Search, world: &World, q: V3) -> Result<(usize, IBig, IBig), Stop> {
    let n = int_float(&world.n);
    let a = world.anchor_float(chart)?;
    let s = [a[0] + q[0] * (1.0 / n), a[1] + q[1] * (1.0 / n), a[2] + q[2] * (1.0 / n)];
    let reach: Vec<f64> = search.middle.iter().map(|m| norm([m[0] - s[0], m[1] - s[1], m[2] - s[2]])).collect();
    let least = reach.iter().cloned().fold(f64::INFINITY, f64::min);
    let faces = (0..mesh.len()).filter(|&f| reach[f] - search.radius[f] <= least);
    let Some((_, f, u, v)) = nearest_of(mesh, chart, search, s, faces)? else {
        return bad("no face near the point");
    };
    let (i, j) = nearest_point(mesh.sides(f), u * n, v * n, n);
    Ok((f, IBig::from(i as i64), IBig::from(j as i64)))
}

/// The level point the search of every face finds nearest q, and its offset, if that's nearer than the start there is
/// (`than` off). Its few steps go wrong on a face much longer than wide: on an open sheet the point below came out 17
/// units down for the 0.9 there were to the world's own first point (crates/surface's random dives, 25 December 2026).
/// (On a smooth chart without the vertex fix always what it finds: those are held to the old add-on's answers.)
fn found_nearer(
    mesh: &Mesh,
    chart: &Chart,
    search: &Search,
    world: &World,
    q: V3,
    than: f64,
) -> Result<Option<(usize, IBig, IBig, V3)>, Stop> {
    let (f, i, j) = global_face(mesh, chart, search, world, q)?;
    let offset = world.offset(chart, f, &i, &j)?;
    let held = matches!(chart, Chart::Smooth(smooth) if !smooth.vertex_fix);
    Ok((held || norm([0, 1, 2].map(|k| q[k] - offset[k])) < than).then_some((f, i, j, offset)))
}

/// Where a walk of level m's cells within reach of p (map units from the anchor's point) starts on each of the mesh's
/// parts that comes so near, but the part of face f, which it walks from the point below: the part's point nearest p,
/// as a face and the level's lattice point nearest there. A walk goes from face to face across their sides, so it never
/// leaves the part it's on: over one of the monkey's eyes only the eye had the floor's pattern, the head bare, and over
/// the head the eyes were (23 December 2026). In a world of over 2^FLOAT_PARTS_BITS cells across, whose points the
/// search's floats can't tell apart, by elsewhere().
#[allow(clippy::too_many_arguments)]
pub fn other_parts(
    mesh: &Mesh,
    chart: &Chart,
    search: &Search,
    world: &World,
    p: V3,
    reach: f64,
    f: usize,
    m: &IBig,
) -> Result<Vec<(usize, IBig, IBig)>, Stop> {
    let mut starts = Vec::new();
    if mesh.part_count() < 2 {
        return Ok(starts);
    }
    if world.n.bit_len() > FLOAT_PARTS_BITS {
        for there in elsewhere(mesh, chart, search, world, p, reach, f)? {
            let of = |base: &IBig, d: f64| {
                let d = crate::numbers::float_rational(d).ok_or_else(|| Stop::Bad("a point with no place".into()))?;
                Ok::<_, Stop>((RBig::from(base.clone()) + d) * RBig::from(m.clone()) / RBig::from(world.n.clone()))
            };
            let there = there.at;
            let (u, v) = (of(&there.base.0, there.d[0])?, of(&there.base.1, there.d[1])?);
            let (i, j) = nearest_point_exact(mesh.sides(there.face), &u, &v, m);
            starts.push((there.face, i, j));
        }
        return Ok(starts);
    }
    let a = world.anchor_float(chart)?;
    let to_mesh = 1.0 / (world.rho * int_float(&world.n));
    let s = [a[0] + p[0] * to_mesh, a[1] + p[1] * to_mesh, a[2] + p[2] * to_mesh];
    let near = faces_within(search, world, chart, p, reach)?;
    let m = int_float(m);
    for part in (0..mesh.part_count()).filter(|&part| part != mesh.part_of(f)) {
        let faces = near.iter().copied().filter(|&g| mesh.part_of(g) == part);
        if let Some((square, g, u, v)) = nearest_of(mesh, chart, search, s, faces)?
            && square.sqrt() <= reach * to_mesh
        {
            let (i, j) = nearest_point(mesh.sides(g), u * m, v * m, m);
            starts.push((g, IBig::from(i as i64), IBig::from(j as i64)));
        }
    }
    Ok(starts)
}

/// The point of another part of the mesh nearest a map point ([`elsewhere`]), as [`below`] finds one, and how far it is
/// from it (map units)
#[derive(Debug, Clone)]
pub struct Elsewhere {
    pub at: Below,
    pub off: f64,
}

/// The point nearest p (map units from the anchor's point) of each of the mesh's parts but face f's that comes within
/// reach of it, however deep the world: from the floats' search of the part's faces, which says where it is to some
/// PARTS_ROOM of a face, walked to exactly (as [`below`] does) in worlds round the same place, each PARTS_BITS finer than
/// the last. Where one of the monkey's eyes meets its head, only the part the drone was over had a pattern from 24
/// halvings down: the other was bare (25 December 2026).
pub fn elsewhere(
    mesh: &Mesh,
    chart: &Chart,
    search: &Search,
    world: &World,
    p: V3,
    reach: f64,
    f: usize,
) -> Result<Vec<Elsewhere>, Stop> {
    let mut found = Vec::new();
    if mesh.part_count() < 2 {
        return Ok(found);
    }
    let a = world.anchor_float(chart)?;
    let to_mesh = 1.0 / (world.rho * int_float(&world.n));
    let s = [a[0] + p[0] * to_mesh, a[1] + p[1] * to_mesh, a[2] + p[2] * to_mesh];
    // (the nearest first: nearest_of() passes over those that can't be nearer than what it has)
    let mut near = faces_within(search, world, chart, p, reach)?;
    near.sort_by(|&g, &h| ball_from(search, g, s).total_cmp(&ball_from(search, h, s)));
    for part in (0..mesh.part_count()).filter(|&part| part != mesh.part_of(f)) {
        let faces = near.iter().copied().filter(|&g| mesh.part_of(g) == part);
        let Some((square, g, u, v)) = nearest_of(mesh, chart, search, s, faces)? else { continue };
        if !(square.sqrt() <= reach * to_mesh + PARTS_ROOM * search.radius[g]) {
            continue;
        }
        let whole = int_float(&(IBig::ONE << FLOAT_PARTS_BITS));
        let (i, j) = nearest_point(mesh.sides(g), u * whole, v * whole, whole);
        // Where it is so far: a face's lattice point, its offset from that, and how many cells there are across
        let mut there = (g, (IBig::from(i as i64), IBig::from(j as i64)), [0.0; 2], IBig::ONE << FLOAT_PARTS_BITS);
        loop {
            let left = world.n.bit_len().saturating_sub(there.3.bit_len() + PARTS_BITS);
            let own;
            let (coarser, to, within) = if left == 0 {
                (world, p, reach)
            } else {
                let (made, share, here) = world.coarser(chart, &world.n >> left)?;
                own = made;
                (&own, [0, 1, 2].map(|k| here[k] + share * p[k]), share * reach)
            };
            let (face, base, d, m) = &there;
            let scale = quotient(&coarser.n, m);
            let base = (&base.0 * &coarser.n / m, &base.1 * &coarser.n / m);
            let [i, j] = beside(mesh.sides(*face), &base, d.map(|x| scale * x), &coarser.n);
            let Some(at) = nearing(mesh, chart, search, coarser, to, within, (*face, i, j))? else { break };
            if left == 0 {
                let off = coarser.rho * norm([0, 1, 2].map(|k| at.foot[k] - to[k] / coarser.rho));
                found.push(Elsewhere { at, off });
                break;
            }
            there = (at.face, at.base, at.d, coarser.n.clone());
        }
    }
    Ok(found)
}

/// The point of a part of the mesh nearest p, walked to from a lattice point of it and on from the lattice point nearest
/// what each walk finds till that's it: none if it's out of reach
fn nearing(
    mesh: &Mesh,
    chart: &Chart,
    search: &Search,
    world: &World,
    p: V3,
    reach: f64,
    mut start: (usize, IBig, IBig),
) -> Result<Option<Below>, Stop> {
    let q = p.map(|x| x / world.rho);
    let apart = |a: V3, b: V3| norm([0, 1, 2].map(|k| a[k] - b[k]));
    for pass in 1..=PARTS_PASSES {
        let at = walked(mesh, chart, search, world, p, Some(start), false)?;
        // (told from so far off: as much of it may be rounding)
        let (off, room) = (apart(at.foot, q), PARTS_TOLD * apart(at.base_offset, q));
        if !(world.rho * (off - room) <= reach && at.d.iter().all(|d| d.is_finite())) {
            break;
        }
        let near = at.d[0].abs().max(at.d[1].abs()) <= PARTS_NEAR || apart(at.foot, at.base_offset) <= room;
        if near || pass == PARTS_PASSES {
            return Ok(Some(at));
        }
        let [i, j] = beside(mesh.sides(at.face), &at.base, at.d, &world.n);
        start = (at.face, i, j);
    }
    Ok(None)
}

/// How far point s (the mesh's own coordinates) is from a face's ball: no point of the face is nearer (under 0 in it)
fn ball_from(search: &Search, f: usize, s: V3) -> f64 {
    let m = search.middle[f];
    norm([m[0] - s[0], m[1] - s[1], m[2] - s[2]]) - search.radius[f]
}

/// The lattice point nearest an offset (cells) from another, kept in a face of so many sides, n cells across
fn beside(sides: usize, base: &(IBig, IBig), d: [f64; 2], n: &IBig) -> [IBig; 2] {
    let mut i = (&base.0 + round_whole(d[0])).clamp(IBig::ZERO, n.clone());
    let mut j = (&base.1 + round_whole(d[1])).clamp(IBig::ZERO, n.clone());
    if sides == 3 && &(i.clone() + &j) > n {
        if i > j {
            i = n - &j;
        } else {
            j = n - &i;
        }
    }
    [i, j]
}

/// The point nearest s (the mesh's own coordinates) of some of its faces: how far it is (squared), its face and place
/// there, each face whose ball is as near searched by a few Gauss-Newton steps from its middle. None of no faces.
fn nearest_of(
    mesh: &Mesh,
    chart: &Chart,
    search: &Search,
    s: V3,
    faces: impl Iterator<Item = usize>,
) -> Result<Option<(f64, usize, f64, f64)>, Stop> {
    let mut best: Option<(f64, usize, f64, f64)> = None;
    for f in faces {
        if best.is_some_and(|(square, ..)| ball_from(search, f, s).max(0.0).powi(2) > square) {
            continue;
        }
        let triangle = mesh.sides(f) == 3;
        let (mut u, mut v) = if triangle { (1.0 / 3.0, 1.0 / 3.0) } else { (0.5, 0.5) };
        for _ in 0..SEARCH_STEPS {
            let (x, ju, jv) = search_frame(chart, search, f, u, v)?;
            let r = [s[0] - x[0], s[1] - x[1], s[2] - x[2]];
            let dot = |p: V3, q: V3| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
            let (a11, a12, a22, b1, b2) = (dot(ju, ju), dot(ju, jv), dot(jv, jv), dot(ju, r), dot(jv, r));
            let det = (a11 * a22 - a12 * a12).max(1e-300);
            u = (u + (a22 * b1 - a12 * b2) / det).clamp(0.0, 1.0);
            v = (v + (a11 * b2 - a12 * b1) / det).clamp(0.0, 1.0);
            // Back into a triangle across its long side
            let over = if triangle { (u + v - 1.0).max(0.0) / 2.0 } else { 0.0 };
            u = (u - over).clamp(0.0, 1.0);
            v = (v - over).clamp(0.0, 1.0);
        }
        let x = search_frame(chart, search, f, u, v)?.0;
        let square = (x[0] - s[0]).powi(2) + (x[1] - s[1]).powi(2) + (x[2] - s[2]).powi(2);
        if best.is_none_or(|(least, ..)| square < least) {
            best = Some((square, f, u, v));
        }
    }
    Ok(best)
}

/// A face's point nearest r (units from its lattice point (I, J)), as either chart's nearest() finds it
fn nearest(chart: &Chart, f: usize, i: &IBig, j: &IBig, n: &IBig, r: V3) -> Result<Nearest, Stop> {
    match chart {
        Chart::Flat(flat) => Ok(flat.nearest(f, i, j, n, r)),
        Chart::Smooth(smooth) => smooth.nearest(f, i, j, n, r),
    }
}

/// The point of the surface nearest map point p, from a search of every face (global_face()) and the walk from the
/// face it finds: the nearest part of the whole body, where below() walks from where it's told to start and stays on
/// the part it's over (a knot's strand, with another a hair away). Not on a level of 2^GLOBAL_BITS cells across or
/// more, where the search's floats can't tell the level's points apart.
pub fn below_anywhere(mesh: &Mesh, chart: &Chart, search: &Search, world: &World, p: V3) -> Result<Below, Stop> {
    if chart.len() != mesh.len() || search.middle.len() != mesh.len() || search.radius.len() != mesh.len() {
        return bad("a chart, search or mesh of other faces");
    }
    if world.n >= (IBig::ONE << GLOBAL_BITS) {
        return bad("a level too fine for a search of every face");
    }
    let q = [p[0] / world.rho, p[1] / world.rho, p[2] / world.rho];
    let start = global_face(mesh, chart, search, world, q)?;
    below(mesh, chart, search, world, p, Some(start))
}

/// The point of the surface nearest map point p (from the anchor's point; map units), walked to from the anchor's
/// point, or from start (face, I, J: a point of the world's level there), as the add-on's Below finds it.
pub fn below(
    mesh: &Mesh,
    chart: &Chart,
    search: &Search,
    world: &World,
    p: V3,
    start: Option<(usize, IBig, IBig)>,
) -> Result<Below, Stop> {
    walked(mesh, chart, search, world, p, start, true)
}

/// ... and whether a start far from the point may be left for the face the search of every face finds, on any of the
/// mesh's parts
fn walked(
    mesh: &Mesh,
    chart: &Chart,
    search: &Search,
    world: &World,
    p: V3,
    start: Option<(usize, IBig, IBig)>,
    anywhere: bool,
) -> Result<Below, Stop> {
    if chart.len() != mesh.len() || search.middle.len() != mesh.len() || search.radius.len() != mesh.len() {
        return bad("a chart, search or mesh of other faces");
    }
    let n = &world.n;
    let n_float = int_float(n);
    let q = [p[0] / world.rho, p[1] / world.rho, p[2] / world.rho];
    let from_foot = start.is_some();
    let (mut f, mut ub, mut vb, mut base_offset) = match start {
        Some((f, i, j)) => {
            let offset = world.offset(chart, f, &i, &j)?;
            // A start far from the point (FAR_START of its face's ball's radius off, on a level the search of every
            // face reaches): from that search instead. The walk crosses a side at a time, WALK_HOPS at most: from a
            // face a dozen off it ended on a face on the way, thousands of units from the foot (the smooth Darb
            // torus, a point 0.5 over a face 200 faces from the start: 11693), at 1 to 7 ms a call on an M1 where the
            // search of every face takes 0.05. A host starts each call from its last foot, and a drone high over a map
            // and fast moves its foot many faces a tick: three calls a frame (the tick's, the flight's two steps),
            // 50 to 120 ms of a frame in the headset as a climb reached a map's top (the user's flight of 10
            // December 2026).
            let apart = norm([q[0] - offset[0], q[1] - offset[1], q[2] - offset[2]]);
            let far = anywhere && *n < (IBig::ONE << GLOBAL_BITS) && apart > FAR_START * search.radius[f] * n_float;
            let nearer = if far { found_nearer(mesh, chart, search, world, q, apart)? } else { None };
            nearer.unwrap_or((f, i, j, offset))
        }
        None => {
            let (f, i, j) = (world.face, world.u.clone(), world.v.clone());
            let reach = if *n < (IBig::ONE << GLOBAL_BITS) {
                WALK_REACH.min(WALK_SHARE * mesh.sigma_lo(f) * n_float)
            } else {
                f64::INFINITY
            };
            let nearer = if norm(q) > reach { found_nearer(mesh, chart, search, world, q, norm(q))? } else { None };
            nearer.unwrap_or((f, i, j, [0.0; 3]))
        }
    };
    // (where the walk starts, and whether from the last foot: what the vertex fix's looks round a vertex go by)
    let first = (f, ub.clone(), vb.clone());
    let mut best: Option<Looked> = None;
    let mut visited = vec![false; mesh.len()];
    for _hop in 0..WALK_HOPS {
        visited[f] = true;
        let r = [q[0] - base_offset[0], q[1] - base_offset[1], q[2] - base_offset[2]];
        let found = nearest(chart, f, &ub, &vb, n, r)?;
        let x = found.place;
        let square = (x[0] - r[0]).powi(2) + (x[1] - r[1]).powi(2) + (x[2] - r[2]).powi(2);
        if best.as_ref().is_none_or(|b| square < b.square) {
            let (base, straight) = ((ub.clone(), vb.clone()), found.straight);
            best = Some(Looked { square, face: f, base, d: found.d, base_offset, place: x, straight });
        }
        let Some(&s) = found.past.first() else { break };
        // Across the side the face's nearest point is furthest past, if there's a face there not yet looked at
        let Some(g) = mesh.across(f, s) else { break };
        if visited[g] {
            break;
        }
        let Some((gi, gj)) = across_from(mesh, n, f, (&ub, &vb), found.d, s, g) else { break };
        f = g;
        ub = gi;
        vb = gj;
        base_offset = world.offset(chart, f, &ub, &vb)?;
    }
    if chart.flat()
        && let Some(at) = best.take()
    {
        best = Some(round_about(mesh, chart, world, q, at, visited, from_foot)?);
    }
    // On a chart with the vertex fix:
    // - Past 2^CORNER_BITS cells across a face, a point found from far off (REBASE_CELLS cells, or REBASE_UNITS units:
    //   by a vertex of many faces a cell is a great many units deep down) is searched for again from the level's point
    //   nearest it (settled). A point's place is told from its base in floats, which hold a height only so far:
    //   measured from a corner's own point, as this did at first for every point within 1e-2 of the face of a corner, a
    //   foot 5e-3 of a face away came out 2.66 to 3.61 for 3 at 2^50 cells (2.7e12 cells off at 2^40: a float's last
    //   digit there is 5e-4 units), every other tick millions of units off, or with a far point the search from the
    //   corner ended on (a review, 10 December 2026). The search there is the exact leaves' wherever the base is
    //   (smooth.rs's nearest()), so the nearest point of the level is as good a base as the corner.
    // - A nearest point on a corner of its face: the surface about a vertex is every face that has it, not only those
    //   the walk crosses a side to (a face by a vertex alone is no neighbour): each other face is looked at from the
    //   vertex, and a nearer point of one taken (the smooth Darb torus, 9 December 2026: the dive's foot stuck on a
    //   vertex of face 1648 while the drone was on the surface of face 594 a few cells from it; the height 7 for 0).
    // - Also for a point only near a corner (within 1e-2 of the face of it), past 2^CORNER_BITS cells. The exact search
    //   goes a leaf at a time: from a base on one face round a vertex it ends short of a foot on another, and the
    //   walk stays where its face's nearest point is inside the face; from the vertex itself the search's rungs reach
    //   any distance. So a walk started on another face round the vertex is found again from the vertex: one started
    //   from the search of every face, whose floats by a vertex of many faces can start it there (the camera 3 over
    //   face 594, 60 cells from its vertex at 2^39: the walk ended on face 1794, 72601 off), and a flight across a
    //   vertex, each tick started from the last foot (half a height a tick across face 1363's at 2^45 cells and
    //   deeper: 3.3 to 8.9 for 3 on the far side, thousands off across face 594's, while this was only up to
    //   2^GLOBAL_BITS: core 0.25.0). The face the point is on is looked at from the vertex too, unless it was.
    //   Each look is a point of the surface, taken only if it's nearer and measured from near enough to say so
    //   (settled first if it may be).
    if matches!(chart, Chart::Smooth(smooth) if smooth.vertex_fix) {
        let deep = n.bit_len() > smooth::CORNER_BITS;
        let look = |g: usize, i: &IBig, j: &IBig| -> Result<Looked, Stop> {
            let offset = world.offset(chart, g, i, j)?;
            let r = [q[0] - offset[0], q[1] - offset[1], q[2] - offset[2]];
            let found = nearest(chart, g, i, j, n, r)?;
            let x = found.place;
            let square = (x[0] - r[0]).powi(2) + (x[1] - r[1]).powi(2) + (x[2] - r[2]).powi(2);
            let (base, straight) = ((i.clone(), j.clone()), found.straight);
            Ok(Looked { square, face: g, base, d: found.d, base_offset: offset, place: x, straight })
        };
        // (a foot within half a cell of its base has no nearer point of the level: a cell by a vertex of many faces can
        // be more than REBASE_UNITS across; nor is one within REBASE_NEAR of it to be told any better, however many cells
        // that is: by a vertex of three faces they are 1e-24 units at 2^150, and a foot told from the cell nearest it
        // was a float's rounding off again, 1e7 cells, and its face passed over for the vertex)
        let far = |at: &Looked| {
            let (cells, units) = (at.d[0].abs().max(at.d[1].abs()), norm(at.place));
            deep && !(cells <= 0.5 || units <= REBASE_NEAR || cells <= REBASE_CELLS && units <= REBASE_UNITS)
        };
        // A look found from far off made again from the level's point nearest its foot, in its face
        let settled = |mut at: Looked| -> Result<Looked, Stop> {
            for _pass in 0..REBASE_PASSES {
                if !(deep && at.d[0].is_finite() && at.d[1].is_finite()) {
                    break;
                }
                let [i, j] = beside(mesh.sides(at.face), &at.base, at.d, n);
                // (one whose nearest point of the level is a corner is always told from there: by a vertex of many faces
                // the surface is searched inside a cell from the vertex alone, Smooth::halvings_beside_vertex())
                let corner = (i == IBig::ZERO || i == *n) && (j == IBig::ZERO || j == *n);
                if (&i, &j) == (&at.base.0, &at.base.1) || !(far(&at) || corner) {
                    break;
                }
                at = look(at.face, &i, &j)?;
            }
            Ok(at)
        };
        if let Some(at) = best.take() {
            best = Some(settled(at)?);
        }
        if let Some(at) = best.as_ref() {
            let count = int_float(n);
            let (fu, fv) = (quotient(&at.base.0, n) + at.d[0] / count, quotient(&at.base.1, n) + at.d[1] / count);
            let (ru, rv) = (if fu < 0.5 { 0.0 } else { 1.0 }, if fv < 0.5 { 0.0 } else { 1.0 });
            let (cu, cv) =
                (if ru == 0.0 { IBig::ZERO } else { n.clone() }, if rv == 0.0 { IBig::ZERO } else { n.clone() });
            let corner = !(mesh.sides(at.face) == 3 && ru == 1.0 && rv == 1.0);
            let on_corner = corner
                && at.base.0.clone() + round_whole(at.d[0]) == cu
                && at.base.1.clone() + round_whole(at.d[1]) == cv
                && (at.d[0] - round_even(at.d[0])).abs() < 1e-6
                && (at.d[1] - round_even(at.d[1])).abs() < 1e-6;
            // (not where the point is the last foot's face's, found from the last foot's base, which isn't a corner's:
            // the walk went on from a point found right, and the looks are a search of each face round the vertex a
            // tick; elsewhere the walk may be on another face than the foot: started afresh, or from a vertex, or
            // across a side, or found again from by a foot far from the last)
            let n_or_zero = |x: &IBig| *x == IBig::ZERO || x == n;
            let carried = from_foot
                && (at.face, &at.base.0, &at.base.1) == (first.0, &first.1, &first.2)
                && !(n_or_zero(&first.1) && n_or_zero(&first.2));
            let off = (fu - ru).abs() + (fv - rv).abs();
            // (shallow, the floats' search stops a hair off a vertex, not on it: by one of three faces, where steps
            // shrink as the way to it does, up to some 1e-7 of the face off)
            let near_corner = corner && if deep { !carried && off < 1e-2 } else { off < BY_VERTEX };
            // (nor where the camera is straight over the point: that is its foot, whichever face it's on. Deep down the
            // surface about it is as good as flat, and a flight by a vertex searched every face round it each tick)
            if (on_corner || near_corner) && !(deep && at.straight) {
                let key: Key = mesh.key(at.face, &cu, &cv, n);
                let from = at.face;
                // (its own face too, unless the point is the look from the vertex already)
                let own = !(on_corner || (&at.base.0, &at.base.1) == (&cu, &cv));
                // (the vertex where the face puts it: another face's corner for the same key must be there too)
                let vertex = world.offset(chart, from, &cu, &cv)?;
                for g in 0..mesh.len() {
                    if g == from && !own {
                        continue;
                    }
                    let Some((gi, gj)) = mesh.param_in(&key, n, g) else { continue };
                    let offset = world.offset(chart, g, &gi, &gj)?;
                    let apart = ((offset[0] - vertex[0]).powi(2)
                        + (offset[1] - vertex[1]).powi(2)
                        + (offset[2] - vertex[2]).powi(2))
                    .sqrt();
                    if !(apart <= 1e-3 + 1e-9 * norm(vertex)) {
                        continue;
                    }
                    let mut other = look(g, &gi, &gj)?;
                    let least = best.as_ref().map_or(f64::INFINITY, |b| b.square);
                    if far(&other) {
                        // (measured from too far to say: made again from by its foot if it may be the nearer, a
                        // float's last digits of its place and the camera's from the vertex allowed for)
                        let coarse = 64.0 * f64::EPSILON * (norm(other.place) + norm(q) + norm(offset));
                        if !((other.square.sqrt() - coarse).max(0.0).powi(2) < least) {
                            continue;
                        }
                        other = settled(other)?;
                        if far(&other) {
                            continue;
                        }
                    }
                    if other.square < least {
                        best = Some(other);
                    }
                }
            }
        }
    }
    let Looked { face: f, base: (ub, vb), d, base_offset, place: x, .. } = best.expect("at least one face looked at");
    let foot = [base_offset[0] + x[0], base_offset[1] + x[1], base_offset[2] + x[2]];
    let inv_n = quotient(&IBig::ONE, n);
    let u = (quotient(&ub, n) + d[0] * inv_n).clamp(0.0, 1.0);
    let v = (quotient(&vb, n) + d[1] * inv_n).clamp(0.0, 1.0);
    let border = matches!(chart, Chart::Smooth(smooth) if smooth.border);
    let normal = if border { None } else { Some(chart.normals(&[f as i64], &[u], &[v])?[0]) };
    let out = [q[0] - foot[0], q[1] - foot[1], q[2] - foot[2]];
    let distance = norm(out);
    let height = match normal {
        Some(nm) if out[0] * nm[0] + out[1] * nm[1] + out[2] * nm[2] < 0.0 => -distance,
        _ => distance,
    };
    Ok(Below { face: f, base: (ub, vb), d, base_offset, foot, normal, height })
}

/// The level's point of a face's side s nearest a point of the face (d steps from its base), in the face across it, g
fn across_from(
    mesh: &Mesh,
    n: &IBig,
    f: usize,
    (ub, vb): (&IBig, &IBig),
    d: [f64; 2],
    s: usize,
    g: usize,
) -> Option<(IBig, IBig)> {
    let k = mesh.sides(f);
    let (steps, from) = match (k, s) {
        (_, 0) => (d[0], ub.clone()),
        (_, 1) => (d[1], vb.clone()),
        (4, 2) => (-d[0], n - ub),
        _ => (-d[1], n - vb),
    };
    let t = (from + round_whole(steps)).clamp(IBig::ZERO, n.clone());
    let (i, j) = Mesh::side_point(k, s, &t, n);
    mesh.param_in(&mesh.key(f, &i, &j, n), n, g)
}

/// The nearest point a walk over a flat chart's faces found, or a nearer one of a face beside its own: the walk goes
/// on only across the side it's furthest past, and ends where the point is straight over a face. By a corner where the
/// faces fold up and down the next dip was nearer, up to 2.7 times; along an open mesh's rim the foot stayed on a corner
/// till the drone was as far along as it was out; and a drone over a room's floor never saw its wall, and flew through
/// it (the whole repo's review and crates/surface's random dives, 25 December 2026). Every face that shares a side or a
/// corner with the point's is looked at from there, and then those beside a nearer one's.
///
/// From the last foot a nearer one is taken only by DIP: right between two dips, or two walls, the foot would go from
/// one to the other and back tick after tick, and every build round it.
fn round_about(
    mesh: &Mesh,
    chart: &Chart,
    world: &World,
    q: V3,
    mut at: Looked,
    mut visited: Vec<bool>,
    from_foot: bool,
) -> Result<Looked, Stop> {
    let n = &world.n;
    let hold = if from_foot { (1.0 - DIP).powi(2) } else { 1.0 };
    let mut least = hold * at.square;
    loop {
        let f = at.face;
        let sides = (0..mesh.sides(f)).filter_map(|s| {
            let g = mesh.across(f, s)?;
            let (i, j) = across_from(mesh, n, f, (&at.base.0, &at.base.1), at.d, s, g)?;
            Some((g, i, j))
        });
        let corners = mesh.face_corners(f).iter().flat_map(|&v| mesh.params(&Key::Vertex(v), n));
        let mut nearer = None;
        for (g, i, j) in sides.chain(corners).collect::<Vec<_>>() {
            if visited[g] {
                continue;
            }
            let base_offset = world.offset(chart, g, &i, &j)?;
            let r = [0, 1, 2].map(|k| q[k] - base_offset[k]);
            if !(norm(r) <= BESIDE * at.square.sqrt()) {
                continue;
            }
            visited[g] = true;
            let found = nearest(chart, g, &i, &j, n, r)?;
            let square = (0..3).map(|k| (found.place[k] - r[k]).powi(2)).sum();
            if square < least {
                least = square;
                let (d, place, straight) = (found.d, found.place, found.straight);
                nearer = Some(Looked { square, face: g, base: (i, j), d, base_offset, place, straight });
            }
        }
        match nearer {
            Some(found) => at = found,
            None => return Ok(at),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shaded_cell_has_the_surfaces_own_normal_at_each_corner() {
        // A flat unit square and a bent one beside it (its far side lifted): the flat one's corners all have its plane's
        // normal, the bent one's turn with it, every one a unit, as many as the polygons' corners
        let positions =
            [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.3], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [2.0, 1.0, 0.3]];
        let faces = vec![vec![0, 1, 4, 3], vec![1, 2, 5, 4]];
        let flat = crate::chart::Bilinear::new(&positions, &faces).unwrap();
        let chart = Chart::Flat(&flat);
        let world = World::new(IBig::from(16), 1.0, 0, IBig::from(8), IBig::from(8));
        for f in 0..2 {
            let (cells, normals) = world.face_about_shaded(&chart, f, 4, [0.0, 0.0, 0.0], 40.0, 2).unwrap();
            assert!(!cells.is_empty());
            assert_eq!(
                cells.iter().map(Vec::len).collect::<Vec<_>>(),
                normals.iter().map(Vec::len).collect::<Vec<_>>()
            );
            for n in normals.iter().flatten() {
                assert!((n[0] * n[0] + n[1] * n[1] + n[2] * n[2] - 1.0).abs() < 1e-9, "{n:?}");
                if f == 0 {
                    assert!(n[0].abs() < 1e-9 && n[1].abs() < 1e-9, "the flat face's normal: {n:?}");
                } else {
                    assert!(n[0].abs() > 1e-3, "the bent face's normal leans: {n:?}");
                }
            }
        }
    }

    #[test]
    fn a_worlds_place_kept_through_a_loop_is_the_one_worked_out_again() {
        // Two unit squares side by side; today's world a point of the first, others here and there at other levels
        let positions =
            [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.3], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [2.0, 1.0, 0.3]];
        let faces = vec![vec![0, 1, 4, 3], vec![1, 2, 5, 4]];
        let flat = crate::chart::Bilinear::new(&positions, &faces).unwrap();
        let mesh = Mesh::new(faces, flat.sigma_lo.clone(), flat.sigma_hi.clone(), vec![0.0; 2]).unwrap();
        let chart = Chart::Flat(&flat);
        let others = ["7 2 1 15 4f", "12 2 0 4b3 815", "10 2 0 12d 205", "3 0 4 0 0", "9 1 1 a1 0"];
        let today = |text: &str| World::from_text(text, 0.37, 2, &mesh).unwrap().1;
        let mut kept = Places::default();
        // (a dive's loop, a second, a climb's back up two, another anchor (a recenter), a loop whose anchor moved a
        // cell, and back by another; each today's earlier ones asked for too: through a loop the same to the bit, else
        // to a rounding)
        let todays = [
            "10 2 0 12c 205",
            "11 2 0 258 40a",
            "12 2 0 4b0 814",
            "10 2 0 12c 205",
            "10 2 0 12b 207",
            "11 2 0 257 40f",
            "10 2 0 12b 207",
        ];
        let exact = [true, true, true, true, false, false, false];
        for (step, here) in todays.into_iter().enumerate() {
            let world = today(here);
            for other in others.into_iter().chain(todays[..step].iter().copied()) {
                let found = kept.place(&mesh, &chart, 2, here, &world, other).unwrap();
                let again = Places::default().place(&mesh, &chart, 2, here, &world, other).unwrap();
                let size = again.0.iter().fold(again.1, |m, x| m.max(x.abs()));
                let same = if exact[step] {
                    (0..3).all(|c| found.0[c].to_bits() == again.0[c].to_bits())
                        && found.1.to_bits() == again.1.to_bits()
                } else {
                    (0..3).all(|c| (found.0[c] - again.0[c]).abs() <= 1e-12 * size) && found.1 == again.1
                };
                assert!(same, "step {step}, {other} in {here}: kept {found:?}, worked out {again:?}");
            }
        }
        assert_eq!(
            loops_between(
                &(0, IBig::from(1024), IBig::from(300), IBig::from(517)),
                &(0, IBig::from(4096), IBig::from(1200), IBig::from(2068)),
                2
            ),
            Some(2)
        );
        assert_eq!(
            loops_between(
                &(0, IBig::from(4096), IBig::from(1200), IBig::from(2068)),
                &(0, IBig::from(1024), IBig::from(300), IBig::from(517)),
                2
            ),
            Some(-2)
        );
        assert_eq!(
            loops_between(
                &(0, IBig::from(1024), IBig::from(300), IBig::from(517)),
                &(0, IBig::from(2048), IBig::from(601), IBig::from(1034)),
                2
            ),
            None
        );
        assert_eq!(
            loops_between(
                &(0, IBig::from(1024), IBig::from(300), IBig::from(517)),
                &(1, IBig::from(2048), IBig::from(600), IBig::from(1034)),
                2
            ),
            None
        );
    }
}
