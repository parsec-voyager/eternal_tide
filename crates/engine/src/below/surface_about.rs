//! The map's own surface about a point as cells (World::face_about(): flat however deep, a bent face too), each
//! cut to a cube round the point. Out of below.rs (the code review's split of 16 December 2026), moved as it was.

use super::*;

/// The part of a polygon (corners in turn, each with its place on the face, u and v) on the inner side of the plane
/// x[axis] = reach (sign 1) or -reach (sign -1): Sutherland-Hodgman, in floats, a new corner's place along the side as
/// its point
fn clip_placed(polygon: &[(V3, [f64; 2])], axis: usize, sign: f64, reach: f64) -> Vec<(V3, [f64; 2])> {
    let inside = |p: &V3| reach - sign * p[axis];
    let mut out = Vec::with_capacity(polygon.len() + 1);
    for (k, (a, ua)) in polygon.iter().enumerate() {
        let (b, ub) = &polygon[(k + 1) % polygon.len()];
        let (da, db) = (inside(a), inside(b));
        if da >= 0.0 {
            out.push((*a, *ua));
        }
        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            out.push(([0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t), [0, 1].map(|i| ua[i] + (ub[i] - ua[i]) * t)));
        }
    }
    out
}

/// The first cells down a walk of a face that are no more than this share of the reach across are what the next walk
/// may start from ([`Reached`]): CELL_SHARE or more, so every cell over them is split again in a cube inside this one,
/// and some levels over the cells drawn, so a few dozen cells cover the cube
const REACHED_SHARE: f64 = 4.0;

/// A cell this many times the cube's reach across or more is far above the cells drawn: where the surface is flat over it,
/// the cells below it that may reach the cube are told from its corners, down to a quarter of that ([`told_below`])
const TOLD_FROM: f64 = 64.0;
/// ... and only so far that what they're off by, for how the surface bends over it (or a float's rounding of its
/// corners, a share of its size), is no more than this share of their own size
const TOLD_OFF: f64 = 1e-4;
const TOLD_LEAST: f64 = 1e-14;
/// ... where one is left out only if it's past the cube by ten times that
const TOLD_SLACK: f64 = 10.0 * TOLD_OFF;

/// How far a cell with these corners is from the base, at least: off its box, and off its plane (the base over its
/// middle); with the base on it, a small share of how far its middle is
fn away(corners: &[V3]) -> f64 {
    let middle = [0, 1, 2].map(|a| corners.iter().map(|c| c[a]).sum::<f64>() / corners.len() as f64);
    let far = (middle[0] * middle[0] + middle[1] * middle[1] + middle[2] * middle[2]).sqrt();
    let boxed = (0..3)
        .map(|a| {
            let (low, high) =
                corners.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), c| (l.min(c[a]), h.max(c[a])));
            low.max(-high).max(0.0).powi(2)
        })
        .sum::<f64>()
        .sqrt();
    let (p, q) = (
        [0, 1, 2].map(|a| corners[1][a] - corners[0][a]),
        [0, 1, 2].map(|a| corners[corners.len() - 1][a] - corners[0][a]),
    );
    let normal = [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]];
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    let plane = if length > 0.0 {
        ((normal[0] * middle[0] + normal[1] * middle[1] + normal[2] * middle[2]) / length).abs()
    } else {
        0.0
    };
    plane.max(boxed.min(far)).max(ON_IT * far)
}

/// The size of a cell with these corners, along the axis it's longest
fn size(corners: &[V3]) -> f64 {
    let along = |a: usize| {
        let (low, high) =
            corners.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), c| (l.min(c[a]), h.max(c[a])));
        high - low
    };
    (0..3).map(along).fold(0.0, f64::max)
}

/// Whether a cell with these corners is wholly past one side of the cube `reach` each way, by more than it may `swell`
fn past(corners: &[V3], reach: f64, swell: f64) -> bool {
    (0..3).any(|a| corners.iter().all(|c| c[a] > reach + swell) || corners.iter().all(|c| c[a] < -reach - swell))
}

/// A cell's cells on the next lattice, k x k (a triangle's k^2): each its corners, in the cell's own sides cut in k
fn children(sides: usize, k: i64) -> Vec<Vec<(i64, i64)>> {
    let mut out = Vec::new();
    for (a, b) in (0..k).flat_map(|a| (0..k).map(move |b| (a, b))) {
        if sides != 3 {
            out.push(vec![(a, b), (a + 1, b), (a + 1, b + 1), (a, b + 1)]);
            continue;
        }
        if a + b < k {
            out.push(vec![(a, b), (a + 1, b), (a, b + 1)]);
        }
        if a + b + 2 <= k {
            out.push(vec![(a + 1, b), (a + 1, b + 1), (a, b + 1)]);
        }
    }
    out
}

/// The point (a, b) of a cell with these corners, its sides cut in k, as if it were flat
fn flat_at(corners: &[V3], (a, b): (i64, i64), k: i64) -> V3 {
    let (s, t) = (a as f64 / k as f64, b as f64 / k as f64);
    let (origin, e1, e2) = (corners[0], corners[1], corners[corners.len() - 1]);
    [0, 1, 2].map(|x| origin[x] + s * (e1[x] - origin[x]) + t * (e2[x] - origin[x]))
}

/// The point (a, b) of a bilinear cell with these corners, its sides cut in k (a triangle's is flat)
fn bilinear_at(corners: &[V3], (a, b): (i64, i64), k: i64) -> V3 {
    let &[c0, c1, c2, c3] = corners else { return flat_at(corners, (a, b), k) };
    let (s, t) = (a as f64 / k as f64, b as f64 / k as f64);
    [0, 1, 2].map(|x| (1.0 - t) * ((1.0 - s) * c0[x] + s * c1[x]) + t * ((1.0 - s) * c3[x] + s * c2[x]))
}

/// How far two points are from each other
fn apart(a: &V3, b: &V3) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// How far a bilinear quad with these corners is off its two triangles at its middle: a quarter of the gap between its
/// diagonals' middles
fn fold(corners: &[V3]) -> f64 {
    let gap = [0, 1, 2].map(|a| corners[0][a] + corners[2][a] - corners[1][a] - corners[3][a]);
    (gap[0] * gap[0] + gap[1] * gap[1] + gap[2] * gap[2]).sqrt() / 4.0
}

/// A flat polygon, each corner with its place on the face (u, v), cut to the cube `reach` each way about the base
fn clipped(mut polygon: Vec<(V3, [f64; 2])>, reach: f64) -> Vec<(V3, [f64; 2])> {
    for axis in 0..3 {
        for sign in [1.0, -1.0] {
            polygon = clip_placed(&polygon, axis, sign, reach);
        }
    }
    polygon
}

/// The polygons of a flat chart's cell (its corners, each with its place on the face) no more than REACHED_SHARE of the
/// reach across: its lattice's cells under it, split and left out as [`World::face_about`]'s walk does and in its order,
/// their corners told from this one's. A flat chart's cell is bilinear, so they're its corners' own mix, off the
/// lattice's exact points by a float's rounding of the reach, hundreds of millions of times under the rounding of the
/// mesh they go into. (Each worked out exactly, numbers of as many digits as the drone is deep, they were nearly all of
/// a build: 17 ms on the Penrose plane, the two surfaces' threads never at rest in a dive, over half of all its
/// background work, 26 December 2026.) `looked`: the walk's count of cells looked at
fn cells_told(
    top: Vec<(V3, [f64; 2])>,
    split: &[Vec<(i64, i64)>],
    k: i64,
    reach: f64,
    looked: &mut usize,
    out: &mut Vec<Vec<(V3, [f64; 2])>>,
) {
    let mut cells = vec![top];
    while let Some(cell) = cells.pop() {
        *looked += 1;
        let corners: Vec<V3> = cell.iter().map(|(p, _)| *p).collect();
        if past(&corners, reach, 0.0) {
            continue;
        }
        let across = size(&corners);
        let bent = || {
            let (bend, away) = (fold(&corners), away(&corners));
            bend > FLAT * away && bend > BEND_LEAST * across && across > CELL_LEAST * away
        };
        if *looked < CELLS_MOST && (across > CELL_SHARE * reach || (corners.len() == 4 && bent())) {
            let (o, e1, e2) = (cell[0].1, cell[1].1, cell[cell.len() - 1].1);
            let at = |&(a, b): &(i64, i64)| {
                let (s, t) = (a as f64 / k as f64, b as f64 / k as f64);
                (bilinear_at(&corners, (a, b), k), [0, 1].map(|i| o[i] + s * (e1[i] - o[i]) + t * (e2[i] - o[i])))
            };
            cells.extend(split.iter().map(|child| child.iter().map(at).collect::<Vec<_>>()));
            continue;
        }
        let polygon = clipped(cell, reach);
        if polygon.len() >= 3 {
            out.push(polygon);
        }
    }
}

/// The cells so many levels below one with these corners that may reach the cube, as if the surface were flat over it:
/// each its corners, in the cell's own sides cut in k^levels, in the order a walk of them all would come to them
/// (`split`: a cell's [`children`]; `swells`: a cell may swell by its own size)
fn told_below(
    corners: &[V3],
    split: &[Vec<(i64, i64)>],
    k: i64,
    levels: u32,
    reach: f64,
    swells: bool,
) -> Vec<Vec<(i64, i64)>> {
    let whole: Vec<(i64, i64)> = match corners.len() {
        3 => vec![(0, 0), (1, 0), (0, 1)],
        _ => vec![(0, 0), (1, 0), (1, 1), (0, 1)],
    };
    let mut out = Vec::new();
    let mut cells = vec![(whole, corners.to_vec(), levels)];
    while let Some((cell, at, left)) = cells.pop() {
        let across = size(&at);
        if past(&at, reach, TOLD_SLACK * across + if swells { across } else { 0.0 }) {
            continue;
        }
        if left == 0 {
            out.push(cell);
            continue;
        }
        let (origin, u, v) = (cell[0], cell[1], cell[cell.len() - 1]);
        let step = |&(a, b): &(i64, i64)| {
            (
                k * origin.0 + a * (u.0 - origin.0) + b * (v.0 - origin.0),
                k * origin.1 + a * (u.1 - origin.1) + b * (v.1 - origin.1),
            )
        };
        cells.extend(split.iter().map(|child| {
            (child.iter().map(step).collect(), child.iter().map(|&c| flat_at(&at, c, k)).collect(), left - 1)
        }));
    }
    out
}

/// The cells a walk of a face reached about its cube (World::face_about_from()), for the next walk to start from:
/// each its corners' places on the face's lattice and its level's cells across, whole numbers that mean the same in
/// every world. Every cell of the face that reaches the cube is one of them or inside one.
pub struct Reached(Vec<(Vec<(IBig, IBig)>, IBig)>);

impl Reached {
    /// How many cells
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A face's cells about a point (World::face_about_from())
pub struct SurfaceCells {
    /// Flat polygons, each clipped to the cube: their corners in turn, in map units from the base
    pub cells: Vec<Vec<V3>>,
    /// The surface's own normal at each corner (none unless asked for)
    pub normals: Vec<Vec<V3>>,
    /// Which of the face's sides each side of a polygon lies along, if any (from its corner on to the next)
    pub sides: Vec<Vec<Option<usize>>>,
    /// The cells the walk reached, for the next to start from
    pub reached: Option<Reached>,
}

/// Which side of a face of so many sides the line between two places on it (u, v) lies along, if one. (By a face's far
/// sides floats tell no cell deeper than their 52 bits from the side itself: all of those count as along it)
fn along_side(sides: usize, a: [f64; 2], b: [f64; 2]) -> Option<usize> {
    let far = |x: f64| x >= 1.0 - 4.0 * f64::EPSILON;
    let on = |side: usize| {
        [a, b].into_iter().all(|[u, v]| match (sides, side) {
            (_, 0) => v == 0.0,
            (3, 1) => far(u + v),
            (3, _) => u == 0.0,
            (_, 1) => far(u),
            (_, 2) => far(v),
            _ => u == 0.0,
        })
    };
    (0..sides).find(|&side| on(side))
}

impl World {
    /// Face f (of so many sides) within the cube reach map units each way about base (map units from the anchor's
    /// point), in map units from base: flat polygons, each clipped to the cube, that together are the face there (empty
    /// if none of it is). The mesh's own surface drawn about the camera however deep. A face no more than CELL_SHARE of
    /// the reach across is itself; a bigger one is its lattice's cells (the floor's own lattice points, so the two
    /// agree), each split k ways (k x k, a triangle's into its k^2) while it reaches into the cube and is bigger than
    /// that: a bent face's corners can be far off its plane near the camera (a monkey's quad 2^31 times its size is
    /// millions of units from its corners' plane there), its small cells aren't. A cell that small is split on while
    /// its flat polygon is further off the face than FLAT of its distance from the base: a quad whose corners aren't
    /// in one plane, and on a smooth chart the curve between its corners (measured at the next lattice's points: its
    /// middle, its sides' middles). A smooth chart's cells that way are thousands, and its exact points too dear for
    /// them (0.4 to 0.6 s a build on the smooth monkey): they're its float points down to FLOAT_BITS, where floats
    /// hold them, and its exact ones below, asked for the curve only where it may come to that. A cell wholly past one side of the
    /// cube is left out (a bilinear cell lies within its corners' hull; a smooth chart's within its own size of it),
    /// so the split follows the camera down a few cells a level. Corners are World::offset_at()'s floats, each rounded
    /// once (infinite past a float's range: such a cell is split till its corners are near), down to the first cells no
    /// more than REACHED_SHARE of the reach across. Where the face is bilinear over one of those (a flat chart's always
    /// is, a smooth one's to BEND_LEAST of the cell from some 30 levels down) the cells under it are told from its
    /// corners ([`cells_told`]).
    ///
    /// Far above the cells drawn an exact walk's cells are only looked at for whether they reach the cube, some 95 a
    /// level. Where the surface is flat over one, those some 30 levels below it that do are told from its corners
    /// ([`told_below`]), and looked at exactly there. The same polygons: no cell over one that reaches the cube is left
    /// out, and one kept that doesn't is left out later. (Each worked out exactly, the first surface of a flight that
    /// starts 1,060 halvings down the smooth Darb torus came in after 13 s, the drone standing still, and a little
    /// deeper the cells ran out on the way, CELLS_MOST: 24 December 2026.)
    pub fn face_about(
        &self,
        chart: &Chart,
        f: usize,
        sides: usize,
        base: V3,
        reach: f64,
        k: u32,
    ) -> Result<Vec<Vec<V3>>, Stop> {
        Ok(self.cells_about(chart, f, sides, base, reach, k, false, None)?.cells)
    }

    /// [`World::face_about`]'s cells and, for each corner, the surface's own normal there (the chart's, at its place on
    /// the face as a float: a cell's facet turns with how finely the face is cut, a loop a level finer, and the
    /// surface lit by its facets changed its shade at every loop, a tenth of the picture on a smooth torus)
    pub fn face_about_shaded(
        &self,
        chart: &Chart,
        f: usize,
        sides: usize,
        base: V3,
        reach: f64,
        k: u32,
    ) -> Result<(Vec<Vec<V3>>, Vec<Vec<V3>>), Stop> {
        let found = self.cells_about(chart, f, sides, base, reach, k, true, None)?;
        Ok((found.cells, found.normals))
    }

    /// [`World::face_about_shaded`] started from the cells an earlier walk of the face reached (from, of any world:
    /// its cube must hold this one's, which is the host's to see, the worlds' places being its own), and the cells
    /// this one reached for the next. The same polygons in the same order as the walk from the face's top, without
    /// its way down: that walk looks at some 95 cells for every loop of depth, each corner an exact point of as many
    /// digits, and builds no more than a few hundred polygons from them (the smooth Darb torus 400 loops down, 22
    /// December 2026: 38,000 cells and 0.7 to 0.9 s a build of 500 polygons, the drone held at the last build's
    /// surface meanwhile; from the last build's cells 2,000 and 0.05 to 0.1 s). A cell left out of the earlier walk was
    /// past its cube, so it's past this one; a cell over the ones kept was more than REACHED_SHARE of that reach
    /// across, so it would be split here too. None reached: a walk through a smooth chart's float points (FLOAT_BITS),
    /// which is cheap, splits by other rules and starts from the top whatever it's given.
    #[allow(clippy::too_many_arguments)]
    pub fn face_about_from(
        &self,
        chart: &Chart,
        f: usize,
        sides: usize,
        base: V3,
        reach: f64,
        k: u32,
        from: Option<&Reached>,
    ) -> Result<SurfaceCells, Stop> {
        self.cells_about(chart, f, sides, base, reach, k, true, from)
    }

    #[allow(clippy::too_many_arguments)]
    fn cells_about(
        &self,
        chart: &Chart,
        f: usize,
        sides: usize,
        base: V3,
        reach: f64,
        k: u32,
        shaded: bool,
        from: Option<&Reached>,
    ) -> Result<SurfaceCells, Stop> {
        type Corner = (IBig, IBig);
        let start: Vec<Corner> = if sides == 3 {
            vec![(IBig::ZERO, IBig::ZERO), (IBig::ONE, IBig::ZERO), (IBig::ZERO, IBig::ONE)]
        } else {
            vec![(IBig::ZERO, IBig::ZERO), (IBig::ONE, IBig::ZERO), (IBig::ONE, IBig::ONE), (IBig::ZERO, IBig::ONE)]
        };
        let kb = IBig::from(k);
        let smooth = !chart.flat();
        // A smooth chart's float points (mesh units, from the anchor's own, times the world's units a mesh unit)
        let floats = if !chart.flat() && self.n.bit_len() <= FLOAT_BITS {
            // (the same for every face: worked out once a world, a surface build asks it of every face in reach)
            let anchor = match self.float_anchor.get() {
                Some(&anchor) => anchor,
                None => {
                    let anchor = smooth_points(
                        chart,
                        &[self.face as i64],
                        &[quotient(&self.u, &self.n)],
                        &[quotient(&self.v, &self.n)],
                    )?[0];
                    *self.float_anchor.get_or_init(|| anchor)
                }
            };
            Some((anchor, int_float(&self.n)))
        } else {
            None
        };
        // Face f's points (I, J) of a level of M cells across, in map units from base (a smooth chart's float points
        // asked for together, and kept by their place on the face: a cell's corners were its parent's middles)
        let mut kept: Map<(u64, u64), V3> = Map::default();
        let mut place = |at: &[(&IBig, &IBig)], m: &IBig| -> Result<Vec<V3>, Stop> {
            let Some((anchor, n)) = floats else {
                return at
                    .iter()
                    .map(|(i, j)| {
                        self.offset_at(chart, f, i, j, m).map(|u| [0, 1, 2].map(|a| self.rho * u[a] - base[a]))
                    })
                    .collect();
            };
            let uv: Vec<(f64, f64)> = at.iter().map(|(i, j)| (quotient(i, m), quotient(j, m))).collect();
            let new: Vec<(f64, f64)> =
                uv.iter().copied().filter(|(u, v)| !kept.contains_key(&(u.to_bits(), v.to_bits()))).collect();
            if !new.is_empty() {
                let (us, vs): (Vec<f64>, Vec<f64>) = new.iter().copied().unzip();
                let points = smooth_points(chart, &vec![f as i64; new.len()], &us, &vs)?;
                for ((u, v), p) in new.iter().zip(points) {
                    kept.insert(
                        (u.to_bits(), v.to_bits()),
                        [0, 1, 2].map(|a| self.rho * n * (p[a] - anchor[a]) - base[a]),
                    );
                }
            }
            Ok(uv.iter().map(|(u, v)| kept[&(u.to_bits(), v.to_bits())]).collect())
        };
        // Units 2^low times the world's hold any of its cells in a float
        let low = self.n.bit_len().saturating_sub(smooth::WALK_BITS);
        let share = ldexp(1.0, -(low as i64));
        // The cells to look at, the last first, each with whether it's inside a cell already kept for the next walk, and
        // the width its splits are to halve and how many haven't (JUMP_SPLITS): from the face's top, or from the cells an
        // earlier walk reached (the last of them first, as it met them)
        let widest = (f64::INFINITY, 0);
        let mut cells: Vec<(Vec<Corner>, IBig, bool, (f64, usize))> = match from.filter(|_| floats.is_none()) {
            Some(from) => from.0.iter().rev().map(|(cell, m)| (cell.clone(), m.clone(), false, widest)).collect(),
            None => vec![(start, IBig::ONE, false, widest)],
        };
        let mut reached = floats.is_none().then(Vec::new);
        // (each polygon's corners with their places on the face, u and v)
        let (mut out, mut looked) = (Vec::<Vec<(V3, [f64; 2])>>::new(), 0);
        let placed = |corners: &[V3], cell: &[Corner], m: &IBig| -> Vec<(V3, [f64; 2])> {
            corners.iter().zip(cell).map(|(p, (i, j))| (*p, [quotient(i, m), quotient(j, m)])).collect()
        };
        let split = children(sides, k as i64);
        // The next lattice's points that tell how far the face is off a cell: at its sides' middles and a quad's middle
        let probes: Vec<(i64, i64)> = {
            let (k, h) = (k as i64, (k as i64 / 2).max(1));
            if sides == 3 { vec![(h, 0), (0, h), (k - h, h)] } else { vec![(h, h), (h, 0), (0, h), (h, k), (k, h)] }
        };
        while let Some((cell, m, mut kept_over, (wide_over, since))) = cells.pop() {
            looked += 1;
            let corners = place(&cell.iter().map(|(i, j)| (i, j)).collect::<Vec<_>>(), &m)?;
            let mut across = size(&corners);
            // Wholly past one side of the cube: left out. A flat chart's cell lies within its corners' hull. A smooth
            // chart's swells out of it, by less than its own size (a surface that turns no tighter than an eighth of
            // the cell across): left out past the cube by that much only. Deep down a face's swell is far more than
            // the reach (a face of 2^24 units under a camera 6 over it: its corners millions of units under the
            // cube), and left out by its corners, as it was, the whole surface was: none was built from some 23
            // levels down on a smooth map (the user's maps, 6 and 7 December 2026: no floor between the design's
            // lines there, and nothing for a click or a step of flight to meet).
            // (A cell with a corner past a float's range has no size in units: it's told in units 2^low times bigger.
            // Told by its infinite size none was left out: past 1,015 halvings of the smooth Darb torus every cell of
            // the top levels was split, CELLS_MOST of them, for a surface that never came in, 23 December 2026)
            let endless_at = |(i, j): &Corner, m: &IBig| -> Result<V3, Stop> {
                let u = self.offset_in(chart, f, i, j, m, low)?;
                Ok([0, 1, 2].map(|a| self.rho * u[a] - base[a] * share))
            };
            let endless = !(across.is_finite() && corners.iter().flatten().all(|x| x.is_finite()));
            let far_corners;
            let (seen, edge) = if endless {
                far_corners = cell.iter().map(|at| endless_at(at, &m)).collect::<Result<Vec<_>, _>>()?;
                (&far_corners, reach * share)
            } else {
                (&corners, reach)
            };
            let wide = size(seen);
            if past(seen, edge, if smooth { wide } else { 0.0 }) {
                continue;
            }
            // A point of the lattice so many times finer: corner + a e1 + b e2 from the corner as many times over
            let last = cell.len() - 1;
            let e1 = (&cell[1].0 - &cell[0].0, &cell[1].1 - &cell[0].1);
            let e2 = (&cell[last].0 - &cell[0].0, &cell[last].1 - &cell[0].1);
            let step = |by: &IBig, (a, b): (i64, i64)| -> Corner {
                (&cell[0].0 * by + &e1.0 * a + &e2.0 * b, &cell[0].1 * by + &e1.1 * a + &e2.1 * b)
            };
            // Far above the cells drawn: how far it's off flat, at its sides' middles (or the next lattice's points
            // nearest them) and a quad's fourth corner, and the cells below it told from its corners as far down as
            // that lets them be
            if floats.is_none() && wide > TOLD_FROM * edge {
                let k = k as i64;
                let (finer, h) = (&m * &kb, (k / 2).max(1));
                let fourth = if sides == 3 { (k - h, h) } else { (k, k) };
                let mut bend = TOLD_LEAST * wide;
                for place_on in [(h, 0), (0, h), fourth] {
                    let at = step(&kb, place_on);
                    let point = if endless { endless_at(&at, &finer)? } else { place(&[(&at.0, &at.1)], &finer)?[0] };
                    let flat = flat_at(seen, place_on, k);
                    bend = (0..3).fold(bend, |b, x| b.max((point[x] - flat[x]).abs()));
                }
                let levels = (TOLD_OFF * wide / bend).min(4.0 * wide / (TOLD_FROM * edge)).ln() / (k as f64).ln();
                if levels >= 1.0 {
                    let levels = levels as u32;
                    let by = kb.pow(levels as usize);
                    let finer = &m * &by;
                    let told = told_below(seen, &split, k, levels, edge, smooth);
                    let whole = |told: &Vec<(i64, i64)>| told.iter().map(|&at| step(&by, at)).collect::<Vec<_>>();
                    cells.extend(told.iter().rev().map(|told| (whole(told), finer.clone(), false, widest)));
                    continue;
                }
            }
            if endless {
                across = f64::INFINITY;
            }
            // (the first cell down its line that small, kept for the next walk; one never split, below, as it is)
            if !kept_over && across <= REACHED_SHARE * reach {
                reached.iter_mut().for_each(|all| all.push((cell.clone(), m.clone())));
                kept_over = true;
                // (all below it told from its corners where the face is bilinear over it: a flat chart's is, a smooth
                // one's if the next lattice's points say so)
                let (mut told, finer) = (floats.is_none(), &m * &kb);
                if smooth && told {
                    for &probe in &probes {
                        let at = step(&kb, probe);
                        let point = place(&[(&at.0, &at.1)], &finer)?[0];
                        told &= apart(&point, &bilinear_at(&corners, probe, k as i64)) <= BEND_LEAST * across;
                        if !told {
                            break;
                        }
                    }
                }
                if told {
                    cells_told(placed(&corners, &cell, &m), &split, k as i64, reach, &mut looked, &mut out);
                    continue;
                }
            }
            // Its cells on the next lattice, k times finer
            let finer = &m * &kb;
            let k = k as i64;
            let true_cell = m.bit_len() <= smooth::BORDER_DEPTH || across < 0.5 * wide_over;
            let width = if true_cell { (across, 0) } else { (wide_over, since + 1) };
            let may = floats.is_none() || (finer.bit_len() <= CELL_BITS && width.1 < JUMP_SPLITS);
            let mut splits = may && across > CELL_SHARE * reach;
            let away = away(&corners);
            // (past FLOAT_BITS a smooth chart's exact points, dear, are asked only where its curve may come to that:
            // off a cell that's 1 / m of its face by its size over m at most, a face that turns by a few radians)
            let curved = smooth && (floats.is_some() || across / int_float(&m) > FLAT * away);
            if may && !splits && curved && looked < CELLS_MOST {
                // How far the face is off the cell's flat polygon: how far the next lattice's points are off it, at its
                // middle (a quad's, against its fold: the polygon is drawn as a fan from its first corner) and its
                // sides' middles (a side's counts for more, SIDE_SHARE). (A flat chart's: cells_told())
                let at: Vec<Corner> = probes.iter().map(|&place| step(&kb, place)).collect();
                let points = place(&at.iter().map(|(i, j)| (i, j)).collect::<Vec<_>>(), &finer)?;
                let mut bend = 0.0f64;
                for (&(a, b), point) in probes.iter().zip(points) {
                    let (flat, share) = if sides != 3 && a == b {
                        let s = a as f64 / k as f64;
                        ([0, 1, 2].map(|x| corners[0][x] + s * (corners[2][x] - corners[0][x])), 1.0)
                    } else {
                        (bilinear_at(&corners, (a, b), k), SIDE_SHARE)
                    };
                    bend = bend.max(apart(&point, &flat) / share);
                }
                splits = bend > FLAT * away && bend > BEND_LEAST * across && across > CELL_LEAST * away;
            }
            if splits && looked < CELLS_MOST {
                let whole = |child: &Vec<(i64, i64)>| child.iter().map(|&at| step(&kb, at)).collect::<Vec<_>>();
                cells.extend(split.iter().map(|child| (whole(child), finer.clone(), kept_over, width)));
                continue;
            }
            if !kept_over {
                reached.iter_mut().for_each(|all| all.push((cell.clone(), m.clone())));
            }
            let polygon = clipped(placed(&corners, &cell, &m), reach);
            if polygon.len() >= 3 {
                out.push(polygon);
            }
        }
        let reached = reached.map(Reached);
        let cells = out.iter().map(|polygon| polygon.iter().map(|(p, _)| *p).collect()).collect();
        let along = |polygon: &Vec<(V3, [f64; 2])>| {
            let next = polygon.iter().cycle().skip(1);
            polygon.iter().zip(next).map(|(a, b)| along_side(sides, a.1, b.1)).collect()
        };
        let along = out.iter().map(along).collect();
        if !shaded {
            return Ok(SurfaceCells { cells, normals: Vec::new(), sides: along, reached });
        }
        // The normals asked of the chart at once, and laid out as the polygons are
        let (us, vs): (Vec<f64>, Vec<f64>) = out.iter().flatten().map(|(_, [u, v])| (*u, *v)).unzip();
        let mut found = chart.normals(&vec![f as i64; us.len()], &us, &vs)?.into_iter();
        let normals = out.iter().map(|polygon| found.by_ref().take(polygon.len()).collect()).collect();
        Ok(SurfaceCells { cells, normals, sides: along, reached })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_surface_from_the_last_builds_cells_is_the_walk_from_the_top() {
        // A flat square and a bent one beside it, in worlds each a level deeper about the same anchor, the camera half
        // as high and the cube half as wide in the map each time (so inside the last): each build from the last one's
        // cells gives the polygons of the walk from the top, and a build with nothing in its cube leaves nothing
        let positions =
            [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.3], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [2.0, 1.0, 0.3]];
        let faces = vec![vec![0, 1, 4, 3], vec![1, 2, 5, 4]];
        let flat = crate::chart::Bilinear::new(&positions, &faces).unwrap();
        let chart = Chart::Flat(&flat);
        for f in 0..2 {
            let mut last: Option<Reached> = None;
            for levels in 4..40usize {
                let n = IBig::from(2).pow(levels);
                let world = World::new(n.clone(), 1.0, 0, &n / IBig::from(2), &n / IBig::from(2));
                let (base, reach) = ([0.3, -0.2, 1.0], 12.0);
                let whole = world.face_about_shaded(&chart, f, 4, base, reach, 2).unwrap();
                let SurfaceCells { cells, normals, reached, .. } =
                    world.face_about_from(&chart, f, 4, base, reach, 2, last.as_ref()).unwrap();
                assert_eq!((&cells, &normals), (&whole.0, &whole.1), "face {f}, {levels} levels down");
                let reached = reached.expect("a flat chart's cells");
                assert!(!reached.is_empty() || cells.is_empty(), "face {f}, {levels} levels down");
                assert!(reached.len() < 100, "{} cells kept", reached.len());
                last = Some(reached);
            }
        }
    }

    /// The cells under a small one told from its corners are the lattice's own points: on a flat triangle and a bent
    /// quad, cut in 2 and in 3 a level, 20 and 700 levels down, each corner of each whole cell against its exact point,
    /// to a float's rounding of the reach
    #[test]
    fn cells_told_from_a_small_ones_corners_are_the_lattices_points() {
        let positions = [[0.0; 3], [0.3090170025, 0.95105654, 0.0], [-1.0, 0.0, 0.0], [-0.7, 1.0, 0.2]];
        for (sides, k, levels) in [3, 4]
            .into_iter()
            .flat_map(|sides| [2i64, 3].into_iter().flat_map(move |k| [20usize, 700].map(|levels| (sides, k, levels))))
        {
            let corners = if sides == 3 { vec![0, 1, 2] } else { vec![0, 1, 3, 2] };
            let flat = crate::chart::Bilinear::new(&positions, &[corners]).unwrap();
            let chart = Chart::Flat(&flat);
            let n = IBig::from(k).pow(levels);
            let world = World::new(n.clone(), 1.18, 0, &n * IBig::from(311) / 997, &n * IBig::from(402) / 997);
            // (the cell with the anchor in it, k^5 of the world's across, its places from there on the lattice's)
            let (fine, wide) = (IBig::from(k).pow(5), k.pow(5) as f64);
            let at = |s: f64, t: f64| {
                let [i, j] = [(&world.u, s), (&world.v, t)]
                    .map(|(x, by)| (x / &fine) * &fine + IBig::from((by * wide).round() as i64));
                world.offset_at(&chart, 0, &i, &j, &n).unwrap().map(|x| world.rho * x)
            };
            let around: &[[f64; 2]] = if sides == 3 {
                &[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]
            } else {
                &[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
            };
            let top: Vec<(V3, [f64; 2])> = around.iter().map(|&[s, t]| (at(s, t), [s, t])).collect();
            let reach = 2.0 * wide;
            let (mut looked, mut out) = (0, Vec::new());
            cells_told(top, &children(sides, k), k, reach, &mut looked, &mut out);
            assert!(out.len() >= 4 && looked > out.len(), "{} cells of {looked} looked at", out.len());
            for (point, [s, t]) in out.iter().flatten() {
                let off = apart(point, &at(*s, *t));
                assert!(off < 1e-13 * reach, "{sides} sides, {k} a level, {levels} down: ({s}, {t}) is {off} off");
            }
        }
    }
}
