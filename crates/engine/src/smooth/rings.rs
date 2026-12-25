//! The surface by an extraordinary corner, in floats at any depth. A face is split toward such a corner for ever, and
//! what each split leaves by it is as good as the split before's, a fixed share as big (the corner's
//! [`OffCorners::shrink`]): the ring of regular pieces between two splits is the same patches over and over, told from
//! the corner's own point. So some splits down, where the rest of the surface no longer shows in them, every further
//! ring is that one, and a point by the corner is told as well a thousand halvings down as fifty, with nothing exact
//! worked out for it.
//!
//! It was worked out by fractions, down the face's tree from its root for each of a level's tiles' roots: a map saved
//! 600 halvings down over a corner of three faces stood for minutes as it was opened, all of its levels cut at once.

use super::steps::Wanted;
use super::*;
use std::collections::BTreeSet;

/// The first ring looked at for whether the next is the same but for its size
const SETTLED_FROM: usize = 32;
/// ... which it is where no coefficient is off by this share of the largest
const SETTLED: f64 = 1e-13;
/// A corner's rings tell a lattice about a point no further from it than this, in the face's parameters
const BY_CORNER: f64 = 0.25;
/// A step this share of the way to the corner or longer is the difference of its two ends told from the corner; a
/// shorter one its patch's own at its start, taken on a little past the patch's side (there the next patch is the same
/// to the second order): either way good to 1e-10 of the step
const SHORT: f64 = 1.0 / 131072.0;
/// A lattice's steps are told in floats by a ring whose pieces are at most 2^this of them across, and at least 2^-this
/// (a float's range is 2^1024 and 2^-1022)
const FLOAT_HALVINGS: i64 = 900;
/// A split's middle piece, of a triangle's
const MIDDLE: usize = 3;
/// How many rings are kept before they're all let go (some 2 KB each)
const RINGS_KEPT: usize = 4096;

/// The pieces between two splits toward a corner, by their numbers among the split's children: each one's patch from the
/// corner's point, over the shrink to the power of the splits above (the corner's own child has none)
#[derive(Debug, Clone)]
pub(super) struct Ring([Vec<f64>; 4]);

impl Ring {
    fn like(&self, other: &Ring) -> bool {
        let (here, there) = (self.0.concat(), other.0.concat());
        let most = here.iter().fold(0.0f64, |most, x| most.max(x.abs()));
        here.iter().zip(&there).all(|(a, b)| (a - b).abs() <= SETTLED * most)
    }
}

/// Where a point by a corner is: how many splits toward the corner are above its ring, which piece of the ring it's on,
/// and where on that
#[derive(Clone, Copy)]
struct At {
    ring: usize,
    piece: usize,
    st: [f64; 2],
}

/// A lattice by a corner of a face, which each split leaves `shrink` as big: its step is `h` 2^-`halvings` of the face's
/// parameters
struct Lattice {
    kind: Kind,
    corner: usize,
    shrink: f64,
    h: f64,
    halvings: i64,
}

/// How many more rings a walk toward a corner is followed for a point past the face's sides
const PAST: i64 = 8;
/// ... to pieces no smaller than this share of a lattice's step (steps.rs's walk: past that it takes the point for one
/// at a corner, and goes round to the face it's on)
const PAST_LEAST: f64 = 0.25;

impl Lattice {
    /// Whether the point `b` steps from the corner is on the face, its other corners far off
    fn holds(&self, b: [f64; 2]) -> bool {
        match (self.kind, self.corner) {
            (Kind::Quad, corner) => {
                let (u, v) = self.kind.corners()[corner];
                b[0] * (1.0 - 2.0 * u) >= 0.0 && b[1] * (1.0 - 2.0 * v) >= 0.0
            }
            (Kind::Triangle, 0) => b[0] >= 0.0 && b[1] >= 0.0,
            (Kind::Triangle, 1) => b[1] >= 0.0 && b[0] + b[1] <= 0.0,
            (Kind::Triangle, _) => b[0] >= 0.0 && b[0] + b[1] <= 0.0,
        }
    }

    /// Where the point `b` steps from the corner is, as a walk down the face's tree finds it: the first split whose
    /// child it's in isn't the corner's (a point past the face's sides is told by the face's own piece beside it, as
    /// that walk has it). None at the corner, for a point past the sides by no piece near enough its size, and at the
    /// face's own split, whose other children may have corners of their own.
    fn at(&self, b: [f64; 2]) -> Option<At> {
        let off = b[0].abs().max(b[1].abs()) * self.h;
        if !(off > 0.0 && off.is_finite()) {
            return None;
        }
        // (by the split it's a half to a whole of the piece off the corner at, in a triangle by the one above it)
        let first = (self.halvings - off.log2().floor() as i64 - 2).max(0);
        let (corner, children) = (self.kind.corners()[self.corner], self.kind.children());
        let holds = self.holds(b);
        let at = (first..first + PAST).find_map(|ring| {
            let step = ldexp(self.h, ring - self.halvings);
            if !holds && 2.0 * step * PAST_LEAST > 1.0 {
                return None;
            }
            let [s, t] = b.map(|b| step * b);
            let piece = self.kind.child(corner.0 + s, corner.1 + t);
            let ((os, ot), turn) = children[piece];
            // (from the piece's own corner: what's told apart by it is a whole number of halves, exactly)
            let st = [turn * (2.0 * corner.0 - os + 2.0 * s), turn * (2.0 * corner.1 - ot + 2.0 * t)];
            (piece != self.corner).then_some(At { ring: ring as usize, piece, st })
        })?;
        (at.ring > 0).then_some(at)
    }
}

impl Smooth {
    /// [`Smooth::offsets`]' points told by the rings of the corner (u, v) is by, those that can be: `out` theirs, and the
    /// numbers of the others
    pub(super) fn offsets_by_corner(
        &self,
        face: usize,
        (u, v, h): (&RBig, &RBig, &RBig),
        (gi, gj): (&[f64], &[f64]),
        out: &mut [V3],
    ) -> Result<Vec<usize>, Stop> {
        let all = || Ok((0..gi.len()).collect());
        let Some((lattice, from)) = self.by_corner(face, (u, v, h)) else { return all() };
        let (kind, halvings) = (lattice.kind, lattice.halvings);
        let root = lattice.at(from);
        let at_corner = from == [0.0; 2];
        if (root.is_none() && !at_corner) || !lattice.holds(from) {
            return all();
        }
        let points: Vec<([f64; 2], Option<At>)> = gi
            .iter()
            .zip(gj)
            .map(|(&i, &j)| {
                let b = [from[0] + i, from[1] + j];
                (b, lattice.at(b))
            })
            .collect();
        // Every ring asked for, those past where they settle once
        let rings: BTreeSet<usize> =
            root.iter().chain(points.iter().filter_map(|p| p.1.as_ref())).map(|at| at.ring).collect();
        let told = self.rings(face, &lattice, &rings)?;
        let n = self.order;
        let place = |at: &At| -> Option<V3> {
            let (ring, size) = told.get(&at.ring)?;
            Some(patch::value(&ring.0[at.piece], n, at.st[0], at.st[1], 0, 0).map(|x| x * size))
        };
        // The lattice's point's own patch about it, for what's near it beside the way to the corner
        let own = root.and_then(|at| {
            let (ring, size) = told.get(&at.ring)?;
            let mut e = shifted(&ring.0[at.piece], n, at.st[0], at.st[1]);
            e[..3].fill(0.0);
            let step = 2.0 * kind.children()[at.piece].1 * ldexp(lattice.h, at.ring as i64 - halvings);
            Some((at, e, *size, step, place(&at)?))
        });
        if own.is_none() && !at_corner {
            return all();
        }
        let short = SHORT * from[0].abs().max(from[1].abs());
        let mut left = Vec::new();
        for (row, (b, at)) in points.iter().enumerate() {
            let (i, j) = (gi[row], gj[row]);
            // (its place from the corner; none for a ring that isn't told)
            let here = at.as_ref().and_then(place);
            out[row] = match (&own, at) {
                (Some((from, e, size, step, _)), at)
                    if i.abs().max(j.abs()) < short
                        || at.is_some_and(|at| (at.ring, at.piece) == (from.ring, from.piece)) =>
                {
                    patch::value(e, n, step * i, step * j, 0, 0).map(|x| x * size)
                }
                (own, Some(_)) if here.is_some() => {
                    let (here, there) = (here.unwrap_or_default(), own.as_ref().map_or([0.0; 3], |own| own.4));
                    [0, 1, 2].map(|k| here[k] - there[k])
                }
                // (at the corner, or its offset's rounding off it)
                (own, None) if b[0].abs().max(b[1].abs()) <= 8.0 * f64::EPSILON * i.abs().max(j.abs()) => {
                    own.as_ref().map_or([0.0; 3], |own| own.4.map(|x| -x))
                }
                _ => {
                    left.push(row);
                    continue;
                }
            };
        }
        Ok(left)
    }

    /// Face f's point (u, v) from the point of the corner it's by, in units of h, and the corner's point, exactly; None
    /// for a point by no extraordinary corner, or that its rings don't tell
    pub(crate) fn off_corner_of(
        &self,
        face: usize,
        (u, v, h): (&RBig, &RBig, &RBig),
    ) -> Result<Option<(V3, [RBig; 3])>, Stop> {
        let Some((lattice, from)) = self.by_corner(face, (u, v, h)) else { return Ok(None) };
        if !lattice.holds(from) {
            return Ok(None);
        }
        if from == [0.0; 2] {
            return Ok(Some(([0.0; 3], self.corner_point(face, lattice.corner)?)));
        }
        let Some(at) = lattice.at(from) else { return Ok(None) };
        let told = self.rings(face, &lattice, &BTreeSet::from([at.ring]))?;
        let Some((ring, size)) = told.get(&at.ring) else { return Ok(None) };
        let off = patch::value(&ring.0[at.piece], self.order, at.st[0], at.st[1], 0, 0).map(|x| x * size);
        if !off.iter().all(|x| x.is_finite()) {
            return Ok(None);
        }
        Ok(Some((off, self.corner_point(face, lattice.corner)?)))
    }

    /// The point of a face's corner, exactly
    fn corner_point(&self, face: usize, corner: usize) -> Result<[RBig; 3], Stop> {
        let (u, v) = self.kinds[face].corners_whole()[corner];
        self.exact_point(face, &whole(u), &whole(v))
    }

    /// The lattice of steps of h by the extraordinary corner face f's point (u, v) is by, and where the point is on it
    /// from the corner; None by no such corner
    fn by_corner(&self, face: usize, (u, v, h): (&RBig, &RBig, &RBig)) -> Option<(Lattice, [f64; 2])> {
        let kind = self.kinds[face];
        let shrinks = self.off_corners.as_ref()?.shrink.get(face)?;
        let (corner, cu, cv) = kind.corners_whole().iter().enumerate().find_map(|(k, &(cu, cv))| {
            let off = [to_float(&(u - whole(cu))), to_float(&(v - whole(cv)))];
            (off[0].abs().max(off[1].abs()) < BY_CORNER).then_some((k, cu, cv))
        })?;
        let shrink = shrinks[corner];
        if !(shrink > 0.0) {
            return None;
        }
        let halvings = -bits_of(h);
        let lattice = Lattice { kind, corner, shrink, h: to_float(&(h * two_to(halvings))), halvings };
        let from = [to_float(&((u - whole(cu)) / h)), to_float(&((v - whole(cv)) / h))];
        (lattice.h.is_finite() && from.iter().all(|x| x.is_finite())).then_some((lattice, from))
    }

    /// These rings of the corner a lattice is by, those past where they settle once, each with how big its patches'
    /// numbers are in the lattice's steps; one that isn't all patches is left out, and one so much bigger or smaller than
    /// a step that floats don't hold its patches in steps
    fn rings(
        &self,
        face: usize,
        lattice: &Lattice,
        rings: &BTreeSet<usize>,
    ) -> Result<BTreeMap<usize, (Arc<Ring>, f64)>, Stop> {
        let mut told = BTreeMap::new();
        let (corner, shrink) = (lattice.corner, lattice.shrink);
        let settled = match rings.last() {
            Some(&deepest) => self.settled(face, corner, shrink, deepest)?,
            None => return Ok(told),
        };
        for &ring in rings {
            let halvings = lattice.halvings - ring as i64;
            let size = (2.0 * shrink).powi(ring as i32) * ldexp(1.0 / lattice.h, halvings);
            if halvings > FLOAT_HALVINGS || !(size > ldexp(1.0, -FLOAT_HALVINGS)) {
                continue;
            }
            if let Some(found) = self.ring(face, corner, shrink, ring.min(settled))? {
                told.insert(ring, (found, size));
            }
        }
        Ok(told)
    }

    /// How many splits down a corner's rings are one another's but for their size, or `most` where they aren't by then
    fn settled(&self, face: usize, corner: usize, shrink: f64, most: usize) -> Result<usize, Stop> {
        let mut depth = SETTLED_FROM;
        while depth < most {
            let here = self.ring(face, corner, shrink, depth)?;
            if let (Some(here), Some(next)) = (here, self.ring(face, corner, shrink, depth + 1)?)
                && here.like(&next)
            {
                return Ok(depth);
            }
            depth += depth / 2;
        }
        Ok(most)
    }

    /// The ring under so many splits toward a corner; None where one of its pieces isn't a patch (by a border)
    fn ring(&self, face: usize, corner: usize, shrink: f64, depth: usize) -> Result<Option<Arc<Ring>>, Stop> {
        let key = (face, corner, depth);
        if let Some(found) = self.trees.read().unwrap().rings.get(&key) {
            return Ok(found.clone());
        }
        let ring = self.ring_afresh(face, corner, shrink, depth)?.map(Arc::new);
        let mut trees = self.trees.write().unwrap();
        if trees.rings.len() >= RINGS_KEPT {
            trees.rings.clear();
        }
        trees.rings.insert(key, ring.clone());
        Ok(ring)
    }

    fn ring_afresh(&self, face: usize, corner: usize, shrink: f64, depth: usize) -> Result<Option<Ring>, Stop> {
        let point = self.corner_point(face, corner)?;
        let mut wanted = self.wanted();
        let found = self.leaves(face, corner, depth, &mut wanted)?;
        if wanted.any() {
            // (with every other ring's to where they're likely to settle: whoever asks a point by the corner asks for
            // others as it goes down to it, and starts again at each stop)
            for depth in 1..=SETTLED_FROM + 1 {
                self.leaves(face, corner, depth, &mut wanted)?;
            }
            wanted.all()?;
        }
        let Some(leaves) = found else { return Ok(None) };
        let mut ring = Ring(Default::default());
        // (the pieces are the shrink to the depth's power as big as the face's own: over that, near 1)
        let small = -(depth as f64) * shrink.log2();
        let (up, rest) = (small.floor(), (small - small.floor()).exp2());
        for (piece, patch, whole) in leaves {
            let c: Vec<f64> = (patch.c.iter().enumerate())
                .map(|(at, c)| {
                    let own = |under: &IBig| quotient(&(c << up as usize), under);
                    if at >= 3 {
                        return rest * own(&patch.d);
                    }
                    let (top, under) = (point[at].numerator(), IBig::from(point[at].denominator().clone()));
                    rest * quotient(&((c * &under - top * &patch.d) << up as usize), &(&patch.d * under))
                })
                .collect();
            ring.0[piece] = if whole { c } else { whole_of(&c, self.order, self.kinds[face].children()[MIDDLE]) };
        }
        Ok(Some(ring))
    }

    /// The patches of the pieces a corner's split under so many others leaves beside it: each one's number, and whether
    /// the patch is the piece's or its middle's (by a corner of three triangles the middle piece is no leaf, two of its
    /// patch's twelve points being the same one, and its own four are: they're all of one patch). None where one is
    /// neither, or a node of theirs is still wanted.
    fn leaves(
        &self,
        face: usize,
        corner: usize,
        depth: usize,
        wanted: &mut Wanted,
    ) -> Result<Option<Vec<(usize, Arc<ExactPatch>, bool)>>, Stop> {
        let (mut leaves, mut all) = (Vec::new(), true);
        for piece in (0..4).filter(|&piece| piece != corner) {
            let mut path = vec![corner as u8; depth];
            path.push(piece as u8);
            let Some(mut found) = wanted.had(self.exact_leaf(face, &path))? else {
                all = false;
                continue;
            };
            let whole = found.is_some() || self.kinds[face] == Kind::Quad || piece != MIDDLE;
            if !whole {
                path.push(MIDDLE as u8);
                found = wanted.had(self.exact_leaf(face, &path))?.flatten();
            }
            match found {
                Some(patch) => leaves.push((piece, patch, whole)),
                None => all = false,
            }
        }
        Ok(all.then_some(leaves))
    }
}

/// The patch of a piece from its child's, where the child's is all of it: the child's (s, t) are turn (2 s - o)
fn whole_of(c: &[f64], n: usize, ((os, ot), turn): ((f64, f64), f64)) -> Vec<f64> {
    let mut out = shifted(c, n, -turn * os, -turn * ot);
    for (at, x) in out.iter_mut().enumerate() {
        *x *= (2.0 * turn).powi((at / 3 / n + at / 3 % n) as i32);
    }
    out
}

/// 2^n as a fraction
fn two_to(n: i64) -> RBig {
    let power = RBig::from(IBig::ONE << n.unsigned_abs() as usize);
    if n < 0 { RBig::ONE / power } else { power }
}
