//! A rung's face models: each face's place as a polynomial about its root (its frame, and its curve on a bent face),
//! fitted where the floor is, held to the point below, and a near cut's own model at the foot. Out of sub_ground.rs
//! (the code review's split of 16 December 2026), moved as it was.

use super::*;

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
    let small = map.rule.shrink_float(level.d, 0);
    let stray = match level.roots.get(&face.face).and_then(|root| root.placed) {
        Some(keep::Placed { uv: [ur, vr], .. }) => {
            let frames = &map.faces.frames;
            let skew = (frames.ev_x[face.face as usize], frames.ev_y[face.face as usize]);
            fit_face(map.chart, skew, (ur, vr), level.scale, small, face, at, reach, foot)?
        }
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

/// fitted()'s fit, given the chart, the face's skew (ex, ey), its root's parameters, the level's map units a level unit
/// and its level unit in the face's parameters
#[allow(clippy::too_many_arguments)]
pub fn fit_face(
    chart: &Chart,
    (ex, ey): (f64, f64),
    (ur, vr): (f64, f64),
    scale: f64,
    small: f64,
    face: &mut RungFace,
    at: [f64; 2],
    reach: f64,
    foot: f64,
) -> Result<f64, Stop> {
    // (a level unit too small a part of the face to measure by the chart's points: its root's, held to the point below
    // where the drone is over it, fitted()'s pin())
    if small < FIT_LEAST {
        return Ok(face.bend * reach * reach);
    }
    let apart = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    // (a face whose tiles aren't cut to it: they run on past its sides, a tile out, at a coarse level a face or more,
    // where the next face's surface is at other parameters and no model of its own stands for it; measured there, the
    // smooth monkey's fits strayed by whole faces. Its root's bend, as before; anchored again at the foot where the
    // foot is on the face and the model's own second order out to it is more than the foot may be off by, the whole
    // model the surface's there)
    if face.sides.is_none() {
        let on = face.on_face(at);
        if apart(on, at) == 0.0 && face.bend * apart(at, face.about).powi(2) > foot {
            anchor(chart, (ex, ey), (ur, vr), scale, small, face, at, true)?;
        }
        return Ok(face.bend * reach * reach);
    }
    let at = face.on_face(at);
    // (measured at the fit's own reach, a stray nearer in less: by the distance's square, short of a curve's third
    // order, which strays with its cube; measured so much further out, every coarse level of the smooth monkey was over)
    let within = |fit: &Fit| (apart(at, fit.about) + reach) / fit.reach;
    if let Some(fit) = face.fit
        && within(&fit) <= 1.0
    {
        // (off at the foot by its curve's drift from the surface's where it's anchored, over the distance squared, and
        // by the fit's stray by the same square, twice that to be sure: past what the foot may be, anchored again
        // there, its curve the fit's. A fit's stray alone said nothing of it: a curve best over a face's width was off
        // by the drone's height a few hundred heights from where it was anchored)
        let off = apart(at, face.about);
        if 0.5 * face.drift * off * off + 2.0 * fit.stray * (off / fit.reach).powi(2) > foot {
            anchor(chart, (ex, ey), (ur, vr), scale, small, face, at, false)?;
        }
        return Ok(fit.stray * within(&fit).powi(2));
    }
    let params = |p: [f64; 2]| (ur + small * (p[0] - p[1] * ex / ey), vr + small * p[1] / ey);
    let far = FIT_SLACK * reach;
    // The root, where it's taken, and two rings, at the fit's reach and half of it (each point as far out as the face
    // goes that way)
    let mut points: Vec<[f64; 2]> = vec![[0.0; 2], at];
    points.extend(face.rings(at, far));
    let (us, vs): (Vec<f64>, Vec<f64>) = points.iter().map(|&p| params(p)).unzip();
    let surface = chart.points_deep(&vec![face.face; points.len()], &us, &vs)?;
    let found = chart.derivatives(&[face.face], &[us[1]], &[vs[1]])?;
    let (frame, bend, curve) = face_model(&found, ex, ey, scale, small);
    // (a parameter `scale / small` map units: the surface's points from the root's in map units)
    let to_map = scale / small;
    let from_root = |q: V3| -> V3 { std::array::from_fn(|k| to_map * (q[k] - surface[0][k])) };
    let base = from_root(surface[1]);
    // The curve that fits the rings best (least squares, the frame the surface's own there): the second derivatives
    // where it's taken bent the whole reach as the surface bends there, and by a fold or an irregular corner of the
    // smooth monkey that strayed twice what a flat frame did
    let own = curve;
    let curve = best_curve(&points[2..], &surface[2..], at, base, frame, &from_root).unwrap_or(curve);
    (face.about, face.base, face.frame, face.curve, face.bend, face.drift) =
        (at, base, frame, curve, bend, drift(&curve, &own));
    // (off the surface along its normal: what a bar may stray. A point past the face's sides is the next face's,
    // whose parameters run another way, and the same parameters there slide along the surface from the model's; the
    // pattern slides with them, as a build's does)
    let stray = points[2..]
        .iter()
        .zip(&surface[2..])
        .map(|(&p, &q)| {
            let (model, truth) = (face.surface_at(p), from_root(q));
            let [tx, ty] = face.tangents_at(p);
            let n = [tx[1] * ty[2] - tx[2] * ty[1], tx[2] * ty[0] - tx[0] * ty[2], tx[0] * ty[1] - tx[1] * ty[0]];
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            ((0..3).map(|k| (model[k] - truth[k]) * n[k]).sum::<f64>() / length).abs()
        })
        .fold(0.0, f64::max);
    let fit = Fit { about: at, reach: far, stray };
    face.fit = Some(fit);
    Ok(stray * within(&fit).powi(2))
}

/// A face's model anchored at `at` (level units from its root): the surface's point and tangents there, and its
/// second order there too if `curve` (a face whose tiles aren't cut to it: its model is the surface's at one point),
/// else the curve it has (the one a fit found best round where it was fitted). What it's off by at `at` is then the
/// chart's rounding.
#[allow(clippy::too_many_arguments)]
fn anchor(
    chart: &Chart,
    (ex, ey): (f64, f64),
    (ur, vr): (f64, f64),
    scale: f64,
    small: f64,
    face: &mut RungFace,
    at: [f64; 2],
    curve: bool,
) -> Result<(), Stop> {
    let params = |p: [f64; 2]| (ur + small * (p[0] - p[1] * ex / ey), vr + small * p[1] / ey);
    let ((u0, v0), (u1, v1)) = (params([0.0; 2]), params(at));
    let surface = chart.points_deep(&[face.face, face.face], &[u0, u1], &[v0, v1])?;
    let found = chart.derivatives(&[face.face], &[u1], &[v1])?;
    let (frame, bend, second) = face_model(&found, ex, ey, scale, small);
    let to_map = scale / small;
    face.about = at;
    face.base = std::array::from_fn(|k| to_map * (surface[1][k] - surface[0][k]));
    face.frame = frame;
    if curve {
        (face.curve, face.bend) = (second, bend);
    }
    face.drift = drift(&face.curve, &second);
    Ok(())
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
    let small = map.rule.shrink_float(level.d, 0);
    let on = face.on_face(at);
    if small >= FIT_LEAST
        && let Some(keep::Placed { uv: [ur, vr], .. }) = level.roots.get(&face.face).and_then(|root| root.placed)
    {
        let frames = &map.faces.frames;
        let skew = (frames.ev_x[face.face as usize], frames.ev_y[face.face as usize]);
        anchor(map.chart, skew, (ur, vr), level.scale, small, &mut local, on, true)?;
        local.fit = None;
    }
    if let Some(point) = below {
        pin(&mut local, on, point, 0.0);
    }
    Ok(local)
}

/// How far a near cut's model ([`local`]'s, about `at`: level units from the root) strays from the surface out to
/// `reach` round it (level units), along its normal (map units of the rung's world): the surface at two rings, at the
/// reach and half of it, each point as far out as the face goes that way. Where the chart can't say (a level unit
/// under FIT_LEAST of its parameters, its root not placed), the model's bend out there; a flat chart's face, exact,
/// none. (A near cut was judged by the face's shared model, a fit best over the reach of the level a step finer drawn
/// as supertiles from it, its stray scaled only by how far the foot had gone from where it was fitted: a coarse level
/// whose own model was the surface to a hair over its box was ruled too bent, its cut let go and nothing drawn of it
/// for as long as its build took, the drone over its bar: the floor's backdrop another color, 27 to 44% of the
/// picture, in the smooth Darb torus's slow dive, 14 December 2026.)
pub fn local_stray(map: &levels::Map, level: &Kept, model: &RungFace, at: [f64; 2], reach: f64) -> Result<f64, Stop> {
    if model.exact {
        return Ok(0.0);
    }
    let small = map.rule.shrink_float(level.d, 0);
    let Some(keep::Placed { uv: [ur, vr], .. }) =
        level.roots.get(&model.face).and_then(|root| root.placed).filter(|_| small >= FIT_LEAST)
    else {
        return Ok(model.bend * reach * reach);
    };
    let frames = &map.faces.frames;
    let (ex, ey) = (frames.ev_x[model.face as usize], frames.ev_y[model.face as usize]);
    let params = |p: [f64; 2]| (ur + small * (p[0] - p[1] * ex / ey), vr + small * p[1] / ey);
    let at = model.on_face(at);
    // (the root first: the surface's points are measured from it, as the model is)
    let mut points: Vec<[f64; 2]> = vec![[0.0; 2]];
    points.extend(model.rings(at, reach));
    let (us, vs): (Vec<f64>, Vec<f64>) = points.iter().map(|&p| params(p)).unzip();
    let surface = map.chart.points_deep(&vec![model.face; points.len()], &us, &vs)?;
    let to_map = level.scale / small;
    let from_root = |q: V3| -> V3 { std::array::from_fn(|k| to_map * (q[k] - surface[0][k])) };
    Ok(points[1..]
        .iter()
        .zip(&surface[1..])
        .map(|(&p, &q)| {
            let (on, truth) = (model.surface_at(p), from_root(q));
            let [tx, ty] = model.tangents_at(p);
            let n = [tx[1] * ty[2] - tx[2] * ty[1], tx[2] * ty[0] - tx[0] * ty[2], tx[0] * ty[1] - tx[1] * ty[0]];
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            ((0..3).map(|k| (on[k] - truth[k]) * n[k]).sum::<f64>() / length).abs()
        })
        .fold(0.0, f64::max))
}

/// The curve (xx, xy, yy) whose model, about `at` with `base` and `frame`, comes nearest the surface's points (`truth`
/// of each of `points`, level units from the root) in least squares; None if the points don't tell the three apart
fn best_curve(
    points: &[[f64; 2]],
    truth: &[V3],
    at: [f64; 2],
    base: V3,
    frame: [V3; 2],
    from_root: &dyn Fn(V3) -> V3,
) -> Option<[V3; 3]> {
    // (each point's terms of the three, dx^2 / 2, dx dy, dy^2 / 2, against what's left of it past the frame)
    let mut a = [[0.0f64; 3]; 3];
    let mut b = [[0.0f64; 3]; 3];
    for (p, q) in points.iter().zip(truth) {
        let (dx, dy) = (p[0] - at[0], p[1] - at[1]);
        let terms = [0.5 * dx * dx, dx * dy, 0.5 * dy * dy];
        let t = from_root(*q);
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
            face.fit = Some(Fit { stray: r * kept.fit.stray, ..kept.fit });
            carried += 1;
        }
        carried
    }
}
