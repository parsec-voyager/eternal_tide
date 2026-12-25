//! What of a mesh comes within reach of a point, and a walk from face to face across their sides doesn't come to: the
//! mesh's other parts (a monkey's eyes in its head share no side with it), and a face of the same part joined only by a
//! way round outside the reach (the far wall of a narrow gap, the next strand of a knot). A walk starts on each anew.
//! Bare till 25 December 2026: the parts from 24 halvings down, the drone's own part at any depth.

use super::*;
use std::collections::BTreeMap;

/// The floats' first look at a smooth face goes by its search polynomial: it's this share of the face's ball's radius
/// off at most (fitted to the face, where no polynomial is its own)
const ROOM: f64 = 0.05;
/// ... and the second, by the surface's own floats, this share. Of a flat face, of the mesh's coordinates
const FLOATS_TELL: f64 = 1e-9;
const FLAT_TELLS: f64 = 1e-12;
/// A point this near a side of its face, of the face's parameters, is on it
const ON_SIDE: f64 = 1e-12;
/// Steps of either look at most
const STEPS: usize = 12;
/// The exact one goes down from the floats' lattice of so many bits across a face, so many bits of the world's size at a
/// time: a walk from further off ends short of the point where a face's surface is told leaf by leaf
const FLOAT_BITS: usize = 24;
const BITS: usize = 64;
/// At each it walks on from the lattice point nearest what it found so many times at most ...
const PASSES: usize = 8;
/// ... till it's no more than so many cells from there, or this share of the way to the point looked from (a float's
/// digits hold a thousandth of that)
const NEAR: f64 = 1024.0;
const TOLD: f64 = 1e-12;
/// Within so small a share of a face's ball's radius of a corner no fold is looked for: of the faces round it only those
/// come near that a walk round it comes to. Of a flat one, where that's told exactly, so many times nearer
const SMALL: f64 = 1e-8;
const FLAT_SMALL: f64 = 0.02;

/// A point of the mesh nearest a map point that a walk from the point below doesn't come to, as [`below`] finds one, and
/// how far it is from it (map units)
#[derive(Debug, Clone)]
pub struct Elsewhere {
    pub at: Below,
    pub off: f64,
}

impl Elsewhere {
    /// The point nearest it of the level of m cells across a face: where a walk of that level's cells starts there
    pub fn on_level(&self, mesh: &Mesh, world: &World, m: &IBig) -> Result<(usize, IBig, IBig), Stop> {
        let of = |base: &IBig, d: f64| {
            let d = crate::numbers::float_rational(d).ok_or_else(|| Stop::Bad("a point with no place".into()))?;
            Ok::<_, Stop>((RBig::from(base.clone()) + d) * RBig::from(m.clone()) / RBig::from(world.n.clone()))
        };
        let Below { face, base, d, .. } = &self.at;
        let (i, j) = nearest_point_exact(mesh.sides(*face), &of(&base.0, d[0])?, &of(&base.1, d[1])?, m);
        Ok((*face, i, j))
    }
}

/// The points to walk on from round p (map units from the anchor's point), within reach of it: one at a time, each
/// told what the walks before it came to ([`Others::next`])
pub struct Others<'a> {
    mesh: &'a Mesh,
    chart: &'a Chart<'a>,
    search: &'a Search,
    world: &'a World,
    p: V3,
    reach: f64,
    /// p in the mesh's own coordinates, and a map unit there
    s: V3,
    to_mesh: f64,
    /// The faces that may come so near and weren't come to or found too far off, by their balls the nearest first, and
    /// what's been told of each
    near: Vec<(usize, Option<Told>)>,
    /// Those that are only beside what was come to ([`Others::beside`])
    beside: Vec<usize>,
    /// How far off each face looked at is at least (the mesh's units)
    looked: Vec<(usize, f64)>,
}

/// The point nearest p of each of the mesh's parts but face f's that comes within reach of it (map units from the
/// anchor's point), however deep the world
pub fn elsewhere(
    mesh: &Mesh,
    chart: &Chart,
    search: &Search,
    world: &World,
    p: V3,
    reach: f64,
    f: usize,
) -> Result<Vec<Elsewhere>, Stop> {
    let mut found: Vec<Elsewhere> = Vec::new();
    if mesh.part_count() > 1 {
        let mut others = Others::new(mesh, chart, search, world, p, reach)?;
        let come = |found: &[Elsewhere], g: usize| {
            let part = mesh.part_of(g);
            part == mesh.part_of(f) || found.iter().any(|there| part == mesh.part_of(there.at.face))
        };
        while let Some(there) = others.next(&|g| come(&found, g))? {
            found.push(there);
        }
    }
    Ok(found)
}

/// How far off faces were from a point at least when they were last looked at, by the floats (the mesh's units): what
/// spares the next look round a point near it all of them (a frame's, [`Others::spare`])
#[derive(Debug, Clone, Default)]
pub struct FarOff(BTreeMap<usize, (V3, f64)>);

/// A face's point nearest p by the floats: how far it is and by how much that may be off (the mesh's units), and where
#[derive(Clone, Copy)]
struct Told {
    off: f64,
    room: f64,
    uv: [f64; 2],
}

impl<'a> Others<'a> {
    pub fn new(
        mesh: &'a Mesh,
        chart: &'a Chart<'a>,
        search: &'a Search,
        world: &'a World,
        p: V3,
        reach: f64,
    ) -> Result<Others<'a>, Stop> {
        let a = world.anchor_float(chart)?;
        let to_mesh = 1.0 / (world.rho * int_float(&world.n));
        let s = [0, 1, 2].map(|k| a[k] + p[k] * to_mesh);
        let mut near = faces_within(search, world, chart, p, reach)?;
        near.sort_by(|&g, &h| ball_from(search, g, s).total_cmp(&ball_from(search, h, s)));
        let near = near.into_iter().map(|g| (g, None)).collect();
        Ok(Others { mesh, chart, search, world, p, reach, s, to_mesh, near, beside: Vec::new(), looked: Vec::new() })
    }

    /// Without a look at the faces that were too far off to be within reach now
    pub fn spare(&mut self, far: &FarOff) {
        let reach = self.reach * self.to_mesh;
        let past = |g: &usize| {
            let Some((at, off)) = far.0.get(g) else { return false };
            off - norm([0, 1, 2].map(|k| self.s[k] - at[k])) > reach
        };
        self.near.retain(|(g, _)| !past(g));
    }

    /// How far off each face looked at so far is, for the looks to come
    pub fn tell(&self, far: &mut FarOff) {
        far.0.extend(self.looked.iter().map(|&(g, off)| (g, (self.s, off))));
    }

    /// A point within reach of p on a face that no walk came to yet (`come` says which faces they did), however deep the
    /// world: of another part of the mesh its nearest, of a part come to its nearest on some face. None if there's none
    /// left. A walk is to start there before the next is asked for: it comes to the face the point is on.
    pub fn next(&mut self, come: &dyn Fn(usize) -> bool) -> Result<Option<Elsewhere>, Stop> {
        let mesh = self.mesh;
        let reach = self.reach * self.to_mesh;
        self.near.retain(|&(g, _)| !come(g));
        if self.near.is_empty() {
            return Ok(None);
        }
        let mut known = vec![false; mesh.part_count()];
        (0..mesh.len()).filter(|&f| come(f)).for_each(|f| known[mesh.part_of(f)] = true);
        for at in 0..self.near.len() {
            if known[mesh.part_of(self.near[at].0)] {
                self.look(at)?;
            }
        }
        self.near.retain(|(_, told)| told.is_none_or(|told| told.off <= reach + told.room));
        self.go_beside(come);
        while let Some(&(first, _)) = self.near.first() {
            let part = mesh.part_of(first);
            let (g, told) = if known[part] {
                (first, self.look(0)?)
            } else {
                // (the nearest first: a face whose ball is further off than what there is has no nearer point)
                let mut best: Option<(usize, Told)> = None;
                for at in 0..self.near.len() {
                    let (g, _) = self.near[at];
                    let further = |(_, least): (usize, Told)| ball_from(self.search, g, self.s) > least.off;
                    if mesh.part_of(g) != part || best.is_some_and(further) {
                        continue;
                    }
                    let told = self.look(at)?;
                    if best.is_none_or(|(_, least)| told.off < least.off) {
                        best = Some((g, told));
                    }
                }
                best.expect("a face of the part")
            };
            if known[part] {
                self.near.remove(0);
            }
            let (sure, near) = (told.off + told.room <= reach, told.off <= reach + told.room);
            let found = if sure || near && !(known[part] && self.joined(g, come)?) {
                self.exactly(g, told.uv, come)?
            } else {
                None
            };
            if found.is_some() {
                return Ok(found);
            }
            if !known[part] {
                self.near.retain(|&(g, _)| mesh.part_of(g) != part);
            }
        }
        Ok(None)
    }

    /// What the floats tell of a face that may be near, looked at once
    fn look(&mut self, at: usize) -> Result<Told, Stop> {
        let (g, told) = self.near[at];
        if let Some(told) = told {
            return Ok(told);
        }
        let told = self.told(g)?;
        self.near[at].1 = Some(told);
        self.looked.push((g, told.off - told.room));
        Ok(told)
    }

    /// Lets go of the faces surely within reach whose nearest point is on a side or at a corner they share with a face
    /// come to, or with another such: what's nearest there is that face's, and the way to them is over it
    fn go_beside(&mut self, come: &dyn Fn(usize) -> bool) {
        let reach = self.reach * self.to_mesh;
        loop {
            let (mesh, beside) = (self.mesh, &self.beside);
            let there = |g: usize| come(g) || beside.contains(&g);
            let Some(at) = self.near.iter().position(|&(g, told)| {
                let Some(told) = told.filter(|told| told.off + told.room <= reach) else { return false };
                let corners = mesh.face_corners(g);
                let on = on_sides(told.uv, corners.len());
                let next = |s: usize| (s + 1) % corners.len();
                (0..corners.len()).any(|s| {
                    on[s]
                        && (mesh.across(g, s).is_some_and(there)
                            || on[next(s)] && self.round_a_corner(g, corners[next(s)], &there))
                })
            }) else {
                return;
            };
            let (g, _) = self.near.remove(at);
            self.beside.push(g);
        }
    }

    /// A face's point nearest p, by Gauss-Newton steps kept on the face
    fn told(&self, f: usize) -> Result<Told, Stop> {
        let triangle = self.mesh.sides(f) == 3;
        let radius = self.search.radius[f];
        let mut uv = if triangle { [1.0 / 3.0; 2] } else { [0.5; 2] };
        let mut look = |frame: &dyn Fn(f64, f64) -> Result<(V3, V3, V3), Stop>| -> Result<f64, Stop> {
            let mut off = f64::INFINITY;
            for _ in 0..STEPS {
                let (x, ju, jv) = frame(uv[0], uv[1])?;
                let r = [0, 1, 2].map(|k| self.s[k] - x[k]);
                off = norm(r);
                let next = nearest_step(uv, ju, jv, r, triangle);
                let still = (next[0] - uv[0]).abs() + (next[1] - uv[1]).abs() <= 1e-13;
                if still || !next.iter().all(|x| x.is_finite()) {
                    break;
                }
                uv = next;
            }
            Ok(off)
        };
        let first = look(&|u, v| search_frame(self.chart, self.search, f, u, v))?;
        let Chart::Smooth(smooth) = self.chart else {
            return Ok(Told { off: first, room: FLAT_TELLS * (1.0 + norm(self.s)), uv });
        };
        if !(first <= self.reach * self.to_mesh + ROOM * radius) {
            return Ok(Told { off: first, room: 0.0, uv });
        }
        let own = |u: f64, v: f64| {
            let found = smooth.evaluate(&[f as i64], &[u], &[v], &[(0, 0), (1, 0), (0, 1)], None)?;
            Ok([0, 1, 2].map(|k| [found[k][0], found[k][1], found[k][2]]).into())
        };
        Ok(Told { off: look(&own)?, room: FLOATS_TELL * radius, uv })
    }

    /// Whether a face not come to, as near as the reach for all the floats tell, is only beside those that were: round a
    /// corner it shares with one, across sides, and no nearer there than the way round (that's past the reach, or the
    /// walk had come round it)
    fn joined(&self, g: usize, come: &dyn Fn(usize) -> bool) -> Result<bool, Stop> {
        let radius = self.search.radius[g];
        if !(self.reach * self.to_mesh <= FLAT_SMALL * radius) {
            return Ok(false);
        }
        let (mesh, n) = (self.mesh, &self.world.n);
        let corners = mesh.face_corners(g);
        let q = self.p.map(|x| x / self.world.rho);
        // (from the nearest such corner, the way from which is told as many times better than the face's own floats tell
        // it as it's nearer)
        let mut nearest_corner: Option<(f64, IBig, IBig, V3)> = None;
        for (k, &vertex) in corners.iter().enumerate() {
            if !self.round_a_corner(g, vertex, come) {
                continue;
            }
            if let Chart::Smooth(smooth) = self.chart {
                // (further from the corner a surface that isn't folded there is further off than the floats' last digits)
                let (u, v) = Mesh::corner_point(corners.len(), k, &IBig::ONE);
                let at = &smooth.evaluate(&[g as i64], &[int_float(&u)], &[int_float(&v)], &[(0, 0)], None)?[0];
                if norm([0, 1, 2].map(|k| at[k] - self.s[k])) <= SMALL * radius {
                    return Ok(true);
                }
                continue;
            }
            let (i, j) = Mesh::corner_point(corners.len(), k, n);
            let offset = self.world.offset(self.chart, g, &i, &j)?;
            let r = [0, 1, 2].map(|k| q[k] - offset[k]);
            if nearest_corner.as_ref().is_none_or(|(least, ..)| norm(r) < *least) {
                nearest_corner = Some((norm(r), i, j, r));
            }
        }
        let Some((far, i, j, r)) = nearest_corner else { return Ok(false) };
        let place = nearest(self.chart, g, &i, &j, n, r)?.place;
        let off = norm([0, 1, 2].map(|k| place[k] - r[k]));
        Ok(off > self.reach / self.world.rho * (1.0 + FLAT_TELLS) + 64.0 * f64::EPSILON * far)
    }

    /// Whether a face come to is met round one of a face's corners, from side to side
    fn round_a_corner(&self, g: usize, vertex: usize, come: &dyn Fn(usize) -> bool) -> bool {
        let mut round = vec![g];
        let mut next = 0;
        while next < round.len() {
            let f = round[next];
            next += 1;
            let corners = self.mesh.face_corners(f);
            for s in (0..corners.len()).filter(|&s| [corners[s], corners[(s + 1) % corners.len()]].contains(&vertex)) {
                let Some(h) = self.mesh.across(f, s) else { continue };
                if come(h) {
                    return true;
                }
                if !round.contains(&h) {
                    round.push(h);
                }
            }
        }
        false
    }

    /// The point nearest p of what isn't come to yet, from where the floats have it on a face: walked to exactly (as
    /// [`below`] does) in worlds round the same place, each BITS finer than the last
    fn exactly(&self, g: usize, [u, v]: [f64; 2], come: &dyn Fn(usize) -> bool) -> Result<Option<Elsewhere>, Stop> {
        let (world, mesh, chart) = (self.world, self.mesh, self.chart);
        let whole = int_float(&(IBig::ONE << FLOAT_BITS));
        let (i, j) = nearest_point(mesh.sides(g), u * whole, v * whole, whole);
        // Where it is so far: a face's lattice point, its offset from that, and how many cells there are across
        let mut there = (g, (IBig::from(i as i64), IBig::from(j as i64)), [0.0; 2], IBig::ONE << FLOAT_BITS);
        loop {
            let left = world.n.bit_len().saturating_sub(there.3.bit_len() + BITS);
            let own;
            let (coarser, to, within) = if left == 0 {
                (world, self.p, self.reach)
            } else {
                let (made, share, here) = world.coarser(chart, &world.n >> left)?;
                own = made;
                (&own, [0, 1, 2].map(|k| here[k] + share * self.p[k]), share * self.reach)
            };
            let (face, base, d, m) = &there;
            let scale = quotient(&coarser.n, m);
            let base = (&base.0 * &coarser.n / m, &base.1 * &coarser.n / m);
            let [i, j] = beside(mesh.sides(*face), &base, d.map(|x| scale * x), &coarser.n);
            let Some(at) = self.nearing(coarser, to, within, (*face, i, j), come)? else { return Ok(None) };
            if left == 0 {
                let off = coarser.rho * norm([0, 1, 2].map(|k| at.foot[k] - to[k] / coarser.rho));
                return Ok(Some(Elsewhere { at, off }));
            }
            there = (at.face, at.base, at.d, coarser.n.clone());
        }
    }

    /// The point nearest p of what isn't come to yet, walked to from a lattice point of it and on from the lattice point
    /// nearest what each walk finds till that's it: none if it's out of reach
    fn nearing(
        &self,
        world: &World,
        p: V3,
        reach: f64,
        mut start: (usize, IBig, IBig),
        come: &dyn Fn(usize) -> bool,
    ) -> Result<Option<Below>, Stop> {
        let q = p.map(|x| x / world.rho);
        let apart = |a: V3, b: V3| norm([0, 1, 2].map(|k| a[k] - b[k]));
        for pass in 1..=PASSES {
            let at = walked(self.mesh, self.chart, self.search, world, p, Some(start), Some(come))?;
            // (told from so far off: as much of it may be rounding)
            let (off, room) = (apart(at.foot, q), TOLD * apart(at.base_offset, q));
            if !(world.rho * (off - room) <= reach && at.d.iter().all(|d| d.is_finite())) {
                break;
            }
            let near = at.d[0].abs().max(at.d[1].abs()) <= NEAR || apart(at.foot, at.base_offset) <= room;
            if near || pass == PASSES {
                return Ok(Some(at));
            }
            let [i, j] = beside(self.mesh.sides(at.face), &at.base, at.d, &world.n);
            start = (at.face, i, j);
        }
        Ok(None)
    }
}

/// Which of a face's sides a point of it is on
fn on_sides([u, v]: [f64; 2], sides: usize) -> [bool; 4] {
    let on = |x: f64| x.abs() <= ON_SIDE;
    if sides == 3 { [on(v), on(1.0 - u - v), on(u), false] } else { [on(v), on(1.0 - u), on(1.0 - v), on(u)] }
}

/// Where on a face the point nearest one r off it is, as its tangents there have it: of the point straight under it, if
/// that's on the face, and the nearest on each side's line and at its corners
fn nearest_step([u, v]: [f64; 2], ju: V3, jv: V3, r: V3, triangle: bool) -> [f64; 2] {
    let of = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (a, b, c, p, q) = (of(ju, ju), of(ju, jv), of(jv, jv), of(ju, r), of(jv, r));
    let det = a * c - b * b;
    let on = |[x, y]: [f64; 2]| {
        let within = |x: f64| (0.0..=1.0).contains(&x);
        within(x) && within(y) && !(triangle && x + y > 1.0)
    };
    let free = [u + (c * p - b * q) / det, v + (a * q - b * p) / det];
    if on(free) {
        return free;
    }
    // Along a side from one of its corners: the nearest point of its line, no further than its ends
    let side = |[x, y]: [f64; 2], [dx, dy]: [f64; 2]| {
        let (from, square) = ([x - u, y - v], a * dx * dx + 2.0 * b * dx * dy + c * dy * dy);
        let pull = dx * (p - a * from[0] - b * from[1]) + dy * (q - b * from[0] - c * from[1]);
        let t = if square > 0.0 { (pull / square).clamp(0.0, 1.0) } else { 0.0 };
        let at = [x + t * dx, y + t * dy];
        let (du, dv) = (at[0] - u, at[1] - v);
        // (how much nearer or further than from (u, v), squared)
        (a * du * du + 2.0 * b * du * dv + c * dv * dv - 2.0 * (p * du + q * dv), at)
    };
    let quad = [([0.0, 0.0], [1.0, 0.0]), ([0.0, 0.0], [0.0, 1.0]), ([1.0, 0.0], [0.0, 1.0]), ([0.0, 1.0], [1.0, 0.0])];
    let half = [quad[0], quad[1], ([1.0, 0.0], [-1.0, 1.0])];
    let sides = if triangle { &half[..] } else { &quad[..] };
    sides.iter().map(|&(at, way)| side(at, way)).min_by(|x, y| x.0.total_cmp(&y.0)).map_or([u, v], |found| found.1)
}
