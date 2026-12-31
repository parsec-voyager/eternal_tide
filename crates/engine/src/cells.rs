//! A square or triangle map's cells near a point, at one of its levels (the add-on's surface_cells.tiles()): face by
//! face from the one below the point, each face's root (the level's lattice point nearest where the walk came in)
//! placed exactly from the world's anchor, the grid of its cells within reach (the mesh's face grid), then on to the
//! faces across the sides its kept cells reach. A cells floor build's own walk, its last big piece in Python (some
//! three tenths of it).

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use dashu::integer::IBig;

use crate::bars;
use crate::below::{Others, Search, World, how_far};
use crate::chart::{Chart, V3};
use crate::folds::{Folds, is_in};
use crate::mesh::Mesh;
use crate::numbers::{divided, quotient, rest_inside};
use crate::own_reach::{Clear, OwnReach, Seen};
use crate::smooth::Stop;
use crate::tiling::split_near_flat;

/// A cell's kind: a quad face's square cell, or a triangle face's cell pointing out (its corner 0 the square cell's)
/// or back (its corner 0 the square cell's (I + 1, J))
pub const SQUARE: i8 = 0;
pub const UP: i8 = 1;
pub const DOWN: i8 = 2;

/// A face the walk went through: its root (I, J) of the level, and the root's place (map units from the anchor's
/// point, not from the walk's center)
#[derive(Debug, Clone)]
pub struct Root {
    pub face: usize,
    pub i: IBig,
    pub j: IBig,
    pub place: V3,
}

/// The cells found: each one's face, kind and offsets from its face's root (I, J steps), in the walk's order (face by
/// face as it went, a face's cells as its grid has them), and every face's root in the order the walk went through them
#[derive(Debug, Clone, Default)]
pub struct Cells {
    pub face: Vec<i64>,
    pub kind: Vec<i8>,
    pub coef: Vec<[i64; 2]>,
    pub roots: Vec<Root>,
    /// Where cells were left out for being too small where they are, or there was no room for them ([`Cells::short`]),
    /// till when that holds
    pub clear: Option<Clear>,
    /// Where there were more cells within the window than a level may have ([`MOST_CELLS`]), how far off its middle the
    /// nearest left out is about (map units)
    pub short: Option<f64>,
}

fn norm(x: V3) -> f64 {
    (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt()
}

fn whole(x: i64) -> IBig {
    IBig::from(x)
}

impl Cells {
    /// Of the cells from this one on only those that `stay` (all of one face)
    fn only(&mut self, first: usize, stay: impl Fn(usize) -> bool) {
        let mut to = first;
        for from in first..self.face.len() {
            if stay(from) {
                (self.kind[to], self.coef[to]) = (self.kind[from], self.coef[from]);
                to += 1;
            }
        }
        self.face.truncate(to);
        self.kind.truncate(to);
        self.coef.truncate(to);
    }
}

/// What the walk is asked: the level (m cells across a face of the mesh; scale map units its own unit), the point it's
/// round (center, map units from the anchor's point) and how far (window, map units), the most steps a face's grid may
/// reach (cap), and where it starts: the face below the center and the point of the level nearest it there. `others`:
/// what else of the mesh is within reach is walked on from the point of it nearest the center ([`Others`]), or not.
/// `seen`: where it's seen from, so a face whose cells are much smaller has only those near enough to see
/// ([`OwnReach`]; only with `others`), or None: each face has all of its cells within the window
pub struct Ask<'a> {
    pub m: &'a IBig,
    pub scale: f64,
    pub center: V3,
    pub window: f64,
    pub cap: i64,
    pub start: (usize, IBig, IBig),
    pub others: Option<&'a Search>,
    pub seen: Option<Seen>,
}

/// A level is of so many cells at most, or half as many again as the mesh has faces: past that the walk ends where it is,
/// the drone's own face and those round it gone through, the last of them only in part, its nearest cells. A level by the
/// drone is some hundreds to thousands. 100,000 are some 300 MB of bars, and more is what a mesh of faces of unlike sizes
/// came to before each had its own reach ([`OwnReach`]): 13 GB for a floor in Blender. (The game has had a ceiling on its
/// pieces all along.)
pub const MOST_CELLS: usize = 100_000;
/// A cell far longer than the window is wide ([`bars::LONG`]) may be out of reach though its middle is no further than
/// its radius past it. Where a face has more of them than this, they're looked at closer ([`out_of_reach`])
const FEW_LONG: usize = 32;
/// ... cut so many times at most (each time to a quarter of their width or so)
const MOST_CUTS: usize = 64;

/// Which of a face's cells, each a row and its corners (from the window's middle, and their steps along I and J), have
/// no part within reach of the window: each cut to a box round it a quarter as wide as itself and what's left put back
/// on the surface, again and again till few are left, as a bar far wider than the view is (`cut_to_box()` in bars.rs)
/// but all of them at once. By an open edge's corner of many faces, where steps grow off the edge alone, cells are as
/// thin as anywhere and thousands of times as long (30,000 by one of seven triangles 60 halvings down): by their middles
/// two thousand a level were within reach, and each of their bars was placed exactly and cut to nothing by itself.
fn out_of_reach(
    mut cells: Vec<(usize, Vec<[f64; 5]>)>,
    window: f64,
    place: impl Fn(&[[f64; 5]]) -> Result<Vec<V3>, Stop>,
) -> Result<BTreeSet<usize>, Stop> {
    let mut gone = BTreeSet::new();
    let mut spare = Vec::new();
    for _ in 0..MOST_CUTS {
        if cells.len() <= FEW_LONG {
            break;
        }
        // How far the surface stands off each, flat between its corners: at its sides' middles and its own
        let mean = |points: &[[f64; 5]]| -> [f64; 5] {
            std::array::from_fn(|x| points.iter().map(|p| p[x]).sum::<f64>() / points.len() as f64)
        };
        let middles: Vec<[f64; 5]> = cells
            .iter()
            .flat_map(|(_, c)| (0..c.len()).map(|k| mean(&[c[k], c[(k + 1) % c.len()]])).chain([mean(c)]))
            .collect();
        let mut off =
            place(&middles)?.into_iter().zip(&middles).map(|(p, q)| norm([p[0] - q[0], p[1] - q[1], p[2] - q[2]]));
        cells.retain_mut(|(row, c)| {
            let bulge = off.by_ref().take(c.len() + 1).fold(0.0, f64::max);
            let (mut wide, mut near) = (0.0f64, true);
            for x in 0..3 {
                let (lo, hi) =
                    c.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p[x]), hi.max(p[x])));
                wide = wide.max(hi - lo);
                near &= lo <= window + 2.0 * bulge && hi >= -window - 2.0 * bulge;
            }
            if near && (wide <= bars::BOX_WIDE * window || bulge > bars::ROUND * wide) {
                return false;
            }
            if near {
                bars::clip_to_box(c, window.max(wide / bars::BOX_WIDE) + 2.0 * bulge, &mut spare);
            }
            let left = near && c.len() >= 3;
            if !left {
                gone.insert(*row);
            }
            left
        });
        // What's left of them, on the surface
        let corners: Vec<[f64; 5]> = cells.iter().flat_map(|(_, c)| c.iter().copied()).collect();
        for (p, on) in cells.iter_mut().flat_map(|(_, c)| c).zip(place(&corners)?) {
            p[..3].copy_from_slice(&on);
        }
    }
    Ok(gone)
}

/// The level's cells within the window of the center (the add-on's surface_cells.tiles()): their middles no further
/// than their radius past it.
pub fn cells(mesh: &Mesh, chart: &Chart, world: &World, ask: &Ask) -> Result<Cells, Stop> {
    if chart.len() != mesh.len() {
        return Err(Stop::Bad(format!("a chart of {} faces for a mesh of {}", chart.len(), mesh.len())));
    }
    let m = ask.m;
    if *m <= IBig::ZERO {
        return Err(Stop::Bad("a level of no cells".into()));
    }
    let mut out = Cells::default();
    let mut done = vec![false; mesh.len()];
    let mut queue: VecDeque<(usize, IBig, IBig)> = VecDeque::from([ask.start.clone()]);
    let own = match (&ask.seen, ask.others) {
        (Some(seen), Some(search)) => {
            OwnReach::of(mesh, chart, search, world, (m, ask.scale), (ask.center, [ask.window; 2]), (seen, true))?
        }
        _ => None,
    };
    let eye = ask.seen.map_or(ask.center, |seen| seen.eye);
    out.clear = own.as_ref().map(|own| own.clear);
    let left_out = |f: usize| own.as_ref().is_some_and(|own| own.out[f]);
    let mut parts = own.iter().flat_map(|own| &own.parts);
    let others = ask.others.map(|search| Others::new(mesh, chart, search, world, ask.center, ask.window));
    let mut others = others.transpose()?.map(|others| match &own {
        Some(own) => others.but(&own.out),
        None => others,
    });
    let most = MOST_CELLS.max(mesh.len() + mesh.len() / 2);
    let mut short = f64::INFINITY;
    let mut folds = Folds::default();
    let from_middle = |p: V3, center: V3| norm([0, 1, 2].map(|c| p[c] + center[c] - ask.center[c]));
    while out.face.len() < most {
        // The next face to go through, from where, and how far off cells are kept: within the window of the center, or
        // of one taken in part within its own reach of the eye
        let mut next = queue.pop_front().filter(|&(f, ..)| !left_out(f));
        if next.is_none() && queue.is_empty() {
            let there = others.as_mut().map(|others| others.next(&|f| done[f])).transpose()?.flatten();
            next = there.map(|there| there.on_level(mesh, world, m)).transpose()?;
        }
        // (another fold of a face gone through: after the faces themselves, each from its own nearest point)
        let mut again = false;
        if next.is_none() && queue.is_empty() {
            next = folds.next();
            again = next.is_some();
        }
        let (mut center, mut window) = (ask.center, ask.window);
        if next.is_none() && queue.is_empty() {
            let Some((reach, there)) = parts.next() else { break };
            let (f, i, j) = there.on_level(mesh, world, m)?;
            again = done.get(f) == Some(&true) && !folds.holds(f, &i, &j);
            next = Some((f, i, j));
            (center, window) = (eye, *reach);
        }
        let Some((f, ir, jr)) = next else { continue };
        if f >= mesh.len() {
            return Err(Stop::Bad(format!("face {f} of {}", mesh.len())));
        }
        if done[f] && !again {
            continue;
        }
        done[f] = true;
        let k = mesh.sides(f);
        let units = world.offset_at(chart, f, &ir, &jr, m)?;
        let place = [world.rho * units[0], world.rho * units[1], world.rho * units[2]];
        // (a face has one root, what its other folds' cells are told from too)
        let shift = match out.roots.iter().find(|root| again && root.face == f) {
            Some(root) => match [&ir - &root.i, &jr - &root.j].map(|x| i64::try_from(x).ok()) {
                [Some(i), Some(j)] => [i, j],
                _ => continue,
            },
            None => {
                out.roots.push(Root { face: f, i: ir.clone(), j: jr.clone(), place });
                [0; 2]
            }
        };
        let reference = [place[0] - center[0], place[1] - center[1], place[2] - center[2]];
        if !reference.iter().all(|x| x.is_finite()) {
            continue;
        }
        let grid = mesh.face_grid(chart, f, &ir, &jr, m, reference, window, ask.cap, ask.scale)?;
        if let Some(off) = grid.short {
            short = short.min((off - from_middle([0.0; 3], center)).max(0.0));
        }
        let before = if again { folds.before(f, &ir, &jr) } else { Vec::new() };
        // (one taken in part has its folds told already)
        folds.walked(mesh, others.as_ref().filter(|_| !again && !left_out(f)), (f, &ir, &jr), m, &grid)?;
        let (rows, width) = (grid.rows(), grid.width());
        if rows < 2 || width < 2 {
            continue;
        }
        let (di0, dj0) = (grid.di.0, grid.dj.0);
        let place_at = |x: usize, y: usize| grid.places[x * width + y];
        let offset_at = |x: usize, y: usize| [di0 + x as i64, dj0 + y as i64];
        // The face's cells as its grid has them: a quad's row by row; a triangle's pointing out, then pointing back
        // (each corner's grid point, in the cell's order)
        let mut found: Vec<(i8, [usize; 4], usize)> = Vec::new();
        if k == 4 {
            for x in 0..rows - 1 {
                for y in 0..width - 1 {
                    found.push((
                        SQUARE,
                        [x * width + y, (x + 1) * width + y, (x + 1) * width + y + 1, x * width + y + 1],
                        4,
                    ));
                }
            }
        } else {
            let total = |x: usize, y: usize| (di0 + x as i64 + dj0 + y as i64) as f64;
            for x in 0..rows - 1 {
                for y in 0..width - 1 {
                    if total(x, y) + 1.0 <= grid.rem {
                        found.push((UP, [x * width + y, (x + 1) * width + y, x * width + y + 1, 0], 3));
                    }
                }
            }
            for x in 0..rows - 1 {
                for y in 0..width - 1 {
                    if total(x, y) + 2.0 <= grid.rem {
                        found.push((DOWN, [(x + 1) * width + y, (x + 1) * width + y + 1, x * width + y + 1, 0], 3));
                    }
                }
            }
        }
        // Kept: those whose middle is no further than their radius past the window (a NaN place keeps nothing)
        let mut kept: Vec<[i64; 2]> = Vec::new();
        let (first_kept, mut long) = (out.face.len(), Vec::new());
        // (how far off each kept is)
        let mut offs: Vec<f64> = Vec::new();
        for &(kind, corners, count) in &found {
            // The cell's own place: its square cell's corner (a back-pointing one's corner 0 is (I + 1, J))
            let first = offset_at(corners[0] / width, corners[0] % width);
            let cell = if kind == DOWN { [first[0] - 1, first[1]] } else { first };
            if before.iter().any(|lines| is_in(cell, lines)) {
                continue;
            }
            let points = &corners.map(|q| place_at(q / width, q % width))[..count];
            let mut middle = [0.0; 3];
            for p in points {
                for c in 0..3 {
                    middle[c] += p[c];
                }
            }
            let middle = middle.map(|x| x / count as f64);
            let radius = points
                .iter()
                .map(|p| norm([p[0] - middle[0], p[1] - middle[1], p[2] - middle[2]]))
                .fold(f64::NEG_INFINITY, |a, b| if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) });
            // (Not "> window": a NaN distance keeps nothing, as numpy's comparison does)
            #[allow(clippy::neg_cmp_op_on_partial_ord)]
            if !(norm(middle) - radius <= window) {
                continue;
            }
            // (on a face taken in part, that's round the eye: within the window too, and by the cell's own size)
            if let (true, Some(seen), Some(clear)) = (left_out(f), &ask.seen, &mut out.clear) {
                let side = |c: usize| {
                    let (p, q) = (points[c], points[(c + 1) % count]);
                    norm([p[0] - q[0], p[1] - q[1], p[2] - q[2]])
                };
                let cell = (0..count).map(side).fold(0.0, f64::max);
                let off = |from: V3| norm([0, 1, 2].map(|c| middle[c] + center[c] - from[c])) - radius;
                let (round, off) = (off(ask.center), [off(eye), off(seen.foot)]);
                if round > ask.window {
                    continue;
                }
                if seen.past(cell, off) {
                    clear.told(seen, cell, off);
                    continue;
                }
            }
            if radius > bars::LONG * window {
                let part = (0..count).map(|c| (points[c], offset_at(corners[c] / width, corners[c] % width)));
                long.push((out.face.len(), part.map(|(p, o)| [p[0], p[1], p[2], o[0] as f64, o[1] as f64]).collect()));
            }
            out.face.push(f as i64);
            out.kind.push(kind);
            out.coef.push([cell[0] + shift[0], cell[1] + shift[1]]);
            offs.push((from_middle(middle, center) - radius).max(0.0));
            for &q in &corners[..count] {
                kept.push(offset_at(q / width, q % width));
            }
        }
        if kept.is_empty() {
            continue;
        }
        // (the faces past this one are walked on to from all of those: what's left out here is only not built)
        if long.len() > FEW_LONG {
            let place = |at: &[[f64; 5]]| -> Result<Vec<V3>, Stop> {
                let [gi, gj] = [3, 4].map(|w| at.iter().map(|p| p[w]).collect::<Vec<f64>>());
                let offsets = Mesh::grid_offsets(chart, f, &ir, &jr, m, &gi, &gj)?;
                Ok(offsets.iter().map(|o| [0, 1, 2].map(|c| reference[c] + ask.scale * o[c])).collect())
            };
            let gone = out_of_reach(long, window, place)?;
            out.only(first_kept, |row| !gone.contains(&row));
            let mut row = first_kept..;
            offs.retain(|_| row.next().is_some_and(|row| !gone.contains(&row)));
        }
        // No more of them than there's room for, the nearest
        let room = most - first_kept;
        if offs.len() > room {
            let mut by_off: Vec<usize> = (0..offs.len()).collect();
            let (_, &mut first, _) = by_off.select_nth_unstable_by(room, |&a, &b| offs[a].total_cmp(&offs[b]));
            short = short.min(offs[first]);
            let mut has = vec![false; offs.len()];
            by_off[..room].iter().for_each(|&row| has[row] = true);
            out.only(first_kept, |row| has[row - first_kept]);
            break;
        }
        if left_out(f) {
            continue;
        }
        // The faces across the sides its kept cells reach (their corners on that side): a side as which offset (None:
        // I + J, a triangle's long side) and where it is along that
        let sides: Vec<(Option<usize>, IBig)> = if k == 4 {
            vec![(Some(1), -jr.clone()), (Some(0), m - &ir), (Some(1), m - &jr), (Some(0), -ir.clone())]
        } else {
            vec![(Some(1), -jr.clone()), (None, m - &ir - &jr), (Some(0), -ir.clone())]
        };
        for (s, (axis, at)) in sides.into_iter().enumerate() {
            // (I + J goes up by as many as both ways' steps together: counted as one way's, a long side the window came
            // over with the last of its cells was taken for out of reach, and the face past it had none)
            let ways = if axis.is_none() { 2 } else { 1 };
            let reach = whole(ways * grid.steps[0].max(grid.steps[1])) + IBig::ONE;
            let beyond = if at < IBig::ZERO { -at.clone() } else { at.clone() };
            if beyond > reach {
                continue;
            }
            let Some(g) = mesh.across(f, s) else { continue };
            if done[g] || left_out(g) {
                continue;
            }
            let at = i64::try_from(&at).map_err(|_| Stop::Bad("a side past int64 within reach".into()))?;
            let along = |o: &[i64; 2]| match axis {
                None => o[0] + o[1],
                Some(a) => o[a],
            };
            let Some(o) = kept.iter().find(|o| along(o) == at) else { continue };
            let (i, j) = (&ir + whole(o[0]), &jr + whole(o[1]));
            if let Some((ig, jg)) = mesh.param_in(&mesh.key(f, &i, &j, m), m, g) {
                queue.push_back((g, ig, jg));
            }
        }
    }
    if out.face.len() >= most {
        // (and the faces it didn't come to)
        let parts: Vec<usize> = parts.map(|(_, there)| there.at.face).collect();
        let bare = |f: usize| !done[f] && (!left_out(f) || parts.contains(&f));
        let near = |search| how_far(mesh, chart, search, world, ask.center, ask.window, &bare);
        let off = match ask.others {
            Some(search) => near(search)?,
            None if (0..mesh.len()).any(bare) => 0.0,
            None => ask.window,
        };
        if off < ask.window {
            short = short.min(off);
        }
        while let Some((f, i, j)) = folds.next() {
            let place = world.offset_at(chart, f, &i, &j, m)?.map(|x| world.rho * x);
            short = short.min(from_middle(place, [0.0; 3]));
        }
    }
    if short < f64::INFINITY {
        let (f, i, j) = &ask.start;
        let cell = ask.scale * mesh.cell_at(chart, m, &mesh.key(*f, i, j, m))?;
        out.short = Some(short);
        out.clear = Some(Clear::ends_short(out.clear, ask.center, short, cell));
    }
    Ok(out)
}

/// What a cells floor build is asked beyond its walk ([`Ask`], whose window is the build's reach, a coarse one's times
/// its box's corner): whether it's coarse, and how far from their root a coarse build's cells may be before their face
/// is re-rooted; each face's least and most stretch and its bend (the mesh's, a face each: the cells' faces' sigma,
/// sigma_hi and the chart's bend norms); the rule's tables, the level, the motif's bars, the view and measures as
/// [`bars::level_bars`] takes them; and where bars too big for their distance are cut near (the camera, else the point
/// below), the cut's tile (map units) and ratio ([`split_near_flat`]).
pub struct FloorAsk<'a> {
    pub coarse: bool,
    pub coarse_coef: i64,
    pub sigma: &'a [f64],
    pub sigma_hi: &'a [f64],
    pub twist: &'a [f64],
    pub tables: &'a bars::Tables<'a>,
    pub level: &'a bars::Level,
    pub outlined: &'a [bars::Bars<'a>],
    pub cores: Option<&'a [bars::Bars<'a>]>,
    pub view: &'a bars::View,
    pub measures: &'a bars::Measures,
    pub split_middle: V3,
    pub split_tile: f64,
    pub split_ratio: f64,
}

/// A cells floor build: its bars' corners from the view's center (map units, float32), how many each has and their
/// codes; the lift, whether any bar was cut into pieces and the code of a bar holding the view ([`bars::Plain`]'s);
/// whether any of its cells is on a face that bends; the cells [`bars::level_bars`] left (for the host to build the
/// level its own way: none, as it is); and where cells were left out, till when that holds ([`Cells::clear`]).
pub struct Floor {
    pub corners: Vec<f32>,
    pub sizes: Vec<i64>,
    pub codes: Vec<i8>,
    pub lift: f64,
    pub split: bool,
    pub cover: Option<i8>,
    pub bends: bool,
    pub left: Vec<usize>,
    pub clear: Option<Clear>,
}

/// A cells floor level built, all in one: its cells walked ([`cells`]), a coarse build's faces whose cells are
/// coarse_coef steps or more from their root re-rooted at their cell nearest their cells' mean (Level.reroot(): placed
/// exactly again), each cell's face's root's place and (u, v) gathered, its bars ([`bars::level_bars`]), and those too
/// big for their distance cut near the camera ([`split_near_flat`]).
pub fn floor(mesh: &Mesh, chart: &Chart, world: &World, ask: &Ask, floor: &FloorAsk) -> Result<Floor, Stop> {
    let faces = mesh.len();
    if floor.sigma.len() != faces || floor.sigma_hi.len() != faces || floor.twist.len() != faces {
        return Err(Stop::Bad(format!("a face's stretch and bend for each of the mesh's {faces} faces")));
    }
    let found = cells(mesh, chart, world, ask)?;
    let n = found.face.len();
    let mut coef = found.coef;
    // Each face's root as the walk placed it, those of faces with cells, in the walk's order
    let with_cells: BTreeSet<i64> = found.face.iter().copied().collect();
    let mut roots: Vec<Root> =
        found.roots.into_iter().filter(|root| with_cells.contains(&(root.face as i64))).collect();
    let far = |c: &[i64; 2]| c[0].abs().max(c[1].abs());
    if floor.coarse && coef.iter().map(far).max().is_some_and(|most| most > floor.coarse_coef) {
        for root in roots.iter_mut() {
            let rows: Vec<usize> = (0..n).filter(|&t| found.face[t] == root.face as i64).collect();
            if rows.iter().map(|&t| far(&coef[t])).max().is_none_or(|most| most < floor.coarse_coef) {
                continue;
            }
            // The cell nearest its cells' mean, the first of the nearest (their places are whole numbers: summed in
            // any order, the same)
            let (mut x, mut y) = (0.0f64, 0.0f64);
            for &t in &rows {
                (x, y) = (x + coef[t][0] as f64, y + coef[t][1] as f64);
            }
            let (mx, my) = (x / rows.len() as f64, y / rows.len() as f64);
            let (mut middle, mut nearest) = (rows[0], f64::INFINITY);
            for &t in &rows {
                let (dx, dy) = (coef[t][0] as f64 - mx, coef[t][1] as f64 - my);
                let distance = (dx * dx + dy * dy).sqrt();
                if distance < nearest {
                    (middle, nearest) = (t, distance);
                }
            }
            let shift = coef[middle];
            root.i += IBig::from(shift[0]);
            root.j += IBig::from(shift[1]);
            for &t in &rows {
                coef[t] = [coef[t][0] - shift[0], coef[t][1] - shift[1]];
            }
            let units = world.offset_at(chart, root.face, &root.i, &root.j, ask.m)?;
            root.place = [world.rho * units[0], world.rho * units[1], world.rho * units[2]];
        }
    }
    // Each cell's face's root: its place and (u, v), exactly I / m and J / m rounded once
    // (and what each is past those floats: [`crate::smooth::Smooth::step`]'s)
    let mut placed = vec![None; faces];
    for root in &roots {
        let (u, past_u) = divided(&root.i, ask.m);
        let (v, past_v) = divided(&root.j, ask.m);
        let mut past = [past_u, past_v];
        if mesh.sides(root.face) == 3 {
            past = rest_inside([u, v], past, quotient(&(ask.m - &root.i - &root.j), ask.m));
        }
        placed[root.face] = Some((root.place, [u, v], past));
    }
    let (mut place, mut ur, mut vr) = (Vec::with_capacity(3 * n), Vec::with_capacity(n), Vec::with_capacity(n));
    let mut rest = Vec::with_capacity(n);
    let (mut sigma, mut sigma_hi, mut twist) = (Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n));
    for &f in &found.face {
        let f = f as usize;
        let (p, [u, v], past) =
            placed[f].ok_or_else(|| Stop::Bad(format!("cells on face {f}, which the walk gave no root")))?;
        place.extend_from_slice(&p);
        ur.push(u);
        vr.push(v);
        rest.push(past);
        sigma.push(floor.sigma[f]);
        sigma_hi.push(floor.sigma_hi[f]);
        twist.push(floor.twist[f]);
    }
    let kind: Vec<i64> = found.kind.iter().map(|&k| k as i64).collect();
    let rel: Vec<f64> = coef.iter().flat_map(|c| [c[0] as f64, c[1] as f64]).collect();
    let (rot, mirror, ev_x, ev_y) = (vec![0i64; n], vec![0u8; n], vec![0.0; n], vec![1.0; n]);
    let ends = |f: i64| {
        let root = roots.iter().find(|root| root.face as i64 == f);
        let root = root.ok_or_else(|| Stop::Bad(format!("cells on face {f}, which the walk gave no root")))?;
        Ok([&root.i, &root.j].map(|way| [quotient(way, ask.m), quotient(&(ask.m - way), ask.m)]))
    };
    let small = quotient(&IBig::ONE, ask.m);
    let of = (found.face.as_slice(), kind.as_slice(), rel.as_slice());
    let uneven = grown(mesh, floor.tables, small, of, (&ev_x, &ev_y), &ends, [&mut sigma, &mut sigma_hi])?;
    let tiles = bars::Tiles {
        face: &found.face,
        kind: &kind,
        rot: &rot,
        mirror: &mirror,
        rel: &rel,
        place: &place,
        ur: &ur,
        vr: &vr,
        rest: &rest,
        ev_x: &ev_x,
        ev_y: &ev_y,
        sigma: &sigma,
        sigma_hi: &sigma_hi,
        twist: &twist,
        uneven: &uneven,
        sides: None,
    };
    let ask = BarsAsk {
        tables: floor.tables,
        level: floor.level,
        outlined: floor.outlined,
        cores: floor.cores,
        view: floor.view,
        measures: floor.measures,
        split_middle: floor.split_middle,
        split_tile: floor.split_tile,
        split_ratio: floor.split_ratio,
    };
    Ok(Floor { clear: found.clear, ..bars_floor(chart, &tiles, &ask)? })
}

/// How far a level's tiles reach at most, by how the surface stretches where each is ([`Mesh::growth`]), put in their
/// faces' stretches (`sigma`) in place; and which of them are by an uneven corner ([`Mesh::uneven`]). Taken for as stretched as its face is at its
/// most, a tile by a corner of three faces was thousands of times its size, so near that all of them were drawn as if
/// under the drone: in millions of pieces, tens of seconds and gigabytes a build. `small` is a level unit in the faces'
/// parameters, and `root` a face's root's way from either end of each of its two ways (u and 1 - u, v and 1 - v).
/// Nothing but on a subdivision's surface (no tile told of).
pub(crate) fn grown(
    mesh: &Mesh,
    tables: &bars::Tables,
    small: f64,
    (face, kind, rel): (&[i64], &[i64], &[f64]),
    (ev_x, ev_y): (&[f64], &[f64]),
    root: &dyn Fn(i64) -> Result<[[f64; 2]; 2], Stop>,
    sigma: [&mut [f64]; 2],
) -> Result<Vec<bool>, Stop> {
    if !mesh.is_subdivided() {
        return Ok(Vec::new());
    }
    let mut roots = BTreeMap::new();
    for f in face.iter().copied().collect::<BTreeSet<_>>() {
        roots.insert(f, root(f)?);
    }
    let [sigma, sigma_hi] = sigma;
    let mut uneven = Vec::with_capacity(face.len());
    for t in 0..face.len() {
        let [u, v] = roots[&face[t]];
        let dv = rel[2 * t + 1] / ev_y[t];
        let du = rel[2 * t] - dv * ev_x[t];
        let at = [[u[0] + small * du, u[1] - small * du], [v[0] + small * dv, v[1] - small * dv]];
        // (from the tile's own first point, all of it)
        let k = kind[t] as usize;
        let reach = small * (tables.middles[2 * k].hypot(tables.middles[2 * k + 1]) + tables.radii[k]);
        let by = mesh.growth(face[t] as usize, at, 0.0, reach);
        sigma[t] *= by;
        sigma_hi[t] *= by;
        uneven.push(mesh.uneven(face[t] as usize, at, reach));
    }
    Ok(uneven)
}

/// What a floor build's bars are made with once its tiles are found: [`bars::level_bars`]'s tables, level, motif bars,
/// view and measures, and where bars too big for their distance are cut near (the middle, map units, the cut's tile
/// and ratio: [`split_near_flat`]). The one tail of a cells map's floor build and of a substitution map's
/// ([`crate::sub_floor`]).
pub struct BarsAsk<'a> {
    pub tables: &'a bars::Tables<'a>,
    pub level: &'a bars::Level,
    pub outlined: &'a [bars::Bars<'a>],
    pub cores: Option<&'a [bars::Bars<'a>]>,
    pub view: &'a bars::View,
    pub measures: &'a bars::Measures,
    pub split_middle: V3,
    pub split_tile: f64,
    pub split_ratio: f64,
}

/// A floor build's tiles drawn: their bars ([`bars::level_bars`]), those too big for their distance cut near the camera
/// ([`split_near_flat`]), and the corners as float32 from the view's center, which is the precision a host draws at.
pub fn bars_floor(chart: &Chart, tiles: &bars::Tiles, ask: &BarsAsk) -> Result<Floor, Stop> {
    let plain = bars::level_bars(chart, tiles, ask.tables, ask.level, ask.outlined, ask.cores, ask.view, ask.measures)?;
    let bends = tiles.twist.iter().any(|&b| b != 0.0);
    let (corners, sizes, codes) = if plain.sizes.is_empty() {
        (plain.corners, plain.sizes, plain.codes)
    } else {
        let (corners, sizes, rows) =
            split_near_flat(plain.corners, plain.sizes, 3, ask.split_middle, ask.split_tile, ask.split_ratio)
                .map_err(|error| Stop::Bad(error.0))?;
        let codes = rows.iter().map(|&r| plain.codes[r as usize]).collect();
        (corners, sizes, codes)
    };
    let c = ask.view.center;
    let mut from_center = Vec::with_capacity(corners.len());
    for p in corners.chunks_exact(3) {
        from_center.extend_from_slice(&[(p[0] - c[0]) as f32, (p[1] - c[1]) as f32, (p[2] - c[2]) as f32]);
    }
    Ok(Floor {
        corners: from_center,
        sizes,
        codes,
        lift: plain.lift,
        split: plain.split,
        cover: plain.cover,
        bends,
        left: plain.left,
        clear: None,
    })
}
