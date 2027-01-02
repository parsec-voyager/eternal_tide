//! Where a flown map's drone is on its surface, for a host whose flight asks (Blender's add-on: its own flight's auto
//! scale, stops and loops, and the core's through it): the point below a point ([`Flown::under`], what every other
//! question starts from), and the worlds the map loops and recenters into. A world is asked about by its text, and a
//! new one is answered as its text, the host's to keep.

use crate::flown::Flown;
use crate::{Surface, Today, world_text};
use dashu::integer::IBig;
use dashu::rational::RBig;
use eternal_tide_engine::below::{Below, World, below, below_from, cell_place, nearest_point_exact};
use eternal_tide_engine::chart::V3;
use eternal_tide_engine::numbers::quotient;
use eternal_tide_engine::smooth::Stop;
use std::sync::Arc;

/// How many points below are kept: a tick asks for the camera's before and after its move and for the end of the move,
/// each two or three times, and with auto scale's Ahead First for up to 12 places ahead in between, of which the next tick's
/// isn't to go by
const KEPT: usize = 18;
/// Two points are the same within this share of the bigger's coordinates, a few steps of the host camera's own float32
/// rounding: scaled about itself, or taken along with its map, it comes back a step or two off
const SAME: f64 = 4.0 / 16_777_216.0;
/// How much further (a share of the height) the point below in the dip the last one was in may be than the nearest
/// before the point below moves to the nearest's ([`Flown::under`])
const STICK: f64 = 0.05;

fn length(a: V3) -> f64 {
    a.iter().map(|x| x * x).sum::<f64>().sqrt()
}

/// The furthest two points are apart along an axis
fn apart(a: V3, b: V3) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).abs()).fold(0.0, f64::max)
}

impl Surface {
    /// The point of the surface below p (map units from the world's anchor), walked to from start, its height signed by
    /// the side of the surface p is on: by a border between quads and triangles the walk gives no normal and a bare
    /// distance, and the chart is asked for the normal there
    pub(crate) fn below(&self, world: &World, p: V3, start: Option<(usize, IBig, IBig)>) -> Result<Below, Stop> {
        let chart = self.chart();
        let found = self.asked(|| below(&self.mesh, &chart, &self.search, world, p, start.clone()))?;
        self.sided(world, p, found)
    }

    /// The point below p on the fold of the surface another is on ([`below_from`]), its height signed the same
    fn below_from(&self, world: &World, p: V3, over: &Below) -> Result<Below, Stop> {
        let (chart, start) = (self.chart(), (over.face, over.base.0.clone(), over.base.1.clone()));
        let found = self.asked(|| below_from(&self.mesh, &chart, &self.search, world, p, start.clone()))?;
        self.sided(world, p, found)
    }

    fn sided(&self, world: &World, p: V3, mut found: Below) -> Result<Below, Stop> {
        if found.normal.is_none() {
            let chart = self.chart();
            let step = quotient(&IBig::ONE, &world.n);
            let at = |base: &IBig, d: f64| (quotient(base, &world.n) + d * step).clamp(0.0, 1.0);
            let (u, v) = (at(&found.base.0, found.d[0]), at(&found.base.1, found.d[1]));
            let normal = self.asked(|| chart.normal(found.face, u, v))?;
            let over: f64 = (0..3).map(|k| (p[k] / world.rho - found.foot[k]) * normal[k]).sum();
            found.height = if over >= 0.0 { found.height.abs() } else { -found.height.abs() };
        }
        Ok(found)
    }

    /// Faces' points on the surface at (u, v), in the mesh's own units, for a tool that wants its shape
    pub fn points(&self, faces: &[i64], u: &[f64], v: &[f64]) -> Result<Vec<V3>, String> {
        let fits = |(&f, (&u, &v)): (&i64, (&f64, &f64))| {
            usize::try_from(f).is_ok_and(|f| f < self.corners.len())
                && (0.0..=1.0).contains(&u)
                && (0.0..=1.0).contains(&v)
        };
        if u.len() != faces.len() || v.len() != faces.len() || !faces.iter().zip(u.iter().zip(v)).all(fits) {
            return Err("points not on the mesh's faces".into());
        }
        self.asked(|| self.chart().points(faces, u, v)).map_err(|e| format!("the surface's points: {e:?}"))
    }

    /// Whether (x, y) of a cell of a kind (its own units: 0 a square, 1 a triangle face's upright half of one) is clear
    /// of a cells map's design
    pub fn clear(&self, kind: i64, [x, y]: [f64; 2]) -> bool {
        let Some(bars) = self.motif.bars.get(&kind) else { return true };
        let inside = |row: usize, corners: usize| {
            let corner = |c: usize| {
                let at = 2 * (row * bars.width + c % corners);
                [bars.polygons[at] - x, bars.polygons[at + 1] - y]
            };
            (0..corners).all(|c| {
                let (a, b) = (corner(c), corner(c + 1));
                (b[0] - a[0]) * -a[1] - (b[1] - a[1]) * -a[0] >= 0.0
            })
        };
        !bars.counts.iter().enumerate().any(|(row, &corners)| inside(row, corners as usize))
    }
}

impl Today {
    /// Where the point below is in a level's cells of its face, to the lattice point nearest it there
    fn nearest(&self, map: &Surface, level: i64) -> Option<(usize, IBig, IBig, IBig)> {
        let below = &self.below;
        let (u, v): (RBig, RBig) = cell_place(self.levels, map.k, (&below.base.0, &below.base.1), below.d, level)?;
        let across = IBig::from(map.k).pow(usize::try_from(level).ok()?);
        let (i, j) = nearest_point_exact(map.mesh.sides(below.face), &u, &v, &across);
        Some((below.face, i, j, across))
    }
}

impl Flown {
    /// The world of a text and the point below p in it (map units from its anchor), as good for a point within the
    /// host's own rounding of p (what was asked last is kept, and asked for again within a tick).
    ///
    /// Over a saddle, a corner with more than 360 degrees of faces round it (the Darb and Penrose tori's inner special
    /// points, 432), the faces fold up and down round the corner, and a point above it is nearer a face folded up than
    /// the corner, one dip on each side. Diving at such a corner, the nearest point jumped from one dip to the other,
    /// some 0.6 heights, at a point of each loop's dive, and back and forth tick after tick in a mirror plane of the
    /// tiling, where the two are as near to the last digits; and every build that's made round it with it: the 3D
    /// frames' finest level, a few tenths of a height across, was built round one and then the other, missing from 47%
    /// of the frames of such a dive. So the point below stays in the dip it was in (walked down to from the last one)
    /// until that's STICK of the height further than the nearest. Walked from a point below in a face next to it it's
    /// the same point, so elsewhere nothing changes.
    pub(crate) fn under(&mut self, text: &str, p: V3) -> Result<Today, String> {
        let same = SAME * p.iter().fold(0.0, |most: f64, x| most.max(x.abs()));
        if let Some((_, kept)) = self.kept_below.iter().find(|(at, kept)| kept.text == text && apart(*at, p) <= same) {
            return Ok(kept.clone());
        }
        let (levels, world) = self.world(text)?;
        let map = &self.map;
        let mut found = map.below(&world, p, None).map_err(|e| format!("the point below: {e:?}"))?;
        // (the kept point nearest this one: of this world's, if it has any)
        let here = self.kept_below.iter().any(|(_, kept)| kept.text == text);
        let last = self
            .kept_below
            .iter()
            .filter(|(_, kept)| !here || kept.text == text)
            .min_by(|a, b| apart(a.0, p).total_cmp(&apart(b.0, p)));
        if let Some((_, last)) = last.filter(|(_, last)| last.below.face != found.face)
            && let Some((face, i, j, _)) = last.nearest(map, levels)
            && let Ok(stay) = map.below(&world, p, Some((face, i, j)))
            && stay.height.abs() <= found.height.abs() * (1.0 + STICK)
        {
            found = stay;
        }
        let today = Today { text: text.to_owned(), world, levels, below: found };
        self.kept_below.insert(0, (p, today.clone()));
        self.kept_below.truncate(KEPT);
        Ok(today)
    }

    /// The world of a text today and the point below the camera itself: its builds go by it
    pub(crate) fn today(&mut self, text: &str, camera: V3) -> Result<Today, String> {
        if let Some((_, today)) = self.kept_below.iter().find(|(at, today)| *at == camera && today.text == text) {
            return Ok(today.clone());
        }
        let mut today = self.under(text, camera)?;
        // (one kept for a point a rounding off: walked to again from there)
        if !self.kept_below.iter().any(|(at, kept)| *at == camera && kept.text == text) {
            let start = Some((today.below.face, today.below.base.0.clone(), today.below.base.1.clone()));
            today.below = self.map.below(&today.world, camera, start).map_err(|e| format!("the point below: {e:?}"))?;
            self.kept_below.insert(0, (camera, today.clone()));
            self.kept_below.truncate(KEPT);
        }
        Ok(today)
    }

    /// From p to the point of the surface below it (map units): what auto scale measures to, and the way down
    pub fn way_down(&mut self, text: &str, p: V3) -> Result<V3, String> {
        let today = self.under(text, p)?;
        Ok([0, 1, 2].map(|k| today.world.rho * today.below.foot[k] - p[k]))
    }

    /// From p to the mesh's own origin (map units), a torus's or a planet's center: what zoom and orbit scale and turn
    /// the drone about, since the map's own origin is the anchor's point, which follows the drone. Infinite past a
    /// float's range.
    pub fn way_to_center(&mut self, text: &str, p: V3) -> Result<V3, String> {
        let (_, world) = self.world(text)?;
        let (map, chart) = (&self.map, self.map.chart());
        let origin = map.asked(|| world.origin(&chart)).map_err(|e| format!("the mesh's center: {e:?}"))?;
        Ok([0, 1, 2].map(|k| origin[k] - p[k]))
    }

    /// If a move from start to end crosses the surface from over it, the heights of its ends (map units, the end's not
    /// over 0), else None
    pub fn crossing(&mut self, text: &str, start: V3, end: V3) -> Result<Option<(f64, f64)>, String> {
        let rho = self.map.rho;
        let today = self.under(text, start)?;
        let over = today.below.height;
        // (a move starting under the surface, or shorter than the height it starts at, can't cross it: its end's point
        // below isn't needed, a millisecond or two on a smooth map)
        if over <= 0.0 || over > length([0, 1, 2].map(|k| end[k] - start[k])) / rho {
            return Ok(None);
        }
        // (through the fold it starts over, though another may be nearer its end: a wall's far side)
        let end =
            self.map.below_from(&today.world, end, &today.below).map_err(|e| format!("the point below: {e:?}"))?;
        let end = end.height;
        Ok((end <= 0.0).then_some((over * rho, end * rho)))
    }

    /// The world j levels finer at the same anchor: a dive's loop, everything in map units k^j times bigger
    pub fn dived(&mut self, text: &str, j: u32) -> Result<String, String> {
        let (levels, world) = self.world(text)?;
        let grow = IBig::from(self.map.k).pow(j as usize);
        let key = self.map.mesh.key(world.face, &(&world.u * &grow), &(&world.v * &grow), &(&world.n * &grow));
        Ok(world_text(levels + i64::from(j), &key))
    }

    /// The world j levels coarser, anchored at the point of its lattice nearest the one below p: a climb's loop. With
    /// it the move of the map's origin to there, in map units before the loop (the drone moves by minus it first).
    pub fn climbed(&mut self, text: &str, j: u32, p: V3) -> Result<(String, V3), String> {
        let today = self.under(text, p)?;
        self.anchored(&today, today.levels - i64::from(j))
    }

    /// The world anchored at its lattice's point nearest the one below p, with the move of the map's origin to there
    /// (map units), once p is further from the anchor than the map's reach (so many units, or of p's heights over the
    /// surface); None until then, or at the anchor still
    pub fn recentered(&mut self, text: &str, p: V3) -> Result<Option<(String, V3)>, String> {
        let today = self.under(text, p)?;
        let reach = self.map.recenter_units.max(today.below.height.abs() * self.map.recenter_heights);
        if length(p) / self.map.rho < reach {
            return Ok(None);
        }
        let (found, step) = self.anchored(&today, today.levels)?;
        Ok((found != text).then_some((found, step)))
    }

    /// The world of a level anchored at the point of its lattice nearest today's point below, and where that is from
    /// today's anchor (map units)
    fn anchored(&self, today: &Today, level: i64) -> Result<(String, V3), String> {
        let (map, chart) = (&self.map, self.map.chart());
        let (face, i, j, across) =
            today.nearest(map, level).ok_or_else(|| format!("no point of level {level} below the drone"))?;
        let step = map
            .asked(|| today.world.offset_at(&chart, face, &i, &j, &across))
            .map_err(|e| format!("a point of level {level}: {e:?}"))?;
        Ok((world_text(level, &map.mesh.key(face, &i, &j, &across)), step.map(|x| map.rho * x)))
    }

    /// The anchor's place in its (first) face, of a level so many cells across: what an endless plane's top is made up
    /// again from
    pub fn anchor(&mut self, text: &str) -> Result<Arc<World>, String> {
        Ok(self.world(text)?.1)
    }
}
