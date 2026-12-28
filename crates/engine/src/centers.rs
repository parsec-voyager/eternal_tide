//! The point below as each face near it sees it: what a deep level's tiles are kept round ([`crate::keep::keep_near`]),
//! and the faces a deep level 0 takes.
//!
//! In its own face the point is the one below, exactly (its lattice base and its offset from it, a float's own
//! fraction). In a face across a side from one already placed it's the side's point nearest the foot, exactly, moved
//! to the foot along that face's patch carried past its side: a least-squares step on its Jacobian there, in floats
//! (the step is small). What that step leaves over is kept too (map units: the foot's height off the carried patch,
//! about nothing unless the surface folds there). Faces whose side's point is further than the window aren't placed.
//!
//! The first face's (u, v) are exact; the others hold a float step, so they're the add-on's to its rounding (its
//! least-squares is a library's SVD, this one the normal equations).

use crate::below::Others;
use crate::chart::{Chart, V3, least_squares};
use crate::faces::Faces;
use crate::keep::{Center, World, offset_of};
use crate::mesh::Mesh;
use crate::numbers::{Q5, float_rational, quotient};
use crate::smooth::Stop;
use crate::tick::Under;
use dashu::integer::IBig;
use dashu::rational::RBig;
use std::collections::{BTreeMap, VecDeque};

/// The point below as the faces near it see it: each one's (u, v), exactly, and what [`crate::keep::keep_near`]
/// takes of it (its ideal point and what the step onto the face left over); `order` is the faces as they were
/// placed, the point's own first (the order a deep level 0 takes its faces' tiles in)
#[derive(Debug, Clone)]
pub struct Centers {
    pub order: Vec<i64>,
    pub uv: BTreeMap<i64, (RBig, RBig)>,
    pub seen: BTreeMap<i64, Center>,
}

/// The point `t` along a face's side `s` (from its corner s), as (u, v)
pub fn side_uv(s: usize, t: &RBig, sides: usize) -> (RBig, RBig) {
    let (zero, one, back) = (RBig::ZERO, RBig::ONE, RBig::ONE - t);
    match (sides, s) {
        (_, 0) => (t.clone(), zero),
        (3, 1) => (back, t.clone()),
        (3, _) => (zero, back),
        (_, 1) => (one, t.clone()),
        (_, 2) => (back, one),
        _ => (zero, back),
    }
}

/// How far along a face's side `s` (from its corner s) the point (u, v) is, as [`side_uv`] counts
pub fn side_t(u: &RBig, v: &RBig, s: usize, sides: usize) -> RBig {
    match (sides, s) {
        (_, 0) => u.clone(),
        (3, 1) => (RBig::ONE + v - u) / RBig::from(2),
        (3, _) => RBig::ONE - v,
        (_, 1) => v.clone(),
        (_, 2) => RBig::ONE - u,
        _ => RBig::ONE - v,
    }
}

fn float_of(x: &RBig) -> f64 {
    quotient(x.numerator(), &IBig::from(x.denominator().clone()))
}

fn exact(x: f64, what: &str) -> Result<RBig, Stop> {
    float_rational(x).ok_or_else(|| Stop::Bad(format!("{what} isn't a number: {x}")))
}

/// The point below in its own face, exactly: its (u, v) there
fn own_uv(world: &World, under: &Under) -> Result<(RBig, RBig), Stop> {
    if world.n < 0 {
        return Err(Stop::Bad(format!("a world of {} levels", world.n)));
    }
    let two_n = RBig::from(IBig::ONE << world.n as usize);
    let u0 = (RBig::from(under.base.0.clone()) + exact(under.d[0], "the point below's offset")?) / &two_n;
    let v0 = (RBig::from(under.base.1.clone()) + exact(under.d[1], "the point below's offset")?) / &two_n;
    Ok((u0, v0))
}

/// The point below as its own face alone sees it: [`centers`] with no face across a side looked at (none of the
/// chart is asked, so nothing is needed of a smooth one)
pub fn own(faces: &Faces, world: &World, under: &Under) -> Result<Centers, Stop> {
    let f = under.face as i64;
    let (u, v) = own_uv(world, under)?;
    let (x, y) = faces.ideal_exact(under.face, &u, &v).ok_or_else(|| Stop::Bad(format!("face {f} has no frame")))?;
    Ok(Centers {
        order: vec![f],
        uv: BTreeMap::from([(f, (u, v))]),
        seen: BTreeMap::from([(f, Center { x, y, extra: 0.0 })]),
    })
}

/// The point below (`under`: its face, its base of the world's level and its offset from it in level steps; `foot`:
/// its place, map units from the world's anchor) as each face within `window` of it sees it. A smooth chart may
/// stop at what it needs given: the call is made again then, from the start (nothing is kept between). What else of the
/// mesh is so near, and no side within the window leads to, is seen from the point of it nearest `foot` on: told by
/// `others` (round `foot`, as far), or left out.
pub fn centers(
    mesh: &Mesh,
    chart: &Chart,
    faces: &Faces,
    world: &World,
    under: &Under,
    foot: V3,
    window: f64,
    mut others: Option<Others>,
) -> Result<Centers, Stop> {
    let count = mesh.len().min(chart.len()).min(faces.frames.q_ev_y.len());
    if under.face >= count {
        return Err(Stop::Bad(format!("face {} of {count}", under.face)));
    }
    let (u0, v0) = own_uv(world, under)?;
    let two_n = RBig::from(IBig::ONE << world.n as usize);
    let mut found = Centers { order: vec![under.face as i64], uv: BTreeMap::new(), seen: BTreeMap::new() };
    let mut extra: BTreeMap<i64, f64> = BTreeMap::new();
    found.uv.insert(under.face as i64, (u0, v0));
    extra.insert(under.face as i64, 0.0);
    // The step is solved in the mesh's units (map units over rho 2^n, as many as there are: 2^n alone is past a
    // float's range 1024 levels down), then scaled exactly
    let unit = exact(world.rho, "the world's unit")? * &two_n;
    let anchor = world.anchor_rational();
    let clamp = |x: RBig| {
        if x < RBig::ZERO {
            RBig::ZERO
        } else if x > RBig::ONE {
            RBig::ONE
        } else {
            x
        }
    };
    let mut queue = VecDeque::from([under.face]);
    loop {
        let Some(f) = queue.pop_front() else {
            // (past `count`, a face has no frame)
            let come = |g: usize| g >= count || found.uv.contains_key(&(g as i64));
            let there = others.as_mut().map(|others| others.next(&come)).transpose()?.flatten();
            let Some(there) = there else { break };
            let at = &there.at;
            let of =
                |base: &IBig, d: f64| Ok::<_, Stop>((RBig::from(base.clone()) + exact(d, "a near point")?) / &two_n);
            let g = at.face as i64;
            found.uv.insert(g, (of(&at.base.0, at.d[0])?, of(&at.base.1, at.d[1])?));
            extra.insert(g, there.off);
            found.order.push(g);
            queue.push_back(at.face);
            continue;
        };
        let (u, v) = found.uv[&(f as i64)].clone();
        let sides = mesh.sides(f);
        for s in 0..sides {
            let Some((g, side, same)) = mesh.side_across(f, s) else { continue };
            if g >= count || found.uv.contains_key(&(g as i64)) {
                continue;
            }
            let t = clamp(side_t(&u, &v, s, sides));
            let (ue, ve) = side_uv(side, &if same { t } else { RBig::ONE - t }, mesh.sides(g));
            let point = chart.point_q5(g, &Q5::new(ue.clone(), RBig::ZERO), &Q5::new(ve.clone(), RBig::ZERO))?;
            let place = offset_of(&point, &anchor, world.n, world.rho);
            let gap = [0, 1, 2].map(|k| foot[k] - place[k]);
            // (hypot: a far face's gap squared overflows; a gap that isn't a number isn't near)
            if !(gap[0].hypot(gap[1]).hypot(gap[2]) <= window) {
                continue;
            }
            let derivatives = chart.derivatives(&[g as i64], &[float_of(&ue)], &[float_of(&ve)])?;
            let (ju, jv): (V3, V3) =
                (std::array::from_fn(|k| derivatives[0][k]), std::array::from_fn(|k| derivatives[1][k]));
            let step = least_squares(ju, jv, gap);
            if unit == RBig::ZERO {
                return Err(Stop::Bad("a world of no size".into()));
            }
            let at = (
                ue + exact(step[0], "the step onto a face")? / &unit,
                ve + exact(step[1], "the step onto a face")? / &unit,
            );
            let left = [0, 1, 2].map(|k| ju[k] * step[0] + jv[k] * step[1] - gap[k]);
            found.uv.insert(g as i64, at);
            // (squared, it's past a float's range from 500 halvings of a face on: from past 1,024 down a level 0 kept
            // nothing of such a face, and no level cut from it had tiles there)
            let off = (left[0] * left[0] + left[1] * left[1] + left[2] * left[2]).sqrt();
            extra.insert(g as i64, if off.is_finite() { off } else { left[0].hypot(left[1]).hypot(left[2]) });
            found.order.push(g as i64);
            queue.push_back(g);
        }
    }
    // Each one's ideal point (x, and y over the ring's stretch)
    for (&f, (u, v)) in &found.uv {
        let (x, y) = faces.ideal_exact(f as usize, u, v).ok_or_else(|| Stop::Bad(format!("face {f} has no frame")))?;
        found.seen.insert(f, Center { x, y, extra: extra[&f] });
    }
    Ok(found)
}

/// The point below as the faces within `reach` of it, over the faces themselves, see it (`reach` in units of 2^`shift`
/// of the world's lattice steps, of the faces' ideal units: in the steps themselves a face is past a float's range from
/// 1,024 levels down, and so is a coarse level's reach): in a face across a side from one already placed, as if the two
/// lay flat, that one turned about the side they share into this one's frame, the side as long as this one has it. What
/// a cut finds a level's tiles near the point below by ([`crate::levels::cut_levels`]). [`centers`] has the point where
/// the map has it, by a step off the side along the face's tangents, and by a corner of few faces, where those shrink to
/// nothing, the step lands tiles by the hundred off. Never further from a face's points than the way to them over the
/// faces is (round a corner past half a turn, nearer).
pub fn unfolded(
    mesh: &Mesh,
    faces: &Faces,
    levels: i64,
    under: &Under,
    (reach, shift): (f64, i64),
) -> Result<BTreeMap<i64, Center>, Stop> {
    let count = mesh.len().min(faces.frames.q_ev_y.len());
    if under.face >= count || levels < 0 || !(0..=levels).contains(&shift) {
        return Err(Stop::Bad(format!("face {} of {count} in a world of {levels} levels, by {shift}", under.face)));
    }
    let two_n = RBig::from(IBig::ONE << levels as usize);
    let offset = "the point below's offset";
    let u0 = (RBig::from(under.base.0.clone()) + exact(under.d[0], offset)?) / &two_n;
    let v0 = (RBig::from(under.base.1.clone()) + exact(under.d[1], offset)?) / &two_n;
    // (how many of the units a face's side is)
    let units = RBig::from(IBig::ONE << (levels - shift) as usize);
    // A face's ideal point of a (u, v), as floats
    let ideal = |f: usize, u: f64, v: f64| [u + faces.frames.ev_x[f] * v, faces.frames.ev_y[f] * v];
    // The corner a face's side s starts from (its first corner again past the last)
    let corner = |f: usize, s: usize| {
        let (u, v) = side_uv(s % mesh.sides(f), &RBig::ZERO, mesh.sides(f));
        ideal(f, float_of(&u), float_of(&v))
    };
    // A side of a face: along it (from its first corner on) and into the face, unit vectors, and its length
    let side_of = |f: usize, s: usize| {
        let (a, b, past) = (corner(f, s), corner(f, s + 1), corner(f, s + 2));
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dy);
        let along = [dx / length, dy / length];
        let inward = if along[0] * (past[1] - a[1]) - along[1] * (past[0] - a[0]) > 0.0 { 1.0 } else { -1.0 };
        (along, [-inward * along[1], inward * along[0]], length)
    };
    let mut uv: BTreeMap<i64, (RBig, RBig)> = BTreeMap::from([(under.face as i64, (u0, v0))]);
    let mut queue = VecDeque::from([under.face]);
    while let Some(f) = queue.pop_front() {
        let (u, v) = uv[&(f as i64)].clone();
        let sides = mesh.sides(f);
        for s in 0..sides {
            let Some((g, side, same)) = mesh.side_across(f, s) else { continue };
            if g >= count || uv.contains_key(&(g as i64)) {
                continue;
            }
            let (along, inward, length) = side_of(f, s);
            // The side's point nearest (its corner past an end), and the way from it (units): a point of the side as
            // it comes, then how much further along it the nearest is
            let clamp = |t: RBig| t.max(RBig::ZERO).min(RBig::ONE);
            let way = |t: &RBig| {
                let (ue, ve) = side_uv(s, t, sides);
                let [x, y] = ideal(f, float_of(&((&u - ue) * &units)), float_of(&((&v - ve) * &units)));
                (x * along[0] + y * along[1], x * inward[0] + y * inward[1])
            };
            let t = clamp(side_t(&u, &v, s, sides));
            // (a way past a float's range is past any reach, and says nothing of where the nearest point is)
            let (on, off) = way(&t);
            if !(on.is_finite() && off.is_finite()) {
                continue;
            }
            let t = clamp(&t + exact(on / length, "a step along a side")? / &units);
            let (on, off) = way(&t);
            if !(on.hypot(off) <= reach) {
                continue;
            }
            // The same way from the same point in the face across: along the side, and as far out of that face as it is
            // into this one
            let (over, into, across) = side_of(g, side);
            let (on, off) = (if same { on } else { -on } * across / length, -off * across / length);
            let (du, dv) = faces.frames.uv_float(g, on * over[0] + off * into[0], on * over[1] + off * into[1]);
            let (ue, ve) = side_uv(side, &if same { t } else { RBig::ONE - t }, mesh.sides(g));
            let step = "a step off a side";
            uv.insert(g as i64, (ue + exact(du, step)? / &units, ve + exact(dv, step)? / &units));
            queue.push_back(g);
        }
    }
    uv.into_iter()
        .map(|(f, (u, v))| {
            let (x, y) =
                faces.ideal_exact(f as usize, &u, &v).ok_or_else(|| Stop::Bad(format!("face {f} has no frame")))?;
            Ok((f, Center { x, y, extra: 0.0 }))
        })
        .collect()
}
