//! What of a mesh comes within reach of a point, and a walk from face to face across their sides doesn't come to: the
//! mesh's other parts (a monkey's eyes in its head share no side with it), and a face of the same part joined only by a
//! way round outside the reach (the far wall of a narrow gap, the next strand of a knot). A walk starts on each anew.
//! Bare till 25 December 2026: the parts from 24 halvings down, the drone's own part at any depth.

use super::*;
use crate::closest::nearest_on_triangle;

/// The floats' first look at a smooth face goes by its search polynomial: it's this share of the face's ball's radius
/// off at most (fitted to the face, where no polynomial is its own)
const ROOM: f64 = 0.05;
/// ... and the second, by the surface's own floats, this share. Of a flat face, of the mesh's coordinates
const FLOATS_TELL: f64 = 1e-9;
const FLAT_TELLS: f64 = 1e-12;
/// A point this near a side of its face, of the face's parameters, is on it
const ON_SIDE: f64 = 1e-12;
/// No reach is told as further than this (map units)
const FURTHEST: f64 = 1e300;
/// Steps of either look at most, and where the first begins high over a face: at the nearest of so many points a side
const STEPS: usize = 12;
const GRID: usize = 4;
/// How much nearer than one of those a point of the face round it may be at most (a share of its ball's radius)
const GRID_STEP: f64 = 0.4;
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
/// By an open edge's corner, or on a map with one by any corner, a search tells a place only to this share of the way
/// from the corner, and some (smooth/nearest.rs's BORDER_SHARE). A world still to be made finer than, that may be many
/// times the reach: what's past it there by no more is looked at again closer
const ROUGHLY: f64 = 1e-4;
/// Within so small a share of a face's ball's radius of a corner no fold is looked for: of the faces round it only those
/// come near that a walk round it comes to. Of a flat one, where that's told exactly, so many times nearer
const SMALL: f64 = 1e-8;
const FLAT_SMALL: f64 = 0.02;
/// A face a walk looked at is looked at again for another of its own dips only from further off than this share of its
/// ball's radius: from nearer by only a crossing of its own could be nearer yet, looked for on the face the walk ended on
const DIPS: f64 = 1e-3;
/// What turns a line across a face has at least for another fold of it to be looked for (a cosine), and in how many
/// steps a side it's looked for
const TURNS: f64 = 0.3;
const FOLDS: usize = 16;
/// Two points a mesh comes nearest another at are one if they're no further apart than this share of how far it is
const SAME: f64 = 0.1;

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
    /// Which faces are only beside what was come to ([`Others::go_beside`]), by the mesh's faces
    beside: Vec<bool>,
    /// Faces no walk goes on to, by the mesh's faces (none: [`Others::but`])
    out: Option<&'a [bool]>,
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

/// How far from p (map units from the anchor's point) no more than `most` of the mesh's parts come, by their faces' balls:
/// endless for a mesh of no more
pub fn parts_reach(
    mesh: &Mesh,
    chart: &Chart,
    search: &Search,
    world: &World,
    p: V3,
    most: usize,
) -> Result<f64, Stop> {
    if mesh.part_count() <= most {
        return Ok(f64::INFINITY);
    }
    let a = world.anchor_float(chart)?;
    let unit = world.rho * int_float(&world.n);
    let s = [0, 1, 2].map(|k| a[k] + p[k] / unit);
    let mut off = vec![f64::INFINITY; mesh.part_count()];
    for f in 0..mesh.len() {
        let off = &mut off[mesh.part_of(f)];
        *off = off.min(ball_from(search, f, s));
    }
    let (_, &mut next, _) = off.select_nth_unstable_by(most, f64::total_cmp);
    Ok(next.max(0.0) * unit)
}

/// The points where the mesh comes nearest p (map units from the anchor's point), each nearer than any beside it, but for
/// the one it's over (`from`: its face, and where it is as p is told): on its other parts, on the far side of a narrow
/// gap, on another fold of a bent face. Those within a reach of each face's own, however deep the world
pub fn feet(
    mesh: &Mesh,
    chart: &Chart,
    search: &Search,
    world: &World,
    p: V3,
    reach: &dyn Fn(usize) -> f64,
    from: (usize, V3),
) -> Result<Vec<Elsewhere>, Stop> {
    let furthest = (0..mesh.len()).map(reach).fold(0.0, f64::max);
    let mut others = Others::new(mesh, chart, search, world, p, furthest)?;
    let (s, to_mesh) = (others.s, others.to_mesh);
    let within = |g: usize| reach(g).min(FURTHEST) * to_mesh;
    others.near.retain(|&(g, _)| ball_from(search, g, s) <= within(g));
    let mut looked: Map<usize, Told> = Map::default();
    let mut met = vec![from];
    let mut found: Vec<Elsewhere> = Vec::new();
    for at in 0..others.near.len() {
        let g = others.near[at].0;
        let told = others.kept(&mut looked, g)?;
        let mut there = Vec::new();
        if told.off <= within(g) + told.room && others.lowest(g, told, &mut looked)? {
            let come = |f: usize| met.iter().any(|&(face, _)| face == f);
            if told.off + told.room <= within(g) || !come(g) && !others.joined(g, told.uv, &come)? {
                there.push(told.uv);
            }
        }
        // (one on a side is the face's there, or the way to it is over that)
        there.extend(
            others.dips(g, Some(told.uv))?.into_iter().filter(|&uv| on_sides(uv, mesh.sides(g), ON_SIDE) == [false; 4]),
        );
        for uv in there {
            let Some(there) = others.exactly(g, uv, &|_| false)? else { continue };
            let foot = there.at.foot.map(|x| world.rho * x);
            // (one a tenth as far from another as p is off them is the same, or as good)
            let same = |&(f, to): &(usize, V3)| {
                let apart = norm([0, 1, 2].map(|k| foot[k] - to[k]));
                mesh.part_of(f) == mesh.part_of(there.at.face) && apart <= SAME * there.off
            };
            if there.off <= reach(there.at.face) && !met.iter().any(same) {
                met.push((there.at.face, foot));
                found.push(there);
            }
        }
    }
    Ok(found)
}

/// Each of these faces' own point nearest p (map units from the anchor's point), whatever is nearer beside the face:
/// how far off p it is at least (map units), and the point if it's within the reach given of that face, with those of
/// the face's other folds that are
pub fn on_faces(
    mesh: &Mesh,
    chart: &Chart,
    search: &Search,
    world: &World,
    p: V3,
    faces: &[(usize, f64)],
) -> Result<Vec<(f64, Vec<Elsewhere>)>, Stop> {
    let mut others = Others::round(mesh, chart, search, world, p, 0.0)?;
    let mut found = Vec::with_capacity(faces.len());
    for &(f, reach) in faces {
        others.reach = reach.min(FURTHEST);
        let told = others.told(f)?;
        // (a little less, as in look(): the steps may end over another dip of the face than the nearest)
        let off = told.off * (1.0 - ROOM) - told.room;
        let mut there = Vec::new();
        if off <= others.reach * others.to_mesh {
            for uv in std::iter::once(told.uv).chain(others.dips(f, Some(told.uv))?) {
                there.extend(others.exactly(f, uv, &|g| g != f)?);
            }
        }
        found.push((if off > 0.0 { off / others.to_mesh } else { 0.0 }, there));
    }
    Ok(found)
}

/// Where a face comes nearest p (map units from the anchor's point), if that's within reach and a place on it that was
/// taken for it (`uv`, its parameters) isn't: by the floats. None for most faces, most ticks: where that place is within
/// reach, or the face is known not to be at all
#[allow(clippy::too_many_arguments)]
pub fn nearer_on(
    mesh: &Mesh,
    chart: &Chart,
    search: &Search,
    world: &World,
    p: V3,
    f: usize,
    [u, v]: [f64; 2],
    reach: f64,
) -> Result<Option<[f64; 2]>, Stop> {
    let others = Others::round(mesh, chart, search, world, p, reach)?;
    let (reach, radius) = (others.reach * others.to_mesh, search.radius[f]);
    if ball_from(search, f, others.s) > reach || search.far.past(others.s, f, reach) || !(u + v).is_finite() {
        return Ok(None);
    }
    let away = |x: V3| norm([0, 1, 2].map(|k| others.s[k] - x[k]));
    // (kept on the face: past its sides its polynomials are nowhere near the surface)
    let u = u.clamp(0.0, 1.0);
    let v = v.clamp(0.0, if mesh.sides(f) == 3 { 1.0 - u } else { 1.0 });
    let mut off = away(search_frame(chart, search, f, u, v)?.0);
    if let Chart::Smooth(smooth) = chart
        && (off - reach).abs() <= ROOM * radius
    {
        // (too near to tell by the search polynomial)
        let found = smooth.evaluate(&[f as i64], &[u], &[v], &[(0, 0)], None)?;
        off = away([0, 1, 2].map(|k| found[0][k]));
    }
    if off <= reach {
        return Ok(None);
    }
    let told = others.told(f)?;
    others.tell(f, told);
    Ok((told.off < off && told.off <= reach + told.room).then_some(told.uv))
}

/// How far off p (map units from the anchor's point) the nearest of some of the mesh's faces is at least, if that's
/// within reach (else the reach)
pub(crate) fn how_far(
    mesh: &Mesh,
    chart: &Chart,
    search: &Search,
    world: &World,
    p: V3,
    reach: f64,
    which: &dyn Fn(usize) -> bool,
) -> Result<f64, Stop> {
    let others = Others::round(mesh, chart, search, world, p, reach)?;
    let mut near = others.reach * others.to_mesh;
    let balls = (0..mesh.len()).filter(|&f| which(f)).map(|f| (ball_from(search, f, others.s), f));
    let mut balls: Vec<(f64, usize)> = balls.collect();
    balls.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (ball, f) in balls {
        if ball >= near {
            break;
        }
        let told = others.told(f)?;
        near = near.min((told.off * (1.0 - ROOM) - told.room).max(0.0));
    }
    Ok(near / others.to_mesh)
}

/// How far off each face was at least from a point when it was last looked at, by the floats (the mesh's units), by the
/// map's faces: what spares the next look round a point near that one all of those further off, and a frame's looks most
/// of theirs. Another thread at it, a look does without.
#[derive(Debug, Default)]
pub struct FarOff(Mutex<Vec<(V3, f64)>>);

impl FarOff {
    /// Leaves the faces that aren't further off s than a reach, for all it knows
    fn spare(&self, s: V3, reach: f64, faces: &mut Vec<usize>) {
        if let Ok(kept) = self.0.try_lock() {
            faces.retain(|&g| !further(&kept, s, g, reach));
        }
    }

    /// Whether face g is further off s than a reach, for all it knows
    fn past(&self, s: V3, g: usize, reach: f64) -> bool {
        self.0.try_lock().is_ok_and(|kept| further(&kept, s, g, reach))
    }

    /// A face was looked at from s: `off` away at least
    fn tell(&self, s: V3, g: usize, off: f64) {
        if let Ok(mut kept) = self.0.try_lock() {
            if kept.len() <= g {
                kept.resize(g + 1, ([0.0; 3], f64::NEG_INFINITY));
            }
            kept[g] = (s, off);
        }
    }
}

/// Whether face g is further off s than a reach by what was kept of it ([`FarOff`])
fn further(kept: &[(V3, f64)], s: V3, g: usize, reach: f64) -> bool {
    kept.get(g).is_some_and(|&(at, off)| off - norm([0, 1, 2].map(|k| s[k] - at[k])) > reach)
}

/// (what's kept is only for speed: a copy begins with nothing)
impl Clone for FarOff {
    fn clone(&self) -> FarOff {
        FarOff::default()
    }
}

/// A bent face's points at each FOLDS-th of its sides (a triangle's past its long side infinitely far), and how far
/// apart two of a cell between them are at most
#[derive(Debug)]
struct Folds {
    points: [[V3; FOLDS + 1]; FOLDS + 1],
    widest: f64,
}

impl Folds {
    /// A cell's corners as two triangles: those that are on the face
    fn cell(&self, i: usize, j: usize) -> impl Iterator<Item = [V3; 3]> {
        let at = |a: usize, b: usize| self.points[i + a][j + b];
        let halves = [[at(0, 0), at(1, 0), at(0, 1)], [at(1, 1), at(0, 1), at(1, 0)]];
        halves.into_iter().filter(|half| half.iter().all(|x| x[0].is_finite()))
    }
}

/// The cells of a bent face's points
fn fold_cells() -> impl Iterator<Item = (usize, usize)> {
    (0..FOLDS).flat_map(|i| (0..FOLDS).map(move |j| (i, j)))
}

/// Which faces bend so far that another of their folds may come near one ([`bends`]), and points all over those, told
/// once a face
#[derive(Debug, Default)]
pub struct Bent(OnceLock<Vec<OnceLock<Option<Box<Folds>>>>>);

impl Bent {
    /// The points of face f, None of one that doesn't
    fn folds(&self, mesh: &Mesh, chart: &Chart, search: &Search, f: usize) -> Result<Option<&Folds>, Stop> {
        let kept = &self.0.get_or_init(|| (0..mesh.len()).map(|_| OnceLock::new()).collect())[f];
        if let Some(folds) = kept.get() {
            return Ok(folds.as_deref());
        }
        let folds = if bends(mesh, chart, search, f)? {
            let mut folds = Box::new(Folds { points: [[[f64::INFINITY; 3]; FOLDS + 1]; FOLDS + 1], widest: 0.0 });
            for (i, j) in (0..=FOLDS).flat_map(|i| (0..=FOLDS).map(move |j| (i, j))) {
                if mesh.sides(f) != 3 || i + j <= FOLDS {
                    let [u, v] = [i, j].map(|x| x as f64 / FOLDS as f64);
                    folds.points[i][j] = search_frame(chart, search, f, u, v)?.0;
                }
            }
            let sides = fold_cells().flat_map(|(i, j)| folds.cell(i, j).collect::<Vec<_>>());
            let sides = sides.flat_map(|[a, b, c]| [[a, b], [b, c], [c, a]]);
            folds.widest = sides.map(|[a, b]| norm([0, 1, 2].map(|k| a[k] - b[k]))).fold(0.0, f64::max);
            Some(folds)
        } else {
            None
        };
        Ok(kept.get_or_init(|| folds).as_deref())
    }
}

/// (what's kept is only for speed: a copy begins with nothing)
impl Clone for Bent {
    fn clone(&self) -> Bent {
        Bent::default()
    }
}

/// Whether a line across a face in its parameters turns by more than TURNS from one place to another: one that turns
/// less than a right angle comes near no point twice
fn bends(mesh: &Mesh, chart: &Chart, search: &Search, f: usize) -> Result<bool, Stop> {
    const ACROSS: usize = 2 * GRID;
    let triangle = mesh.sides(f) == 3;
    let mut ways: [Vec<V3>; 4] = Default::default();
    for at in (0..=ACROSS).flat_map(|i| (0..=if triangle { ACROSS - i } else { ACROSS }).map(move |j| [i, j])) {
        let [u, v] = at.map(|x| x as f64 / ACROSS as f64);
        let (_, ju, jv) = search_frame(chart, search, f, u, v)?;
        for (way, (a, b)) in ways.iter_mut().zip([(1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, -1.0)]) {
            let line = [0, 1, 2].map(|k| a * ju[k] + b * jv[k]);
            let length = norm(line);
            if length > 0.0 {
                way.push(line.map(|x| x / length));
            }
        }
    }
    let of = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    // (all of them within half that turn of one way: most faces, spared the thousands of pairs)
    let half = (0.5 * (1.0 + TURNS)).sqrt();
    let turns = |way: &Vec<V3>| {
        let sum = way.iter().fold([0.0; 3], |sum, x| [0, 1, 2].map(|k| sum[k] + x[k]));
        let least = half * norm(sum) * (1.0 + FLAT_TELLS);
        !(least > 0.0 && way.iter().all(|&x| of(x, sum) >= least))
            && way.iter().enumerate().any(|(n, &a)| way[..n].iter().any(|&b| of(a, b) < TURNS))
    };
    Ok(ways.iter().any(turns))
}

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
        let mut others = Others::round(mesh, chart, search, world, p, reach)?;
        let (reach, s) = (others.reach * others.to_mesh, others.s);
        // (only those whose balls come within the reach itself, not within the cube round it that faces_within() takes,
        // whose corners are 1.7 times as far: from high over a map that was most of its faces, 1,800 of the smooth Darb
        // torus's 1,980 where 70 come near enough, each looked at 4 to 10 times a frame. A climb over its top fell to 54
        // frames a second in the headset (the user's flight of 1 January 2027))
        let most = reach + FLAT_TELLS * (1.0 + norm(s));
        let mut near: Vec<usize> = (0..mesh.len()).filter(|&g| !(ball_from(search, g, s) > most)).collect();
        search.far.spare(s, reach, &mut near);
        near.sort_by(|&g, &h| ball_from(search, g, s).total_cmp(&ball_from(search, h, s)));
        others.near = near.into_iter().map(|g| (g, None)).collect();
        others.beside = vec![false; mesh.len()];
        Ok(others)
    }

    /// ... with no face to look at yet
    fn round(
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
        // (past 1,024 halvings a coarse level's tile is no float in map units, nor is a map unit one in the mesh's: a
        // reach told by one was no number, and nothing was within it)
        let reach = reach.min(FURTHEST);
        let (near, beside, out) = (Vec::new(), Vec::new(), None);
        Ok(Others { mesh, chart, search, world, p, reach, s, to_mesh, near, beside, out })
    }

    /// The same but for some faces (by the mesh's faces) that no walk goes on to, nor over to others
    pub fn but(mut self, out: &'a [bool]) -> Others<'a> {
        self.near.retain(|&(g, _)| !out[g]);
        self.out = Some(out);
        self
    }

    fn left_out(&self, g: usize) -> bool {
        self.out.is_some_and(|out| out[g])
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
            let found = if sure || near && !(known[part] && self.joined(g, told.uv, come)?) {
                self.exactly(g, told.uv, &|h| come(h) || self.left_out(h))?
            } else {
                None
            };
            if let Some(there) = found {
                // (the walk may go on to a nearer face beside this one, whose own part in reach the ways from there
                // needn't come to: this one is asked after again. A bottle's bottom, seen from its neck)
                let to = self.near.iter().position(|&(f, _)| f != g && f == there.at.face);
                if let Some(at) = to.filter(|_| known[part]) {
                    self.near[at] = (g, Some(told));
                }
                return Ok(Some(there));
            }
            if !known[part] {
                self.near.retain(|&(g, _)| mesh.part_of(g) != part);
            }
        }
        Ok(None)
    }

    /// The mesh's point nearest p if that's within reach, less than what a walk found that looked at the faces `seen`: on
    /// another fold of the surface or another part of it, or in another dip of a bent face; or where the face the walk
    /// ended on (`ended`, and where on it) crosses itself
    pub(super) fn nearest(
        mut self,
        seen: &dyn Fn(usize) -> bool,
        ended: (usize, [f64; 2]),
    ) -> Result<Option<Below>, Stop> {
        let reach = self.reach * self.to_mesh;
        let mut found: Vec<(usize, Told)> = Vec::new();
        for at in 0..self.near.len() {
            let (g, _) = self.near[at];
            if seen(g) && reach < DIPS * self.search.radius[g] {
                if g == ended.0 {
                    for uv in self.every_dip(g, Some(ended.1))? {
                        if let Some(there) = self.exactly(g, uv, &|_| false)? {
                            return Ok(Some(there.at));
                        }
                    }
                }
                continue;
            }
            // (a face whose ball is further off than what there is has no nearer point)
            if found.iter().any(|(_, told)| ball_from(self.search, g, self.s) > told.off + told.room) {
                break;
            }
            let told = self.look(at)?;
            // (what the floats can't tell from the walk's own point is that, on the faces it looked at)
            if told.off + told.room <= reach || told.off <= reach + told.room && !seen(g) {
                found.push((g, told));
            }
        }
        found.sort_by(|(_, a), (_, b)| a.off.total_cmp(&b.off));
        for (g, told) in found {
            let sure = told.off + told.room <= reach;
            if !sure && self.joined(g, told.uv, seen)? {
                continue;
            }
            let there = self.exactly(g, told.uv, &|g| !sure && seen(g))?;
            if let Some(there) = there {
                return Ok(Some(there.at));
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
        self.tell(g, told);
        Ok(told)
    }

    /// Keeps how far off a face was told to be, for the looks after it ([`FarOff`])
    fn tell(&self, g: usize, told: Told) {
        // (a little less: from far off the steps may end over another dip of the face than the nearest)
        self.search.far.tell(self.s, g, told.off * (1.0 - ROOM) - told.room);
    }

    /// What the floats tell of any face, looked at once
    fn kept(&self, looked: &mut Map<usize, Told>, g: usize) -> Result<Told, Stop> {
        if let Some(&told) = looked.get(&g) {
            return Ok(told);
        }
        let told = self.told(g)?;
        looked.insert(g, told);
        Ok(told)
    }

    /// Whether a face's point nearest p is as near as any beside it, for all the floats tell: inside the face, or on a side
    /// or at a corner of it from where none of the faces round it goes on nearer
    fn lowest(&self, g: usize, told: Told, looked: &mut Map<usize, Told>) -> Result<bool, Stop> {
        let mesh = self.mesh;
        let corners = mesh.face_corners(g);
        let on = on_sides(told.uv, corners.len(), ON_SIDE);
        for s in (0..corners.len()).filter(|&s| on[s]) {
            let next = (s + 1) % corners.len();
            let round = if on[next] { mesh.faces_at(corners[next]).collect() } else { Vec::new() };
            for h in mesh.across(g, s).into_iter().chain(round).filter(|&h| h != g) {
                let there = self.kept(looked, h)?;
                if there.off < told.off - told.room - there.room {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    /// Lets go of the faces surely within reach whose nearest point is on a side or at a corner they share with a face
    /// come to, or with another such: what's nearest there is that face's, and the way to them is over it.
    ///
    /// Pass after pass over them all, till one lets none go. (Begun again from the first for each let go, the work went
    /// with the square of how many there are and more: over a map's big face its 2,000 small ones were all within reach,
    /// and the game stood still at 0.6 s a frame. 27 December 2026)
    fn go_beside(&mut self, come: &dyn Fn(usize) -> bool) {
        let reach = self.reach * self.to_mesh;
        let (mut near, mut beside) = (std::mem::take(&mut self.near), std::mem::take(&mut self.beside));
        loop {
            let before = near.len();
            near.retain(|&(g, told)| {
                let Some(told) = told.filter(|told| told.off + told.room <= reach) else { return true };
                let there = |h: usize| beside[h] || come(h);
                let corners = self.mesh.face_corners(g);
                let on = on_sides(told.uv, corners.len(), ON_SIDE);
                let next = |s: usize| (s + 1) % corners.len();
                let gone = (0..corners.len()).any(|s| {
                    on[s]
                        && (self.led_from(g, s).is_some_and(there)
                            || on[next(s)] && self.round_a_corner(g, corners[next(s)], &there))
                });
                beside[g] |= gone;
                !gone
            });
            if near.len() == before {
                break;
            }
        }
        (self.near, self.beside) = (near, beside);
    }

    /// A face's point nearest p, by Gauss-Newton steps kept on the face: from its middle, or where p may be over
    /// another dip of it (a smooth face bends as far as a drone near a map's top is high) from the nearest of a grid's
    /// points, and from each of them that's nearer than those round it, or on a side than those beside it there. (From
    /// the nearest alone they ended in the inner dip of a long, gently bent face, and passed over the other, by a side
    /// of it: the height was up to 9% too far. 31 December 2026)
    fn told(&self, f: usize) -> Result<Told, Stop> {
        if let Some(folds) = self.search.bent.folds(self.mesh, self.chart, self.search, f)? {
            return self.told_bent(f, folds);
        }
        let triangle = self.mesh.sides(f) == 3;
        let radius = self.search.radius[f];
        let away = |x: V3| [0, 1, 2].map(|k| self.s[k] - x[k]);
        // (the nearest first)
        let grid = || -> Result<Vec<(f64, [f64; 2])>, Stop> {
            // (each with a row round it that's nowhere near)
            let mut points = [[f64::INFINITY; GRID + 3]; GRID + 3];
            let at = |[i, j]: [usize; 2]| [i, j].map(|x| x as f64 / GRID as f64);
            let every = (0..=GRID).flat_map(|i| (0..=if triangle { GRID - i } else { GRID }).map(move |j| [i, j]));
            for [i, j] in every.clone() {
                let [u, v] = at([i, j]);
                points[i + 1][j + 1] = norm(away(search_frame(self.chart, self.search, f, u, v)?.0));
            }
            // Whether one's no further off than the two beside it one way (of two as near one alone)
            let along = |[i, j]: [usize; 2], [x, y]: [usize; 2]| {
                let (here, beside) = ([i + 1, j + 1], [[i + x, j + y], [i + 2 - x, j + 2 - y]]);
                beside.into_iter().all(|at| (points[here[0]][here[1]], here) <= (points[at[0]][at[1]], at))
            };
            let lowest = |&at: &[usize; 2]| {
                let [i, j] = at;
                // (which of the sides it's on, and the ways along those)
                let sides = if triangle {
                    [(i == 0, [1, 0]), (j == 0, [0, 1]), (i + j == GRID, [0, 2])]
                } else {
                    [(i == 0 || i == GRID, [1, 0]), (j == 0 || j == GRID, [0, 1]), (false, [0, 0])]
                };
                points[i + 1][j + 1] < f64::INFINITY
                    && (sides.into_iter().any(|(on, way)| on && along(at, way))
                        || [[0, 0], [0, 1], [0, 2], [1, 0]].into_iter().all(|way| along(at, way)))
            };
            let mut lows: Vec<_> = every.filter(lowest).map(|[i, j]| (points[i + 1][j + 1], at([i, j]))).collect();
            lows.sort_by(|a, b| a.0.total_cmp(&b.0));
            Ok(lows)
        };
        let fitted = |u: f64, v: f64| search_frame(self.chart, self.search, f, u, v);
        let (reach, dips) = (self.reach * self.to_mesh, DIPS * radius);
        let mut starts = Vec::new();
        if reach > dips {
            starts = grid()?;
        }
        if starts.is_empty() {
            let mut uv = if triangle { [1.0 / 3.0; 2] } else { [0.5; 2] };
            let first = self.steps_from(f, &fitted, &mut uv)?;
            if reach <= dips && first > dips {
                // (p is far from where the middle's steps end: they may have ended there at the furthest, not the
                // nearest)
                starts = grid()?;
            }
            if starts.first().is_none_or(|&(off, _)| !(off < first)) {
                return self.surely(f, first, uv);
            }
        }
        let mut ends: Vec<(f64, [f64; 2])> = Vec::with_capacity(starts.len());
        for (off, mut uv) in starts {
            // (no dip is nearer than the nearest found by there, nor another than one found within half a step of
            // the grid; nor has a face that turns no further over all its width two of them, seen from within a step of
            // it)
            let lone = |end: f64| off > end + GRID_STEP * radius || end * GRID as f64 <= self.mesh.sigma_lo(f);
            if ends.iter().any(|end| lone(end.0)) {
                break;
            }
            if ends.iter().any(|(_, end)| (0..2).all(|k| (end[k] - uv[k]).abs() * GRID as f64 <= 0.5)) {
                continue;
            }
            ends.push((self.steps_from(f, &fitted, &mut uv)?, uv));
        }
        ends.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut best = self.surely(f, ends[0].0, ends[0].1)?;
        for &(first, uv) in ends[1..].iter().take_while(|&&(first, _)| first <= ends[0].0 + ROOM * radius) {
            let told = self.surely(f, first, uv)?;
            if told.off < best.off {
                best = told;
            }
        }
        Ok(best)
    }

    /// ... of one that bends far, which may come near p in more than one place: from each of its cells that's nearer p
    /// than those round it ([`Others::lows`]), but for those surely further off than what another led to. (From the
    /// nearest of the coarse grid alone the steps ended in the wrong dip about once in 250 flights at a wall of a thin,
    /// bent body, and did all the way there: the drone was up to 380 times too high. 27 December 2026)
    fn told_bent(&self, f: usize, folds: &Folds) -> Result<Told, Stop> {
        let radius = self.search.radius[f];
        let fitted = |u: f64, v: f64| search_frame(self.chart, self.search, f, u, v);
        let nearest = folds.points.iter().flatten().map(|&x| norm([0, 1, 2].map(|k| self.s[k] - x[k])));
        let nearest = nearest.fold(f64::INFINITY, f64::min);
        let mut best: Option<Told> = None;
        for (off, mut uv) in self.lows(folds, nearest + ROOM * radius, false) {
            if best.is_some_and(|best| off > best.off + ROOM * radius) {
                break;
            }
            let first = self.steps_from(f, &fitted, &mut uv)?;
            let told = self.surely(f, first, uv)?;
            if best.is_none_or(|best| told.off < best.off) {
                best = Some(told);
            }
        }
        // (none for a point no float has a distance from)
        Ok(best.unwrap_or(Told { off: f64::INFINITY, room: ROOM * radius, uv: [1.0 / 3.0; 2] }))
    }

    /// Where a bent face may come nearer p than round there, no further off than `most`: how far off about there at least,
    /// the nearest first, and where. The cells between its points at the FOLDS-ths of its sides, as flat triangles, that
    /// come nearer than those round them (of the points alone none may, over the near one of two folds not much further
    /// apart than they are). For `every` one, not only the nearest, the points too that are nearer than those round them,
    /// but for such a cell's own: the triangles cut through a fold thinner than they are, and only go away from p up to
    /// its far wall
    fn lows(&self, folds: &Folds, most: f64, every: bool) -> Vec<(f64, [f64; 2])> {
        const ROUND: usize = FOLDS + 3;
        let away = |x: V3| norm([0, 1, 2].map(|k| self.s[k] - x[k]));
        // (each with a row round it that's nowhere near)
        let mut points = [[f64::INFINITY; ROUND]; ROUND];
        for (i, j) in (0..=FOLDS).flat_map(|i| (0..=FOLDS).map(move |j| (i, j))) {
            points[i + 1][j + 1] = away(folds.points[i][j]);
        }
        let mut cells = [[f64::INFINITY; ROUND]; ROUND];
        for (i, j) in fold_cells() {
            let corners = [points[i + 1][j + 1], points[i + 2][j + 1], points[i + 1][j + 2], points[i + 2][j + 2]];
            if corners.into_iter().fold(f64::INFINITY, f64::min) - folds.widest <= most {
                let halves = folds.cell(i, j).map(|[a, b, c]| away(nearest_on_triangle(self.s, a, b, c)));
                cells[i + 1][j + 1] = halves.fold(f64::INFINITY, f64::min);
            }
        }
        // Whether one's nearer than those round it (one of two as near alone)
        let round = |(i, j): (usize, usize)| {
            let all = (i - 1..=i + 1).flat_map(move |x| (j - 1..=j + 1).map(move |y| (x, y)));
            all.filter(move |&at| at != (i, j))
        };
        let lowest = |off: &[[f64; ROUND]; ROUND], (i, j): (usize, usize)| {
            let here = off[i][j];
            here.is_finite() && round((i, j)).all(|at| here < off[at.0][at.1] || here == off[at.0][at.1] && (i, j) < at)
        };
        let mut found = Vec::new();
        let mut taken = [[false; ROUND]; ROUND];
        for (i, j) in fold_cells().map(|(i, j)| (i + 1, j + 1)) {
            if cells[i][j] <= most && lowest(&cells, (i, j)) {
                // (a half's middle, where the other is past a triangle's long side)
                let middle = if points[i + 1][j + 1].is_finite() { 0.5 } else { 1.0 / 3.0 };
                found.push((cells[i][j], [i, j].map(|x| ((x - 1) as f64 + middle) / FOLDS as f64)));
                [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)].into_iter().for_each(|at| taken[at.0][at.1] = true);
            }
        }
        let every = if every { FOLDS + 1 } else { 0 };
        for (i, j) in (1..=every).flat_map(|i| (1..=every).map(move |j| (i, j))) {
            if !taken[i][j] && lowest(&points, (i, j)) {
                let there = round((i, j)).map(|at| points[at.0][at.1]).filter(|off| off.is_finite());
                let least = 2.0 * points[i][j] - there.fold(points[i][j], f64::max);
                if least <= most {
                    found.push((least, [i, j].map(|x| (x - 1) as f64 / FOLDS as f64)));
                }
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found
    }

    /// What's told of a face from where the first look at it ended, so far off p: by the surface's own floats, if it's
    /// near enough to matter
    fn surely(&self, f: usize, first: f64, mut uv: [f64; 2]) -> Result<Told, Stop> {
        let radius = self.search.radius[f];
        let Chart::Smooth(smooth) = self.chart else {
            return Ok(Told { off: first, room: FLAT_TELLS * (1.0 + norm(self.s)), uv });
        };
        if !(first <= self.reach * self.to_mesh + ROOM * radius) {
            return Ok(Told { off: first, room: ROOM * radius, uv });
        }
        let own = |u: f64, v: f64| {
            let found = smooth.evaluate(&[f as i64], &[u], &[v], &[(0, 0), (1, 0), (0, 1)], None)?;
            Ok([0, 1, 2].map(|k| [found[k][0], found[k][1], found[k][2]]).into())
        };
        Ok(Told { off: self.steps_from(f, &own, &mut uv)?, room: FLOATS_TELL * radius, uv })
    }

    /// Gauss-Newton steps from a point uv of a face, as frame has the face, kept on it: to where it comes nearest p from
    /// there, and how far off that is
    #[allow(clippy::type_complexity)]
    fn steps_from(
        &self,
        f: usize,
        frame: &dyn Fn(f64, f64) -> Result<(V3, V3, V3), Stop>,
        uv: &mut [f64; 2],
    ) -> Result<f64, Stop> {
        let triangle = self.mesh.sides(f) == 3;
        let away = |x: V3| [0, 1, 2].map(|k| self.s[k] - x[k]);
        let step = |uv, (x, ju, jv): (V3, V3, V3)| nearest_step(uv, ju, jv, away(x), triangle);
        let here = frame(uv[0], uv[1])?;
        let mut off = norm(away(here.0));
        let mut next = step(*uv, here);
        for _ in 0..STEPS {
            let still = (next[0] - uv[0]).abs() + (next[1] - uv[1]).abs() <= 1e-13;
            if still || !next.iter().all(|x| x.is_finite()) {
                break;
            }
            let there = frame(next[0], next[1])?;
            let far = norm(away(there.0));
            if far <= off + FLAT_TELLS * self.search.radius[f] {
                (*uv, off) = (next, far);
                next = step(*uv, there);
            } else {
                // (over a bend it goes too far)
                next = [0, 1].map(|k| 0.5 * (uv[k] + next[k]));
            }
        }
        Ok(off)
    }

    /// Where a bent face comes nearest p on each of its folds within reach, by the floats: none of one that doesn't
    /// bend, nor for a reach so small against the face that only a crossing of its own could come within it; and not the
    /// one at `known`
    pub fn dips(&self, f: usize, known: Option<[f64; 2]>) -> Result<Vec<[f64; 2]>, Stop> {
        if self.reach * self.to_mesh < DIPS * self.search.radius[f] { Ok(Vec::new()) } else { self.every_dip(f, known) }
    }

    /// ... for any reach
    fn every_dip(&self, f: usize, known: Option<[f64; 2]>) -> Result<Vec<[f64; 2]>, Stop> {
        let (reach, radius) = (self.reach * self.to_mesh, self.search.radius[f]);
        let mut found = Vec::new();
        let Some(folds) = self.search.bent.folds(self.mesh, self.chart, self.search, f)? else { return Ok(found) };
        let frame = |u: f64, v: f64| search_frame(self.chart, self.search, f, u, v);
        for (_, mut uv) in self.lows(folds, reach + ROOM * radius, true) {
            if known.is_some_and(|at| (0..2).all(|k| (at[k] - uv[k]).abs() * FOLDS as f64 <= 1.0)) {
                continue;
            }
            let first = self.steps_from(f, &frame, &mut uv)?;
            let Told { off: far, room, uv } = self.surely(f, first, uv)?;
            // (two may lead to the same)
            let there = |at: &[f64; 2]| (0..2).all(|k| (at[k] - uv[k]).abs() <= SMALL);
            // (nor one that leads from elsewhere to the known one: deep down each would be walked to exactly again)
            if far <= reach + room && !found.iter().chain(&known).any(there) {
                found.push(uv);
            }
        }
        Ok(found)
    }

    /// Whether a face not come to, as near as the reach for all the floats tell, is only beside those that were: round a
    /// corner it shares with one, across sides, and no nearer there than the way round (that's past the reach, or the
    /// walk had come round it)
    fn joined(&self, g: usize, uv: [f64; 2], come: &dyn Fn(usize) -> bool) -> Result<bool, Stop> {
        let radius = self.search.radius[g];
        if !(self.reach * self.to_mesh <= FLAT_SMALL * radius) {
            return Ok(false);
        }
        let (mesh, n) = (self.mesh, &self.world.n);
        let corners = mesh.face_corners(g);
        // (nor is a smooth surface folded at a side)
        let on = on_sides(uv, corners.len(), SMALL);
        if !self.chart.flat() && (0..corners.len()).any(|s| on[s] && self.led_from(g, s).is_some_and(come)) {
            return Ok(true);
        }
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

    /// The face across a side of one that a walk comes over that side from: none where three faces or more share the
    /// side and the one across it goes on to another of them
    fn led_from(&self, g: usize, s: usize) -> Option<usize> {
        let back = |&h: &usize| (0..self.mesh.sides(h)).any(|t| self.mesh.across(h, t) == Some(g));
        self.mesh.across(g, s).filter(back)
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
                let Some(h) = self.led_from(f, s).filter(|&h| !self.left_out(h)) else { continue };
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
        if world.n.bit_len() < FLOAT_BITS {
            return self.in_a_finer(FLOAT_BITS - world.n.bit_len(), g, [u, v], come);
        }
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
            let Some(at) = self.nearing(coarser, to, within, (*face, i, j), come, left == 0)? else { return Ok(None) };
            if left == 0 {
                let off = coarser.rho * norm([0, 1, 2].map(|k| at.foot[k] - to[k] / coarser.rho));
                return Ok(Some(Elsewhere { at, off }));
            }
            there = (at.face, at.base, at.d, coarser.n.clone());
        }
    }

    /// ... in a world so many bits finer round the same anchor, told as this one's: a coarse level may have no point near
    /// enough to walk from
    fn in_a_finer(
        &self,
        bits: usize,
        g: usize,
        [u, v]: [f64; 2],
        come: &dyn Fn(usize) -> bool,
    ) -> Result<Option<Elsewhere>, Stop> {
        let (world, scale) = (self.world, (bits as f64).exp2());
        let finer = World::new(&world.n << bits, world.rho / scale, world.face, &world.u << bits, &world.v << bits);
        let across = int_float(&finer.n);
        let (i, j) = nearest_point(self.mesh.sides(g), u * across, v * across, across);
        let start = (g, IBig::from(i as i64), IBig::from(j as i64));
        let Some(at) = self.nearing(&finer, self.p, self.reach, start, come, true)? else { return Ok(None) };
        let place = [int_float(&at.base.0) + at.d[0], int_float(&at.base.1) + at.d[1]];
        let (i, j) = nearest_point(self.mesh.sides(at.face), place[0] / scale, place[1] / scale, across / scale);
        let from = |x: &IBig, d: f64, i: f64| (int_float(&(x - (IBig::from(i as i64) << bits))) + d) / scale;
        let d = [from(&at.base.0, at.d[0], i), from(&at.base.1, at.d[1], j)];
        let base = (IBig::from(i as i64), IBig::from(j as i64));
        let base_offset = world.offset(self.chart, at.face, &base.0, &base.1)?;
        let foot = at.foot.map(|x| x / scale);
        let off = world.rho * norm([0, 1, 2].map(|k| foot[k] - self.p[k] / world.rho));
        let at = Below { base, d, base_offset, foot, height: at.height / scale, ..at };
        Ok(Some(Elsewhere { at, off }))
    }

    /// The point nearest p of what isn't come to yet, walked to from a lattice point of it and on from the lattice point
    /// nearest what each walk finds till that's it: none if it's out of reach (`last`: surely so; else a finer world is
    /// to say, but for one that's out of it by more than this one can be wrong)
    #[allow(clippy::too_many_arguments)]
    fn nearing(
        &self,
        world: &World,
        p: V3,
        reach: f64,
        mut start: (usize, IBig, IBig),
        come: &dyn Fn(usize) -> bool,
        last: bool,
    ) -> Result<Option<Below>, Stop> {
        let q = p.map(|x| x / world.rho);
        let apart = |a: V3, b: V3| norm([0, 1, 2].map(|k| a[k] - b[k]));
        for pass in 1..=PASSES {
            let (at, _) = walked(self.mesh, self.chart, self.search, world, p, Some(start), Some(come))?;
            // (told from so far off: as much of it may be rounding)
            let (off, from) = (apart(at.foot, q), apart(at.base_offset, q));
            let near = at.d[0].abs().max(at.d[1].abs()) <= NEAR || apart(at.foot, at.base_offset) <= TOLD * from;
            let ends = near || pass == PASSES;
            let room = if last && ends { TOLD * from } else { ROUGHLY * (from + self.search.radius[at.face]) };
            if !(world.rho * (off - room) <= reach && at.d.iter().all(|d| d.is_finite())) {
                break;
            }
            if ends {
                return Ok(Some(at));
            }
            let [i, j] = beside(self.mesh.sides(at.face), &at.base, at.d, &world.n);
            start = (at.face, i, j);
        }
        Ok(None)
    }
}

/// Which of a face's sides a point of it is on, or this near
fn on_sides([u, v]: [f64; 2], sides: usize, near: f64) -> [bool; 4] {
    let on = |x: f64| x.abs() <= near;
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
