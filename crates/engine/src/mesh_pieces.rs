//! A surface map's 3D frames level, built round one of its lattice points, in one call: the lattice point nearest the
//! point below the drone ([`lattice_point`]), the level's lattice near it ([`Mesh::near`]), the pieces laid out on it
//! ([`lay_out`]: a post on each inner point, a beam or arch on each edge between them), and the point's place in the
//! map, exactly from the world's anchor. What else of the mesh is within reach has its own too ([`Beyond`]): the monkey's
//! eyes meet its head in a crease with no side in common, and its ears are folded. Each piece comes out in the level's
//! own units (the mesh's times M) from the point built round, so a host draws a level as instances placed by one
//! transform, whatever the map's depth.

use crate::below::{Below, Others, Search, World, cell_place, nearest_point_exact};
use crate::chart::{Bilinear, Chart, V3};
use crate::layout::{BadLayout, Solids, lay_out};
use crate::mesh::{InPart, Mesh, Start, Walked, Whole};
use crate::numbers::{float_rational, ldexp};
use crate::own_reach::{Clear, OwnReach, ROOM, Seen};
use crate::smooth::Stop;
use dashu::integer::IBig;
use dashu::rational::RBig;

/// A whole level's radius (cells) for [`Mesh::near`]: past any mesh's own extent, so every point of the level is in
/// (a whole level is a few thousand points at most); its face grids stop at the faces' sides
pub(crate) const WHOLE_RADIUS: f64 = 1e9;

/// A level's pieces: posts first (kind 0), then beams (kind 1), each a place, up, size, frame (axes as columns, times
/// nothing: the size is apart; row-major), how high it reaches (its top, in its sizes) and the point its distance is
/// measured from, all in the level's own units from the lattice point built round; that point in the map (origin, map
/// units of the world it was built in) and map units an own unit (scale); and the point's own frame (place, up and
/// cell: the post on it's).
#[derive(Debug, Clone)]
pub struct Pieces {
    pub level: i64,
    pub radius: f64,
    pub origin: V3,
    pub scale: f64,
    pub places: Vec<V3>,
    pub ups: Vec<V3>,
    pub sizes: Vec<f64>,
    pub frames: Vec<[f64; 9]>,
    pub kinds: Vec<u8>,
    pub tops: Vec<f64>,
    /// Each piece's bend to follow the floor (layout::edge_bend(): a beam's middle lifted, its own z units; 0 for a
    /// post), as many as the pieces or none (none bent)
    pub bends: Vec<f64>,
    pub distance_points: Vec<V3>,
    pub center: (V3, V3, f64),
    /// Where pieces were left out for being too small to see, till when that holds (map units of the world it was built
    /// in)
    pub clear: Option<Clear>,
}

/// The sizes of a cell, in its pieces' own units, whose pieces a host's 32-bit floats hold as they are, each side of a
/// unit in powers of 2 ([`Pieces::held()`])
const HELD: f64 = 48.0;

impl Pieces {
    /// The same pieces in own units that a host's 32-bit floats hold: as they are, or, where a cell is under 2^-48 or
    /// over 2^48 of their units across, in units about a cell across. A level's units are the lattice's steps, some 2^40
    /// of them a cell (a sphere's) or one (a surface's), as its faces' middles have them: by a corner of few faces the
    /// surface draws the lattice in, a cell to nothing beside its step, so deep down there every place and size was 0
    /// as 32-bit floats and every frame was gone (past some 230 halvings right by a corner of three triangles, 24
    /// December 2026).
    pub fn held(mut self) -> Pieces {
        let power = self.center.2.log2().round();
        if !power.is_finite() || power.abs() <= HELD {
            return self;
        }
        let by = |x: &mut f64| *x = ldexp(*x, -power as i64);
        self.places.iter_mut().chain(&mut self.distance_points).flatten().for_each(by);
        self.center.0.iter_mut().chain(&mut self.sizes).chain([&mut self.center.2]).for_each(by);
        self.scale = ldexp(self.scale, power as i64);
        self
    }
}

/// The point of a level's lattice nearest the point below: its face, (I, J) and M (the level's cells across a face,
/// k^level), in a world of so many levels, k x k a level
pub fn lattice_point(mesh: &Mesh, below: &Below, levels: i64, k: i64, level: i64) -> Option<(usize, IBig, IBig, IBig)> {
    if level < 0 {
        return None;
    }
    let m = IBig::from(k).pow(level as usize);
    let (u, v) = cell_place(levels, k, (&below.base.0, &below.base.1), below.d, level)?;
    let (i, j) = nearest_point_exact(mesh.sides(below.face), &u, &v, &m);
    Some((below.face, i, j, m))
}

/// A level-n cell's size at face f's point (I, J) of the world's level (the point below's base, or the anchor), in map
/// units: the geometric mean of the face's Jacobian's columns there; zero or not finite where a face folds flat
pub fn level_cell(chart: &Bilinear, world: &World, f: usize, i: &IBig, j: &IBig) -> f64 {
    let (a, b, _w) = chart.frame(f, i, j, &world.n);
    let norm = |v: V3| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    world.rho * (norm(a) * norm(b)).sqrt()
}

/// Whether a level of M cells across is kept whole: built whole once, it stays as the drone moves
pub fn is_whole(mesh: &Mesh, m: &IBig, global_points: f64) -> bool {
    let m = crate::numbers::int_float(m);
    mesh.len() as f64 * m * m <= global_points
}

/// Where a level's pieces round a lattice point (center: [`lattice_point`]) go on that the walk from it doesn't come to,
/// one at a time ([`Beyond::next`], for [`Mesh::near_from`]): on what else of the mesh is as near in a straight line, at
/// the lattice point nearest center's nearest there. The mesh's other parts: without these the monkey's frames stood on
/// one side of the crease where an eye meets the head (25 December 2026). The far side of a narrow gap, joined to this
/// one only by a way round further than the level reaches, and the other fold of a face bent back on itself: by the
/// smooth monkey's ears a level lacked up to three quarters of its posts and beams (26 December 2026).
pub struct Beyond<'a> {
    mesh: &'a Mesh,
    chart: &'a Chart<'a>,
    search: &'a Search,
    world: &'a World,
    m: &'a IBig,
    radius: f64,
    /// The lattice point's offset from the world's anchor (the world's units), and the level's own unit in the world's
    origin: V3,
    unit: f64,
    /// The faces it doesn't go on to (None: to any)
    in_part: Option<&'a InPart>,
    others: Option<Others<'a>>,
    /// How many of the faces walked were looked at for other folds, and those found
    looked: usize,
    folds: Vec<(usize, (IBig, IBig))>,
    /// The parts with nothing within reach of their own cells
    far: Vec<usize>,
}

impl<'a> Beyond<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        mesh: &'a Mesh,
        chart: &'a Chart<'a>,
        search: &'a Search,
        world: &'a World,
        levels: i64,
        k: i64,
        level: i64,
        center: &'a (usize, IBig, IBig, IBig),
        radius: f64,
        in_part: Option<&'a InPart>,
    ) -> Result<Beyond<'a>, Stop> {
        let (f, i, j, m) = center;
        let origin = world.offset_at(chart, *f, i, j, m)?;
        let unit = (k as f64).powf((levels - level) as f64);
        let (others, looked, folds, far) = (None, 0, Vec::new(), Vec::new());
        Ok(Beyond { mesh, chart, search, world, m, radius, origin, unit, in_part, others, looked, folds, far })
    }

    /// The next point to go on from, by what the walk has come to: none if it has all
    pub fn next(&mut self, walked: &Walked) -> Result<Option<Start>, Stop> {
        let (mesh, chart, world, m) = (self.mesh, self.chart, self.world, self.m);
        let mut others = match self.others.take() {
            Some(others) => others,
            None => {
                let (at, reach) = (self.origin.map(|x| world.rho * x), world.rho * walked.reach * self.unit);
                let others = Others::new(mesh, chart, self.search, world, at, reach)?;
                match self.in_part {
                    Some(faces) => others.but(&faces.out),
                    None => others,
                }
            }
        };
        let found = loop {
            // (one taken in part has been looked at for them from the eye: from here it would be walked again, round the
            // eye as before, and never come to them)
            let in_part = |f: usize| self.in_part.is_some_and(|faces| faces.out[f]);
            for f in walked.faces().skip(self.looked).filter(|&f| !in_part(f)) {
                for uv in others.dips(f, None)? {
                    self.folds.push((f, on_lattice(mesh, f, uv, m)?));
                }
            }
            self.looked = walked.faces().len();
            let (g, (i, j)) = match self.folds.pop() {
                Some((f, (i, j))) if walked.has(f, &i, &j) => continue,
                Some(fold) => fold,
                None => {
                    let far = &self.far;
                    let come = |g| walked.came_to(g) || far.contains(&mesh.part_of(g));
                    let Some(there) = others.next(&come)? else { break None };
                    let (g, i, j) = there.on_level(mesh, world, m)?;
                    (g, (i, j))
                }
            };
            let offset = world.offset_at(chart, g, &i, &j, m)?;
            let place = [0, 1, 2].map(|c| (offset[c] - self.origin[c]) / self.unit);
            // (its lattice point is up to a cell from the nearest)
            let ([cell, _], goes) = mesh.goes(chart, m, &mesh.key(g, &i, &j, m), self.radius, walked, self.in_part)?;
            if place.iter().map(|x| x * x).sum::<f64>().sqrt() <= goes + cell {
                break Some(Start { face: g, point: (i, j), place });
            }
            if !walked.faces().any(|f| mesh.part_of(f) == mesh.part_of(g)) {
                self.far.push(mesh.part_of(g));
            }
        };
        self.others = Some(others);
        Ok(found)
    }
}

/// The point of a level of m cells across nearest a face's point, told by floats
fn on_lattice(mesh: &Mesh, f: usize, uv: [f64; 2], m: &IBig) -> Result<(IBig, IBig), Stop> {
    let [u, v] = uv.map(|x| float_rational(x).map(|x| x * RBig::from(m.clone())));
    let (Some(u), Some(v)) = (u, v) else { return Err(Stop::Bad("a fold with no place".into())) };
    Ok(nearest_point_exact(mesh.sides(f), &u, &v, m))
}

/// Level `level`'s pieces round its lattice point (face, I, J of M across: [`lattice_point`]) out to radius cells
/// (infinite: the whole level), in a world of so many levels, k x k a level; posts if `posts`, beams if `beams`, laid
/// out for the solids. A level kept whole ([`is_whole`]) is given its whole lattice ([`Mesh::whole`], made once) and its
/// points are picked from it, as the add-on's are, every island and every point within reach in a straight line;
/// another's are found by walking the faces from the point, and with a search on whatever else comes as near
/// ([`Beyond`]). With `seen` too, a face whose cells are much smaller than the point's has only the pieces near enough
/// to the eye to see ([`OwnReach`]).
#[allow(clippy::too_many_arguments)]
pub fn build(
    mesh: &Mesh,
    chart: &Chart,
    search: Option<&Search>,
    world: &World,
    levels: i64,
    k: i64,
    level: i64,
    center: &(usize, IBig, IBig, IBig),
    radius: f64,
    solids: &Solids,
    posts: bool,
    beams: bool,
    whole: Option<&Whole>,
    seen: Option<&Seen>,
) -> Result<Pieces, Stop> {
    let walked = search.filter(|_| whole.is_none());
    let (in_part, clear) = match walked.zip(seen.filter(|_| radius.is_finite())) {
        Some((search, seen)) => in_part(mesh, chart, search, world, levels, k, level, center, radius, seen)?.unzip(),
        None => (None, None),
    };
    let in_part = in_part.as_ref();
    let beyond = |search| Beyond::new(mesh, chart, search, world, levels, k, level, center, radius, in_part);
    let mut beyond = walked.map(beyond).transpose()?;
    let more = &mut |walked: &Walked| beyond.as_mut().map_or(Ok(None), |beyond| beyond.next(walked));
    laid(mesh, chart, world, levels, k, level, center, radius, solids, posts, beams, whole, false, in_part, more)
        .map(|(pieces, _)| Pieces { clear, ..pieces })
}

/// Which faces a level's pieces round a lattice point ([`build`]) are taken on only in part or not at all, for the walk
/// from it, and where that's told from and how far off it holds ([`Pieces::clear`]). None where all are taken.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn in_part(
    mesh: &Mesh,
    chart: &Chart,
    search: &Search,
    world: &World,
    levels: i64,
    k: i64,
    level: i64,
    (f, i, j, m): &(usize, IBig, IBig, IBig),
    radius: f64,
    seen: &Seen,
) -> Result<Option<(InPart, Clear)>, Stop> {
    let key = mesh.key(*f, i, j, m);
    let (r_in, r_out) = mesh.reach(chart, m, &key, radius, mesh.cell_at(chart, m, &key)?)?;
    let unit = (k as f64).powf((levels - level) as f64);
    let origin = world.offset_at(chart, *f, i, j, m)?;
    let (at, scale) = (origin.map(|x| world.rho * x), world.rho * unit);
    let around = (at, [r_in, r_out].map(|r| scale * r));
    let Some(mut own) = OwnReach::of(mesh, chart, search, world, (m, scale), around, (seen, false))? else {
        return Ok(None);
    };
    // (the walk begins on one of the point's own faces at least: with the eye far from it, on the one of its longest)
    let at_point: Vec<usize> = mesh.params(&key, m).into_iter().map(|(f, ..)| f).collect();
    if at_point.iter().all(|&f| own.out[f])
        && let Some(&f) =
            at_point.iter().max_by(|&&f, &&g| mesh.longest_cell(f, m)[1].total_cmp(&mesh.longest_cell(g, m)[1]))
    {
        own.out[f] = false;
        own.parts.retain(|(_, there)| there.at.face != f);
    }
    let mut parts = Vec::with_capacity(own.parts.len());
    for (reach, there) in own.parts {
        let (face, i, j) = there.on_level(mesh, world, m)?;
        let offset = world.offset_at(chart, face, &i, &j, m)?;
        let place = [0, 1, 2].map(|c| (offset[c] - origin[c]) / unit);
        parts.push((reach / scale, Start { face, point: (i, j), place }));
    }
    let eye = [0, 1, 2].map(|c| (seen.eye[c] - at[c]) / scale);
    Ok(Some((InPart { of: mesh.part_of(*f), out: own.out, eye, cells: ROOM * seen.cells, parts }, own.clear)))
}

/// The lattice a level's pieces were laid out on ([`build`]): its points (their keys: Near::key()), its inner points'
/// rows in order (the posts', in turn) and the edges' rows (the beams'), for what each piece stands on
pub struct Laid {
    pub near: crate::mesh::Near,
    pub inner: Vec<usize>,
    pub edges: Vec<[usize; 2]>,
    pub posts: usize,
}

impl Laid {
    /// The lattice rows piece row stands on: a post's point then its neighbors, a beam's two ends
    pub fn piece_rows(&self, row: usize) -> Vec<usize> {
        if row < self.posts {
            let r = self.inner[row];
            let width = self.near.width;
            let around =
                self.near.neighbors[r * width..(r + 1) * width].iter().filter(|&&n| n >= 0).map(|&n| n as usize);
            std::iter::once(r).chain(around).collect()
        } else {
            self.edges[row - self.posts].to_vec()
        }
    }
}

/// [`build`], with the lattice it laid the pieces out on; unless it's kept whole gone on with where `more` says
/// ([`Mesh::near_from`])
#[allow(clippy::too_many_arguments)]
pub fn laid(
    mesh: &Mesh,
    chart: &Chart,
    world: &World,
    levels: i64,
    k: i64,
    level: i64,
    center: &(usize, IBig, IBig, IBig),
    radius: f64,
    solids: &Solids,
    posts: bool,
    beams: bool,
    whole: Option<&Whole>,
    other: bool,
    in_part: Option<&InPart>,
    more: &mut dyn FnMut(&Walked) -> Result<Option<Start>, Stop>,
) -> Result<(Pieces, Laid), Stop> {
    let (f, i, j, m) = center;
    let key = mesh.key(*f, i, j, m);
    let reach = if radius.is_finite() { radius } else { WHOLE_RADIUS };
    let near = match whole {
        Some(whole) => whole.near(mesh, chart, m, &key, reach)?,
        None => mesh.near_from(chart, m, &key, reach, other, in_part, more)?,
    };
    let inner: Vec<usize> = near.inner.iter().enumerate().filter(|(_, inside)| **inside).map(|(r, _)| r).collect();
    let edges: Vec<[usize; 2]> = near.edges.iter().map(|e| [e[0].max(0) as usize, e[1].max(0) as usize]).collect();
    let slopes = posts.then_some(&near.slopes[..]);
    let laid = lay_out(
        &near.places,
        &near.normals,
        &inner,
        &near.neighbors,
        near.width,
        &edges,
        near.center_row,
        slopes,
        solids,
    )
    .map_err(|BadLayout(why)| Stop::Bad(why))?;
    let mut out = Pieces {
        level,
        radius,
        origin: world.offset_at(chart, *f, i, j, m)?.map(|x| world.rho * x),
        scale: world.rho * (k as f64).powf((levels - level) as f64),
        places: Vec::new(),
        ups: Vec::new(),
        sizes: Vec::new(),
        frames: Vec::new(),
        kinds: Vec::new(),
        tops: Vec::new(),
        bends: Vec::new(),
        distance_points: Vec::new(),
        center: (near.places[inner[laid.middle]], near.normals[inner[laid.middle]], laid.sizes[laid.middle]),
        clear: None,
    };
    if posts {
        for (n, &r) in inner.iter().enumerate() {
            out.places.push(laid.places[n]);
            out.ups.push(near.normals[r]);
            out.sizes.push(laid.sizes[n]);
            out.frames.push(laid.frames[n]);
            out.kinds.push(0);
            out.tops.push(solids.vertex_top);
            out.bends.push(0.0);
            out.distance_points.push(near.places[r]);
        }
    }
    if beams {
        for (n, e) in edges.iter().enumerate() {
            let (a, b) = (near.places[e[0]], near.places[e[1]]);
            out.places.push(laid.edge_places[n]);
            out.ups.push(laid.edge_ups[n]);
            out.sizes.push(laid.edge_lengths[n]);
            out.frames.push(laid.edge_frames[n]);
            out.kinds.push(1);
            out.tops.push(laid.edge_tops[n]);
            // (only where the floor curves between lattice points: a smooth chart's; a flat-faced mesh's floor is
            // flat between its creases, and a post on a crease has the two faces' normals' mean, which bent beams
            // where nothing bows)
            out.bends.push(if chart.flat() { 0.0 } else { laid.edge_bends[n] });
            out.distance_points.push([0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1]), 0.5 * (a[2] + b[2])]);
        }
    }
    let laid =
        Laid { near, inner, edges, posts: if posts { out.kinds.iter().filter(|&&k| k == 0).count() } else { 0 } };
    Ok((out, laid))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A post and a beam of a level a cell of whose is `cell` own units across, a unit `scale` of the map's
    fn pieces(cell: f64, scale: f64) -> Pieces {
        let turned = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        Pieces {
            level: 900,
            radius: 9.8,
            origin: [0.5, -2.0, 0.25],
            scale,
            places: vec![[0.0; 3], [0.75 * cell, -1.5 * cell, 0.125 * cell]],
            ups: vec![[0.0, 0.0, 1.0]; 2],
            sizes: vec![0.3 * cell, 0.2 * cell],
            frames: vec![turned; 2],
            kinds: vec![0, 1],
            tops: vec![1.1, 0.9],
            bends: vec![0.0, 0.01],
            distance_points: vec![[0.1 * cell, 0.0, 0.0], [0.5 * cell, -cell, 0.0]],
            center: ([0.25 * cell, 0.0, 0.0], [0.0, 0.0, 1.0], cell),
            clear: None,
        }
    }

    #[test]
    fn a_level_drawn_in_by_a_corner_is_held_by_32_bit_floats_in_the_same_place() {
        // (a cell in its level's units: a surface's, a sphere's, right by a corner of three triangles 230 and 900
        // halvings down, and one by a corner of many faces, whose cells grow)
        for (cell, same) in [(1.0, true), (2f64.powi(41), true), (1e-60, false), (1e-250, false), (1e40, false)] {
            let made = pieces(cell, 3.0 / cell);
            let held = made.clone().held();
            assert_eq!(same, held.sizes == made.sizes && held.scale == made.scale, "a cell of {cell} units");
            for (a, b) in [(held.sizes[1], made.sizes[1]), (held.places[1][0], made.places[1][0])] {
                assert!((a as f32).is_normal() && ((a as f32).powi(2)).is_normal(), "a cell of {cell} units: {a}");
                assert!((a * held.scale / (b * made.scale) - 1.0).abs() < 1e-12, "a cell of {cell} units has moved");
            }
            for k in 0..3 {
                for (a, b) in [
                    (held.distance_points[1][k], made.distance_points[1][k]),
                    (held.center.0[k], made.center.0[k]),
                    (held.places[1][k], made.places[1][k]),
                    ([held.center.2, held.sizes[0], 0.0][k], [made.center.2, made.sizes[0], 0.0][k]),
                ] {
                    let (a, b) = (a * held.scale, b * made.scale);
                    assert!((a - b).abs() <= 1e-12 * b.abs(), "a cell of {cell} units: {a} for {b}");
                }
            }
            assert_eq!((held.ups, held.tops, held.bends), (made.ups, made.tops, made.bends));
        }
    }
}
