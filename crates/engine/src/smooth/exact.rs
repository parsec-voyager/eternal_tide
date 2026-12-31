//! A smooth chart's points exactly: the [`Number`]s the exact questions are asked in (fractions, unreduced ones, and
//! Q(sqrt 5)'s), the trees' exact leaves, and a face's point and frame at exact (u, v). Out of smooth.rs (the code
//! review's split of 16 December 2026), moved as it was.

use super::*;
use crate::hash::map_with;
use crate::supply::beyond_corners;

/// A number the exact questions are asked in: a fraction, or `a + b sqrt 5` (a Penrose or girih point of a face).
pub trait Number: Clone {
    fn of(r: &RBig) -> Self;
    fn plus(&self, y: &Self) -> Self;
    fn minus(&self, y: &Self) -> Self;
    fn times(&self, k: &RBig) -> Self;
    fn product(&self, y: &Self) -> Self;
    fn less(&self, y: &Self) -> bool;
    /// How many halvings its denominator holds at most
    fn den_bits(&self) -> usize;
    /// A patch's point at (s, t): in whole numbers over one denominator, brought to lowest terms once at the end
    /// (as fractions, each of a quartic's few hundred products and sums was brought to lowest terms: with numbers
    /// of a thousand digits that was most of an exact point, and more than the Python took)
    fn value(patch: &ExactPatch, n: usize, s: &Self, t: &Self) -> [Self; 3];
}

/// (p, q) with x = p / q, q > 0.
fn parts(x: &RBig) -> (IBig, IBig) {
    (x.numerator().clone(), IBig::from(x.denominator().clone()))
}

/// p^a q^(n - 1 - a) for a = 0 .. n - 1: the powers of p / q over one denominator, q^(n - 1).
fn level_powers<T: Clone>(
    p: &T,
    q: &IBig,
    n: usize,
    one: T,
    times: impl Fn(&T, &T) -> T,
    scale: impl Fn(&T, &IBig) -> T,
) -> Vec<T> {
    let mut ps = vec![one];
    let mut qs = vec![IBig::ONE];
    for k in 1..n {
        ps.push(times(&ps[k - 1], p));
        qs.push(&qs[k - 1] * q);
    }
    (0..n).map(|a| scale(&ps[a], &qs[n - 1 - a])).collect()
}

impl Number for RBig {
    fn of(r: &RBig) -> RBig {
        r.clone()
    }
    fn plus(&self, y: &RBig) -> RBig {
        self + y
    }
    fn minus(&self, y: &RBig) -> RBig {
        self - y
    }
    fn times(&self, k: &RBig) -> RBig {
        self * k
    }
    fn product(&self, y: &RBig) -> RBig {
        self * y
    }
    fn less(&self, y: &RBig) -> bool {
        self < y
    }
    fn den_bits(&self) -> usize {
        self.denominator().bit_len()
    }
    fn value(patch: &ExactPatch, n: usize, s: &RBig, t: &RBig) -> [RBig; 3] {
        let ((ps, qs), (pt, qt)) = (parts(s), parts(t));
        let sp = level_powers(&ps, &qs, n, IBig::ONE, |a, b| a * b, |a, k| a * k);
        let tp = level_powers(&pt, &qt, n, IBig::ONE, |a, b| a * b, |a, k| a * k);
        let mut total = [IBig::ZERO, IBig::ZERO, IBig::ZERO];
        for a in 0..n {
            for b in 0..n {
                let cell = &patch.c[(a * n + b) * 3..(a * n + b) * 3 + 3];
                if cell.iter().all(|c| *c == IBig::ZERO) {
                    continue;
                }
                let power = &sp[a] * &tp[b];
                for k in 0..3 {
                    total[k] += &power * &cell[k];
                }
            }
        }
        let under = RBig::from(&patch.d * qs.pow(n - 1) * qt.pow(n - 1));
        total.map(|x| RBig::from(x) / &under)
    }
}

/// Fractions never brought to lowest terms (dashu's Relaxed): a point wanted only as a float of its difference from
/// another, a plain surface's corner deep down (below.rs's offset_at()). In lowest terms each corner's last division
/// and its difference from the anchor were GCDs of numbers hundreds of digits long: the two surface builders 97% of
/// a core each in a fast dive on the smooth Darb torus, 15 December 2026, beside the frames' builder on the
/// headset's three cores. The same value, so the same float.
impl Number for Relaxed {
    fn of(r: &RBig) -> Relaxed {
        r.clone().relax()
    }
    fn plus(&self, y: &Relaxed) -> Relaxed {
        self + y
    }
    fn minus(&self, y: &Relaxed) -> Relaxed {
        self - y
    }
    fn times(&self, k: &RBig) -> Relaxed {
        self * k.clone().relax()
    }
    fn product(&self, y: &Relaxed) -> Relaxed {
        self * y
    }
    fn less(&self, y: &Relaxed) -> bool {
        self < y
    }
    fn den_bits(&self) -> usize {
        self.denominator().bit_len()
    }
    fn value(patch: &ExactPatch, n: usize, s: &Relaxed, t: &Relaxed) -> [Relaxed; 3] {
        if let Some(found) = value_by_halves(patch, n, s, t) {
            return found;
        }
        let part = |x: &Relaxed| (x.numerator().clone(), IBig::from(x.denominator().clone()));
        let ((ps, qs), (pt, qt)) = (part(s), part(t));
        let sp = level_powers(&ps, &qs, n, IBig::ONE, |a, b| a * b, |a, k| a * k);
        let tp = level_powers(&pt, &qt, n, IBig::ONE, |a, b| a * b, |a, k| a * k);
        let mut total = [IBig::ZERO, IBig::ZERO, IBig::ZERO];
        for a in 0..n {
            for b in 0..n {
                let cell = &patch.c[(a * n + b) * 3..(a * n + b) * 3 + 3];
                if cell.iter().all(|c| *c == IBig::ZERO) {
                    continue;
                }
                let power = &sp[a] * &tp[b];
                for k in 0..3 {
                    total[k] += &power * &cell[k];
                }
            }
        }
        let under = &patch.d * qs.pow(n - 1) * qt.pow(n - 1);
        let (sign, under) = (under.signum(), under.unsigned_abs());
        total.map(|x| Relaxed::from_parts(x * &sign, under.clone()))
    }
}

/// [`Number::value`] at a point of halvings alone, s = p / 2^x and t = q / 2^y (every lattice point's on faces that
/// split 2 x 2): the powers of two by shifts, so its products are of p's and q's powers and no longer than they are, a
/// quarter of the work deep down. None for another point.
fn value_by_halves(patch: &ExactPatch, n: usize, s: &Relaxed, t: &Relaxed) -> Option<[Relaxed; 3]> {
    let halvings = |x: &Relaxed| {
        let zeros = x.denominator().trailing_zeros()?;
        (zeros + 1 == x.denominator().bit_len()).then_some(zeros)
    };
    let (x, y) = (halvings(s)?, halvings(t)?);
    let powers = |p: &IBig| {
        let mut all = vec![IBig::ONE];
        (1..n).for_each(|k| all.push(&all[k - 1] * p));
        all
    };
    let (ps, qt) = (powers(s.numerator()), powers(t.numerator()));
    let mut total = [IBig::ZERO, IBig::ZERO, IBig::ZERO];
    for a in 0..n {
        for b in 0..n {
            let cell = &patch.c[(a * n + b) * 3..(a * n + b) * 3 + 3];
            if cell.iter().all(|c| *c == IBig::ZERO) {
                continue;
            }
            let (power, shift) = (&ps[a] * &qt[b], x * (n - 1 - a) + y * (n - 1 - b));
            for k in 0..3 {
                total[k] += (&power * &cell[k]) << shift;
            }
        }
    }
    let (sign, under) = (patch.d.signum(), (&patch.d).unsigned_abs() << ((x + y) * (n - 1)));
    Some(total.map(|x| Relaxed::from_parts(x * &sign, under.clone())))
}

/// a + b sqrt 5 in whole numbers over one denominator: ((A, B), q) with x = (A + B sqrt 5) / q.
fn q5_parts(x: &Q5) -> ((IBig, IBig), IBig) {
    let ((pa, qa), (pb, qb)) = (parts(&x.a), parts(&x.b));
    ((&pa * &qb, &pb * &qa), qa * qb)
}

/// The sign of `a + b sqrt 5`, exactly.
fn q5_sign(x: &Q5) -> i8 {
    let zero = RBig::ZERO;
    if x.a >= zero && x.b >= zero {
        return if x.a == zero && x.b == zero { 0 } else { 1 };
    }
    if x.a <= zero && x.b <= zero {
        return -1;
    }
    // Opposite signs: whichever of a^2 and 5 b^2 is bigger wins
    let big = &x.a * &x.a - RBig::from(5) * &x.b * &x.b;
    if big > zero {
        if x.a > zero { 1 } else { -1 }
    } else if big < zero {
        if x.b > zero { 1 } else { -1 }
    } else {
        0
    }
}

impl Number for Q5 {
    fn of(r: &RBig) -> Q5 {
        Q5::new(r.clone(), RBig::ZERO)
    }
    fn plus(&self, y: &Q5) -> Q5 {
        self.add(y)
    }
    fn minus(&self, y: &Q5) -> Q5 {
        self.sub(y)
    }
    fn times(&self, k: &RBig) -> Q5 {
        self.scale(k)
    }
    fn product(&self, y: &Q5) -> Q5 {
        self.mul(y)
    }
    fn less(&self, y: &Q5) -> bool {
        q5_sign(&self.sub(y)) < 0
    }
    fn den_bits(&self) -> usize {
        self.a.denominator().bit_len().max(self.b.denominator().bit_len())
    }
    fn value(patch: &ExactPatch, n: usize, s: &Q5, t: &Q5) -> [Q5; 3] {
        // In Z[sqrt 5]: (A, B) (C, D) = (A C + 5 B D, A D + B C)
        type Pair = (IBig, IBig);
        let times =
            |x: &Pair, y: &Pair| -> Pair { (&x.0 * &y.0 + IBig::from(5) * &x.1 * &y.1, &x.0 * &y.1 + &x.1 * &y.0) };
        let scale = |x: &Pair, k: &IBig| -> Pair { (&x.0 * k, &x.1 * k) };
        let ((ps, qs), (pt, qt)) = (q5_parts(s), q5_parts(t));
        let one: Pair = (IBig::ONE, IBig::ZERO);
        let sp = level_powers(&ps, &qs, n, one.clone(), times, scale);
        let tp = level_powers(&pt, &qt, n, one, times, scale);
        let mut total = [(IBig::ZERO, IBig::ZERO), (IBig::ZERO, IBig::ZERO), (IBig::ZERO, IBig::ZERO)];
        for a in 0..n {
            for b in 0..n {
                let cell = &patch.c[(a * n + b) * 3..(a * n + b) * 3 + 3];
                if cell.iter().all(|c| *c == IBig::ZERO) {
                    continue;
                }
                let power = times(&sp[a], &tp[b]);
                for k in 0..3 {
                    total[k].0 += &power.0 * &cell[k];
                    total[k].1 += &power.1 * &cell[k];
                }
            }
        }
        let under = RBig::from(&patch.d * qs.pow(n - 1) * qt.pow(n - 1));
        total.map(|(a, b)| Q5::new(RBig::from(a) / &under, RBig::from(b) / &under))
    }
}

pub(super) fn whole(x: i64) -> RBig {
    RBig::from(x)
}

pub(super) fn half() -> RBig {
    RBig::from_parts(IBig::ONE, dashu::integer::UBig::from(2u8))
}

impl Kind {
    /// The corners' places as whole numbers.
    pub(super) fn corners_whole(self) -> &'static [(i64, i64)] {
        match self {
            Kind::Quad => &[(0, 0), (1, 0), (1, 1), (0, 1)],
            Kind::Triangle => &[(0, 0), (1, 0), (0, 1)],
        }
    }

    /// Whether the face holds the exact point (s, t) of its parameters.
    pub(super) fn holds<N: Number>(self, s: &N, t: &N) -> bool {
        let (zero, one) = (N::of(&RBig::ZERO), N::of(&RBig::ONE));
        match self {
            Kind::Quad => !(s.less(&zero) || t.less(&zero) || one.less(s) || one.less(t)),
            Kind::Triangle => !(s.less(&zero) || t.less(&zero) || one.less(&s.plus(t))),
        }
    }

    /// [`Kind::clamp`] for exact numbers: the face's point nearest (s, t).
    fn clamp_exactly<N: Number>(self, s: &N, t: &N) -> (N, N) {
        let (zero, one) = (N::of(&RBig::ZERO), N::of(&RBig::ONE));
        let up = |x: &N| if x.less(&zero) { zero.clone() } else { x.clone() };
        let down = |x: N| if one.less(&x) { one.clone() } else { x };
        let (s, t) = (up(s), up(t));
        match self {
            Kind::Quad => (down(s), down(t)),
            Kind::Triangle => {
                let over = s.plus(&t).minus(&one);
                if !zero.less(&over) {
                    return (s, t);
                }
                let back = over.times(&half());
                let (s, t) = (up(&s.minus(&back)), up(&t.minus(&back)));
                let over = s.plus(&t).minus(&one);
                if !zero.less(&over) {
                    (s, t)
                } else if t.less(&s) {
                    (s.minus(&over), t)
                } else {
                    let t = t.minus(&over);
                    (s, t)
                }
            }
        }
    }

    /// [`Kind::child`] for exact numbers.
    fn child_exactly<N: Number>(self, s: &N, t: &N) -> usize {
        let half = N::of(&half());
        match self {
            Kind::Quad => [[0, 3], [1, 2]][!s.less(&half) as usize][!t.less(&half) as usize],
            Kind::Triangle => {
                if !s.less(&half) {
                    1
                } else if !t.less(&half) {
                    2
                } else if s.plus(t).less(&half) {
                    0
                } else {
                    3
                }
            }
        }
    }
}

/// The affine map from a face's parameters to those of the face beyond its side k, whose side j that is (`against`:
/// wound the other way than the first, [`Sides::against`]): ((L, a 2 x 2), t), q = L p + t, exactly. The two joined as
/// the regular lattice joins them: a quad's neighbor the square beside it, a triangle's the triangle completing a
/// parallelogram; a triangle beside a quad stands on its side, as far out as the quad's other side is in.
fn side_map(here: Kind, k: usize, there: Kind, (j, against): (usize, bool)) -> ([[RBig; 2]; 2], [RBig; 2]) {
    let corners =
        |kind: Kind| -> Vec<[RBig; 2]> { kind.corners_whole().iter().map(|&(a, b)| [whole(a), whole(b)]).collect() };
    let (p, g) = (corners(here), corners(there));
    let (m, n) = (p.len(), g.len());
    let (a, b) = (&p[k], &p[(k + 1) % m]);
    let half = half();
    let out: [RBig; 2] = if m == 4 {
        let before = &p[(k + m - 1) % m];
        [&a[0] - &before[0], &a[1] - &before[1]]
    } else {
        let third = &p[(k + 2) % m];
        [(&a[0] + &b[0]) * &half - &third[0], (&a[1] + &b[1]) * &half - &third[1]]
    };
    let far: [RBig; 2] = if n == 4 {
        [&a[0] + &out[0], &a[1] + &out[1]]
    } else {
        [(&a[0] + &b[0]) * &half + &out[0], (&a[1] + &b[1]) * &half + &out[1]]
    };
    // Columns: the side back (a - b) and out to the far corner (far - b), here; their images there
    let (f00, f10, f01, f11) = (&a[0] - &b[0], &a[1] - &b[1], &far[0] - &b[0], &far[1] - &b[1]);
    let [g0, g1, g2] = beyond_corners(j, n, against).map(|c| &g[c]);
    let (h00, h10, h01, h11) = (&g1[0] - &g0[0], &g1[1] - &g0[1], &g2[0] - &g0[0], &g2[1] - &g0[1]);
    let det = &f00 * &f11 - &f01 * &f10;
    let (i00, i01, i10, i11) = (&f11 / &det, -&f01 / &det, -&f10 / &det, &f00 / &det);
    let l = [
        [&h00 * &i00 + &h01 * &i10, &h00 * &i01 + &h01 * &i11],
        [&h10 * &i00 + &h11 * &i10, &h10 * &i01 + &h11 * &i11],
    ];
    let t = [&g0[0] - &l[0][0] * &b[0] - &l[0][1] * &b[1], &g0[1] - &l[1][0] * &b[0] - &l[1][1] * &b[1]];
    (l, t)
}

/// A leaf of an exact tree where a walk found it: its patch, and where it is in the face's parameters (its own
/// s = sign (u - u0) / size).
#[derive(Debug, Clone)]
pub struct ExactLeaf {
    pub patch: Arc<ExactPatch>,
    pub u0: RBig,
    pub v0: RBig,
    pub size: RBig,
    pub sign: i64,
}

impl ExactLeaf {
    /// The face's exact (u, v) in the leaf's own parameters.
    pub(super) fn local<N: Number>(&self, u: &N, v: &N) -> (N, N) {
        let scale = whole(self.sign) / &self.size;
        (u.minus(&N::of(&self.u0)).times(&scale), v.minus(&N::of(&self.v0)).times(&scale))
    }
}

/// A patch's point at exact (s, t).
pub(super) fn exact_value<N: Number>(patch: &ExactPatch, n: usize, s: &N, t: &N) -> [N; 3] {
    N::value(patch, n, s, t)
}

impl Smooth {
    // ----- what the exact questions are given -----

    fn patch_fits(&self, d: &IBig, c: &[IBig]) -> Result<(), Stop> {
        if *d == IBig::ZERO || c.len() != self.order * self.order * 3 {
            return bad("an exact patch that doesn't fit the chart's order");
        }
        Ok(())
    }

    /// A regular face's patch exactly: its coefficients times d.
    pub fn set_patch(&self, face: usize, d: IBig, c: Vec<IBig>) -> Result<(), Stop> {
        self.patch_fits(&d, &c)?;
        if face >= self.len() {
            return bad("no such face");
        }
        self.trees.write().unwrap().exact_patches.insert(face, Arc::new(ExactPatch { d, c }));
        Ok(())
    }

    /// What's at a node of an irregular face's exact tree: its patch (its coefficients times d) if it's a regular
    /// piece; else, where there are no borders, its corner that's an extraordinary vertex and the vertex's limit
    /// point, if it has one.
    pub fn set_node(
        &self,
        face: usize,
        path: &[u8],
        leaf: Option<(IBig, Vec<IBig>)>,
        corner: Option<(usize, [RBig; 3])>,
    ) -> Result<(), Stop> {
        if face >= self.len()
            || path.iter().any(|&c| c >= 4)
            || corner.as_ref().is_some_and(|(k, _)| *k >= self.kinds[face].corners().len())
        {
            return bad("no such face, child or corner");
        }
        let node = match leaf {
            Some((d, c)) => {
                self.patch_fits(&d, &c)?;
                ExactNode::Leaf(Arc::new(ExactPatch { d, c }))
            }
            None => ExactNode::Split(corner),
        };
        self.trees.write().unwrap().exact.insert((face, path.to_vec()), node);
        Ok(())
    }

    /// By a border: the limit point of a corner of a node of a face's exact tree.
    pub fn set_corner(&self, face: usize, path: &[u8], corner: usize, point: [RBig; 3]) -> Result<(), Stop> {
        if face >= self.len() || corner >= self.kinds[face].corners().len() {
            return bad("no such face or corner");
        }
        self.trees.write().unwrap().exact_corners.insert((face, path.to_vec(), corner), point);
        Ok(())
    }

    // ----- the exact questions -----

    /// [`Smooth::relocated`] exactly: face f's point (u, v) as (the face it's on, its u and v there), clamped to the last
    /// face where it's past MOST_HOPS of them, or past the mesh's edge, as the floats' is. (An error till 24 December
    /// 2026: a coarse level's tile is many times a small face's size, its frame's ends six sides off it, and past 24
    /// levels down no coarse build over one of 288 of the smooth Darb torus's 1,980 faces came back.)
    pub fn relocated_exactly<N: Number>(&self, face: usize, u: &N, v: &N) -> Result<(usize, N, N), Stop> {
        self.moved_exactly(face, u, v, &mut [[1.0, 0.0], [0.0, 1.0]])
    }

    /// [`Smooth::relocated_exactly`]; `turn`: a map to the first face's parameters, taken on to the last one's
    fn moved_exactly<N: Number>(
        &self,
        face: usize,
        u: &N,
        v: &N,
        turn: &mut [[f64; 2]; 2],
    ) -> Result<(usize, N, N), Stop> {
        let (mut f, mut u, mut v) = (face, u.clone(), v.clone());
        let zero = N::of(&RBig::ZERO);
        for _ in 0..MOST_HOPS {
            let kind = self.kinds[f];
            if kind.holds(&u, &v) {
                return Ok((f, u, v));
            }
            let p = kind.corners_whole();
            let m = p.len();
            let (mu, mv) = (
                whole(p.iter().map(|c| c.0).sum::<i64>()) / whole(m as i64),
                whole(p.iter().map(|c| c.1).sum::<i64>()) / whole(m as i64),
            );
            // The side the way from the middle leaves by: the least room / toward
            let mut best: Option<(usize, N, RBig)> = None;
            for k in 0..m {
                let (a, b) = (p[k], p[(k + 1) % m]);
                let (n0, n1) = (whole(b.1 - a.1), whole(a.0 - b.0));
                let toward = u.minus(&N::of(&mu)).times(&n0).plus(&v.minus(&N::of(&mv)).times(&n1));
                if !zero.less(&toward) {
                    continue;
                }
                let room = &n0 * (whole(a.0) - &mu) + &n1 * (whole(a.1) - &mv);
                if best.as_ref().is_none_or(|(_, most, least)| most.times(&room).less(&toward.times(least))) {
                    best = Some((k, toward, room));
                }
            }
            let Some((k, _, _)) = best else { return bad(format!("face {f}: a point off it past no side")) };
            let g = self.sides.beyond[f][k];
            if g < 0 {
                break;
            }
            let j = self.sides.beyond_side[f][k];
            if j < 0 || j as usize >= self.kinds[g as usize].corners().len() {
                return bad(format!("face {f}: no side of the face beyond its side {k}"));
            }
            let (l, t) = side_map(kind, k, self.kinds[g as usize], (j as usize, self.sides.against(f, k)));
            let moved = (
                u.times(&l[0][0]).plus(&v.times(&l[0][1])).plus(&N::of(&t[0])),
                u.times(&l[1][0]).plus(&v.times(&l[1][1])).plus(&N::of(&t[1])),
            );
            (u, v) = moved;
            f = g as usize;
            let row = |a: &[RBig; 2]| [0, 1].map(|i| to_float(&a[0]) * turn[0][i] + to_float(&a[1]) * turn[1][i]);
            *turn = [row(&l[0]), row(&l[1])];
        }
        let (u, v) = self.kinds[f].clamp_exactly(&u, &v);
        Ok((f, u, v))
    }

    /// An irregular face's point at exact (u, v): the leaf it's in, or its point if it's an extraordinary vertex's.
    pub(super) fn exact_at<N: Number>(
        &self,
        face: usize,
        u: &N,
        v: &N,
    ) -> Result<(Option<ExactLeaf>, Option<[RBig; 3]>), Stop> {
        let kind = self.kinds[face];
        if !kind.holds(u, v) {
            // Off the face, the walk toward an extraordinary corner beside it never ends
            return bad(format!("face {face}: a point that is off it"));
        }
        // A split puts a vertex at every multiple of its pieces' size: by a border a point a whole number over 2^k
        // is a corner by k levels down or in a regular piece before; any other may walk along a border for ever
        let deepest = if self.rough { u.den_bits().max(v.den_bits()) + 64 } else { EXACT_DEPTH };
        let same = |a: &N, b: &N| !a.less(b) && !b.less(a);
        let (two, children) = (whole(2), kind.children());
        let (mut path, mut s, mut t) = (Vec::new(), u.clone(), v.clone());
        let mut place = ExactPlace::root();
        while path.len() < deepest {
            let key = (face, path.clone());
            let node = self.had(|trees| trees.exact.get(&key).cloned(), || Need::Node(face, path.clone()))?;
            match node {
                ExactNode::Leaf(patch) => return Ok((Some(place.leaf(patch)), None)),
                ExactNode::Split(corner) => {
                    if self.rough {
                        for (k, &(cs, ct)) in kind.corners_whole().iter().enumerate() {
                            if same(&s, &N::of(&whole(cs))) && same(&t, &N::of(&whole(ct))) {
                                let key = (face, path.clone(), k);
                                let given = |trees: &Trees| trees.exact_corners.get(&key).cloned();
                                return Ok((None, Some(self.had(given, || Need::Corner(face, path.clone(), k))?)));
                            }
                        }
                    } else if let Some((k, point)) = corner {
                        let (cs, ct) = kind.corners_whole()[k];
                        if same(&s, &N::of(&whole(cs))) && same(&t, &N::of(&whole(ct))) {
                            return Ok((None, Some(point)));
                        }
                    }
                }
            }
            let c = kind.child_exactly(&s, &t);
            place = place.child(children[c]);
            let ((ou, ov), turn) = children[c];
            let (ou, ov, turn) = (whole(ou as i64), whole(ov as i64), whole(turn as i64));
            s = s.times(&two).minus(&N::of(&ou)).times(&turn);
            t = t.times(&two).minus(&N::of(&ov)).times(&turn);
            path.push(c as u8);
        }
        if self.rough {
            return bad(format!(
                "face {face}: no exact point there: near a border between quads and triangles, only at halves, quarters, ... of the face"
            ));
        }
        bad(format!("face {face}: no leaf within {EXACT_DEPTH} levels"))
    }

    fn exact_patch(&self, face: usize) -> Result<Arc<ExactPatch>, Stop> {
        self.had(|trees| trees.exact_patches.get(&face).cloned(), || Need::Patch(face))
    }

    /// Face f's point at exact (u, v), in fractions or in Q(sqrt 5): past its sides, the surface's there.
    pub fn exact_point<N: Number>(&self, face: usize, u: &N, v: &N) -> Result<[N; 3], Stop> {
        if face >= self.len() {
            return bad(format!("face {face} of {}", self.len()));
        }
        let (f, u, v) = self.relocated_exactly(face, u, v)?;
        if self.regular[f] {
            return Ok(exact_value(&*self.exact_patch(f)?, self.order, &u, &v));
        }
        match self.exact_at(f, &u, &v)? {
            (Some(leaf), _) => {
                let (s, t) = leaf.local(&u, &v);
                Ok(exact_value(&leaf.patch, self.order, &s, &t))
            }
            (None, Some(point)) => Ok(point.map(|c| N::of(&c))),
            (None, None) => bad("an exact walk that found nothing"),
        }
    }
}

impl Smooth {
    /// Face f's exact point (I, J) of a level of M cells across (in lowest terms: World::offset_at()), in fractions
    /// never brought to lowest terms (Relaxed): kept for every world. A dive's next loop asks most of the same points
    /// again (its new world's surface is a level finer at the bottom alone, the cells down to there the same), and the
    /// map's whole surface and near one ask the same ones: worked out afresh for each world, they were most of the
    /// plain surface's builds deep down (21 December 2026).
    pub fn exact_point_kept(&self, face: usize, i: &IBig, j: &IBig, m: &IBig) -> Result<[Relaxed; 3], Stop> {
        let key = (face, i.clone(), j.clone(), m.clone());
        if let Some(found) = self.points.lock().unwrap().get(&key) {
            return Ok(found.clone());
        }
        let den = m.unsigned_abs();
        let (u, v) = (
            Relaxed::from_parts(i.clone() * m.signum(), den.clone()),
            Relaxed::from_parts(j.clone() * m.signum(), den),
        );
        let point = self.exact_point(face, &u, &v)?;
        let mut points = self.points.lock().unwrap();
        let old = (points.len() >= POINTS_KEPT).then(|| std::mem::replace(&mut *points, map_with(POINTS_KEPT)));
        points.insert(key, point.clone());
        drop(points);
        if let Some(old) = old {
            // (Freed on a thread of its own, as the trees' old nodes are (Trees::turn()): with the store locked it was
            // 32 ms deep down, the builders and the frame's own question of the point below waiting behind it, 24
            // December 2026. No thread to be had: freed here)
            let freeing = std::thread::Builder::new().name("er points let go".into());
            crate::threads::let_go(freeing.spawn(move || drop(old)));
        }
        Ok(point)
    }

    /// Face f's Jacobian's columns at its point (I, J) of a level of M cells across, and its mixed second derivative
    /// there (a flat chart's is [`crate::chart::Bilinear::frame`]): how a step of its parameters moves its point. Right
    /// at an extraordinary vertex there is no such thing (the surface's parameters pinch there: a piece deep by it has
    /// columns of any size): its are the leaf's beside it, half a step of the level in toward the face's middle,
    /// carried to the vertex. What a level's cells are sized by where the drone is, and the drone is over a face's
    /// corner as often as not.
    pub fn frame(&self, face: usize, i: &IBig, j: &IBig, m: &IBig) -> Result<(V3, V3, V3), Stop> {
        if face >= self.len() || *m <= IBig::ZERO {
            return bad(format!("face {face} of {}, or a level of no cells", self.len()));
        }
        let of = |x: &IBig| RBig::from(x.clone()) / RBig::from(m.clone());
        self.frame_at(face, &of(i), &of(j), &of(&IBig::ONE))
    }

    /// [`Smooth::frame`] at (u, v), for steps of `h` of the face's parameters
    fn frame_at(&self, face: usize, u: &RBig, v: &RBig, h: &RBig) -> Result<(V3, V3, V3), Stop> {
        let float_at = |u: &RBig, v: &RBig| -> Result<(V3, V3, V3), Stop> {
            let d = self.evaluate(&[face as i64], &[to_float(u)], &[to_float(v)], &[(1, 0), (0, 1), (1, 1)], None)?;
            Ok(([d[0][0], d[0][1], d[0][2]], [d[1][0], d[1][1], d[1][2]], [d[2][0], d[2][1], d[2][2]]))
        };
        if self.regular[face] {
            return float_at(u, v);
        }
        let (mut leaf, _point) = self.exact_at(face, u, v)?;
        if leaf.is_none() {
            let middle = match self.kinds[face] {
                Kind::Quad => half(),
                Kind::Triangle => RBig::ONE / whole(3),
            };
            let inward = |x: &RBig| if *x < middle { x + h * half() } else { x - h * half() };
            leaf = self.exact_at(face, &inward(u), &inward(v))?.0;
        }
        let scale = to_float(&(RBig::ONE / h));
        let Some(leaf) = leaf else {
            let fit = self.difference_fit(face, u, v, h)?;
            return Ok((fit[0], fit[1], fit[3].map(|x| x * scale)));
        };
        let n = self.order;
        let s0 = self.exact_point(face, u, v)?;
        let (e, _c, _) = leaf.expansion(n, u, v, h, &s0, [0.0, 0.0], false)?;
        let at = |a: usize, b: usize| [0, 1, 2].map(|x| e[(a * n + b) * 3 + x]);
        Ok((at(1, 0), at(0, 1), at(1, 1).map(|x| x * scale)))
    }

    /// [`Smooth::frame_at`]'s first two at an extraordinary corner of a face for steps `h` of [`LONG_STEP`] or longer:
    /// half such a step in from the corner floats are as good as exact, so it's the same piece's, carried to the corner
    /// the same, in floats. None anywhere else, for a shorter step, or by a border where floats have no regular piece
    /// there. (A substitution map's coarsest level has every face in sight's root at its corner. Exactly, each took a
    /// third of a millisecond, nearly all of it to work out the first pieces of the face's exact tree: 187 faces were
    /// 84 ms in the tick the smooth Darb torus's slow dive cut the level in, 25 December 2026.)
    fn corner_frame(&self, face: usize, u: &RBig, v: &RBig, h: &RBig) -> Result<Option<[V3; 2]>, Stop> {
        let step = to_float(h);
        let kind = self.kinds[face];
        let corner = kind.corners_whole().iter().position(|&(cu, cv)| *u == whole(cu) && *v == whole(cv));
        let Some(corner) = corner.filter(|_| (LONG_STEP..=1.0).contains(&step) && !self.regular[face]) else {
            return Ok(None);
        };
        if self.root(face)?.1[corner] {
            return Ok(None);
        }
        let (cu, cv) = kind.corners()[corner];
        // (toward the face's middle, from 0 up and from 1 down)
        let inward = |c: f64| (c - 0.5 * step).abs();
        let leaf =
            self.float_leaf(face, inward(cu), inward(cv), if self.rough { BORDER_DEPTH } else { FLOAT_DEPTH })?;
        if !leaf.proper {
            return Ok(None);
        }
        let scale = leaf.sign / leaf.size;
        let (s, t) = ((cu - leaf.u0) * scale, (cv - leaf.v0) * scale);
        let along = |a: usize, b: usize| patch::value(&leaf.q, self.order, s, t, a, b).map(|x| x * scale);
        Ok(Some([along(1, 0), along(0, 1)]))
    }

    /// Whether floats are too coarse for a face's derivatives at (u, v) ([`Smooth::evaluate`]): closer by one of its
    /// extraordinary corners than [`BLUR`]. (Regular corners aren't told apart from none, nor is any corner of a chart
    /// not told where they are: [`Smooth::off_corners`].)
    pub fn floats_blur(&self, face: usize, u: f64, v: f64) -> bool {
        self.irregular_corners(face).any(|[a, b]| (u - a).abs().max((v - b).abs()) < BLUR)
    }

    /// The (u, v) of a face's extraordinary corners (a corner of a chart not told where they are isn't one, as in
    /// [`Smooth::floats_blur`])
    pub fn irregular_corners(&self, face: usize) -> impl Iterator<Item = [f64; 2]> + '_ {
        let off = self.off_corners.as_ref();
        let found = off.and_then(|off| Some((off.corner.get(face)?, off.nudge.get(face)?)));
        found.into_iter().flat_map(|(corners, nudge)| (0..4).filter(|&k| nudge[k] > 0.0).map(|k| corners[k]))
    }

    /// Face f's first and second derivatives at exact (u, v), over steps of `h` of its parameters ([`Smooth::orders`]);
    /// past its sides the next face's there, back in its own parameters, as [`Smooth::evaluate`] has them in floats
    pub fn orders_past(&self, face: usize, u: &RBig, v: &RBig, h: &RBig) -> Result<([V3; 2], [V3; 3]), Stop> {
        let mut turn = [[1.0, 0.0], [0.0, 1.0]];
        let (face, u, v) = self.moved_exactly(face, u, v, &mut turn)?;
        let Orders { first: [by_u, by_v], second: [uu, uv, vv], .. } = self.orders(face, &u, &v, h)?;
        if turn == [[1.0, 0.0], [0.0, 1.0]] {
            return Ok(([by_u, by_v], [uu, uv, vv]));
        }
        let first = [0, 1].map(|i| [0, 1, 2].map(|k| turn[0][i] * by_u[k] + turn[1][i] * by_v[k]));
        let second = [(0, 0), (0, 1), (1, 1)].map(|(i, j)| {
            let (a, b, c) =
                (turn[0][i] * turn[0][j], turn[0][i] * turn[1][j] + turn[1][i] * turn[0][j], turn[1][i] * turn[1][j]);
            [0, 1, 2].map(|k| a * uu[k] + b * uv[k] + c * vv[k])
        });
        Ok((first, second))
    }

    /// Face f's surface about its point at exact (u, v), in steps of `h` of its parameters: its patch's own expansion
    /// there, so as good at any depth and however close by an extraordinary corner. The columns of its Jacobian are
    /// [`Smooth::frame`]'s. Right at such a corner, where the surface has no orders in its parameters, they're frame()'s
    /// stand-ins and the third infinite: nothing may be drawn by them.
    pub fn orders(&self, face: usize, u: &RBig, v: &RBig, h: &RBig) -> Result<Orders, Stop> {
        if face >= self.len() || *h <= RBig::ZERO {
            return bad(format!("face {face} of {}, or steps of no length", self.len()));
        }
        let (u, v) = self.kinds[face].clamp_exactly(u, v);
        if let Some(first) = self.corner_frame(face, &u, &v, h)? {
            return Ok(Orders { first, second: [[0.0; 3]; 3], third: [[f64::INFINITY; 3]; 4] });
        }
        let leaf = if self.regular[face] { None } else { self.exact_at(face, &u, &v)?.0 };
        let Some(leaf) = leaf else {
            let (a, b, _twist) = self.frame_at(face, &u, &v, h)?;
            return Ok(Orders { first: [a, b], second: [[0.0; 3]; 3], third: [[f64::INFINITY; 3]; 4] });
        };
        let n = self.order;
        let (e, _c, _) = leaf.expansion(n, &u, &v, h, &[RBig::ZERO, RBig::ZERO, RBig::ZERO], [0.0, 0.0], false)?;
        // (a derivative is its coefficient times a! b!)
        let at = |a: usize, b: usize, times: f64| {
            [0, 1, 2].map(|x| if a < n && b < n { times * e[(a * n + b) * 3 + x] } else { 0.0 })
        };
        Ok(Orders {
            first: [at(1, 0, 1.0), at(0, 1, 1.0)],
            second: [at(2, 0, 2.0), at(1, 1, 1.0), at(0, 2, 2.0)],
            third: [at(3, 0, 6.0), at(2, 1, 2.0), at(1, 2, 2.0), at(0, 3, 6.0)],
        })
    }
}

/// How close by an extraordinary corner, in the face's parameters, its derivatives are no longer taken in floats: its
/// pieces halve toward it, their points' rounding (some 1e-16) stays, and so a first derivative is off by that over
/// the piece's size, in a surface that itself flattens there (by a corner of three triangles by the way to it). This
/// close it's still good to one part in 4,000; at 3e-8 it was rounding alone, and a level's cells laid out by it stood
/// up out of the floor like a wall (24 December 2026).
const BLUR: f64 = 1.0 / 1_048_576.0;

/// The least step of a face's parameters whose frame at an extraordinary corner is taken in floats
/// ([`Smooth::corner_frame`]): they're good there to a ten-millionth of itself at the worst corner of the smooth Darb
/// torus, one of three faces, to 10^-11 at all others tried, and lose a digit each halving or so on. (A finer level is
/// in view on a few faces round a corner, not on hundreds.)
const LONG_STEP: f64 = 1.0 / 64.0;

/// A surface's derivatives at a point of a face, over a step of its parameters ([`Smooth::orders`]): along u and along
/// v; u twice, u and v, v twice; and the four third ones, u thrice first
#[derive(Debug, Clone, Copy)]
pub struct Orders {
    pub first: [V3; 2],
    pub second: [V3; 3],
    pub third: [V3; 4],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_of_halvings_is_the_same_by_shifts() {
        let mut state = 9u64;
        let mut next = |most: u64| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 20) % most
        };
        for n in [4, 5] {
            for halvings in [0, 1, 7, 90, 1100] {
                let c = (0..n * n * 3).map(|_| IBig::from(next(4001)) - IBig::from(2000)).collect();
                let patch = ExactPatch { c, d: IBig::from(1 + next(700)) };
                let mut part = |more: usize| {
                    let under = IBig::ONE << (halvings + more);
                    Relaxed::from_parts(&under * IBig::from(next(997)) / IBig::from(991), under.unsigned_abs())
                };
                let (s, t) = (part(0), part(3));
                let by_shifts = value_by_halves(&patch, n, &s, &t).expect("a point of halvings");
                let lowest = |x: &Relaxed| x.clone().canonicalize();
                let wanted = <RBig as Number>::value(&patch, n, &lowest(&s), &lowest(&t));
                assert_eq!(by_shifts.map(Relaxed::canonicalize), wanted);
            }
        }
        let third = Relaxed::from_parts(IBig::ONE, dashu::integer::UBig::from(3u8));
        let patch = ExactPatch { c: vec![IBig::ONE; 48], d: IBig::ONE };
        assert!(value_by_halves(&patch, 4, &third, &Relaxed::ZERO).is_none());
    }
}
