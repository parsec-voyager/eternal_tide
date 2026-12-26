//! A surface map flown by the core (eternal_return_surface): the add-on hands over the map's data once and, each tick,
//! where the drone is; what comes back is what changed of what's drawn, as the arrays Blender keeps.

use super::*;
use eternal_return_surface::floor::Look;
use eternal_return_surface::flown::{Ask, Flown};
use eternal_return_surface::frames;
use eternal_return_surface::laid::{self, Laid};
use eternal_return_surface::pool::pool;
use eternal_return_surface::{complete, shape, sphere};
use pyo3::exceptions::PyRuntimeError;

/// What draws a part of a map: its own surface, a level of design, a giant level of its frames (each its number)
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Plain,
    Level(i64),
    Giant(i64),
}

/// What's drawn now of a map: each part's vertices' looks, which of its colors each has
type Looks = BTreeMap<Part, Vec<u32>>;

fn laid_out<'py>(py: Python<'py>, laid: &Laid) -> PyResult<Bound<'py, PyTuple>> {
    (
        laid.looks.len(),
        bytearray_of(py, &laid.vertices, f32::to_ne_bytes)?,
        bytearray_of(py, &laid.corner_verts, i32::to_ne_bytes)?,
        bytearray_of(py, &laid.face_starts, i32::to_ne_bytes)?,
        bytearray_of(py, &laid.edges, i32::to_ne_bytes)?,
        bytearray_of(py, &laid.corner_edges, i32::to_ne_bytes)?,
    )
        .into_pyobject(py)
}

/// The solids of a map's 3D frames, from their pieces' text (JSON: the map's data's "frames" "pieces"); `bent`, those
/// along edges in two straight halves, as Blender draws them on a surface that bends between their posts
fn frames_shape(pieces: &str, bent: bool) -> PyResult<mesh_giants::GiantShape> {
    let read = || Ok(shape::halved(&shape::pieces(&serde_json::from_str(pieces).map_err(|e| e.to_string())?)?, bent));
    read().map_err(|e: String| PyValueError::new_err(e))
}

/// A surface map flown: its data's text (JSON: the add-on's map_data.py, `surface::complete`'s form), what it leaves
/// out worked out. ValueError for one that can't be flown.
#[pyclass(frozen, module = "eternal_return_core._native")]
pub(crate) struct SurfaceMap {
    flown: Mutex<(Flown, Looks)>,
}

#[pymethods]
impl SurfaceMap {
    #[new]
    fn new(py: Python<'_>, text: &str) -> PyResult<SurfaceMap> {
        let map = py
            .detach(|| {
                eternal_return_surface::Surface::completed(serde_json::from_str(text).map_err(|e| e.to_string())?)
            })
            .map_err(|e: String| PyValueError::new_err(e))?;
        Ok(SurfaceMap { flown: Mutex::new((Flown::new(Arc::new(map)), Looks::new())) })
    }

    /// How near the camera draws anything (map units: its clip start), for the ticks from now on: levels of design whose
    /// bars are too thin to show there aren't built (0, as at first: down to the drone's height).
    fn set_near(&self, near: f64) {
        self.lock().0.near = near;
    }

    /// A tick of everything the map draws on its surface: its world's text, the camera (map units from the anchor), how
    /// far the drone sees (map units), the share of that the floor is drawn out to, how many cells of the plain surface
    /// make that, how the levels are drawn ((focal, half_width, outline, radius, min_bar_px, fade), or None for none),
    /// the time (s), whether it's a flight's start, whether builds go to the workers, and how long those made here may
    /// take before those that only better a level wait (s).
    ///
    /// Returns (the plain surface's mesh if it's to be written, (its middle, its scale), None or the levels': (written
    /// [(d, shown, mesh or None)], recolored [(d, shown)], freed [d], places [(d, middle, scale)], the tint (d, whether
    /// it's an outline strip, its paint) or None, the levels finest first)). A mesh is (how many vertices, their places
    /// from the middle, each face corner's vertex, each face's first corner, the edges, each face corner's edge).
    #[pyo3(signature = (text, camera, view, window, cells, look, now, first, workers, budget))]
    #[allow(clippy::too_many_arguments)]
    fn tick<'py>(
        &self,
        py: Python<'py>,
        text: &str,
        camera: &Bound<'py, PyAny>,
        view: f64,
        window: f64,
        cells: f64,
        look: Option<(f64, f64, f64, f64, f64, Vec<f64>)>,
        now: f64,
        first: bool,
        workers: bool,
        budget: f64,
    ) -> PyResult<Bound<'py, PyTuple>> {
        let look = look.map(|(focal, half_width, outline, radius, min_bar_px, fade)| Look {
            focal,
            half_width,
            outline,
            radius,
            min_bar_px,
            fade,
        });
        let camera = floats::<3>(camera, "camera")?;
        let ask = Ask { text, camera, view, window, cells, look: look.as_ref(), now, first, workers, budget };
        // (without Python's lock: a start's builds take seconds)
        let ticked = py.detach(|| self.lock().0.tick(&ask)).map_err(PyRuntimeError::new_err)?;
        let mut kept = self.lock();
        let looks = &mut kept.1;
        let plain = ticked.plain.as_ref().map(|laid| laid_out(py, laid)).transpose()?;
        let levels = match ticked.levels {
            Some(drawn) => {
                for d in &drawn.freed {
                    looks.remove(&Part::Level(*d));
                }
                let mut written = Vec::with_capacity(drawn.written.len());
                for (d, shown, laid) in drawn.written {
                    written.push((d, shown, laid.as_ref().map(|laid| laid_out(py, laid)).transpose()?));
                    match laid {
                        Some(laid) => looks.insert(Part::Level(d), laid.looks),
                        None => looks.remove(&Part::Level(d)),
                    };
                }
                let tint = drawn.tint.map(|(d, (strip, paint))| (d, strip, paint));
                Some((written, drawn.recolored, drawn.freed, drawn.places, tint, drawn.pushed).into_pyobject(py)?)
            }
            None => None,
        };
        if let Some(laid) = ticked.plain {
            looks.insert(Part::Plain, laid.looks);
        }
        (plain, ticked.plain_place, levels).into_pyobject(py)
    }

    /// Each vertex's color (RGBA, float32) of level d as drawn, or of the plain surface (None), from a table of its
    /// colors (RGBA, float32): a level's by its bars' codes (each paint's bar, outline strip and both blended), the
    /// surface's by the map's faces. None where nothing is drawn.
    #[pyo3(signature = (d, table))]
    fn colors<'py>(
        &self,
        py: Python<'py>,
        d: Option<i64>,
        table: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyByteArray>>> {
        self.colored(py, d.map_or(Part::Plain, Part::Level), table)
    }

    /// Each vertex's color (RGBA, float32) of the frames' giant level as drawn, from a table of its pieces' colors at
    /// the level's turn (RGBA, float32, a piece each in the map's order). None where nothing is drawn.
    fn giant_colors<'py>(
        &self,
        py: Python<'py>,
        level: i64,
        table: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyByteArray>>> {
        self.colored(py, Part::Giant(level), table)
    }

    /// The map's 3D frames' pieces (their text, as the map's data has them), or None for none: every level starts over,
    /// nothing drawn
    #[pyo3(signature = (pieces, bent=false))]
    fn set_frames(&self, pieces: Option<&str>, bent: bool) -> PyResult<()> {
        let shape = pieces.map(|pieces| frames_shape(pieces, bent)).transpose()?;
        let mut kept = self.lock();
        kept.0.set_frames(shape);
        kept.1.retain(|part, _| !matches!(part, Part::Giant(_)));
        Ok(())
    }

    // Where the drone is. A world is its text, a point three floats, map units from the world's anchor.

    /// From p to the point of the surface below it, map units
    fn way_down(&self, text: &str, p: &Bound<'_, PyAny>) -> PyResult<[f64; 3]> {
        self.lock().0.way_down(text, floats::<3>(p, "p")?).map_err(PyRuntimeError::new_err)
    }

    /// From p to the mesh's own origin (a torus's center), map units, infinite past a float's range
    fn way_to_center(&self, text: &str, p: &Bound<'_, PyAny>) -> PyResult<[f64; 3]> {
        self.lock().0.way_to_center(text, floats::<3>(p, "p")?).map_err(PyRuntimeError::new_err)
    }

    /// If a move from start to end crosses the surface from over it, the heights of its ends (map units), else None
    fn crossing(&self, text: &str, start: &Bound<'_, PyAny>, end: &Bound<'_, PyAny>) -> PyResult<Option<(f64, f64)>> {
        let (start, end) = (floats::<3>(start, "start")?, floats::<3>(end, "end")?);
        self.lock().0.crossing(text, start, end).map_err(PyRuntimeError::new_err)
    }

    /// The world levels finer at the same anchor (a dive's loop)
    fn dived(&self, text: &str, levels: u32) -> PyResult<String> {
        self.lock().0.dived(text, levels).map_err(PyRuntimeError::new_err)
    }

    /// The world levels coarser, anchored under p (a climb's loop), and the move of the map's origin to there, in map
    /// units before the loop
    fn climbed(&self, text: &str, levels: u32, p: &Bound<'_, PyAny>) -> PyResult<(String, [f64; 3])> {
        self.lock().0.climbed(text, levels, floats::<3>(p, "p")?).map_err(PyRuntimeError::new_err)
    }

    /// The world anchored under p and the move of the map's origin to there (map units), if p has left its anchor's
    /// neighborhood, else None
    fn recentered(&self, text: &str, p: &Bound<'_, PyAny>) -> PyResult<Option<(String, [f64; 3])>> {
        self.lock().0.recentered(text, floats::<3>(p, "p")?).map_err(PyRuntimeError::new_err)
    }

    /// The anchor's place, (face, I, J), in the first face it's on
    fn anchor<'py>(&self, py: Python<'py>, text: &str) -> PyResult<(usize, Bound<'py, PyAny>, Bound<'py, PyAny>)> {
        let world = self.lock().0.anchor(text).map_err(PyRuntimeError::new_err)?;
        Ok((world.face, int_out(py, &world.u)?, int_out(py, &world.v)?))
    }

    /// The surface's points at faces' (u, v) (int64 and float64 each), in the mesh's own units: float64, three a point
    fn points<'py>(
        &self,
        py: Python<'py>,
        faces: &Bound<'py, PyAny>,
        u: &Bound<'py, PyAny>,
        v: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyByteArray>> {
        let faces = numbers::<i64>(faces, "faces", "int64")?;
        let (u, v) = (numbers::<f64>(u, "u", "float64")?, numbers::<f64>(v, "v", "float64")?);
        let found = py.detach(|| self.lock().0.map.points(&faces, &u, &v)).map_err(PyValueError::new_err)?;
        points_out(py, &found)
    }

    /// Whether (x, y) of a cell of a kind (0 a square, 1 a triangle face's upright half of one) is clear of the design
    fn clear(&self, kind: i64, x: f64, y: f64) -> bool {
        self.lock().0.map.clear(kind, [x, y])
    }

    /// A tick of the map's 3D frames, after its own (tick()) at the same camera: text and camera as there; how
    /// they're drawn, `look`: ((first_level, count, phases), (build, ahead, margin, fine, exact_from, window), fade or
    /// None); how far the drone sees (map units), its camera's `axes` (its right, up and back in map units, unit, the
    /// columns: nine numbers row by row) or None, and the `tangents` of its half angles across and up or None; the time
    /// (s), whether it's in flight (not a flight's start), whether builds go to the workers, and how long those made
    /// here may take (s).
    ///
    /// Returns (freed [level], written [(level, positions, frames (4 x 4, column by column), refs)], shown [(level,
    /// positions or None (as they were written), whether each point is shown)], places [(level, origin, scale)], the
    /// giant levels' giants [(level, whose turn of its pieces' colors it is, mesh as tick()'s, or None)] and
    /// giant_places [(level, middle, scale)]).
    #[pyo3(signature = (text, camera, look, sees, axes, tangents, now, flying, workers, budget))]
    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    fn frames_tick<'py>(
        &self,
        py: Python<'py>,
        text: &str,
        camera: &Bound<'py, PyAny>,
        look: FramesLook,
        sees: f64,
        axes: Option<[f64; 9]>,
        tangents: Option<(f64, f64)>,
        now: f64,
        flying: bool,
        workers: bool,
        budget: f64,
    ) -> PyResult<Bound<'py, PyTuple>> {
        let eye = axes.map(|axes| frames::Eye { axes, tangents: tangents.map(|(across, up)| [across, up]) });
        let ask = frames::Ask { sees, eye, now, flying, workers, budget };
        let camera = floats::<3>(camera, "camera")?;
        let drawn = py
            .detach(|| self.lock().0.frames_tick(text, camera, &frames_look(look), &ask))
            .map_err(PyRuntimeError::new_err)?;
        frames_drawn(py, drawn, &mut self.lock().1)
    }

    /// The levels drawn, the builds still to write, and the jobs that wait and that run (every map's)
    fn counts(&self) -> (usize, usize, usize, usize) {
        let (drawn, ready) = self.lock().0.levels.counts();
        let (waiting, running) = pool().counts();
        (drawn, ready, waiting, running)
    }
}

/// Each vertex's color of a part as drawn, from a table of its colors (None: nothing of it is drawn)
fn colored<'py>(
    py: Python<'py>,
    looks: &Looks,
    part: Part,
    table: &Bound<'py, PyAny>,
) -> PyResult<Option<Bound<'py, PyByteArray>>> {
    let table: Vec<f32> = numbers(table, "table", "float32")?;
    let Some(looks) = looks.get(&part) else { return Ok(None) };
    let found = laid::colors(looks, &table).ok_or_else(|| PyValueError::new_err("a table short of colors"))?;
    Ok(Some(bytearray_of(py, &found, f32::to_ne_bytes)?))
}

/// How a map's 3D frames are drawn, as Python has it: ((first_level, count, phases), (build, ahead, margin, fine,
/// exact_from, window), fade or None)
type FramesLook = ((i64, usize, i64), (f64, f64, f64, f64, f64, f64), Option<(f64, f64)>);

fn frames_look(look: FramesLook) -> frames::Look {
    let ((first, count, phases), (build, ahead, margin, fine, exact_from, window), fade) = look;
    let fade = fade.map(|(near, far)| [near, far]);
    frames::Look { first, build, ahead, margin, fade, fine, exact_from, window, count, phases }
}

/// What a tick of the frames changed, as Python takes it (SurfaceMap.frames_tick()), the giant levels' looks kept
fn frames_drawn<'py>(py: Python<'py>, drawn: frames::Drawn, looks: &mut Looks) -> PyResult<Bound<'py, PyTuple>> {
    let written = drawn
        .written
        .iter()
        .map(|(level, points)| {
            Ok((
                *level,
                bytearray_of(py, &points.positions, f32::to_ne_bytes)?,
                bytearray_of(py, &points.frames, f32::to_ne_bytes)?,
                bytearray_of(py, &points.refs, i32::to_ne_bytes)?,
            ))
        })
        .collect::<PyResult<Vec<_>>>()?;
    let shown = drawn
        .shown
        .iter()
        .map(|(level, places, shown)| {
            let places = places.as_ref().map(|places| bytearray_of(py, places, f32::to_ne_bytes)).transpose()?;
            Ok((*level, places, bytearray_of(py, shown, |s| [s as u8])?))
        })
        .collect::<PyResult<Vec<_>>>()?;
    let mut giants = Vec::with_capacity(drawn.giants.len());
    for (level, turn, laid) in drawn.giants {
        giants.push((level, turn, laid.as_ref().map(|laid| laid_out(py, laid)).transpose()?));
        match laid {
            Some(laid) => looks.insert(Part::Giant(level), laid.looks),
            None => looks.remove(&Part::Giant(level)),
        };
    }
    (drawn.freed, written, shown, drawn.places, giants, drawn.giant_places).into_pyobject(py)
}

/// A sphere map's 3D frames flown by the core, of their pieces
#[pyclass(frozen, module = "eternal_return_core._native")]
pub(crate) struct SphereFrames {
    flown: Mutex<(sphere::Frames, Looks)>,
}

impl SphereFrames {
    fn lock(&self) -> std::sync::MutexGuard<'_, (sphere::Frames, Looks)> {
        self.flown.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[pymethods]
impl SphereFrames {
    /// (their pieces' text, JSON, and whether those along edges are bent: as SurfaceMap.set_frames() takes them)
    #[new]
    #[pyo3(signature = (pieces, bent=false))]
    fn new(pieces: &str, bent: bool) -> PyResult<SphereFrames> {
        Ok(SphereFrames { flown: Mutex::new((sphere::Frames::new(frames_shape(pieces, bent)?), Looks::new())) })
    }

    /// A tick of them in the map's world (a SphereWorld): the camera, and `lifted`, as the sphere sees it (over 3D
    /// tiles), in map units; the rest, and what it returns, as SurfaceMap.frames_tick()
    #[pyo3(signature = (world, camera, lifted, look, sees, axes, tangents, now, flying, workers, budget))]
    #[allow(clippy::too_many_arguments)]
    fn tick<'py>(
        &self,
        py: Python<'py>,
        world: &Bound<'py, SphereWorld>,
        camera: &Bound<'py, PyAny>,
        lifted: &Bound<'py, PyAny>,
        look: FramesLook,
        sees: f64,
        axes: Option<[f64; 9]>,
        tangents: Option<(f64, f64)>,
        now: f64,
        flying: bool,
        workers: bool,
        budget: f64,
    ) -> PyResult<Bound<'py, PyTuple>> {
        let eye = axes.map(|axes| frames::Eye { axes, tangents: tangents.map(|(across, up)| [across, up]) });
        let ask = frames::Ask { sees, eye, now, flying, workers, budget };
        let (camera, lifted) = (floats::<3>(camera, "camera")?, floats::<3>(lifted, "lifted")?);
        let mut kept = self.lock();
        let (flown, looks) = &mut *kept;
        let drawn =
            flown.tick(&world.get().kept, camera, lifted, &frames_look(look), &ask).map_err(PyRuntimeError::new_err)?;
        frames_drawn(py, drawn, looks)
    }

    /// Each vertex's color of a giant level as drawn, as SurfaceMap.giant_colors()
    fn giant_colors<'py>(
        &self,
        py: Python<'py>,
        level: i64,
        table: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyByteArray>>> {
        colored(py, &self.lock().1, Part::Giant(level), table)
    }
}

impl SurfaceMap {
    fn colored<'py>(
        &self,
        py: Python<'py>,
        part: Part,
        table: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyByteArray>>> {
        colored(py, &self.lock().1, part, table)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, (Flown, Looks)> {
        // (one tick at a time, Blender's main thread's: a poisoned lock is a tick that panicked, whose map is still
        // whole enough to be asked again)
        self.flown.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

// ----- a mesh made ready to be a map (the add-on's tile_object.py and layout.py), and a map's file -----

/// A map's data (SurfaceMap()'s text) with all it leaves out written out: what a host that reads files flies
#[pyfunction]
pub(crate) fn surface_map_file(py: Python<'_>, text: &str) -> PyResult<String> {
    py.detach(|| {
        let mut data = serde_json::from_str(text).map_err(|e| e.to_string())?;
        complete::complete(&mut data)?;
        Ok(data.to_string())
    })
    .map_err(|e: String| PyValueError::new_err(e))
}

/// A mesh's faces from its corners (int64, a face after another) and how many each has (int64)
fn faces_of(corners: &Bound<'_, PyAny>, sides: &Bound<'_, PyAny>) -> PyResult<Vec<Vec<usize>>> {
    let corners = numbers::<i64>(corners, "corners", "int64")?;
    let sides = numbers::<i64>(sides, "sides", "int64")?;
    let mut rest = corners.iter().map(|&c| c as usize);
    let faces: Vec<Vec<usize>> = sides.iter().map(|&k| rest.by_ref().take(k.max(0) as usize).collect()).collect();
    if faces.iter().zip(&sides).any(|(face, &k)| face.len() as i64 != k) || rest.next().is_some() {
        return Err(PyValueError::new_err("corners that don't fit the faces"));
    }
    Ok(faces)
}

fn points_out<'py>(py: Python<'py>, points: &[[f64; 3]]) -> PyResult<Bound<'py, PyByteArray>> {
    floats_out(py, points.as_flattened())
}

/// Each vertex's point on the surface a map flies of a mesh (float64, three a vertex): its positions (float64), its
/// faces' corners and sides (int64), and its chart ("bilinear", "catmull_clark", "loop" or "stam_loop")
#[pyfunction]
pub(crate) fn surface_points<'py>(
    py: Python<'py>,
    positions: &Bound<'py, PyAny>,
    corners: &Bound<'py, PyAny>,
    sides: &Bound<'py, PyAny>,
    chart: &str,
) -> PyResult<Bound<'py, PyByteArray>> {
    let positions = eternal_return_surface::triples(&numbers::<f64>(positions, "positions", "float64")?);
    let faces = faces_of(corners, sides)?;
    let found = py.detach(|| complete::vertex_points(&faces, &positions, chart)).map_err(PyValueError::new_err)?;
    points_out(py, &found)
}

/// `complete::fitted`: the positions a mesh's vertices are to have for its smooth surface to go through
/// the ones it's given at them (surface_points()'s arguments, any smooth chart): (positions, float64; how far the
/// surface still is from the furthest; how many rounds it took)
#[pyfunction]
pub(crate) fn surface_fitted<'py>(
    py: Python<'py>,
    positions: &Bound<'py, PyAny>,
    corners: &Bound<'py, PyAny>,
    sides: &Bound<'py, PyAny>,
) -> PyResult<(Bound<'py, PyByteArray>, f64, usize)> {
    let positions = eternal_return_surface::triples(&numbers::<f64>(positions, "positions", "float64")?);
    let faces = faces_of(corners, sides)?;
    let found = py.detach(|| complete::fitted(faces, &positions)).map_err(PyValueError::new_err)?;
    Ok((points_out(py, &found.points)?, found.miss, found.rounds))
}

/// tiling::face_topology(): a mesh's faces as Blender takes them, from each polygon's corner count (sizes, int64),
/// fanned or not: (corner_vert, face_starts, edges (two corners each), corner_edge), each a bytearray of int32.
#[pyfunction]
#[allow(clippy::type_complexity)]
pub(crate) fn face_topology<'py>(
    py: Python<'py>,
    sizes: &Bound<'py, PyAny>,
    fan: bool,
) -> PyResult<(Bound<'py, PyByteArray>, Bound<'py, PyByteArray>, Bound<'py, PyByteArray>, Bound<'py, PyByteArray>)> {
    let sizes = numbers::<i64>(sizes, "sizes", "int64")?;
    let found = py.detach(|| tiling::face_topology(&sizes, fan)).map_err(|error| PyValueError::new_err(error.0))?;
    Ok((
        bytearray_of(py, &found.corner_vert, i32::to_ne_bytes)?,
        bytearray_of(py, &found.face_starts, i32::to_ne_bytes)?,
        bytearray_of(py, &found.edges, i32::to_ne_bytes)?,
        bytearray_of(py, &found.corner_edge, i32::to_ne_bytes)?,
    ))
}
