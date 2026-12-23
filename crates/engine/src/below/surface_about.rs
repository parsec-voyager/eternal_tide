//! The map's own surface about a point as cells (World::face_about(): flat however deep, a bent face too), each
//! cut to a cube round the point. Out of below.rs (the code review's split of 16 December 2026), moved as it was.

use super::*;

/// The part of a polygon (corners in turn) on the inner side of the plane x[axis] = reach (sign 1) or -reach (sign
/// -1): Sutherland-Hodgman, in floats
fn clip_float(polygon: &[V3], axis: usize, sign: f64, reach: f64) -> Vec<V3> {
    let inside = |p: &V3| reach - sign * p[axis];
    let mut out = Vec::with_capacity(polygon.len() + 1);
    for (k, a) in polygon.iter().enumerate() {
        let b = &polygon[(k + 1) % polygon.len()];
        let (da, db) = (inside(a), inside(b));
        if da >= 0.0 {
            out.push(*a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            out.push([0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t));
        }
    }
    out
}

/// clip_float() for corners that each carry their place on the face (u, v), a new corner's along the side as its point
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
    /// hold them, and its exact ones, unsplit for their curve, below. A cell wholly past one side of the
    /// cube is left out (a bilinear cell lies within its corners' hull; a smooth chart's within its own size of it),
    /// so the split follows the camera down a few cells a level. Corners are World::offset_at()'s floats, each rounded once (infinite past a float's range: such a
    /// cell is split till its corners are near).
    pub fn face_about(
        &self,
        chart: &Chart,
        f: usize,
        sides: usize,
        base: V3,
        reach: f64,
        k: u32,
    ) -> Result<Vec<Vec<V3>>, Stop> {
        Ok(self.cells_about(chart, f, sides, base, reach, k, false)?.0)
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
        self.cells_about(chart, f, sides, base, reach, k, true)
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
    ) -> Result<(Vec<Vec<V3>>, Vec<Vec<V3>>), Stop> {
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
        // The size of a cell with these corners, along the axis it's longest
        let size = |corners: &[V3]| {
            let along = |a: usize| {
                let (low, high) =
                    corners.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), c| (l.min(c[a]), h.max(c[a])));
                high - low
            };
            (0..3).map(along).fold(0.0, f64::max)
        };
        // Units 2^low times the world's hold any of its cells in a float
        let low = self.n.bit_len().saturating_sub(smooth::WALK_BITS);
        let share = ldexp(1.0, -(low as i64));
        let mut cells: Vec<(Vec<Corner>, IBig)> = vec![(start, IBig::ONE)];
        let (mut out, mut looked) = (Vec::new(), 0);
        // (each polygon's corners' places on the face, u and v, when shaded)
        let mut places: Vec<Vec<[f64; 2]>> = Vec::new();
        while let Some((cell, m)) = cells.pop() {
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
            // (A smooth cell with a corner past a float's range has no size in units: it's told in units 2^low times
            // bigger. Told by its infinite size none was left out: past 1,015 halvings of the smooth Darb torus every
            // cell of the top levels was split, CELLS_MOST of them, for a surface that never came in, 23 December 2026)
            let endless = smooth && !(across.is_finite() && corners.iter().flatten().all(|x| x.is_finite()));
            let (seen, edge) = if endless {
                let at = |(i, j): &Corner| -> Result<V3, Stop> {
                    let u = self.offset_in(chart, f, i, j, &m, low)?;
                    Ok([0, 1, 2].map(|a| self.rho * u[a] - base[a] * share))
                };
                (&cell.iter().map(at).collect::<Result<Vec<_>, _>>()?, reach * share)
            } else {
                (&corners, reach)
            };
            let swell = if smooth { size(seen) } else { 0.0 };
            if (0..3).any(|a| seen.iter().all(|c| c[a] > edge + swell) || seen.iter().all(|c| c[a] < -edge - swell)) {
                continue;
            }
            if endless {
                across = f64::INFINITY;
            }
            // Its cells on the next lattice, k times finer: corner + a e1 + b e2 from the corner k times over
            let at = |c: &Corner| (&c.0 * &kb, &c.1 * &kb);
            let step = |from: &Corner, a: i64, b: i64, e1: &Corner, e2: &Corner| -> Corner {
                (&from.0 + &e1.0 * a + &e2.0 * b, &from.1 + &e1.1 * a + &e2.1 * b)
            };
            let origin = at(&cell[0]);
            let e1 = (&cell[1].0 - &cell[0].0, &cell[1].1 - &cell[0].1);
            let last = cell.len() - 1;
            let e2 = (&cell[last].0 - &cell[0].0, &cell[last].1 - &cell[0].1);
            let finer = &m * &kb;
            let k = k as i64;
            let splits = floats.is_none() || finer.bit_len() <= CELL_BITS;
            let mut split = splits && across > CELL_SHARE * reach;
            if splits && !split && (floats.is_some() || (sides != 3 && chart.flat())) && looked < CELLS_MOST {
                // How far the face is off the cell's flat polygon. A flat chart's quad: its corners' own bend (its two
                // triangles' fold is off the bilinear cell's middle by a quarter of the gap between its diagonals'
                // middles). A smooth chart's cell: how far the next lattice's points are off it, at its middle (a
                // quad's, against its fold: the polygon is drawn as a fan from its first corner) and its sides'
                // middles (a side's counts for more, SIDE_SHARE).
                let mut bend = 0.0f64;
                if floats.is_some() {
                    let h = (k / 2).max(1);
                    let places: &[(i64, i64, f64)] = if sides == 3 {
                        &[(h, 0, SIDE_SHARE), (0, h, SIDE_SHARE), (k - h, h, SIDE_SHARE)]
                    } else {
                        &[(h, h, 1.0), (h, 0, SIDE_SHARE), (0, h, SIDE_SHARE), (h, k, SIDE_SHARE), (k, h, SIDE_SHARE)]
                    };
                    let at: Vec<Corner> = places.iter().map(|&(a, b, _)| step(&origin, a, b, &e1, &e2)).collect();
                    let points = place(&at.iter().map(|(i, j)| (i, j)).collect::<Vec<_>>(), &finer)?;
                    for (&(a, b, share), point) in places.iter().zip(points) {
                        let (s, t) = (a as f64 / k as f64, b as f64 / k as f64);
                        let off = (0..3)
                            .map(|x| {
                                let flat = if sides == 3 {
                                    corners[0][x]
                                        + s * (corners[1][x] - corners[0][x])
                                        + t * (corners[2][x] - corners[0][x])
                                } else if a == b {
                                    corners[0][x] + s * (corners[2][x] - corners[0][x])
                                } else {
                                    (1.0 - s) * (1.0 - t) * corners[0][x]
                                        + s * (1.0 - t) * corners[1][x]
                                        + s * t * corners[2][x]
                                        + (1.0 - s) * t * corners[3][x]
                                };
                                (point[x] - flat).powi(2)
                            })
                            .sum::<f64>()
                            .sqrt();
                        bend = bend.max(off / share);
                    }
                } else {
                    let gap = [0, 1, 2].map(|a| corners[0][a] + corners[2][a] - corners[1][a] - corners[3][a]);
                    bend = (gap[0] * gap[0] + gap[1] * gap[1] + gap[2] * gap[2]).sqrt() / 4.0;
                }
                // How far the cell is from the base, at least: off its box, and off its plane (the base over its
                // middle); seen edge on, a share of how far its middle is
                let middle = [0, 1, 2].map(|a| corners.iter().map(|c| c[a]).sum::<f64>() / corners.len() as f64);
                let far = (middle[0] * middle[0] + middle[1] * middle[1] + middle[2] * middle[2]).sqrt();
                let boxed = (0..3)
                    .map(|a| {
                        let (low, high) = corners
                            .iter()
                            .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), c| (l.min(c[a]), h.max(c[a])));
                        low.max(-high).max(0.0).powi(2)
                    })
                    .sum::<f64>()
                    .sqrt();
                let (p, q) = (
                    [0, 1, 2].map(|a| corners[1][a] - corners[0][a]),
                    [0, 1, 2].map(|a| corners[last][a] - corners[0][a]),
                );
                let normal = [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]];
                let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
                let plane = if length > 0.0 {
                    ((normal[0] * middle[0] + normal[1] * middle[1] + normal[2] * middle[2]) / length).abs()
                } else {
                    0.0
                };
                let away = plane.max(boxed.min(far)).max(EDGE_ON * far);
                split = bend > FLAT * away && bend > BEND_LEAST * across && across > CELL_LEAST * away;
            }
            if split && looked < CELLS_MOST {
                for a in 0..k {
                    for b in 0..k {
                        let p = |da: i64, db: i64| step(&origin, a + da, b + db, &e1, &e2);
                        if sides == 3 {
                            if a + b < k {
                                cells.push((vec![p(0, 0), p(1, 0), p(0, 1)], finer.clone()));
                            }
                            if a + b + 2 <= k {
                                cells.push((vec![p(1, 0), p(1, 1), p(0, 1)], finer.clone()));
                            }
                        } else {
                            cells.push((vec![p(0, 0), p(1, 0), p(1, 1), p(0, 1)], finer.clone()));
                        }
                    }
                }
                continue;
            }
            if shaded {
                // (each corner with its place on the face, cut at the cube's sides as its point is)
                let mut polygon: Vec<(V3, [f64; 2])> =
                    corners.iter().zip(&cell).map(|(p, (i, j))| (*p, [quotient(i, &m), quotient(j, &m)])).collect();
                for axis in 0..3 {
                    for sign in [1.0, -1.0] {
                        polygon = clip_placed(&polygon, axis, sign, reach);
                    }
                }
                if polygon.len() >= 3 {
                    out.push(polygon.iter().map(|(p, _)| *p).collect());
                    places.push(polygon.iter().map(|(_, uv)| *uv).collect());
                }
                continue;
            }
            let mut polygon = corners;
            for axis in 0..3 {
                for sign in [1.0, -1.0] {
                    polygon = clip_float(&polygon, axis, sign, reach);
                }
            }
            if polygon.len() >= 3 {
                out.push(polygon);
            }
        }
        if !shaded {
            return Ok((out, Vec::new()));
        }
        // The normals asked of the chart at once, and laid out as the polygons are
        let (us, vs): (Vec<f64>, Vec<f64>) = places.iter().flatten().map(|[u, v]| (*u, *v)).unzip();
        let found = chart.normals(&vec![f as i64; us.len()], &us, &vs)?;
        let mut at = found.into_iter();
        let normals = places.iter().map(|polygon| polygon.iter().filter_map(|_| at.next()).collect()).collect();
        Ok((out, normals))
    }
}
