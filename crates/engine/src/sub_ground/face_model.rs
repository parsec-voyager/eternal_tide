//! A rung's face models: each face's place as a polynomial about its root (its frame, and its curve on a bent face),
//! fitted where the floor is, held to the point below, and a near cut's own model at the foot. Out of sub_ground.rs
//! (the code review's split of 16 December 2026), moved as it was.

use super::*;
use crate::below::{World, nearer_on};

/// A face's frame, bend and curve at a point of it (the chart's derivatives there: d/du, d/dv, d2/du2, d2/du dv,
/// d2/dv2; the face's skew ex, ey; the level's map units a level unit, `scale`, and its level unit in the face's
/// parameters, `small`). An ideal step (x, y) is (x - y ex / ey, y / ey) of the face's parameters times `small` (bars.rs's
/// Job::map), and a parameter `scale / small` map units: the frame the first derivatives so, the curve the second
/// (a flat chart's face is bilinear, the curve its whole bend; a smooth chart's, its bend near the point).
pub fn face_model(found: &[Vec<f64>], ex: f64, ey: f64, scale: f64, small: f64) -> ([V3; 2], f64, [V3; 3]) {
    let (ju, jv): (V3, V3) = (std::array::from_fn(|k| found[0][k]), std::array::from_fn(|k| found[1][k]));
    let frame = [ju.map(|a| scale * a), std::array::from_fn(|k| scale * (jv[k] / ey - ju[k] * ex / ey))];
    // (a level unit is `small` of the face's parameters, times its skew's longest side; a second derivative's stray
    // over a step of h is half its size times h squared, the three of them at most twice that)
    let skew = (1.0f64 + (ex / ey).abs()).max(1.0 / ey.abs());
    let second =
        (2..5).map(|which| (0..3).map(|k| found[which][k] * found[which][k]).sum::<f64>().sqrt()).fold(0.0, f64::max);
    let bend = scale * small * second * skew * skew;
    let h: [V3; 3] = std::array::from_fn(|which| std::array::from_fn(|k| scale * small * found[2 + which][k]));
    let curve = [
        h[0],
        std::array::from_fn(|k| (h[1][k] - h[0][k] * ex) / ey),
        std::array::from_fn(|k| (h[0][k] * ex * ex - 2.0 * h[1][k] * ex + h[2][k]) / (ey * ey)),
    ];
    (frame, bend, curve)
}

/// What a face's model is taken from: the chart, the face's skew (ex, ey), its root as placed, and the level's unit, in
/// map units (`scale`) and in the face's parameters (`small`, 0 once under a float's range; `unit`, however small)
pub struct Source<'a> {
    pub chart: &'a Chart<'a>,
    pub skew: (f64, f64),
    pub root: keep::Placed,
    pub scale: f64,
    pub small: f64,
    pub unit: Small,
}

impl<'a> Source<'a> {
    /// A level's face's; None where its root isn't placed
    pub fn of(map: &'a levels::Map, level: &Kept, face: i64) -> Option<Source<'a>> {
        let root = level.roots.get(&face)?.placed?;
        let frames = &map.faces.frames;
        Some(Source {
            chart: map.chart,
            skew: (frames.ev_x[face as usize], frames.ev_y[face as usize]),
            root,
            scale: level.scale,
            small: map.rule.shrink_float(level.d, 0),
            unit: map.rule.small(level.d),
        })
    }

    /// A step of the level's plane as one of the face's parameters (both level units)
    fn step(&self, p: [f64; 2]) -> [f64; 2] {
        let (ex, ey) = self.skew;
        [p[0] - p[1] * ex / ey, p[1] / ey]
    }

    /// The face's (u, v) at `p` (level units from its root)
    fn params(&self, p: [f64; 2]) -> [f64; 2] {
        let (ex, ey) = self.skew;
        let [ur, vr] = self.root.uv;
        [ur + self.small * (p[0] - p[1] * ex / ey), vr + self.small * p[1] / ey]
    }

    /// Where the face's (u, v) is, level units from its root: [`Source::params`] back
    fn at(&self, uv: [f64; 2]) -> [f64; 2] {
        let (ex, ey) = self.skew;
        let [u, v] = [0, 1].map(|k| (uv[k] - self.root.uv[k]) / self.small);
        [u + v * ex, v * ey]
    }

    /// The face's extraordinary corners by its root ([`CORNER_REACH`]): `whole` where the root's (u, v) are exact, so
    /// how far a corner is; else they're a shallow world's floats, a corner nearer the root than those tell being the
    /// root
    pub fn corners(&self, face: i64, whole: bool) -> Result<Vec<Corner>, Stop> {
        let mut found = Vec::new();
        let (ex, ey) = self.skew;
        for uv in self.chart.irregular_corners(face as usize) {
            // (level units; not a number, both under a float's range: by it)
            let about = (0..2).map(|k| (uv[k] - self.root.uv[k]).abs()).fold(0.0, f64::max) / self.small;
            if about > 2.0 * CORNER_REACH {
                continue;
            }
            let unit = self.unit.exact().ok_or_else(|| Stop::Bad("a level with no unit".into()))?;
            let mut off = [0.0; 2];
            for k in 0..2 {
                off[k] =
                    to_float(&((of_float(uv[k])? - of_float(self.root.uv[k])? - of_float(self.root.rest[k])?) / &unit));
            }
            if !whole && off[0].abs().max(off[1].abs()) < SAME_CORNER {
                off = [0.0; 2];
            }
            let at = [off[0] + off[1] * ex, off[1] * ey];
            if at[0].hypot(at[1]) <= CORNER_REACH {
                found.push(Corner { uv, at });
            }
        }
        Ok(found)
    }

    /// The corner of the face nearest `p` (level units from the root), and the step of the face's parameters there from
    /// it (level units; none within [`ON_CORNER`])
    fn nearest_corner(&self, face: &RungFace, p: [f64; 2]) -> Option<(Corner, [f64; 2])> {
        let off = |corner: &Corner| (p[0] - corner.at[0]).hypot(p[1] - corner.at[1]);
        let corner = *face.corners.iter().min_by(|a, b| off(a).total_cmp(&off(b)))?;
        let by = [p[0] - corner.at[0], p[1] - corner.at[1]];
        Some((corner, if off(&corner) < ON_CORNER { [0.0; 2] } else { self.step(by) }))
    }

    /// Whether `p` (level units from the root) is behind one of the face's corners, past both sides that meet there.
    /// Past one side the next face's surface goes on from this one's in its parameters; what's behind a corner comes in
    /// them by one way round it or by the other, and the two don't meet.
    fn behind(&self, face: &RungFace, p: [f64; 2]) -> bool {
        let Some((corner, [du, dv])) = self.nearest_corner(face, p) else { return false };
        // (a corner's (u, v) are 0s and 1s: a face goes from it to the other end each way, a triangle from its second
        // and third to the side between them)
        let [past_u, past_v] =
            [(du, corner.uv[0]), (dv, corner.uv[1])].map(|(d, end)| if end == 0.0 { d < 0.0 } else { d > 0.0 });
        match (self.chart.triangle(face.face as usize), corner.uv) {
            (true, [1.0, _]) => past_v && du + dv > 0.0,
            (true, [_, 1.0]) => past_u && du + dv > 0.0,
            _ => past_u && past_v,
        }
    }

    /// The points a model at `at` is measured at, out to `reach`'s half side round it (along its ways, level units): two
    /// rings, at the reach and half of it, each point as far out as the face goes that way, and the corners within it,
    /// where the surface bends most
    fn round(&self, face: &RungFace, at: [f64; 2], reach: &Square) -> Vec<[f64; 2]> {
        let within = |c: &[f64; 2]| {
            let off = reach.at([c[0] - at[0], c[1] - at[1]]);
            off[0].hypot(off[1]) <= reach.half
        };
        face.rings(at, reach).into_iter().chain(face.corners.iter().map(|c| c.at).filter(within)).collect()
    }

    /// The surface at `points` (level units from the face's root), map units from the root's place: by the chart's own
    /// points, or a level unit being too small a part of the face for those, by its steps from the root, as the level's
    /// tiles are placed
    fn places(&self, face: &RungFace, points: &[[f64; 2]]) -> Result<Vec<V3>, Stop> {
        let count = points.len();
        if self.small >= FIT_LEAST {
            // (a parameter `scale / small` map units: the surface's points from the root's in map units)
            let to_map = self.scale / self.small;
            let (us, vs): (Vec<f64>, Vec<f64>) =
                std::iter::once(&[0.0; 2]).chain(points).map(|&p| self.params(p).into()).unzip();
            let found = self.chart.points_deep(&vec![face.face; count + 1], &us, &vs)?;
            return Ok(found[1..].iter().map(|q| std::array::from_fn(|k| to_map * (q[k] - found[0][k]))).collect());
        }
        let (us, vs): (Vec<f64>, Vec<f64>) = points.iter().map(|&p| self.step(p).into()).unzip();
        let ([ur, vr], rest) = (self.root.uv.map(|x| vec![x; count]), vec![self.root.rest; count]);
        // (a map unit of the face's parameters: floats' points of a face with an uneven corner are off by what they round
        // to however small the step, thousands of map units 64 halvings down)
        let map_unit = Some(self.small / self.scale);
        let found = self.chart.steps(&vec![face.face; count], &ur, &vr, &rest, &us, &vs, 1, self.unit, map_unit)?;
        Ok(found.chunks_exact(3).map(|q| std::array::from_fn(|k| self.scale * q[k])).collect())
    }

    /// How far a face's model taken `far` level units off may be from the surface for want of its third order (map units
    /// of the level's world): ten times that of a face as bent as it's wide
    fn third(&self, far: f64) -> f64 {
        10.0 * self.scale * far * (self.small * far).powi(2)
    }

    /// The face's model at `at` (level units from its root): its frame, bend and curve ([`face_model`]). By a corner
    /// they're taken from the corner, exactly: as far as they are from it is what they go by. Right at one there's
    /// only what a step a level unit long makes of the surface, off by about as much as it's long a unit out.
    fn model(&self, face: &RungFace, at: [f64; 2]) -> Result<([V3; 2], f64, [V3; 3]), Stop> {
        let (ex, ey) = self.skew;
        let Some((corner, step)) = self.nearest_corner(face, at) else {
            let [u, v] = self.params(at);
            let found = self.chart.derivatives(&[face.face], &[u], &[v])?;
            return Ok(face_model(&found, ex, ey, self.scale, self.small));
        };
        let unit = self.unit.exact().ok_or_else(|| Stop::Bad("a level with no unit".into()))?;
        let along = |k: usize| Ok::<_, Stop>(of_float(corner.uv[k])? + of_float(step[k])? * &unit);
        let found = self.chart.derivatives_over(face.face as usize, (&along(0)?, &along(1)?), &unit)?;
        let (frame, mut bend, curve) = face_model(&found, ex, ey, self.scale, 1.0);
        if step == [0.0; 2] {
            bend = frame.map(|way| way.iter().map(|x| x * x).sum::<f64>().sqrt()).into_iter().fold(bend, f64::max);
        }
        Ok((frame, bend, curve))
    }
}

/// A face's model by an extraordinary corner taken by the foot (`foot`: map units of the rung's world), as near as the
/// surface is one curve: again where it has the foot on the face, from its root's, till that's no way off. Its root at
/// such a corner itself, it's first taken at the middle of its tiles (`middle`: level units from the root): there the
/// surface has no second order in the face's parameters, and its first is 0 (three faces) or without end (five and
/// more), so a model taken there was some 100 times too small a thousand units out, or a tenth, and had no bend to say
/// so. A smooth Penrose cube's big tiles hung in the sky beside it, and by such corners of the smooth Penrose monkey
/// they weren't there (26 December 2026).
pub fn take_by(source: &Source, face: &mut RungFace, middle: [f64; 2], foot: V3) -> Result<(), Stop> {
    let far = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let near = |face: &RungFace| face.corners.iter().map(|c| far(face.about, c.at)).fold(f64::INFINITY, f64::min);
    if near(face) < AT_CORNER {
        anchor(source, face, middle, true)?;
    }
    for _ in 0..TAKEN_BY {
        let at = from_root(face, foot);
        // (not a number: a level so far off that its face is past a float's range)
        if !(far(at, face.about) > CORNER_SHARE * near(face) && at[0].is_finite() && at[1].is_finite()) {
            break;
        }
        anchor(source, face, at, true)?;
    }
    Ok(())
}

/// Where a map point (the rung's world's map units) is on a face of it, from its root, in level units: the frame's
/// least squares (what's off the face's plane there dropped)
pub fn from_root(face: &RungFace, point: V3) -> [f64; 2] {
    let dot = |p: V3, q: V3| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let r = [point[0] - face.place[0], point[1] - face.place[1], point[2] - face.place[2]];
    // (the least squares in the tangents there, from the root's; on a curved face again from where that lands, a few
    // times: Newton's steps onto the surface as its curve has it)
    let mut at = face.about;
    for _ in 0..if face.curved() { 6 } else { 1 } {
        let [ex, ey] = face.tangents_at(at);
        let on = face.surface_at(at);
        let off = [r[0] - on[0], r[1] - on[1], r[2] - on[2]];
        let (a11, a12, a22, b1, b2) = (dot(ex, ex), dot(ex, ey), dot(ey, ey), dot(ex, off), dot(ey, off));
        let det = (a11 * a22 - a12 * a12).max(1e-300);
        let step = [(a22 * b1 - a12 * b2) / det, (a11 * b2 - a12 * b1) / det];
        at = [at[0] + step[0], at[1] + step[1]];
        if !(at[0].is_finite() && at[1].is_finite())
            || step[0].abs().max(step[1].abs()) < 1e-12 * (1.0 + at[0].abs().max(at[1].abs()))
        {
            break;
        }
    }
    at
}

/// A rung's face [`fitted`] where the foot is on it (`there`: map units of the rung's world): at `at`, by the model it
/// has, and then where the one just fitted has the foot, till that's where it was taken; `known`: `at` is the foot's
/// own place, not a model's. (A face beside the drone's, by a corner, had its first tick's bars round where its model of
/// before had the foot: off by up to all their distance for that one tick, at 3 of 1,000 random places. 31 December 2026)
#[allow(clippy::too_many_arguments)]
pub fn fitted_by(
    map: &levels::Map,
    level: &Kept,
    face: &mut RungFace,
    mut at: [f64; 2],
    known: bool,
    there: V3,
    reach: f64,
    foot: f64,
    over: bool,
) -> Result<f64, Stop> {
    let below = over.then_some(there);
    for _ in 0..FITTED_AGAIN {
        let was = face.about;
        let stray = fitted(map, level, face, at, reach, foot, below)?;
        if known || face.about == was || !stray.is_finite() {
            return Ok(stray);
        }
        let now = from_root(face, there);
        if !((now[0] - at[0]).hypot(now[1] - at[1]) > FOOT_MOVED * reach) {
            return Ok(stray);
        }
        at = now;
    }
    fitted(map, level, face, at, reach, foot, below)
}

/// Where the foot is (`there`: map units of the rung's world) on a rung's face that the drone isn't over, in level units
/// from its root: by the face's model, which where a level unit is under FIT_LEAST of the face is its root's, a thousand
/// level units off maybe, and is first taken anew by the foot if it may be off by more than `foot` there (map units).
/// (A level of tiles 350,000 map units long was up to 12 off in the faces beside the drone's, 40 halvings down by an
/// uneven corner, and a cut's box, laid round where the model had the foot, up to 120 off it: found by random places, 29
/// December 2026, and the review of 31 December.)
///
/// Of a bigger level unit the model is one of much of the face. Where the face folds, its steps to the foot may end past
/// the face's side or by another low of it: where that's out of `reach` (how far the level is drawn, map units) and the
/// face itself may not be, the place is looked for on the surface ([`nearer_on`]). (1 in 1,000 random places on folded
/// shapes had a level's bars cut 10 to 80 map units aside on a face beside the drone's: 1 January 2027) True where it was
/// found so: the model's own surface there says nothing of where the foot is.
pub fn foot_on(
    map: &levels::Map,
    world: &World,
    level: &Kept,
    face: &mut RungFace,
    there: V3,
    foot: f64,
    reach: f64,
) -> Result<([f64; 2], bool), Stop> {
    let mut at = from_root(face, there);
    if face.exact {
        return Ok((at, false));
    }
    let Some(source) = Source::of(map, level, face.face) else { return Ok((at, false)) };
    if source.small >= FIT_LEAST {
        let uv = source.params(face.on_face(at));
        let found = nearer_on(map.mesh, map.chart, map.search, world, there, face.face as usize, uv, reach)?;
        return Ok(found.map_or((at, false), |uv| (source.at(uv), true)));
    }
    if !face.corners.is_empty() {
        return Ok((at, false));
    }
    for _ in 0..FITTED_AGAIN {
        let on = face.on_face(at);
        let far = (on[0] - face.about[0]).hypot(on[1] - face.about[1]);
        if !(source.third(far) > foot && on.iter().all(|x| x.is_finite())) {
            break;
        }
        anchor(&source, face, on, true)?;
        at = from_root(face, there);
    }
    Ok((at, false))
}

/// How far a face's model strays from the surface within `reach` level units of `at` (level units from its root):
/// map units of the rung's world, the most of a ring of the surface's points round the face's point nearest `at` (on
/// the face itself), its model taken again there first unless its last fit reaches that far round it (FIT_SLACK
/// further, so the foot moves on some before it's taken again). A flat chart's face is its model (0); a face whose
/// level unit is under FIT_LEAST of its parameters, or whose tiles aren't cut to it, keeps its root's, its bend out to
/// `reach` the stray. Taken where
/// the floor is drawn, a smooth chart's curve is the surface there: the smooth Darb torus's coarse levels, built for
/// their faces' bend (the model at the root, flat), are drawn as supertiles (half the levels a slow dive built).
///
/// And at the foot itself no further off the surface than `foot` (map units of the rung's world: a share of the
/// drone's height, the nearest a bar is seen from): past that, the model is anchored again at the foot, the
/// surface's point and tangents there (anchor()). The stray out to `reach` is a share of the distance there; under
/// the drone it's the height that counts. A fit kept while the foot moved on within its reach (a coarse level's
/// reach a face across) was off where the drone was by more than its height: a coarse level drawn over every finer
/// one (the smooth Darb torus's slow dive, the view one bar's color for a second, 40 to 47% of the picture when it
/// went), or under the map's own surface and not seen at all (13 December 2026: its model 1.1 to 2.2 map units off
/// at the foot, the drone 4 to 5 over it, the stray it reported nothing: measured at a reach a face across, scaled by
/// the foot's distance over that).
///
/// The face the drone is over is then held to the point below itself (`below`: map units of the rung's world; None
/// on every other face): pin().
#[allow(clippy::too_many_arguments)]
pub fn fitted(
    map: &levels::Map,
    level: &Kept,
    face: &mut RungFace,
    at: [f64; 2],
    reach: f64,
    foot: f64,
    below: Option<V3>,
) -> Result<f64, Stop> {
    if face.exact {
        return Ok(0.0);
    }
    let stray = match Source::of(map, level, face.face) {
        Some(source) => fit_face(&source, face, at, reach, foot)?,
        None => face.bend * reach * reach,
    };
    if let Some(point) = below {
        pin(face, at, point, foot);
    }
    Ok(stray)
}

/// A face's model held to the point below the drone (`point`: map units of the rung's world, on this face; `at` its
/// place on the face as the model has it, level units from the root): where the model is off it by more than `foot`,
/// taken again about `at`, its tangents and curve its own there and its point the point below's (true if it was moved).
/// Measured, not estimated: the point below is the surface under the drone, what the finer levels are drawn by. A
/// chart's derivatives are some eight digits short of the surface's, and a model taken at a root was off where the
/// drone was by that share of how far the root is: a coarse level deep in a dive has its root some hundred thousand of
/// the drone's heights off, so it was off by thousandths of the height under the drone, past the step the levels are
/// pushed apart by, and more each loop as the drone came down. It was drawn over every finer level, its color over
/// the view for a second, gone as the level's drawing changed (the smooth Darb torus's slow dive, the slab of 12 and
/// 13 December 2026: a level 8's model 0.02% of the height off at the foot growing to 1.4% over 40 frames).
pub fn pin(face: &mut RungFace, at: [f64; 2], point: V3, foot: f64) -> bool {
    let want: V3 = std::array::from_fn(|k| point[k] - face.place[k]);
    let model = face.surface_at(at);
    let off = (0..3).map(|k| (model[k] - want[k]).powi(2)).sum::<f64>().sqrt();
    if off.is_nan() || off <= foot {
        return false;
    }
    face.frame = face.tangents_at(at);
    face.about = at;
    face.base = want;
    true
}

/// fitted()'s fit, given what the face's model is taken from
pub fn fit_face(source: &Source, face: &mut RungFace, at: [f64; 2], reach: f64, foot: f64) -> Result<f64, Stop> {
    // (a level unit too small a part of the face to measure by the chart's points: its root's, held to the point below
    // where the drone is over it, fitted()'s pin(), and taken anew at the foot where the root's third order counts; but
    // by a corner no part of the surface is too small to bend)
    let apart = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    if source.small < FIT_LEAST && face.corners.is_empty() || !(at[0].is_finite() && at[1].is_finite()) {
        let on = face.on_face(at);
        if source.third(apart(on, face.about)) > foot && on.iter().all(|x| x.is_finite()) {
            anchor(source, face, on, true)?;
        }
        return Ok(face.bend * reach * reach);
    }
    // (a face whose tiles aren't cut to it: they run on past its sides, a tile out, at a coarse level a face or more,
    // where the next face's surface is at other parameters and no model of its own stands for it; measured there, the
    // smooth monkey's fits strayed by whole faces. Its root's bend, as before; anchored again at the foot where the
    // foot is on the face and the model's own second order out to it is more than the foot may be off by, the whole
    // model the surface's there)
    if face.sides.is_none() && face.corners.is_empty() {
        let on = face.on_face(at);
        if apart(on, at) == 0.0 && face.bend * apart(at, face.about).powi(2) > foot {
            anchor(source, face, at, true)?;
        }
        return Ok(face.bend * reach * reach);
    }
    let at = face.on_face(at);
    // (the foot behind a corner: a model there is the surface all round, and yet none of the face's own tiles are by it)
    if source.behind(face, at) {
        face.fit = None;
        if face.bend * apart(at, face.about).powi(2) > foot {
            anchor(source, face, at, true)?;
        }
        return Ok(f64::INFINITY);
    }
    // (measured at the fit's own reach, a stray nearer in less, Fit::within(): measured so much further out, every coarse
    // level of the smooth monkey was over)
    if let Some(fit) = face.fit
        && apart(at, fit.about) + reach <= fit.reach
    {
        // (off at the foot by its curve's drift from the surface's where it's anchored, over the distance squared, and
        // by the fit's stray by the same square, twice that to be sure: past what the foot may be, anchored again
        // there, its curve the fit's. A fit's stray alone said nothing of it: a curve best over a face's width was off
        // by the drone's height a few hundred heights from where it was anchored. By an extraordinary corner fitted
        // again: there the tangents are others at every step, and with those of another place the curve isn't the one
        // that was measured, a Darb triangle's tiles slid by a tenth of the drone's height. Not where the foot has
        // moved by little of its way to the corner, as they're nearly those that were: half the fits)
        let off = apart(at, face.about);
        let moved = 0.5 * face.drift * off * off + 2.0 * fit.stray * (off / fit.reach).powi(2) > foot;
        let by_corner = || face.corners.iter().any(|c| apart(at, c.at) < BY_CORNER * apart(at, fit.about));
        if !(moved && by_corner()) {
            if moved {
                anchor(source, face, at, false)?;
            }
            return Ok(fit.within(apart(at, fit.about) + reach));
        }
    }
    let far = FIT_SLACK * reach;
    // Where it's taken, and two rings, at the fit's reach and half of it (each point as far out as the face goes that
    // way)
    let mut points: Vec<[f64; 2]> = vec![at];
    points.extend(source.round(face, at, &Square::plain(far)));
    let surface = source.places(face, &points)?;
    let base = surface[0];
    let (frame, bend, curve) = source.model(face, at)?;
    // The curve that fits the rings best (least squares, the frame the surface's own there): the second derivatives
    // where it's taken bent the whole reach as the surface bends there, and by a fold or an irregular corner of the
    // smooth monkey that strayed twice what a flat frame did
    let own = curve;
    let curve = best_curve(&points[1..], &surface[1..], at, base, frame).unwrap_or(curve);
    (face.about, face.base, face.frame, face.curve, face.bend, face.drift) =
        (at, base, frame, curve, bend, drift(&curve, &own));
    // (off the surface along its normal: what a bar may stray. A point past the face's sides is the next face's,
    // whose parameters run another way, and the same parameters there slide along the surface from the model's; the
    // pattern slides with them, as a build's does)
    let stray = strays(face, &points[1..], &surface[1..]);
    let nearer = if face.corners.is_empty() {
        NONE_NEARER
    } else {
        let own = |k: usize| [apart(points[k], at), strays(face, &points[k..=k], &surface[k..=k])];
        Fit::nearer((1..points.len()).map(own).filter(|[there, _]| *there < far).collect())
    };
    let fit = Fit { about: at, reach: far, stray, nearer };
    face.fit = Some(fit);
    Ok(fit.within(reach))
}

/// A face's model anchored at `at` (level units from its root): the surface's point and tangents there, and its
/// second order there too if `curve` (a face whose tiles aren't cut to it: its model is the surface's at one point),
/// else the curve it has (the one a fit found best round where it was fitted). What it's off by at `at` is then the
/// chart's rounding.
fn anchor(source: &Source, face: &mut RungFace, at: [f64; 2], curve: bool) -> Result<(), Stop> {
    let base = source.places(face, &[at])?[0];
    let (frame, bend, second) = source.model(face, at)?;
    (face.about, face.base, face.frame) = (at, base, frame);
    if curve {
        (face.curve, face.bend) = (second, bend);
    }
    face.drift = drift(&face.curve, &second);
    Ok(())
}

/// How far a face's model is off the surface's places (`surface`: map units from the root) of `points` (level units
/// from it), the most of them: along its normal at each; by a corner a share of it along the surface too
/// ([`CORNER_SLIDE`]). (What a bar may stray is off the surface. Along it the pattern slides, which past the face's
/// sides it does in a build too; but by a corner it slides one way in a face and another in the next, and flat as the
/// surface is there, their bars didn't meet at the side between them, off by a fifth of how far they were.)
fn strays(face: &RungFace, points: &[[f64; 2]], surface: &[V3]) -> f64 {
    points
        .iter()
        .zip(surface)
        .map(|(&p, truth)| {
            let model = face.surface_at(p);
            let off: V3 = std::array::from_fn(|k| model[k] - truth[k]);
            let [tx, ty] = face.tangents_at(p);
            let n = [tx[1] * ty[2] - tx[2] * ty[1], tx[2] * ty[0] - tx[0] * ty[2], tx[0] * ty[1] - tx[1] * ty[0]];
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let up = ((0..3).map(|k| off[k] * n[k]).sum::<f64>() / length).abs();
            if face.corners.is_empty() {
                return up;
            }
            up.max(CORNER_SLIDE * (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt())
        })
        .fold(0.0, f64::max)
}

/// How far one curve is from another: the most of their three terms' differences (map units a level unit squared)
fn drift(a: &[V3; 3], b: &[V3; 3]) -> f64 {
    (0..3).map(|i| (0..3).map(|k| (a[i][k] - b[i][k]).powi(2)).sum::<f64>().sqrt()).fold(0.0, f64::max)
}

/// The face's model as the surface is at `at` (level units from the root; its point of the face nearest it): its point,
/// tangents and second order there, a coarse level's bars cut near the foot drawn by it. Near where it's taken it's
/// the surface to its third order, so across a box round the foot a coarse level's face is many times wider than it
/// strays by a share of the distance a bar may; the face's own model, a fit best over a reach a face across, was off
/// at the foot by most of the drone's height. The face as it is where its chart can't say more (a flat chart's, its
/// model exact; a level unit under FIT_LEAST of its parameters; its root not placed). On the face the drone is over,
/// its point there the point below's (`below`: map units of the rung's world), as pin() holds it.
pub fn local(
    map: &levels::Map,
    level: &Kept,
    face: &RungFace,
    at: [f64; 2],
    below: Option<V3>,
) -> Result<RungFace, Stop> {
    let mut local = face.clone();
    if face.exact {
        return Ok(local);
    }
    let on = face.on_face(at);
    if let Some(source) = Source::of(map, level, face.face)
        && (source.small >= FIT_LEAST || !face.corners.is_empty())
        && on.iter().all(|x| x.is_finite())
    {
        anchor(&source, &mut local, on, true)?;
        local.fit = None;
    }
    if let Some(point) = below {
        pin(&mut local, on, point, 0.0);
    }
    Ok(local)
}

/// How far a near cut's model ([`local`]'s, about `at`: level units from the root) strays from the surface out to
/// `reach`'s half side round it (along its ways: level units), along its normal (map units of the rung's world): the surface at two rings, at the
/// reach and half of it, each point as far out as the face goes that way. Where the chart can't say (a level unit
/// under FIT_LEAST of its parameters, its root not placed), the model's bend out there; a flat chart's face, exact,
/// none. (A near cut was judged by the face's shared model, a fit best over the reach of the level a step finer drawn
/// as supertiles from it, its stray scaled only by how far the foot had gone from where it was fitted: a coarse level
/// whose own model was the surface to a hair over its box was ruled too bent, its cut let go and nothing drawn of it
/// for as long as its build took, the drone over its bar: the floor's backdrop another color, 27 to 44% of the
/// picture, in the smooth Darb torus's slow dive, 14 December 2026.)
pub fn local_stray(
    map: &levels::Map,
    level: &Kept,
    model: &RungFace,
    at: [f64; 2],
    reach: &Square,
) -> Result<f64, Stop> {
    if model.exact {
        return Ok(0.0);
    }
    let source = Source::of(map, level, model.face);
    let Some(source) = source.filter(|source| source.small >= FIT_LEAST || !model.corners.is_empty()) else {
        return Ok(model.bend * reach.furthest().powi(2));
    };
    let points = source.round(model, model.on_face(at), reach);
    Ok(strays(model, &points, &source.places(model, &points)?))
}

/// The curve (xx, xy, yy) whose model, about `at` with `base` and `frame`, comes nearest the surface's points (`truth`:
/// map units from the root, of `points`, level units from it) in least squares; None if the points don't tell the three apart
fn best_curve(points: &[[f64; 2]], truth: &[V3], at: [f64; 2], base: V3, frame: [V3; 2]) -> Option<[V3; 3]> {
    // (each point's terms of the three, dx^2 / 2, dx dy, dy^2 / 2, against what's left of it past the frame)
    let mut a = [[0.0f64; 3]; 3];
    let mut b = [[0.0f64; 3]; 3];
    for (p, t) in points.iter().zip(truth) {
        let (dx, dy) = (p[0] - at[0], p[1] - at[1]);
        let terms = [0.5 * dx * dx, dx * dy, 0.5 * dy * dy];
        let left: V3 = std::array::from_fn(|k| t[k] - base[k] - frame[0][k] * dx - frame[1][k] * dy);
        for i in 0..3 {
            for j in 0..3 {
                a[i][j] += terms[i] * terms[j];
            }
            for k in 0..3 {
                b[i][k] += terms[i] * left[k];
            }
        }
    }
    // (Cramer's rule, three right sides)
    let det = |m: [[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let whole = det(a);
    let scale = a.iter().flatten().fold(0.0f64, |m, x| m.max(x.abs()));
    if !(whole.abs() > 1e-9 * scale * scale * scale) {
        return None;
    }
    let mut curve = [[0.0; 3]; 3];
    for k in 0..3 {
        for (c, row) in curve.iter_mut().enumerate() {
            let mut m = a;
            for r in 0..3 {
                m[r][c] = b[r][k];
            }
            row[k] = det(m) / whole;
        }
    }
    curve.iter().flatten().all(|x| x.is_finite()).then_some(curve)
}

/// Rung faces' fitted models kept past their rungs. A level's rung is cut again as the drone flies past its slack or
/// its window grows, and each new rung's faces were fitted from the start, though a face from the same root is the
/// same model: fitted() takes a kept one again where its fit still reaches round the foot, as it would have on the
/// rung before. (On the smooth Darb torus rung 0 is cut every loop as the dive's coarse level draws out to the sight,
/// 260 to 330 faces fitted each time, 26 of the chart's points each: 4 to 16 ms of the Mac's tick, a single face's
/// 20 ms where the chart's trees were cold, 20 December 2026.) By level and face, each with its root's place on the
/// chart (the same root, the same level units) and its level's map units a level unit (its map units scaled into the
/// next rung's world)
#[derive(Debug, Default)]
pub struct FaceModels(crate::hash::Map<(i64, i64), KeptModel>);

#[derive(Debug, Clone)]
struct KeptModel {
    root: (f64, f64),
    scale: f64,
    about: [f64; 2],
    base: V3,
    frame: [V3; 2],
    curve: [V3; 3],
    bend: f64,
    drift: f64,
    fit: Fit,
}

impl FaceModels {
    /// A rung's fitted faces' models kept, in place of any kept before for the same level and face
    pub fn keep(&mut self, rung: &Rung) {
        for face in &rung.faces {
            let (Some(fit), Some(keep::Placed { uv: [ur, vr], .. })) =
                (face.fit, rung.level.roots.get(&face.face).and_then(|root| root.placed))
            else {
                continue;
            };
            let model = KeptModel {
                root: (ur, vr),
                scale: rung.level.scale,
                about: face.about,
                base: face.base,
                frame: face.frame,
                curve: face.curve,
                bend: face.bend,
                drift: face.drift,
                fit,
            };
            self.0.insert((rung.level.d, face.face), model);
        }
    }

    /// A new rung's unfitted faces given the models kept for them where their roots are the same, their map units
    /// scaled into the rung's world: how many
    pub fn carry(&self, rung: &mut Rung) -> usize {
        let Rung { level, faces } = rung;
        let mut carried = 0;
        for face in faces.iter_mut().filter(|face| !face.exact && face.fit.is_none()) {
            let Some(keep::Placed { uv: [ur, vr], .. }) = level.roots.get(&face.face).and_then(|root| root.placed)
            else {
                continue;
            };
            let Some(kept) = self.0.get(&(level.d, face.face)).filter(|kept| kept.root == (ur, vr)) else { continue };
            let r = level.scale / kept.scale;
            if !(r.is_finite() && r > 0.0) {
                continue;
            }
            let by = |p: V3| p.map(|x| r * x);
            (face.about, face.base, face.frame, face.curve) =
                (kept.about, by(kept.base), kept.frame.map(by), kept.curve.map(by));
            (face.bend, face.drift) = (r * kept.bend, r * kept.drift);
            let nearer = kept.fit.nearer.map(|[far, off]| [far, r * off]);
            face.fit = Some(Fit { stray: r * kept.fit.stray, nearer, ..kept.fit });
            carried += 1;
        }
        carried
    }
}
