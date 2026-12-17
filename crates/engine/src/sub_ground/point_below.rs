//! The point below's place at a level, exactly (below_at()), at every level near the drone each tick from one exact
//! anchor (BelowAt), and the point below as its face sees it (below_seen()). Out of sub_ground.rs (the code review's
//! split of 16 December 2026, moved as it was, its tests with it).

use super::*;

/// Where the point below is in level d, on the face it's on, from the level's root there (level units): exactly, as
/// the giant levels' answer has it (rule_giants::inside_bar(): the point's (u, v), exact, as its face's ideal point,
/// times the level's size, less the root's), not as the face's model has it (from_root()). A model is off the surface
/// by an amount fixed in the map, and from_root() puts the point aside by that much: pinned there (pin()), a model
/// agreed with itself under the drone and laid the level's bars that much aside, more of the view each loop, and a
/// near cut held to the point below (sub_patches.rs's place()) was held along the surface's normal only (the smooth
/// Darb torus's slow dive, 13 December 2026: a coarse level's bar over the view in one dive of three, gone in a frame
/// when the level was cut again; held so, two of eighteen, fainter). `seen`: the point below as its face sees it
/// ([`below_seen`]); `root`: level d's root on that face.
pub fn below_at(rule: &Rule, seen: &keep::Center, root: &keep::Root, d: i64) -> [f64; 2] {
    let (x, y) = keep::exact_xy(rule, &root.tau);
    let grow = rule.q_grow(d);
    [grown_less(&seen.x, &grow, &x), grown_less(&seen.y, &grow, &y) * rule.ring.stretch]
}

/// [`below_at`] for every level near the drone each tick, from one exact anchor: each level's answer worked out exactly
/// at the anchor (the point below as it was seen then, on the face it was on), and the point's move since (one exact
/// difference a tick, as a float) times the level's growth (a float) added: below_at() is linear in the point. Exactly
/// at every level each tick it was 8% of the headset's main thread on the Penrose plane's fast dive (16 December 2026:
/// a hundred products of numbers hundreds of digits long a tick). Off from the exact answer by some 2^-52 of the move in
/// the level's units; anchored again where that's past ANCHOR_REACH (2^-32 of a level unit off at most), as at each of
/// a dive's loops (the point below jumps to its place a level down: the Penrose plane's fast dive loops nearly every
/// tick, and gains nothing).
#[derive(Default)]
pub struct BelowAt {
    /// The anchor: the face it's on and the point below there, exactly
    anchor: Option<(i64, keep::Center)>,
    /// This tick's point below, its move from the anchor exactly, and that move times 2^-bits as floats (x, y)
    now: Option<keep::Center>,
    delta: Option<(Q5, Q5)>,
    moved: [f64; 2],
    /// The anchor's power of two (the first level asked's growth's, its exponent): the moves and growths kept as
    /// floats about it, a deep level's growth past a float's range (phi^1600 at the Penrose plane's 1,600th level,
    /// its moves under it: their product a NaN, 16 December 2026)
    bits: Option<i64>,
    /// Each level's (d, face): its root's tau, the answer at the anchor, its growth times 2^bits as a float; and the
    /// most such growth among them (a move times it past ANCHOR_REACH: anchored again before any is asked)
    levels: std::collections::HashMap<(i64, i64), (Element, [f64; 2], f64)>,
    grow_most: f64,
}

/// How far (a level's units) the point below may move from the anchor before [`BelowAt`] is anchored again
const ANCHOR_REACH: f64 = 1048576.0;
/// update() anchors again at this share of ANCHOR_REACH (its most growth is the cached levels' only: a finer level asked
/// later has the rest)
const ANCHOR_SHARE: f64 = 0.5;

/// x times 2^bits, exactly
fn times_two_to(x: &Q5, bits: i64) -> Q5 {
    let power = UBig::ONE << bits.unsigned_abs() as usize;
    x.scale(&if bits >= 0 { RBig::from(power) } else { RBig::from_parts(IBig::ONE, power) })
}

impl BelowAt {
    /// This tick's point below as the face it's on sees it (None: none): its move from the anchor, or the anchor
    pub fn update(&mut self, face: i64, seen: Option<&keep::Center>) {
        let Some(seen) = seen else {
            (self.anchor, self.now, self.delta) = (None, None, None);
            self.levels.clear();
            return;
        };
        match &self.anchor {
            Some((f, at)) if *f == face => {
                self.delta = Some((seen.x.sub(&at.x), seen.y.sub(&at.y)));
                self.scale_move();
            }
            _ => self.anchor_at(face, seen),
        }
        // (a loop's jump, or a long way in the finest level's units: anchored here, each level worked out once again)
        if !(self.moved[0].abs().max(self.moved[1].abs()) * self.grow_most <= ANCHOR_SHARE * ANCHOR_REACH) {
            self.anchor_at(face, seen);
        }
        self.now = Some(seen.clone());
    }

    /// Anchored at `seen`: every level's answer worked out again as it's asked
    fn anchor_at(&mut self, face: i64, seen: &keep::Center) {
        self.anchor = Some((face, seen.clone()));
        self.levels.clear();
        (self.delta, self.bits, self.moved, self.grow_most) = (None, None, [0.0; 2], 0.0);
    }

    /// The move as floats about the anchor's power of two (none yet: no level asked since the anchor)
    fn scale_move(&mut self) {
        if let (Some((dx, dy)), Some(bits)) = (&self.delta, self.bits) {
            self.moved = [times_two_to(dx, -bits).float(), times_two_to(dy, -bits).float()];
        }
    }

    /// [`below_at`] of this tick's point below for level d's root on `face` (None off the anchor's face)
    pub fn at(&mut self, rule: &Rule, face: i64, root: &keep::Root, d: i64) -> Option<[f64; 2]> {
        if self.anchor.as_ref()?.0 != face {
            return None;
        }
        for again in [false, true] {
            let fresh = self.levels.get(&(d, face)).is_some_and(|(tau, _, _)| *tau == root.tau);
            if !fresh {
                let at = below_at(rule, &self.anchor.as_ref()?.1, root, d);
                let grow = rule.q_grow(d);
                if self.bits.is_none() {
                    // (the growth's power of two, from its logarithm, never its float, which may be infinite; not its
                    // parts' lengths: a level above the root's growth is phi^-k as (L_k - F_k sqrt 5) / 2, its parts
                    // phi^k each: the engine's review of 16 December 2026)
                    self.bits = Some((rule.log_shrink(d, 0) / std::f64::consts::LN_2).round() as i64);
                    self.scale_move();
                }
                let grow = times_two_to(&grow, self.bits.unwrap_or(0)).float();
                self.levels.insert((d, face), (root.tau.clone(), at, grow));
                if at.iter().all(|a| a.is_finite()) && grow.is_finite() {
                    self.grow_most = self.grow_most.max(grow * rule.ring.stretch.max(1.0));
                }
            }
            let (_, at, grow) = self.levels[&(d, face)];
            // (a level so much finer than the point's place that its answer is past a float's range: as below_at()
            // has it, not a NaN of infinities)
            if !(at.iter().all(|a| a.is_finite()) && grow.is_finite()) {
                return self.now.as_ref().map(|now| below_at(rule, now, root, d));
            }
            let off = [self.moved[0] * grow, self.moved[1] * grow * rule.ring.stretch];
            if off[0].abs().max(off[1].abs()) <= ANCHOR_REACH {
                return Some([at[0] + off[0], at[1] + off[1]]);
            }
            // (a level new since the anchor, finer than any before, moved too far in its units: anchored here, and asked
            // again)
            if !again && let Some(now) = self.now.clone() {
                self.anchor_at(face, &now);
            }
        }
        self.now.as_ref().map(|now| below_at(rule, now, root, d))
    }
}

/// `p grow - q` as a float: Q5's mul() and sub() worked in fractions never brought to lowest terms (dashu's Relaxed),
/// brought to them once at the end, so the float is the one they gave (Q5::float() of the same fractions). Each of
/// their steps reduced by a gcd, of numbers hundreds of digits long a deep level down, was most of the point below's
/// place on a face (below_at(), every level near the drone every tick: the Penrose plane's fast dive, 15 December 2026)
fn grown_less(p: &Q5, grow: &Q5, q: &Q5) -> f64 {
    let r = |x: &RBig| Relaxed::from_parts(x.numerator().clone(), x.denominator().clone());
    let (pa, pb, ga, gb) = (r(&p.a), r(&p.b), r(&grow.a), r(&grow.b));
    let five = Relaxed::from_parts(IBig::from(5u8), dashu::integer::UBig::ONE);
    let a = &pa * &ga + &five * &pb * &gb - r(&q.a);
    let b = &pb * &ga + &pa * &gb - r(&q.b);
    // (the float of a + b sqrt 5 from the fractions as they are: sqrt_quotient() is good to 2^-64 of the value however
    // it's written, so it's the float of the lowest terms but where the value is within that of halfway between two
    // floats; bringing them to lowest terms, a gcd of numbers a few thousand bits long each, was most of this)
    let (an, ad) = (a.numerator(), IBig::from(a.denominator().clone()));
    let (bn, bd) = (b.numerator(), IBig::from(b.denominator().clone()));
    crate::numbers::sqrt_quotient(&(an * &bd), &(bn * &ad), 5, &(&ad * &bd), 64)
}

/// The point below as its own face sees it, exactly, for [`below_at`]: its (u, v), the search's lattice point and its
/// offset in the world's level steps (as centers() takes it), as the face's ideal point; None if the face has no frame.
/// Asked of nothing but the face's frame. By centers(), with no window, the world's exact anchor and the points across
/// every side of the face were worked out as well and thrown away: on a smooth chart what they needed was taken as no
/// answer, and the place was had only from the 24th loop of the Penrose monkey's slow dive, every near cut on the face
/// below moving 5,000 to 11,000 of the drone's heights in a frame there; given it, the chart's trees were made down to
/// each new world's depth on the frame's thread, 97 to 126 ms in the headset where a dive first reached 2^36 cells
/// across a face (14 December 2026)
pub fn below_seen(map: &levels::Map, here: &Here, below: &Below) -> Result<Option<keep::Center>, Stop> {
    if below.face >= map.faces.frames.q_ev_y.len() || here.levels < 0 {
        return Err(Stop::Bad(format!("the point below on face {} of a world of {} levels", below.face, here.levels)));
    }
    let two_n = RBig::from(IBig::ONE << here.levels as usize);
    let step = |base: &IBig, d: f64| -> Result<RBig, Stop> {
        let d = crate::numbers::float_rational(d).ok_or_else(|| Stop::Bad(format!("the point below's offset isn't a number: {d}")))?;
        Ok((RBig::from(base.clone()) + d) / &two_n)
    };
    let (u, v) = (step(&below.base.0, below.d[0])?, step(&below.base.1, below.d[1])?);
    Ok(map.faces.ideal_exact(below.face, &u, &v).map(|(x, y)| keep::Center { x, y, extra: 0.0 }))
}

#[cfg(test)]
mod grown_tests {
    use super::*;
    use crate::numbers::q_phi;

    /// grown_less() against Q5's own mul() and sub() and float(): the same float, bit for bit, for fractions of every
    /// size (the point below as a face sees it, LAMBDA^d of every sign and depth, a root's place): 800 of them
    #[test]
    fn grown_less_is_q5s_own() {
        let mut seed = 12345u64;
        let mut next = |bits: u32| -> IBig {
            let mut x = IBig::ZERO;
            for _ in 0..bits.div_ceil(60) {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                x = (x << 60) + IBig::from(seed >> 4);
            }
            if seed & 1 == 1 { -x } else { x }
        };
        for d in [-700i64, -100, -3, 0, 2, 50, 300, 900].into_iter().cycle().take(8 * 25) {
            let grow = q_phi(d);
            for bits in [8u32, 64, 400, 1500] {
                let frac = |n: IBig, den: IBig| {
                    let (_, magnitude) = den.into_parts();
                    RBig::from_parts(n, magnitude + dashu::integer::UBig::ONE)
                };
                let p = Q5::new(frac(next(bits), next(bits / 2 + 1)), frac(next(bits), next(bits / 2 + 1)));
                let q = Q5::new(frac(next(bits), next(9)), frac(next(bits), next(9)));
                let want = p.mul(&grow).sub(&q).float();
                let got = grown_less(&p, &grow, &q);
                assert!(want.to_bits() == got.to_bits(), "d {d} bits {bits}: {want} against {got}");
            }
        }
    }

    /// BelowAt against below_at() itself: the point below a few level units from a root (deep and shallow levels, roots
    /// hundreds of digits long), moved tick by tick out to 20,000 units (past ANCHOR_REACH's anchoring nowhere, then a
    /// move that is): each answer within 2^-30 of a level unit of the exact one, and a root changed on a level heeded
    #[test]
    fn below_at_anchored_is_below_at() {
        let rule = Rule::penrose();
        let mut seed = 777u64;
        let mut next = |bits: u32| -> IBig {
            let mut x = IBig::ZERO;
            for _ in 0..bits.div_ceil(60) {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                x = (x << 60) + IBig::from(seed >> 4);
            }
            if seed & 1 == 1 { -x } else { x }
        };
        let small = |n: i64, den: u64| Q5::new(RBig::from_parts(IBig::from(n), dashu::integer::UBig::from(den)), RBig::ZERO);
        // (the point a few units off a level's root: level 120, and level 1600, whose growth is past a float's range)
        for base in [120i64, 1600] {
            let levels: Vec<i64> = vec![base - 300, base - 40, base, base + 7, base + 60, base + 600];
            let roots: Vec<keep::Root> = levels.iter().map(|_| keep::Root { tau: [next(900), next(900), next(900), next(900)], placed: None }).collect();
            let (rx, ry) = keep::exact_xy(&rule, &roots[2].tau);
            let grow = rule.q_grow(base);
            let start = keep::Center { x: rx.add(&small(3, 7)).div(&grow).unwrap(), y: ry.add(&small(-5, 3)).div(&grow).unwrap(), extra: 0.0 };
            let mut cache = BelowAt::default();
            let mut point = start.clone();
            let mut roots_now = roots.clone();
            for tick in 0..12 {
                // (a move of up to 20,000 of the base level's units, then one far past the anchor's reach)
                let step = if tick == 11 { small(1 << 40, 1) } else { small(1700 * tick + 13, 9) };
                point = keep::Center { x: point.x.add(&step.div(&grow).unwrap()), y: point.y.sub(&step.div(&grow).unwrap()), extra: 0.0 };
                if tick == 6 {
                    roots_now[1] = keep::Root { tau: [next(700), next(700), next(700), next(700)], placed: None };
                }
                cache.update(3, Some(&point));
                for (k, &d) in levels.iter().enumerate() {
                    let want = below_at(&rule, &point, &roots_now[k], d);
                    let got = cache.at(&rule, 3, &roots_now[k], d).unwrap();
                    for c in 0..2 {
                        let same = if want[c].is_finite() {
                            (got[c] - want[c]).abs() <= 2f64.powi(-30) * want[c].abs().max(1.0)
                        } else {
                            got[c].to_bits() == want[c].to_bits()
                        };
                        assert!(same, "base {base} tick {tick} level {d}: {got:?} against {want:?}");
                    }
                }
                assert!(cache.at(&rule, 4, &roots_now[0], 0).is_none(), "another face's answer from this face's anchor");
            }
        }
        // The anchored answers themselves: levels within ten of each other, moves of a few hundred of the finest one's
        // units, the anchor the first tick's all through (above, the finest level's move re-anchors every tick); then
        // another face, and no point at all
        let levels: Vec<i64> = vec![70, 74, 78, 80];
        let roots: Vec<keep::Root> = levels.iter().map(|_| keep::Root { tau: [next(400), next(400), next(400), next(400)], placed: None }).collect();
        let (rx, ry) = keep::exact_xy(&rule, &roots[3].tau);
        let grow = rule.q_grow(80);
        let mut point = keep::Center { x: rx.add(&small(1, 3)).div(&grow).unwrap(), y: ry.add(&small(2, 5)).div(&grow).unwrap(), extra: 0.0 };
        let mut cache = BelowAt::default();
        let mut anchored = None;
        for tick in 0..10 {
            let step = small(37 * tick - 120, 7);
            point = keep::Center { x: point.x.add(&step.div(&grow).unwrap()), y: point.y.add(&step.div(&grow).unwrap()), extra: 0.0 };
            cache.update(2, Some(&point));
            for (k, &d) in levels.iter().enumerate() {
                let want = below_at(&rule, &point, &roots[k], d);
                let got = cache.at(&rule, 2, &roots[k], d).unwrap();
                for c in 0..2 {
                    assert!((got[c] - want[c]).abs() <= 2f64.powi(-30) * want[c].abs().max(1.0), "small moves, tick {tick} level {d}: {got:?} against {want:?}");
                }
            }
            let x = cache.anchor.as_ref().map(|(_, at)| at.x.clone());
            if tick == 0 {
                anchored = x;
            } else {
                assert!(x == anchored, "anchored again at tick {tick}, the moves small");
            }
        }
        cache.update(5, Some(&point));
        assert!(cache.at(&rule, 2, &roots[0], 70).is_none(), "the old face's answer after the point's face changed");
        cache.update(2, None);
        assert!(cache.at(&rule, 2, &roots[0], 70).is_none(), "an answer with no point below");
    }
}
