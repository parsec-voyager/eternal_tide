//! The faces of the frames' pieces turned away from the eye left out of what's drawn: half of a piece's triangles, which
//! the GPU then drops before it fills them (0.5 of a frame's 15.4 ms in the headset, 4 December 2026). From outside a
//! closed solid, a beam, nobody sees them. Two views do, and have both sides drawn as before: from under the surface,
//! where a piece is drawn cut open at its ground (under_shader()), and with an eye, or its clip start's corners, inside
//! a piece, as the drone flies through a beam (that piece's level, then). A solid with a side left out always has both
//! (a post, open below its ground, a tenth of the triangles or so: past a body's edge one may be seen from below), and so
//! do the giant levels, a mesh of many pieces each.

use super::*;

/// How many looks after an eye was last inside one of a level's pieces it's still drawn from both sides: a change
/// costs the frame a little for each of the level's nodes, and an eye among beams goes in and out of them
const HELD: u32 = 36;

/// The pieces' shader without the faces turned away. (Godot's front faces are wound the other way from the solids', so
/// it's what it calls their front that the eye doesn't see.)
pub(super) fn outside_shader() -> String {
    SHADER.replacen("cull_disabled", "cull_front", 1)
}

/// How far from an eye the corners of its clip start are, by its projection (the world's units): a piece nearer than
/// that may be cut open by it. Infinite for one that doesn't say.
pub(super) fn clip_corner(lens: &Projection) -> f64 {
    let [x, y, z, w] = lens.cols.map(|c| [c.x, c.y, c.z, c.w].map(|v| v as f64));
    let start = w[2] / (z[2] - 1.0);
    let (across, up) = ((1.0 + z[0].abs()) / x[0].abs(), (1.0 + z[1].abs()) / y[1].abs());
    let corner = start * (1.0 + across * across + up * up).sqrt();
    if start > 0.0 && corner.is_finite() { corner } else { f64::INFINITY }
}

/// A solid's triangles, for how far a point is from it (its own units, wound outward)
pub(super) struct Faces(Vec<[[f64; 3]; 3]>);

fn minus(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// How far a point is from a triangle, squared: from its inside, or the nearest of its sides
fn off(p: [f64; 3], [a, b, c]: &[[f64; 3]; 3]) -> f64 {
    let (ab, ac, ap) = (minus(*b, *a), minus(*c, *a), minus(p, *a));
    let normal = cross(ab, ac);
    let within = |from: [f64; 3], to: [f64; 3]| dot(cross(minus(to, from), minus(p, from)), normal) >= 0.0;
    let size = dot(normal, normal);
    if size > 0.0 && within(*a, *b) && within(*b, *c) && within(*c, *a) {
        return dot(ap, normal).powi(2) / size;
    }
    let to_side = |from: [f64; 3], to: [f64; 3]| {
        let (side, at) = (minus(to, from), minus(p, from));
        let along = (dot(at, side) / dot(side, side).max(1e-300)).clamp(0.0, 1.0);
        let gap: [f64; 3] = std::array::from_fn(|i| at[i] - along * side[i]);
        dot(gap, gap)
    };
    to_side(*a, *b).min(to_side(*b, *c)).min(to_side(*c, *a))
}

impl Faces {
    pub(super) fn new(solid: &Solid) -> Faces {
        let corner = |i: i32| solid.corners.get(i as usize).map_or([0.0; 3], |c| [c.x as f64, c.y as f64, c.z as f64]);
        Faces(solid.indices.as_chunks::<3>().0.iter().map(|t| t.map(corner)).collect())
    }

    /// How far a point is from the solid: 0 inside it. (Inside: more of its faces over the point look up than down.
    /// Parts that overlap, a beam's lintel and its arch, count one each.)
    pub(super) fn clear(&self, p: [f64; 3]) -> f64 {
        let mut over = 0;
        for t in &self.0 {
            // (each side's test the same from both its triangles: its lower corner first, so a point over a shared side
            // is under one of the two)
            let mut turn = [0.0; 3];
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                let (from, to, sign) = if (a[0], a[1]) <= (b[0], b[1]) { (a, b, 1.0) } else { (b, a, -1.0) };
                let side = (to[0] - from[0]) * (p[1] - from[1]) - (to[1] - from[1]) * (p[0] - from[0]);
                turn[k] = if side >= 0.0 { sign } else { -sign };
            }
            let size = (t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[1][1] - t[0][1]) * (t[2][0] - t[0][0]);
            if size == 0.0 || turn[0] != turn[1] || turn[1] != turn[2] {
                continue;
            }
            // The face's height at the point's place, by how the three corners share it
            let (d1, d2) = ([p[0] - t[0][0], p[1] - t[0][1]], [t[1][0] - t[0][0], t[1][1] - t[0][1]]);
            let d3 = [t[2][0] - t[0][0], t[2][1] - t[0][1]];
            let (u, v) = ((d1[0] * d3[1] - d1[1] * d3[0]) / size, (d2[0] * d1[1] - d2[1] * d1[0]) / size);
            let height = t[0][2] + u * (t[1][2] - t[0][2]) + v * (t[2][2] - t[0][2]);
            if height > p[2] {
                over += if size > 0.0 { 1 } else { -1 };
            }
        }
        if over > 0 {
            return 0.0;
        }
        self.0.iter().map(|t| off(p, t)).fold(f64::INFINITY, f64::min).sqrt()
    }
}

/// How far a point is at least from one instance of a solid (its 16 floats: Bound::ball()'s; the level's units), 0
/// inside it: from its box, or in the box or within `reach` of it, from its faces.
fn clear_of(bound: &Bound, faces: &Faces, instance: &[f32], point: [f32; 3], reach: f32) -> f64 {
    let of = |x: f32| x as f64;
    let away = [0, 1, 2].map(|i| of(point[i]) - of(instance[4 * i + 3]));
    let [a, b, c] = [0, 1, 2].map(|c| [of(instance[c]), of(instance[4 + c]), of(instance[8 + c])]);
    // The least the instance makes of a length, whichever way it lies: its axes' own, less how far from square they are
    // to each other (a beam's upright leans to the ground's own up, some hundredths)
    let (ab, bc, ca) = (dot(a, b).abs(), dot(b, c).abs(), dot(c, a).abs());
    let least = (dot(a, a) - ab - ca).min(dot(b, b) - ab - bc).min(dot(c, c) - bc - ca).max(0.0).sqrt();
    let volume = dot(a, cross(b, c));
    if !(least > 0.0 && volume != 0.0) {
        return 0.0;
    }
    // The point in the solid's own units, and the bend taken out of it (the shader's: a lift by the place along x)
    let mut own = [cross(b, c), cross(c, a), cross(a, b)].map(|n| dot(away, n) / volume);
    let bend = of(instance[12]);
    let past = (0..3).fold(f64::NEG_INFINITY, |past, i| {
        let bent = if i == 2 { bend.abs() * of(bound.bend) } else { 0.0 };
        past.max((own[i] - of(bound.middle[i])).abs() - of(bound.half[i]) - bent)
    });
    if past * least > of(reach) {
        return past * least;
    }
    own[2] -= bend * 4.0 * own[0] * (1.0 - own[0]);
    // (a bent solid's points are nearer each other than a straight one's by its steepest slope at most, and drawn in
    // lengths (BEAM_LENGTHS) it's off its curve by a quarter of the bend at most; drawn straight, with an eye by it, by
    // all of a bend that's next to nothing (layout::STRAIGHT))
    let slope = 4.0 * bend.abs() * (1.0 + 2.0 * (own[0] - 0.5).abs());
    let off = bend.abs().min(0.25 * bend.abs() + layout::STRAIGHT * layout::STRAIGHT_NEAR);
    (faces.clear(own) * least / (1.0 + slope) - off * dot(c, c).sqrt()).max(0.0)
}

/// How far a point of a level's own units is from its closed pieces at least, 0 inside one (exact for those within
/// `reach`, by their balls (view.rs) or their boxes for the rest)
fn clearance(slot: &Slot, bins: Bins, solids: (&[Bound], &[Faces]), point: [f32; 3], reach: f32) -> f32 {
    let gap = |ball: &[f32; 4]| {
        let off = [ball[0] - point[0], ball[1] - point[1], ball[2] - point[2]];
        (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt() - ball[3]
    };
    let mut least = f32::INFINITY;
    for b in 0..slot.chunks.len() {
        let (balls, all) = slot.seen.balls(b);
        let (kind, _) = bins.of(b);
        if slot.counts[b] == 0 || bins.open[kind] {
            continue;
        }
        // (a chunk no nearer than what's found: nothing in it is)
        let whole = gap(all);
        if whole > reach && whole >= least {
            continue;
        }
        let solid = slot.solids + kind;
        let (Some(bound), Some(faces)) = (solids.0.get(solid), solids.1.get(solid)) else { return 0.0 };
        for (ball, instance) in balls.iter().zip(slot.written[b].chunks_exact(INSTANCE_FLOATS)) {
            let mut near = gap(ball);
            if near >= least {
                continue;
            }
            if near <= reach {
                near = clear_of(bound, faces, instance, point, reach) as f32;
            }
            least = least.min(near);
            if least <= 0.0 {
                return 0.0;
            }
        }
    }
    least
}

/// Whether an eye at a point of a level's own units is inside one of its closed pieces or within `reach` of one.
/// Looked for again only once the eye has moved as far as it was from any (Seen::away).
pub(super) fn reached(slot: &mut Slot, bins: Bins, solids: (&[Bound], &[Faces]), point: [f32; 3], reach: f32) -> bool {
    // (the floats' own rounding: the pieces' places have it, some of a level's radius)
    let reach = reach + 1e-6 * (point[0].abs() + point[1].abs() + point[2].abs());
    if let Some((at, clear)) = slot.seen.away {
        let moved = (0..3).map(|i| (point[i] - at[i]).powi(2)).sum::<f32>().sqrt();
        if clear - moved > reach {
            return false;
        }
    }
    let clear = clearance(slot, bins, solids, point, reach);
    slot.seen.away = Some((point, clear));
    clear <= reach
}

/// A level drawn from both sides, an eye inside one of its pieces now, or without the faces turned away once none has
/// been for a while: its closed pieces' chunks given one of the two materials (without them, with them). A material
/// for all the levels, its shader changed, had Godot go over every level's nodes: some 1,260, 3 ms of the frame in the
/// cloud.
pub(super) fn open(slot: &mut Slot, bins: Bins, inside: bool, materials: [&Gd<ShaderMaterial>; 2]) {
    slot.open_for = if inside { HELD } else { slot.open_for.saturating_sub(1) };
    let open = slot.open_for > 0;
    if open != slot.open {
        slot.open = open;
        for (b, chunk) in slot.chunks.iter_mut().enumerate() {
            if !bins.open[bins.of(b).0] {
                chunk.set_material_override(materials[open as usize]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box's faces, wound outward
    fn block(low: [f32; 3], high: [f32; 3], solid: &mut Solid) {
        let at = |i: usize| Vector3::new([low, high][i & 1][0], [low, high][i >> 1 & 1][1], [low, high][i >> 2 & 1][2]);
        for [a, b, c, d] in [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]] {
            let base = solid.corners.len() as i32;
            solid.corners.extend([a, b, c, d].map(at));
            solid.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
        }
    }

    /// An arch's solid: a lintel from post to post and a leg under each end, their boxes overlapping at the corners
    fn arch() -> (Bound, Faces) {
        let mut solid = Solid::default();
        block([0.0, -0.05, 0.3], [1.0, 0.05, 0.4], &mut solid);
        block([0.0, -0.05, 0.0], [0.1, 0.05, 0.35], &mut solid);
        block([0.9, -0.05, 0.0], [1.0, 0.05, 0.35], &mut solid);
        (Bound::new([0.0, -0.05, 0.0], [1.0, 0.05, 0.4]), Faces::new(&solid))
    }

    #[test]
    fn a_point_is_inside_the_stone_and_not_in_the_opening() {
        let (_, faces) = arch();
        for p in [[0.5, 0.0, 0.35], [0.05, 0.0, 0.1], [0.05, 0.0, 0.32], [0.95, 0.04, 0.2], [0.5, 0.0, 0.301]] {
            assert_eq!(faces.clear(p), 0.0, "{p:?}");
        }
        // The opening's middle, over the lintel, beside it, past its end, off a corner
        for (p, off) in [
            ([0.5, 0.0, 0.1], 0.2),
            ([0.5, 0.0, 0.5], 0.1),
            ([0.5, 0.25, 0.35], 0.2),
            ([1.3, 0.0, 0.35], 0.3),
            ([1.3, 0.45, 0.35], 0.5),
            ([0.4, 0.0, -1.0], (0.3f64 * 0.3 + 1.0).sqrt()),
        ] {
            assert!((faces.clear(p) - off).abs() < 1e-6, "{p:?}: {}", faces.clear(p));
        }
        // (over the sides its triangles share, and straight over its corners)
        for x in [0.0, 0.05, 0.1, 0.5, 0.9, 1.0] {
            for y in [-0.05, 0.0, 0.05] {
                assert!(faces.clear([x, y, 0.45]) > 0.0 && faces.clear([x, y, 0.2]) >= 0.0);
                assert!((faces.clear([x, y, 0.45]) - 0.05).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn a_placed_arch_is_as_far_as_its_faces_are() {
        let (bound, faces) = arch();
        // 10 long along y from (100, 50, 5), x across; bent up by `bend` of its size
        let placed = |bend: f32| -> [f32; 16] {
            [0.0, -10.0, 0.0, 100.0, 10.0, 0.0, 0.0, 50.0, 0.0, 0.0, 10.0, 5.0, bend, 0.0, 0.0, 0.0]
        };
        let clear = |bend: f32, point: [f32; 3], reach: f32| clear_of(&bound, &faces, &placed(bend), point, reach);
        assert_eq!(clear(0.0, [100.0, 55.0, 8.5], 0.0), 0.0);
        assert!((clear(0.0, [100.0, 55.0, 6.0], 0.0) - 2.0).abs() < 1e-4);
        assert!((clear(0.0, [102.5, 55.0, 8.5], 0.1) - 2.0).abs() < 1e-4);
        // (outside its box by more than the reach: by the box, no more than the truth)
        let (by_box, by_faces) = (clear(0.0, [103.0, 63.0, 8.5], 0.0), clear(0.0, [103.0, 63.0, 8.5], 10.0));
        assert!(by_box > 0.0 && by_box <= by_faces && (by_faces - (2.5f64 * 2.5 + 3.0 * 3.0).sqrt()).abs() < 1e-4);
        // Bent, its middle is higher: what was in the lintel is in the opening, and what was over it is in it
        assert!(clear(0.15, [100.0, 55.0, 8.5], 0.0) > 0.0);
        assert_eq!(clear(0.15, [100.0, 55.0, 10.0], 0.0), 0.0);
        // Leaning, its upright a tenth along it: no further than it is, and still inside where it was
        let mut leaning = placed(0.0);
        leaning[6] = 1.0;
        let lean = |point: [f32; 3]| clear_of(&bound, &faces, &leaning, point, 1.0);
        assert_eq!(lean([100.0, 55.35, 8.5]), 0.0);
        let off = lean([102.5, 55.0, 8.5]);
        assert!(off > 1.7 && off <= 2.0, "{off}");
    }

    #[test]
    fn a_clip_starts_corner_is_as_far_as_its_lens_puts_it() {
        // (a frustum from its sides at the clip start: 0.5 to the left, 2 to the right, 1.5 down, 1 up, from 1 to 1,000)
        let (left, right, down, up, near, far) = (-0.5f32, 2.0f32, -1.5f32, 1.0f32, 1.0f32, 1000.0f32);
        let lens = |near: f32| {
            let (left, right, down, up) = (left * near, right * near, down * near, up * near);
            Projection::new([
                Vector4::new(2.0 * near / (right - left), 0.0, 0.0, 0.0),
                Vector4::new(0.0, 2.0 * near / (up - down), 0.0, 0.0),
                Vector4::new(
                    (right + left) / (right - left),
                    (up + down) / (up - down),
                    -(far + near) / (far - near),
                    -1.0,
                ),
                Vector4::new(0.0, 0.0, -2.0 * far * near / (far - near), 0.0),
            ])
        };
        let corner = (1.0f64 + 2.0 * 2.0 + 1.5 * 1.5).sqrt();
        for near in [near, 0.01, 30.0] {
            let found = clip_corner(&lens(near));
            assert!((found / near as f64 - corner).abs() < 1e-2 * corner, "{near}: {found}");
        }
        assert_eq!(clip_corner(&Projection::IDENTITY), f64::INFINITY);
    }
}
