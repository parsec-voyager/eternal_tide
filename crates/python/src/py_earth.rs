//! An Earth of 3D tiles on a sphere map: its tiles, streamed and selected for the map's views (EarthTiles), and what
//! the flight asks of their ground (EarthGround). All in meters from the planet's center, the tiles on the map's own
//! sphere (geo::Globe::Sphere).
//!
//! Every call is from Blender's main thread, which draws and flies; the loader's threads are the engine's, and never
//! take Python's lock.

use super::*;
use eternal_return_earth::content::{Content, Form, Part};
use eternal_return_earth::flight::{Ground, Settings};
use eternal_return_earth::geo::{self, Globe};
use eternal_return_earth::tileset::{Limits, MAX_HOLES, Tileset, View};
use std::cell::RefCell;
use std::time::Instant;

const GLOBE: Globe = Globe::Sphere;

type Triple = (f64, f64, f64);
type Bytes<'py> = Bound<'py, PyByteArray>;

fn triple(v: geo::V3) -> Triple {
    (v[0], v[1], v[2])
}

/// A tile's part as Python's GPU takes it (EarthTiles.take_results())
fn part_out<'py>(
    py: Python<'py>,
    part: &Part,
) -> PyResult<(Bytes<'py>, Bytes<'py>, Bytes<'py>, Option<(Bytes<'py>, u32, u32)>)> {
    let pixels = match &part.pixels {
        // (Blender makes textures from floats alone)
        Some(p) => Some((bytearray_of(py, &p.rgba, |x| (x as f32 / 255.0).to_ne_bytes())?, p.width, p.height)),
        None => None,
    };
    Ok((
        bytearray_of(py, part.positions.as_flattened(), f32::to_ne_bytes)?,
        bytearray_of(py, part.uv.as_flattened(), f32::to_ne_bytes)?,
        bytearray_of(py, part.triangles.as_flattened(), u32::to_ne_bytes)?,
        pixels,
    ))
}

/// A tileset streamed: `source` "google", or a tileset's URL or path; `key` Google's (never in an error's text)
#[pyclass(unsendable)]
pub(crate) struct EarthTiles {
    tiles: Tileset,
}

#[pymethods]
impl EarthTiles {
    #[new]
    #[pyo3(signature = (source, key=None))]
    fn new(source: &str, key: Option<String>) -> EarthTiles {
        EarthTiles {
            tiles: Tileset::new(source, key, Limits::default(), Form { globe: GLOBE, mipmaps: false, made_up: None }),
        }
    }

    /// Takes in what's loaded, for `budget` seconds at most. Each tile is handed to `made(index, center, parts)` for
    /// the GPU: its number, its center, and its parts, each (positions from the center, float32, three a vertex;
    /// texture coordinates, float32, two a vertex, v down; triangles, uint32, three each; its texture as (pixels,
    /// float32, RGBA from 0 to 1, rows from the top; width; height) or None), the arrays as bytearrays.
    fn take_results(&mut self, py: Python<'_>, budget: f64, made: &Bound<'_, PyAny>) -> PyResult<()> {
        let (began, failed) = (Instant::now(), RefCell::new(None));
        let hand_over = |index: usize, content: &Content| -> PyResult<()> {
            let parts = content.parts.iter().map(|part| part_out(py, part)).collect::<PyResult<Vec<_>>>()?;
            made.call1((index, triple(content.center), parts))?;
            Ok(())
        };
        self.tiles.take_results(
            &mut || failed.borrow().is_none() && began.elapsed().as_secs_f64() < budget,
            &mut |index, content| {
                if let Err(error) = hand_over(index, content) {
                    failed.replace(Some(error));
                }
            },
        );
        failed.into_inner().map_or(Ok(()), Err)
    }

    /// The tiles dropped since last asked, by number: asked before take_results(), which can give a number to another
    fn dropped(&mut self) -> Vec<usize> {
        self.tiles.dropped()
    }

    /// Selects the tiles the view called `name` shows, if it's moved enough since the last or tiles came or went, and
    /// asks for those it misses: whether the selection is a new one (shown()). `camera`, `forward` (a unit vector),
    /// `planes` (float64, four numbers each: n.x + d >= 0 inside, from the camera, n unit), `k` (pixels per unit of the
    /// view's tangent), `error` (the most a tile may be off, pixels). `drone`: whether the ground's measured in it;
    /// `around`: the drone's distance to the ground (0 if it isn't known, or the view isn't the drone's), within which
    /// the ground is selected out of view too. `moving`: whether detail its motion smears is left unloaded.
    #[pyo3(signature = (name, camera, forward, planes, k, error, drone, around, moving))]
    fn select(
        &mut self,
        name: String,
        camera: &Bound<'_, PyAny>,
        forward: &Bound<'_, PyAny>,
        planes: &Bound<'_, PyAny>,
        k: f64,
        error: f64,
        drone: bool,
        around: f64,
        moving: bool,
    ) -> PyResult<bool> {
        let planes = numbers::<f64>(planes, "planes", "float64")?.as_chunks::<4>().0.to_vec();
        let (camera, forward) = (floats::<3>(camera, "camera")?, floats::<3>(forward, "forward")?);
        if !camera.iter().chain(&forward).chain(planes.as_flattened()).chain(&[k, error]).all(|x| x.is_finite()) {
            return Err(PyValueError::new_err("a view that isn't finite"));
        }
        let view = View { name, drone, camera, forward, planes, k, target: error };
        Ok(self.tiles.selection(&view, around, moving))
    }

    /// What the view called `name` shows (its last select()): the tiles' numbers; the stand-ins for tiles not in yet,
    /// each its number and what its shader clips it to (float32: three rows of four a hole, MAX_HOLES of them: the
    /// hole's center from the tile's and its first half length, its first axis and the second half length, its second
    /// axis; a half length of -1 for none); and whether they cover the view. None if it's never been selected for.
    fn shown<'py>(
        &self,
        py: Python<'py>,
        name: &str,
    ) -> PyResult<Option<(Vec<usize>, Vec<(usize, Bytes<'py>)>, bool)>> {
        let Some(selection) = self.tiles.shown(name) else { return Ok(None) };
        let mut stand_ins = Vec::new();
        for (index, holes) in &selection.fallbacks {
            let Some(tile) = self.tiles.tile(*index) else { continue };
            let mut rows = [[0.0f32, 0.0, 0.0, -1.0]; 3 * MAX_HOLES];
            for (row, hole) in rows.as_chunks_mut::<3>().0.iter_mut().zip(holes) {
                let f = self.tiles.hole_footprint(tile.mesh.center, *hole);
                let four = |v: [f32; 3], w: f32| [v[0], v[1], v[2], w];
                *row = [four(f.center, f.halves[0]), four(f.axes[0], f.halves[1]), four(f.axes[1], 0.0)];
            }
            stand_ins.push((*index, bytearray_of(py, rows.as_flattened(), f32::to_ne_bytes)?));
        }
        Ok(Some((selection.draw.clone(), stand_ins, selection.complete)))
    }

    /// Where a step from `a` to `b` first meets the ground, as the distance along it, or None
    fn step_meets_ground(&self, a: &Bound<'_, PyAny>, b: &Bound<'_, PyAny>) -> PyResult<Option<f64>> {
        Ok(self.tiles.step_meets_ground(floats(a, "a")?, floats(b, "b")?))
    }

    /// The data providers of the tiles the view called `name` shows, most frequent first
    fn attribution(&self, name: &str) -> String {
        self.tiles.attribution(name)
    }

    /// What to say in a view of tiles that don't load as they should, or None. shows: whether the view shows any
    fn trouble(&self, shows: bool) -> Option<String> {
        self.tiles.trouble(shows)
    }

    /// The tiles, nodes and requests so far, in a line
    fn info(&self) -> String {
        self.tiles.info()
    }
}

/// The ground under one drone (flight::Ground): what's kept from tick to tick of its nearest point and of the valley
/// level its height is measured over. `base`, `valley` and `floor` (flight::Settings) can be set at any time.
#[pyclass(unsendable)]
pub(crate) struct EarthGround {
    ground: Ground,
}

#[pymethods]
impl EarthGround {
    #[new]
    fn new() -> EarthGround {
        EarthGround { ground: Ground::new(Settings::default(), GLOBE) }
    }

    /// The map's settings: the lowest valley level, how far round the valley's looked for, the floor (meters over the
    /// ground; in 0.35.0 and before a share of the lens clip's reach, given to floor_of() and floor_move() with it)
    fn set(&mut self, base: f64, valley: f64, floor: f64) {
        self.ground.settings = Settings { base, valley, floor };
    }

    /// How far `point` is over the ground straight below (negative under it), or None with no tile there
    fn height(&mut self, tiles: &mut EarthTiles, point: &Bound<'_, PyAny>) -> PyResult<Option<f64>> {
        Ok(self.ground.ground_height(&mut tiles.tiles, floats(point, "point")?))
    }

    /// How far `point` is from the nearest ground (negative under it), or None with no tile below
    fn distance(&mut self, tiles: &mut EarthTiles, point: &Bound<'_, PyAny>) -> PyResult<Option<f64>> {
        Ok(self.ground.surface_distance(&mut tiles.tiles, floats(point, "point")?))
    }

    /// The last distance() or floor_move() measured, if it's fresh
    fn measured(&self) -> Option<f64> {
        self.ground.measured()
    }

    /// Once a tick: the valley level under a drone at `point`
    fn follow_base(&mut self, tiles: &mut EarthTiles, point: &Bound<'_, PyAny>) -> PyResult<()> {
        self.ground.follow_base(&mut tiles.tiles, floats(point, "point")?);
        Ok(())
    }

    /// How far `point` is over the valley level: what auto scale measures
    fn base_height(&self, point: &Bound<'_, PyAny>) -> PyResult<f64> {
        Ok(self.ground.base_height(floats(point, "point")?))
    }

    /// The least height auto scale measures at `point`: the floor, or a meter without one
    fn least(&self, point: &Bound<'_, PyAny>) -> PyResult<f64> {
        Ok(self.ground.least(floats(point, "point")?))
    }

    /// The floor over the ground for a drone at `point`, 0 for none
    fn floor_of(&self, point: &Bound<'_, PyAny>) -> PyResult<f64> {
        Ok(self.ground.floor_of(floats(point, "point")?))
    }

    /// The move that takes a drone at `point` out of the floor, or None if it isn't in it
    fn floor_move(&mut self, tiles: &mut EarthTiles, point: &Bound<'_, PyAny>) -> PyResult<Option<Triple>> {
        Ok(self.ground.floor_move(&mut tiles.tiles, floats(point, "point")?).map(triple))
    }
}
