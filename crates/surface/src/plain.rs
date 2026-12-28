//! A map's own surface near the drone, plain: the cells of
//! one of its levels, about a quarter of the window across, those near the camera split where the surface bends off
//! them, built round the camera and kept until the view reaches past them. In flight it's built again on a worker
//! and stays as it was until that's done: built in the tick, a smooth chart's took 0.1 to 0.3 s, a freeze at every loop
//! of a dive.

use crate::laid::Laid;
use crate::{Surface, Today};
use dashu::integer::IBig;
use eternal_return_engine::below::{World, cell_place, nearest_point_exact};
use eternal_return_engine::chart::{Chart, V3};
use eternal_return_engine::floor::{self, FloorAsk};
use eternal_return_engine::mesh_pieces;
use eternal_return_engine::tick::Shrink;
use eternal_return_engine::tiling::split_near_flat;
use std::sync::Arc;

/// The surface's cells are split until they bulge no more than this share of their distance from the camera, at most so
/// many times; at most so many cells are walked, no more than so many either way in a face
const FLATNESS: f64 = 1e-3;
const SPLITS: usize = 24;
const MOST_CELLS: usize = 20_000;
const REACH: i64 = 64;
/// Cells split for where the camera was are built again once it has moved this many of its heights, or come down to
/// half its height
const FOLLOW: f64 = 16.0;
/// The cells near the camera are cut into pieces about their distance from it across, down to this share of the drone's
/// height: a cell a quarter of the window across had its depth by the camera off by as much as the levels over it are
/// apart
const SPLIT_TILE: f64 = 0.5;

/// What the surface was built for: the world, the camera then (that world's map units: the mesh is from there), how far
/// it reaches, and if any of its cells were split near the camera, the drone's height then
#[derive(Debug, Clone)]
pub struct Built {
    pub world: Arc<World>,
    pub levels: i64,
    pub center: V3,
    pub window: f64,
    pub split_height: Option<f64>,
}

/// A build asked for: the world with the point below, the camera, how far to reach (map units) and how many cells of
/// the level that is
#[derive(Debug, Clone)]
pub struct Ask {
    pub today: Today,
    pub camera: V3,
    pub window: f64,
    pub cells: f64,
}

/// The level of about `cells` cells to the window where the drone is, no coarser than 0
fn level_of(map: &Surface, today: &Today, window: f64, cells: f64) -> Result<i64, String> {
    let cell = map.level_cell(today)?;
    let wanted = window / cells;
    if !(cell > 0.0 && cell.is_finite()) {
        return Ok(today.levels);
    }
    let steps = (wanted / cell).log2() / (map.k as f64).log2();
    Ok((today.levels as f64 - steps.floor()).max(0.0) as i64)
}

/// The surface built: its mesh, each vertex's color looked up by its face of the host's mesh, and what it was built for
pub fn build(map: &Surface, ask: &Ask) -> Result<(Laid, Built), String> {
    let (today, below) = (&ask.today, &ask.today.below);
    let chart = map.chart();
    let level = level_of(map, today, ask.window, ask.cells)?;
    let m = IBig::from(map.k).pow(level as usize);
    let height = below.height.abs() * map.rho;
    let start = || {
        let (u, v) = cell_place(today.levels, map.k, (&below.base.0, &below.base.1), below.d, level)
            .ok_or("a point below with no place")?;
        let (i, j) = nearest_point_exact(map.mesh.sides(below.face), &u, &v, &m);
        Ok::<_, String>((below.face, i, j))
    };
    let found = {
        let whole = floor::is_whole(&map.mesh, &m, &today.world.n);
        let asked = FloorAsk {
            m: &m,
            scale: map.rho * Shrink::Cells(map.k).shrink_float(level, today.levels),
            camera: ask.camera.map(|x| x / map.rho),
            window: ask.window,
            cap: REACH,
            start: start()?,
            others: Some(&map.search),
            height,
            most_cells: MOST_CELLS,
            flatness: FLATNESS,
            splits: SPLITS,
        };
        let cells = if whole { floor::whole } else { floor::floor };
        map.asked(|| cells(&map.mesh, &chart, &today.world, &asked)).map_err(|e| format!("{e:?}"))?
    };
    let (corners, sizes, of) =
        split_near_flat(found.corners, found.sizes, 3, [0.0; 3], SPLIT_TILE * height, map.constants.split_ratio)
            .map_err(|bad| bad.0)?;
    let looks: Vec<u32> = of.iter().map(|&cell| map.look(found.faces[cell as usize])).collect();
    let corners = corners.iter().map(|&x| x as f32).collect();
    let built = Built {
        world: today.world.clone(),
        levels: today.levels,
        center: ask.camera,
        window: ask.window,
        split_height: found.split.then_some(height),
    };
    Ok((Laid::new(corners, &sizes, &looks, false)?, built))
}

/// Whether the surface needs building again for today's camera and view (map units), wanted as wide as `window`; and
/// where what's built is in today's map: its middle, how many times bigger map units are now than its own
pub fn due(map: &Surface, built: &Built, ask: &Ask, view: f64) -> Result<(bool, V3, f64), String> {
    let (offset, scale) = map
        .asked(|| map.place(&ask.today.world, ask.today.levels, &built.world, built.levels))
        .map_err(|e| format!("{e:?}"))?;
    let middle = [0, 1, 2].map(|a| offset[a] + scale * built.center[a]);
    let moved = {
        let local = [0, 1, 2].map(|a| (ask.camera[a] - offset[a]) / scale - built.center[a]);
        (local[0] * local[0] + local[1] * local[1] + local[2] * local[2]).sqrt()
    };
    let covers = moved + view / scale <= built.window;
    let overbuilt = !(built.window <= map.tunables.overbuilt * (ask.window / scale));
    let nearer = built.split_height.is_some_and(|then| {
        let height = ask.today.below.height.abs() * map.rho / scale;
        moved > FOLLOW * height || height < 0.5 * then
    });
    Ok((!covers || overbuilt || nearer, middle, scale))
}

impl Surface {
    /// A cell of the world's own level where the drone is (map units): [`Surface::cell_at`] the point below's base
    pub fn level_cell(&self, today: &Today) -> Result<f64, String> {
        let below = &today.below;
        self.cell_at(&today.world, below.face, &below.base.0, &below.base.1)
    }

    /// A cell of the world's own level at a face's point (i, j) of it (map units): the geometric mean of its face's
    /// Jacobian's columns there, right at an extraordinary corner (a step of the level out). Zero or not finite where a
    /// face folds flat.
    pub fn cell_at(&self, world: &World, face: usize, i: &IBig, j: &IBig) -> Result<f64, String> {
        match self.chart() {
            Chart::Flat(flat) => Ok(mesh_pieces::level_cell(flat, world, face, i, j)),
            Chart::Smooth(smooth) => {
                let (a, b, _twist) = self.asked(|| smooth.frame(face, i, j, &world.n)).map_err(|e| format!("{e:?}"))?;
                let norm = |d: V3| (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                Ok(world.rho * (norm(a) * norm(b)).sqrt())
            }
        }
    }
}
