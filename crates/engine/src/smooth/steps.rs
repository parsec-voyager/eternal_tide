//! A lattice's steps on a smooth chart: the surface about a point in steps of a level's cell, exactly where floats
//! can't hold it (a border's fitted quadratic, a leaf's expansion about the point), and a tile's steps along it. Out
//! of smooth.rs (the code review's split of 16 December 2026), moved as it was.

use super::*;
use dashu::integer::UBig;
use std::collections::BTreeSet;

impl Smooth {
    /// By a border between quads and triangles (no polynomial piece there): the surface about face f's point (U, V)
    /// in steps of h, its terms up to the second (of gi, gj, gi^2, gi gj, gj^2: three numbers each), a quadratic
    /// fitted to its exact points a step or two round it, on the face (in toward it at a side): the add-on's
    /// _difference_expansion(). Steps of h, or halves of it till a stencil of them fits on the face (a coarse
    /// level's step is the face's side).
    pub(super) fn difference_fit(&self, face: usize, u: &RBig, v: &RBig, h: &RBig) -> Result<[V3; 5], Stop> {
        let kind = self.kinds[face];
        let mut stencils: Vec<Vec<(i64, i64)>> =
            vec![[-1, 0, 1].iter().flat_map(|&i| [-1, 0, 1].map(|j| (i, j))).collect()];
        for d1 in [(1, 0), (-1, 0), (-1, 1), (1, -1)] {
            for d2 in [(0, 1), (0, -1), (-1, 1), (1, -1)] {
                if d1 != d2 && d1.0 * d2.1 - d1.1 * d2.0 != 0 {
                    let points = (0..3i64).flat_map(|i| (0..3i64).filter(move |j| i + j <= 2).map(move |j| (i, j)));
                    stencils.push(points.map(|(i, j)| (i * d1.0 + j * d2.0, i * d1.1 + j * d2.1)).collect());
                }
            }
        }
        let at = |i: i64, j: i64, delta: &RBig| (u + whole(i) * delta, v + whole(j) * delta);
        let mut delta = h.clone();
        let points = loop {
            let fits = |stencil: &&Vec<(i64, i64)>| {
                stencil.iter().all(|&(i, j)| {
                    let (s, t) = at(i, j, &delta);
                    kind.holds(&s, &t)
                })
            };
            if let Some(stencil) = stencils.iter().find(fits) {
                break stencil;
            }
            delta /= whole(2);
        };
        let s0 = self.exact_point(face, u, v)?;
        // The normal equations of the fit (five unknowns, five to eight points)
        let (mut gram, mut right) = ([[0.0f64; 5]; 5], [[0.0f64; 3]; 5]);
        for &(i, j) in points.iter().filter(|&&p| p != (0, 0)) {
            let (s, t) = at(i, j, &delta);
            let p = self.exact_point(face, &s, &t)?;
            let (gi, gj) = (to_float(&(whole(i) * &delta / h)), to_float(&(whole(j) * &delta / h)));
            let row = [gi, gj, gi * gi, gi * gj, gj * gj];
            let value = [0, 1, 2].map(|k| to_float(&((&p[k] - &s0[k]) / h)));
            for a in 0..5 {
                for b in 0..5 {
                    gram[a][b] += row[a] * row[b];
                }
                for k in 0..3 {
                    right[a][k] += row[a] * value[k];
                }
            }
        }
        // (Gauss's elimination, the biggest pivot first; a column with none left is a term the points don't tell: 0)
        let mut fit = [[0.0f64; 3]; 5];
        let mut order = Vec::new();
        for column in 0..5 {
            let from = order.len();
            let Some(pivot) = (from..5).max_by(|&a, &b| gram[a][column].abs().total_cmp(&gram[b][column].abs())) else {
                break;
            };
            if !(gram[pivot][column].abs() > 1e-12) {
                continue;
            }
            gram.swap(from, pivot);
            right.swap(from, pivot);
            for row in 0..5 {
                if row != from {
                    let factor = gram[row][column] / gram[from][column];
                    for c in 0..5 {
                        gram[row][c] -= factor * gram[from][c];
                    }
                    for k in 0..3 {
                        right[row][k] -= factor * right[from][k];
                    }
                }
            }
            order.push(column);
        }
        for (row, &column) in order.iter().enumerate() {
            fit[column] = right[row].map(|x| x / gram[row][column]);
        }
        Ok(fit)
    }
}

// ----- a lattice's steps, exactly -----

/// A fraction as the nearest float.
pub(super) fn to_float(x: &RBig) -> f64 {
    quotient(x.numerator(), &IBig::from(x.denominator().clone()))
}

/// A float as the fraction it is.
pub(crate) fn of_float(x: f64) -> Result<RBig, Stop> {
    let (top, shift) = integer_ratio(x).ok_or_else(|| Stop::Bad("an offset that isn't a number".into()))?;
    Ok(RBig::from(top) / RBig::from(IBig::ONE << shift))
}

/// A polynomial's coefficients (of u^a v^b, n x n x 3) about (u0, v0): the coefficients of du^a dv^b.
pub(crate) fn shifted(coefficients: &[f64], n: usize, u0: f64, v0: f64) -> Vec<f64> {
    let binomial = |i: usize, a: usize| -> f64 { (0..a).fold(1.0, |c, k| c * (i - k) as f64 / (k + 1) as f64).round() };
    let up: Vec<f64> = (0..n).map(|k| u0.powf(k as f64)).collect();
    let vp: Vec<f64> = (0..n).map(|k| v0.powf(k as f64)).collect();
    let mut out = vec![0.0; n * n * 3];
    for i in 0..n {
        for j in 0..n {
            let c = &coefficients[(i * n + j) * 3..(i * n + j) * 3 + 3];
            if c.iter().all(|&x| x == 0.0) {
                continue;
            }
            for a in 0..=i {
                let ka = binomial(i, a) * up[i - a];
                for b in 0..=j {
                    let k = ka * binomial(j, b) * vp[j - b];
                    for (x, value) in c.iter().enumerate() {
                        out[(a * n + b) * 3 + x] += k * value;
                    }
                }
            }
        }
    }
    out
}

/// A piece 2^-SMALL_PIECE of its face across, or whose coefficients are all under that, is taken in floats 2^up times
/// itself (ExactLeaf::floats())
const SMALL_PIECE: usize = 900;

impl ExactLeaf {
    /// The patch's coefficients as floats (each a whole number over a whole number, rounded once) times 2^up, and up:
    /// 0, or for a piece so small beside its face that they or a step over its size would be past a float's range
    /// (2^-1022) what makes the largest about 1 (the constant ones apart: 0 here, an expansion has its point exactly).
    fn floats(&self) -> (Vec<f64>, usize) {
        let (c, d) = (&self.patch.c, &self.patch.d);
        let bits = c[3..].iter().map(|c| c.bit_len()).max().unwrap_or(0);
        let under = d.bit_len().saturating_sub(bits);
        if under < SMALL_PIECE && -bits_of(&self.size) < SMALL_PIECE as i64 {
            return (c.iter().map(|c| quotient(c, d)).collect(), 0);
        }
        let float = |(k, c): (usize, &IBig)| if k < 3 { 0.0 } else { quotient(&(c << under), d) };
        (c.iter().enumerate().map(float).collect(), under)
    }

    /// About the face's point (U, V) + h anchor (a point of this leaf's near the points asked), in steps of h: (E, c),
    /// so the point h (gi, gj) from (U, V) is S0 + h (c + sum E[a][b] (gi - anchor_0)^a (gj - anchor_1)^b): this
    /// patch's Taylor coefficients at the anchor in floats (about a point inside the piece nothing cancels), and
    /// the exact difference of its value there from the surface's at (U, V) (S0), over h, rounded once: a few steps
    /// of h, as small as 2^-1000 of the face. With `strides`, (gi - anchor) in strides of so many steps, the third
    /// returned: 1 but where the powers of an offset within reach may pass a float's range (stride_of()).
    pub(super) fn expansion(
        &self,
        n: usize,
        u: &RBig,
        v: &RBig,
        h: &RBig,
        s0: &[RBig; 3],
        anchor: [f64; 2],
        strides: bool,
    ) -> Result<(Vec<f64>, V3, f64), Stop> {
        let (s, t) = self.local(&(u + h * of_float(anchor[0])?), &(v + h * of_float(anchor[1])?));
        let (floats, up) = self.floats();
        let mut e = shifted(&floats, n, to_float(&s), to_float(&t));
        // h^(a + b - 1) step^(a + b), as step times (h step)^(a + b - 1): h step, the lattice's step in the piece's
        // own parameters, is a number of ordinary size, where step's powers alone overflow (a piece 2^-130 of its
        // face across, a quartic's eighth power); step over the coefficients' 2^up
        let size = quotient(&(self.size.numerator() << up), &IBig::from(self.size.denominator().clone()));
        let step = self.sign as f64 / size;
        let ratio = to_float(&(h * whole(self.sign) / &self.size));
        let stride = if strides { stride_of(&e, n, step, ratio) } else { 1.0 };
        for a in 0..n {
            for b in 0..n {
                let k = if a + b > 0 { step * stride * (ratio * stride).powf((a + b) as f64 - 1.0) } else { 0.0 };
                for x in 0..3 {
                    e[(a * n + b) * 3 + x] *= k;
                }
            }
        }
        let value = exact_value(&self.patch, n, &s, &t);
        let c = [0, 1, 2].map(|i| to_float(&((&value[i] - &s0[i]) / h)));
        Ok((e, c, stride))
    }
}

/// A piece's offsets are taken in steps while a unit, or the piece where it's smaller, is no more steps than this:
/// their eighth powers are well inside a float's range a thousand units off
const STRIDE_LEAST: f64 = 18_446_744_073_709_551_616.0;

/// How many of the lattice's steps an offset on a piece is taken in at a time (ExactLeaf::expansion(): e, its
/// coefficients in its own parameters; step and ratio, a step in them over h and whole): 1, or by a vertex of few faces
/// deep down, where a step is far under a unit, about as many as a unit is or the piece has across, the less; a power
/// of 2, so nothing's rounded for it. A foot was 3.4e38 steps off a vertex of three faces 250 halvings down the smooth
/// Darb torus, that to the eighth past a float's range and the coefficient it's times 0: the piece had no point there,
/// and the search ended short of it (1 random point in 3 wrong; 3 in 4 at 300 halvings; 23 December 2026).
fn stride_of(e: &[f64], n: usize, step: f64, ratio: f64) -> f64 {
    let length = |x: &[f64]| (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt() * step.abs();
    let unit = 1.0 / length(&e[n * 3..n * 3 + 3]).max(length(&e[3..6]));
    let steps = unit.min(1.0 / ratio.abs());
    if steps.is_finite() && steps > STRIDE_LEAST { 2f64.powi(steps.log2().floor() as i32) } else { 1.0 }
}

impl Smooth {
    /// What's at a node of a face's exact tree: its leaf (None: a split).
    pub(super) fn exact_leaf(&self, face: usize, path: &[u8]) -> Result<Option<Arc<ExactPatch>>, Stop> {
        match self.trees.read().unwrap().exact.get(&(face, path.to_vec())) {
            Some(ExactNode::Leaf(patch)) => Ok(Some(patch.clone())),
            Some(ExactNode::Split(_)) => Ok(None),
            None => Err(Stop::Need(Need::Node(face, path.to_vec()))),
        }
    }

    /// An irregular face's points (U, V) + h (gi, gj) (exact base and step, small float offsets in steps) from its
    /// point at (U, V), over h: three floats each. A leaf's points from its patch's expansion about a point of its
    /// own among them; a point within h / 8 of an extraordinary vertex exactly, on its own. On a chart with the vertex fix
    /// those by such a vertex are told by its rings instead ([`super::rings`]).
    pub fn offsets(&self, face: usize, u: &RBig, v: &RBig, h: &RBig, gi: &[f64], gj: &[f64]) -> Result<Vec<V3>, Stop> {
        if face >= self.len() || gj.len() != gi.len() {
            return bad("a face the chart hasn't, or offsets that don't pair");
        }
        if *h == RBig::ZERO {
            return bad("a lattice with no step");
        }
        let (kind, n) = (self.kinds[face], self.order);
        let mut out = vec![[0.0; 3]; gi.len()];
        // By an extraordinary corner in floats, those that can be ([`super::rings`])
        let rows = if self.vertex_fix {
            self.offsets_by_corner(face, (u, v, h), (gi, gj), &mut out)?
        } else {
            (0..gi.len()).collect()
        };
        if rows.is_empty() {
            return Ok(out);
        }
        let s0 = self.exact_point(face, u, v)?;
        let (half, two, four) = (half(), whole(2), whole(4));
        // Down the tree: a node's own parameters of the points are A + B (gi, gj), A exact, B its step: which child
        // each is in, from the middle's place in steps, (1/2 - A) / B, exactly, then against the floats
        // (Past 2^WALK_BITS steps across a face the walk's are 2^low of them, B with them: steps_expansion())
        let low = usize::try_from(-bits_of(h)).unwrap_or(0).saturating_sub(WALK_BITS);
        let (share, many) = (ldexp(1.0, -(low as i64)), RBig::from(IBig::ONE << low));
        let four = four * &many;
        let mut stack: Vec<(Vec<u8>, Vec<usize>, RBig, RBig, RBig, ExactPlace)> =
            vec![(Vec::new(), rows, u.clone(), v.clone(), h * &many, ExactPlace::root())];
        // The nodes the walk came to and hasn't, on a chart with the vertex fix: it goes on past them, for all the points
        // need at once. A call is made again from its start for each need: right by a corner of three faces a cut of
        // 160,000 tiles asked for 148, one at a time, a sixth of a second each.
        let mut wanted = self.wanted();
        while let Some((path, rows, a_s, a_t, b, place)) = stack.pop() {
            if rows.is_empty() {
                continue;
            }
            let Some(found) = wanted.had(self.exact_leaf(face, &path))? else { continue };
            if let Some(patch) = found {
                if wanted.any() {
                    continue;
                }
                // Expanded about a point of the leaf's own among these (the middle one asked, in whole steps)
                let leaf = place.leaf(patch);
                let middle = rows[rows.len() / 2];
                let anchor = [gi[middle].round_ties_even(), gj[middle].round_ties_even()];
                let (mut e, c, _) = leaf.expansion(n, u, v, h, &s0, anchor, false)?;
                e[..3].fill(0.0);
                for &row in &rows {
                    let sum = patch::value(&e, n, gi[row] - anchor[0], gj[row] - anchor[1], 0, 0);
                    out[row] = [c[0] + sum[0], c[1] + sum[1], c[2] + sum[2]];
                }
                continue;
            }
            let positive = b > RBig::ZERO;
            let sign = if positive { 1.0 } else { -1.0 };
            let (middle_s, middle_t) = (to_float(&((&half - &a_s) / &b)), to_float(&((&half - &a_t) / &b)));
            let size = if positive { b.clone() } else { -b.clone() };
            let half_steps = to_float(&(&half / &size));
            let mut parts: [Vec<usize>; 4] = Default::default();
            for &row in &rows {
                let (ds, dt) = (sign * (gi[row] * share - middle_s), sign * (gj[row] * share - middle_t));
                let c = match kind {
                    Kind::Quad => match (ds >= 0.0, dt >= 0.0) {
                        (true, true) => 2,
                        (true, false) => 1,
                        (false, true) => 3,
                        (false, false) => 0,
                    },
                    Kind::Triangle => {
                        if ds >= 0.0 {
                            1
                        } else if dt >= 0.0 {
                            2
                        } else if ds + dt < -half_steps {
                            0
                        } else {
                            3
                        }
                    }
                };
                parts[c].push(row);
            }
            for (c, child) in kind.children().into_iter().enumerate() {
                let sub = std::mem::take(&mut parts[c]);
                if sub.is_empty() {
                    continue;
                }
                let mut down = path.clone();
                down.push(c as u8);
                // (A child under h / 8: |B|, h over the node's size, past 4)
                let near_vertex = if size > four {
                    let Some(leaf) = wanted.had(self.exact_leaf(face, &down))? else { continue };
                    leaf.is_none()
                } else {
                    false
                };
                if near_vertex {
                    // Within h / 8 of an extraordinary vertex (at it, on a lattice): exactly, a point at a time
                    for row in sub {
                        let (gi, gj) = (gi[row], gj[row]);
                        let (mut at_u, mut at_v) = (u + h * of_float(gi)?, v + h * of_float(gj)?);
                        if self.vertex_fix {
                            // (one its offset's rounding off the vertex is the vertex: placed where it was, it walked
                            // some fifty nodes of its face's tree down, each a round of the caller's)
                            let rounding = 8.0 * f64::EPSILON * gi.abs().max(gj.abs());
                            let near = |x: &RBig, end: i64| to_float(&((x - whole(end)) / h)).abs() <= rounding;
                            let ends = kind.corners_whole().iter().copied();
                            for (a, b) in ends {
                                if near(&at_u, a) && near(&at_v, b) {
                                    (at_u, at_v) = (whole(a), whole(b));
                                    break;
                                }
                            }
                        }
                        let Some(p) = wanted.had(self.exact_point(face, &at_u, &at_v))? else { continue };
                        out[row] = [0, 1, 2].map(|k| to_float(&((&p[k] - &s0[k]) / h)));
                    }
                    continue;
                }
                let ((ou, ov), turn) = child;
                let (ou, ov, turn) = (whole(ou as i64), whole(ov as i64), whole(turn as i64));
                stack.push((
                    down,
                    sub,
                    &turn * (&two * &a_s - &ou),
                    &turn * (&two * &a_t - &ov),
                    &two * &turn * &b,
                    place.child(child),
                ));
            }
        }
        wanted.all()?;
        Ok(out)
    }

    /// The nodes a walk of many points comes to and hasn't, to note as it goes on past them: none yet
    pub(crate) fn wanted(&self) -> Wanted {
        Wanted { many: self.vertex_fix, nodes: BTreeSet::new() }
    }
}

/// The nodes of exact trees that a walk of many points came to and the chart hasn't: noted, the walk goes on past them,
/// and they're asked for all at once, as each need has the whole call made again from its start
#[derive(Default)]
pub(crate) struct Wanted {
    /// Whether whoever gives the chart its nodes knows such a need ([`Need::Nodes`]): on a chart with the vertex fix. On
    /// any other the first node wanted stops the walk
    many: bool,
    nodes: BTreeSet<(usize, Vec<u8>)>,
}

impl Wanted {
    /// What was found; None for a node the chart hasn't, noted
    pub(crate) fn had<T>(&mut self, found: Result<T, Stop>) -> Result<Option<T>, Stop> {
        match found {
            Err(Stop::Need(Need::Node(face, path))) if self.many => {
                self.nodes.insert((face, path));
                Ok(None)
            }
            Err(Stop::Need(Need::Nodes(nodes))) if self.many => {
                self.nodes.extend(nodes);
                Ok(None)
            }
            // (another need, with nodes wanted before it: it's come to again once they're given)
            Err(Stop::Need(_)) if !self.nodes.is_empty() => Ok(None),
            found => found.map(Some),
        }
    }

    pub(crate) fn any(&self) -> bool {
        !self.nodes.is_empty()
    }

    /// The end of the walk: a stop for all that was wanted, if anything was
    pub(crate) fn all(mut self) -> Result<(), Stop> {
        match self.nodes.len() {
            0 => Ok(()),
            1 => Err(Stop::Need(self.nodes.pop_first().map(|(face, path)| Need::Node(face, path)).expect("one"))),
            _ => Err(Stop::Need(Need::Nodes(self.nodes.into_iter().collect()))),
        }
    }
}

/// Where a node of an exact tree is in its face's parameters: whole numbers over 2^levels, their fractions made once at
/// a leaf (a fraction a level took its common factors out at each: 700 levels down most of a leaf's making, 1.8 ms)
#[derive(Debug, Clone)]
pub(super) struct ExactPlace {
    pub(super) u0: IBig,
    pub(super) v0: IBig,
    pub(super) levels: usize,
    pub(super) sign: i64,
}

impl ExactPlace {
    pub(super) fn root() -> ExactPlace {
        ExactPlace { u0: IBig::ZERO, v0: IBig::ZERO, levels: 0, sign: 1 }
    }

    /// The place of the node a path leads to: child() all the way down, but the digits of each number put together at
    /// once, those that add and those that take away
    pub(super) fn at(kind: Kind, path: &[u8]) -> ExactPlace {
        let children = kind.children();
        let levels = path.len();
        let mut digits = [[(); 2]; 2].map(|way| way.map(|_| vec![0u8; levels / 8 + 1]));
        let mut turned = false;
        for (level, &c) in path.iter().enumerate() {
            let ((ou, ov), turn) = children[c as usize];
            let digit = levels - 1 - level;
            for (way, o) in digits.iter_mut().zip([ou, ov]) {
                way[turned as usize][digit / 8] |= ((o != 0.0) as u8) << (digit % 8);
            }
            turned ^= turn < 0.0;
        }
        let [u0, v0] =
            digits.map(|[more, less]| IBig::from(UBig::from_le_bytes(&more)) - IBig::from(UBig::from_le_bytes(&less)));
        ExactPlace { u0, v0, levels, sign: if turned { -1 } else { 1 } }
    }

    /// A child's place, by where it is in its parent (Kind::children())
    pub(super) fn child(&self, ((ou, ov), turn): ((f64, f64), f64)) -> ExactPlace {
        let along = |at: &IBig, o: f64| (at << 1) + self.sign * o as i64;
        ExactPlace {
            u0: along(&self.u0, ou),
            v0: along(&self.v0, ov),
            levels: self.levels + 1,
            sign: if turn < 0.0 { -self.sign } else { self.sign },
        }
    }

    pub(super) fn leaf(self, patch: Arc<ExactPatch>) -> ExactLeaf {
        let over = |x: IBig| {
            // (their common factor's a power of two)
            let twos = x.trailing_zeros().unwrap_or(self.levels).min(self.levels);
            RBig::from_parts(x >> twos, UBig::ONE << (self.levels - twos))
        };
        ExactLeaf { patch, u0: over(self.u0), v0: over(self.v0), size: over(IBig::ONE), sign: self.sign }
    }
}

// ----- tiles' steps -----

/// A point tiles are stepped from: its face, and its (u, v) and what it's past those, their floats' bits
type From = (usize, [u64; 4]);

impl Smooth {
    /// A face's point at (u, v): evaluate()'s for one point, without its arrays (a coarse irregular face's tiles
    /// are stepped a point at a time: the arrays, three allocations a point, were a third of the frames builder's
    /// time on the smooth Darb torus, 15 December 2026). Past the face's sides, the surface's there.
    fn point(&self, face: usize, u: f64, v: f64, depth: usize) -> Result<V3, Stop> {
        if face >= self.len() {
            return bad(format!("face {face} of {}", self.len()));
        }
        let depth = if self.border { depth } else { FLOAT_DEPTH };
        let mut found = [[0.0; 3]];
        if self.past_sides(face, u, v) {
            let (g, gu, gv, _) = self.relocated(face, u, v);
            self.at(g, gu, gv, &[(0, 0)], depth, &mut found)?;
        } else {
            self.at(face, u, v, &[(0, 0)], depth, &mut found)?;
        }
        Ok(found[0])
    }

    /// Faces' points at (ur + small du, vr + small dv) from their points at (ur, vr), over small (`step`, as a float: 0
    /// past 2^-1074, where the exact ones still go by what it is): for each face (a tile's) `per` offsets, three numbers
    /// each. A regular face's from its patch's Taylor expansion about
    /// (ur, vr) (an end past its sides, where floats hold small: the surface's there); an irregular face's, where
    /// floats hold small, from its points; deeper, from the patch of the leaf the tile is in if that's far bigger
    /// than the tile, else exactly ([`Smooth::offsets`]).
    ///
    /// `unit`: the size the points are looked at from, in the faces' parameters (a world's unit: the drone's
    /// scale), if that may be finer than the tiles. An irregular face's points in floats are good to some 1e-15 of
    /// the face whatever the step: a tenth of the height of a drone 2^-45 of it. Where floats don't hold `unit`,
    /// an irregular face's steps are exact whatever `small`, the tiles stepped from one point of it all at once.
    ///
    /// `rest`: how much further than (ur, vr) each tile's point is, less than those floats tell (none given: nothing).
    /// By an extraordinary corner the steps go by how far off it they start, and by one at 1 of a parameter that far is
    /// lost: a root 2^-60 of the face off it was taken to be the corner, and past 50 levels down a level's tiles on that
    /// face came out as far off their places as they are from it (24 December 2026).
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &self,
        faces: &[i64],
        ur: &[f64],
        vr: &[f64],
        rest: &[[f64; 2]],
        du: &[f64],
        dv: &[f64],
        per: usize,
        step: Small,
        unit: Option<f64>,
    ) -> Result<Vec<f64>, Stop> {
        let tiles = faces.len();
        let rests = rest.is_empty() || rest.len() == tiles;
        if !rests || ur.len() != tiles || vr.len() != tiles || du.len() != tiles * per || dv.len() != tiles * per {
            return bad("tiles' steps that don't fit their tiles");
        }
        if let Some(face) = faces.iter().find(|&&f| f < 0 || f as usize >= self.len()) {
            return bad(format!("face {face} of {}", self.len()));
        }
        let small = step.float();
        let n = self.order;
        let size = n * n * 3;
        let coarse = small >= FLOAT_STEP;
        let exact = coarse && unit.is_some_and(|unit| unit < FLOAT_STEP);
        // A level's tiles on a face are stepped from one point of it, its root: each root's tiles together, its
        // expansion worked out once for all their points (a tile's own, every time, was most of a level's steps: a
        // plain level is 15,000 tiles of one point or six each, on a few dozen roots, in no order of them)
        let mut places: Map<From, usize> = Map::default();
        let mut roots: Vec<(From, Vec<usize>)> = Vec::new();
        let mut last = usize::MAX;
        for t in 0..tiles {
            let [past_u, past_v] = rest.get(t).copied().unwrap_or([0.0; 2]);
            let key = (faces[t] as usize, [ur[t], vr[t], past_u, past_v].map(f64::to_bits));
            // (most tiles have the last one's root: a piece's corners, a tile's pieces)
            if roots.get(last).is_none_or(|(root, _)| *root != key) {
                last = *places.entry(key).or_insert_with(|| {
                    roots.push((key, Vec::new()));
                    roots.len() - 1
                });
            }
            roots[last].1.push(t);
        }
        // (Each root's tiles left to the exact way: where they are in the answer)
        let mut by_root: BTreeMap<From, Vec<usize>> = BTreeMap::new();
        let mut out = vec![0.0; tiles * per * 3];
        // A root's tiles' points (du, dv), gathered, and their steps put back where each tile's go
        let gather = |rows: &[usize]| -> (Vec<f64>, Vec<f64>) {
            let (mut gu, mut gv) = (Vec::with_capacity(rows.len() * per), Vec::with_capacity(rows.len() * per));
            for &t in rows {
                gu.extend_from_slice(&du[t * per..(t + 1) * per]);
                gv.extend_from_slice(&dv[t * per..(t + 1) * per]);
            }
            (gu, gv)
        };
        let scatter = |out: &mut Vec<f64>, rows: &[usize], steps: &[f64]| {
            for (k, &t) in rows.iter().enumerate() {
                out[t * per * 3..(t + 1) * per * 3].copy_from_slice(&steps[k * per * 3..(k + 1) * per * 3]);
            }
        };
        for (key, rows) in &roots {
            let key = *key;
            let (f, [u0, v0, ..]) = (key.0, key.1.map(f64::from_bits));
            if exact && !self.regular[f] {
                by_root.entry(key).or_default().extend_from_slice(rows);
                continue;
            }
            if self.regular[f] {
                let (gu, gv) = gather(rows);
                let count = rows.len() * per;
                let mut steps = patch::taylor_steps(
                    &self.patches[f * size..(f + 1) * size],
                    n,
                    &[u0],
                    &[v0],
                    &gu,
                    &gv,
                    count,
                    small,
                )
                .map_err(|error| Stop::Bad(error.0))?;
                if coarse {
                    // Ends past the face's sides: the surface's there, not the patch's carried on
                    let mut start = None;
                    for q in 0..count {
                        let (u, v) = (u0 + small * gu[q], v0 + small * gv[q]);
                        if self.past_sides(f, u, v) {
                            let end = self.point(f, u, v, COARSE_DEPTH)?;
                            let from = match start {
                                Some(from) => from,
                                None => *start.insert(self.point(f, u0, v0, COARSE_DEPTH)?),
                            };
                            for k in 0..3 {
                                steps[q * 3 + k] = (end[k] - from[k]) / small;
                            }
                        }
                    }
                }
                scatter(&mut out, rows, &steps);
            } else if coarse {
                // (By a border, every piece is a split: as deep as the tiles need, STEP_EXTRA levels under them)
                let depth = BORDER_DEPTH.min((-small.log2()).ceil().max(0.0) as usize + STEP_EXTRA);
                let from = self.point(f, u0, v0, depth)?;
                for &t in rows {
                    for q in t * per..(t + 1) * per {
                        let end = self.point(f, u0 + small * du[q], v0 + small * dv[q], depth)?;
                        out[q * 3..q * 3 + 3].copy_from_slice(&[
                            (end[0] - from[0]) / small,
                            (end[1] - from[1]) / small,
                            (end[2] - from[2]) / small,
                        ]);
                    }
                }
            } else {
                // Deeper than floats hold the tile's points: from its float leaf's patch, where that's a regular
                // piece far bigger than the tile with the tile's point well in it (the patch's polynomial carried a
                // tile's size past its piece is the surface's there to within the tile's size squared over the
                // piece's); else exactly. The leaf and its expansion are the root's, whether a tile's points
                // stay in it the tile's own.
                let leaf = self.float_leaf(f, u0, v0, if self.border { COARSE_DEPTH } else { FLOAT_DEPTH })?;
                let q = leaf.sign / leaf.size;
                let (s, w) = (q * (u0 - leaf.u0), q * (v0 - leaf.v0));
                let within = match self.kinds[f] {
                    Kind::Triangle => s + w <= 1.0 + LEAF_SLACK,
                    Kind::Quad => s <= 1.0 + LEAF_SLACK && w <= 1.0 + LEAF_SLACK,
                };
                let usable = leaf.proper && s >= -LEAF_SLACK && w >= -LEAF_SLACK && leaf.size >= LEAF_LEAST && within;
                let (mut leafed, mut rest) = (Vec::new(), Vec::new());
                for &t in rows {
                    let reach = small
                        * du[t * per..(t + 1) * per]
                            .iter()
                            .chain(&dv[t * per..(t + 1) * per])
                            .fold(0.0f64, |most, x| most.max(x.abs()));
                    if usable && reach <= LEAF_SHARE * leaf.size { leafed.push(t) } else { rest.push(t) }
                }
                if !leafed.is_empty() {
                    let (gu, gv) = gather(&leafed);
                    let steps = patch::taylor_steps(&leaf.q, n, &[s], &[w], &gu, &gv, leafed.len() * per, q * small)
                        .map_err(|error| Stop::Bad(error.0))?;
                    let steps: Vec<f64> = steps.iter().map(|x| q * x).collect();
                    scatter(&mut out, &leafed, &steps);
                }
                if !rest.is_empty() {
                    // (Exactly, with the others from its point of the face, all at once: a tile at a time, each
                    // one's exact point and its leaves' expansions anew, a level's tiles by a corner of three or
                    // five faces deep down took a millisecond each, ten seconds a level, with every build that
                    // wanted the level waiting on it)
                    by_root.entry(key).or_default().extend_from_slice(&rest);
                }
            }
        }
        for ((f, from), rows) in by_root {
            let [u, v, past_u, past_v] = from.map(f64::from_bits);
            let (mut gi, mut gj) = (Vec::with_capacity(rows.len() * per), Vec::with_capacity(rows.len() * per));
            for &t in &rows {
                gi.extend_from_slice(&du[t * per..(t + 1) * per]);
                gj.extend_from_slice(&dv[t * per..(t + 1) * per]);
            }
            let (u, v) = (of_float(u)? + of_float(past_u)?, of_float(v)? + of_float(past_v)?);
            let h = step.exact().ok_or_else(|| Stop::Bad("a step that isn't a number".into()))?;
            let found = self.offsets(f, &u, &v, &h, &gi, &gj)?;
            for (k, &t) in rows.iter().enumerate() {
                for (q, point) in found[k * per..(k + 1) * per].iter().enumerate() {
                    out[(t * per + q) * 3..(t * per + q) * 3 + 3].copy_from_slice(point);
                }
            }
        }
        Ok(out)
    }
}
