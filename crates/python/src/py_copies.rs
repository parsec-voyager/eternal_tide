//! Maps made of copies of themselves (the engine's copies.rs) for the Blender add-on, which draws the kinds that are
//! nothing but copies on a lattice (the Cantor cubes, the Sierpinski tetrahedron) and flies its drone about them. The
//! add-on keeps where the map is as text on the map's object, so an undo or a file brings it back, and hands it over with
//! every question; what was worked out for the last one is kept here.

use super::*;
use eternal_tide_engine::chart::V3;
use eternal_tide_engine::copies::cells::{Cell, Shape, Whole};
use eternal_tide_engine::copies::digits::copies_map;
use eternal_tide_engine::copies::{Ask, Flown, Place, Rules, pick};
use eternal_tide_engine::surface::Surface;
use eternal_tide_surface::pool::{self, Outcome, pool};
use pyo3::exceptions::PyRuntimeError;
use pyo3::types::PyList;
use serde_json::Value;

/// The pool's name for this engine's jobs, and what they come before: a view with nothing to draw waits for its own
const ENGINE: &str = "copies";
const FIRST: f64 = -1.0e30;
/// The most solids picked (these kinds have none: their pieces have a most of their own)
const MOST: usize = 120_000;
/// A piece's numbers for a shader: its three axes (as long as its side) and its middle, each with a fourth
const NUMBERS: usize = 16;
/// A piece's walls' shades are 5 bits each: so many faces' are in one float32, whole
const FACES_A_FLOAT: u32 = 3;

/// What was picked for a view: each kind's pieces' numbers, the nearest first, and what the next pick is due by
struct Pieces {
    kinds: Vec<Vec<f32>>,
    slack: f64,
    thin: f64,
    nearest: f64,
}

/// (each kind's pieces: float32, sixteen a piece; how far the eye may go; how fine it is; the nearest surface)
type PiecesOut<'py> = (Vec<Bound<'py, PyByteArray>>, f64, f64, f64);

/// 0xRRGGBB, sRGB, as a linear color
fn linear(color: u32) -> [f64; 3] {
    [16, 8, 0].map(|shift| {
        let x = (color >> shift & 255) as f64 / 255.0;
        if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
    })
}

/// A piece as the shader takes it, in units of so many map units
fn told(cell: &Cell, size: f64) -> [f32; NUMBERS] {
    let bits = 5 * FACES_A_FLOAT;
    let walls = [cell.walls & ((1 << bits) - 1), cell.walls >> bits, 0].map(|walls| walls as f32);
    let mut numbers = [0.0; NUMBERS];
    for column in 0..3 {
        for row in 0..3 {
            numbers[4 * column + row] = (cell.turn[row][column] * cell.size / size) as f32;
        }
        numbers[4 * column + 3] = walls[column];
        numbers[12 + column] = (cell.center[column] / size) as f32;
    }
    numbers
}

fn picked(rules: &Rules, wholes: &[usize], ask: &Ask, size: f64) -> Pieces {
    let mut found = pick(rules, ask);
    // (a GPU works out no pixel that's behind what's there already)
    let far = |cell: &Cell| cell.center.iter().map(|x| x * x).sum::<f64>();
    found.cells.sort_unstable_by(|a, b| far(a).total_cmp(&far(b)));
    let kinds = wholes
        .iter()
        .map(|&kind| found.cells.iter().filter(|cell| cell.kind == kind).flat_map(|cell| told(cell, size)).collect());
    Pieces { kinds: kinds.collect(), slack: found.slack, thin: found.thin, nearest: found.nearest }
}

fn point(value: &Bound<'_, PyAny>, name: &str) -> PyResult<V3> {
    let p = floats::<3>(value, name)?;
    if p.iter().all(|x| x.is_finite()) { Ok(p) } else { Err(PyValueError::new_err(format!("{name} must be finite"))) }
}

fn over_0(value: f64, name: &str) -> PyResult<f64> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(PyValueError::new_err(format!("{name} must be over 0, got {value}")))
    }
}

/// A map made of copies of itself, from its file's text (JSON: a `.copies.json`'s `rules`, `center` and `unit`; or an
/// endless digit fractal's, `kind` "fractal", read as one). ValueError for one that can't be flown, or that has solids of
/// its own: only the game draws those.
#[pyclass(frozen, module = "eternal_tide_core._native")]
pub(crate) struct CopiesMap {
    rules: Arc<Rules>,
    /// The kinds with a whole shape
    wholes: Vec<usize>,
    /// The file as it's read: what of a digit fractal's becomes a copies map's
    file: Value,
    start: String,
    flown: Mutex<Option<(String, Flown)>>,
    /// Its number in the workers' pool
    owner: u64,
}

impl CopiesMap {
    fn place(&self, state: &str) -> PyResult<Place> {
        let start: String = state.chars().take(60).collect();
        let bad = |e: String| PyValueError::new_err(format!("not a place in this map: {e}: {start:?}"));
        Place::from_state(&self.rules, &serde_json::from_str(state).map_err(|e| bad(e.to_string()))?).map_err(bad)
    }

    /// The flight at a state, kept from the last question
    fn with<T>(&self, state: &str, look: impl FnOnce(&mut Flown) -> T) -> PyResult<T> {
        // (one a panic left is made anew)
        let mut held = self.flown.lock().unwrap_or_else(|poisoned| {
            let mut held = poisoned.into_inner();
            *held = None;
            held
        });
        let kept = held.take().filter(|(kept, _)| kept == state);
        let kept = match kept {
            Some(kept) => kept,
            None => (state.to_owned(), Flown::new(self.rules.clone(), self.place(state)?)),
        };
        Ok(look(&mut held.insert(kept).1))
    }

    fn text(&self, place: &Place) -> String {
        place.state(&self.rules).to_string()
    }

    /// The state once the flight was changed so, which is the one that's kept from then on
    fn changed(&self, state: &str, change: impl FnOnce(&mut Flown)) -> PyResult<String> {
        let text = self.with(state, |flown| {
            change(flown);
            self.text(flown.place())
        })?;
        if let Ok(mut held) = self.flown.lock()
            && let Some(held) = held.as_mut()
        {
            held.0.clone_from(&text);
        }
        Ok(text)
    }

    #[allow(clippy::too_many_arguments)]
    fn ask(&self, state: &str, eye: V3, reach: f64, thin: f64, least: f64, size: f64) -> PyResult<(Ask, f64)> {
        let (reach, thin) = (over_0(reach, "reach")?, over_0(thin, "thin")?);
        let (least, size) = (over_0(least, "least")?, over_0(size, "size")?);
        Ok((Ask { place: self.place(state)?, eye, reach, thin, least, most: MOST }, size))
    }
}

fn given<'py>(py: Python<'py>, pieces: &Pieces) -> PyResult<PiecesOut<'py>> {
    let kinds = pieces.kinds.iter().map(|numbers| bytearray_of(py, numbers, f32::to_ne_bytes));
    Ok((kinds.collect::<PyResult<Vec<_>>>()?, pieces.slack, pieces.thin, pieces.nearest))
}

/// A map's file as it's read (what of a digit fractal's becomes a copies map's), its rules and where it starts
fn read(text: &str) -> Result<(Value, Arc<Rules>, Place), String> {
    let mut file: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if file.get("kind").and_then(Value::as_str) == Some("fractal") {
        file = copies_map(&file)?;
    }
    let rules = Arc::new(Rules::from_settings(file.get("rules").ok_or("no rules")?)?);
    let part = |k: usize| file.get("center").and_then(|c| c.get(k)).and_then(Value::as_str);
    let center = [part(0), part(1), part(2)].map(|part| part.ok_or("the center: three decimal strings"));
    let [x, y, z] = center;
    let unit = file.get("unit").and_then(Value::as_f64).ok_or("the unit: not a number")?;
    let place = Place::new(&rules, [x?, y?, z?], unit)?;
    Ok((file, rules, place))
}

/// Why the game doesn't open a map made of copies of itself, from its file's text (as CopiesMap takes it, but with solids
/// too), by the rules the game reads it by; None for one it opens. For the exporters, before they write it.
#[pyfunction]
pub(crate) fn copies_problem(text: &str) -> Option<String> {
    read(text).err()
}

#[pymethods]
impl CopiesMap {
    #[new]
    fn new(text: &str) -> PyResult<CopiesMap> {
        let made = || -> Result<CopiesMap, String> {
            let (file, rules, place) = read(text)?;
            let wholes = (0..rules.kinds.len()).filter(|&kind| rules.kinds[kind].whole.is_some()).collect::<Vec<_>>();
            if let Some(kind) = rules.kinds.iter().find(|kind| !kind.solids.is_empty()) {
                return Err(format!("{}: a kind with solids, which only the game draws", kind.name));
            }
            let start = place.state(&rules).to_string();
            Ok(CopiesMap { rules, wholes, file, start, flown: Mutex::new(None), owner: pool::owner() })
        };
        made().map_err(PyValueError::new_err)
    }

    /// Where the map is as its file has it: a state, what every other call takes and those that move the map give back
    #[getter]
    fn start(&self) -> &str {
        &self.start
    }

    /// Whether it goes up for ever
    #[getter]
    fn endless(&self) -> bool {
        self.rules.endless
    }

    /// The map's file as it is at a state (JSON), with everything else the one it was made from had. ValueError so deep
    /// that a float has no such unit
    fn file(&self, state: &str) -> PyResult<String> {
        let (center, unit) = self
            .place(state)?
            .told(&self.rules)
            .ok_or_else(|| PyValueError::new_err("too deep, or too far up, for a map's file"))?;
        let mut file = self.file.clone();
        if let Some(fields) = file.as_object_mut() {
            fields.insert("kind".into(), "copies".into());
            fields.insert("center".into(), center.to_vec().into());
            fields.insert("unit".into(), unit.into());
        }
        Ok(file.to_string())
    }

    /// Each kind's look, in the order pick() gives them: (its shape, "cube" or "tetra"; its lattice as its shader's
    /// #defines; its faces' colors; its copies' shades by their digit, None where there's no copy; under how many pixels a
    /// copy is whole; how many times as big as its copies it is). Colors are linear.
    #[allow(clippy::type_complexity)]
    fn looks<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        let look = |whole: &Whole| {
            let shape = match whole.shape {
                Shape::Cube => "cube",
                Shape::Tetra => "tetra",
            };
            let colors = whole.colors.iter().map(|&color| linear(color)).collect::<Vec<_>>();
            let shades = whole.shades.iter().map(|shade| shade.map(linear)).collect::<Vec<_>>();
            (shape, whole.defines(), colors, shades, whole.pixels, whole.factor)
        };
        PyList::new(py, self.wholes.iter().filter_map(|&kind| self.rules.kinds[kind].whole.as_ref()).map(look))
    }

    /// (how far the surface is from the map point p, the way there: a unit vector), told down to finest (map units); None
    /// right on it
    fn measure(&self, state: &str, p: &Bound<'_, PyAny>, finest: f64) -> PyResult<Option<(f64, V3)>> {
        let p = point(p, "p")?;
        self.with(state, |flown| flown.measure(p, finest))
    }

    /// Whether the straight move from a to b meets the surface: how far along it from each end
    fn crossing(
        &self,
        state: &str,
        a: &Bound<'_, PyAny>,
        b: &Bound<'_, PyAny>,
        finest: f64,
    ) -> PyResult<Option<(f64, f64)>> {
        let (a, b) = (point(a, "a")?, point(b, "b")?);
        self.with(state, |flown| flown.crossing(a, b, finest))
    }

    /// How far along the ray from start along way it first meets what's drawn from there, within far, thin being how many
    /// radians across that is at the least (a pixel); None: nothing. A click's.
    fn seen(
        &self,
        state: &str,
        start: &Bound<'_, PyAny>,
        way: &Bound<'_, PyAny>,
        thin: f64,
        far: f64,
    ) -> PyResult<Option<f64>> {
        let (start, way) = (point(start, "start")?, point(way, "way")?);
        let long = over_0(way.iter().map(|x| x * x).sum::<f64>().sqrt(), "way's length")?;
        self.with(state, |flown| flown.seen(start, way.map(|x| x / long), thin, far))
    }

    /// The state with the map k times as big (a power of two) about its origin, for a drone that's at the map point p then
    fn scaled(&self, state: &str, k: f64, p: &Bound<'_, PyAny>) -> PyResult<String> {
        let p = point(p, "p")?;
        if !(over_0(k, "k")?.log2().fract() == 0.0) {
            return Err(PyValueError::new_err(format!("k must be a power of 2, got {k}")));
        }
        self.changed(state, |flown| {
            flown.rescale(k, [0.0; 3]);
            flown.hold(p);
        })
    }

    /// The state with the map's origin moved to the map point p, where the drone is
    fn moved(&self, state: &str, p: &Bound<'_, PyAny>) -> PyResult<String> {
        let p = point(p, "p")?;
        self.changed(state, |flown| {
            flown.rescale(1.0, p);
            flown.hold([0.0; 3]);
        })
    }

    /// Where another state's origin is in this one's map units, and how many of them one of its units is
    fn finds(&self, state: &str, other: &str) -> PyResult<(V3, f64)> {
        if state == other {
            return Ok(([0.0; 3], 1.0));
        }
        let other = self.place(other)?;
        self.with(state, |flown| flown.place().finds(&self.rules, &other))
    }

    /// What's to be drawn for an eye at a map point, as far as reach (map units), thin being how many radians across it is
    /// at the least (a pixel), and nothing nearer than least being seen (the near plane): (each kind's pieces, the nearest
    /// first; how far the eye may go before something may be missing; thin, or more, if there was too much; how far the
    /// surface is). A piece is sixteen float32, in units of size map units and the map's axes: its x axis, as long as its
    /// side, and the first three walls' shades, its y axis and the others', its z axis and 0, its middle from the eye and 0
    #[allow(clippy::too_many_arguments)]
    fn pick<'py>(
        &self,
        py: Python<'py>,
        state: &str,
        eye: &Bound<'py, PyAny>,
        reach: f64,
        thin: f64,
        least: f64,
        size: f64,
    ) -> PyResult<PiecesOut<'py>> {
        let (ask, size) = self.ask(state, point(eye, "eye")?, reach, thin, least, size)?;
        let pieces = py.detach(|| picked(&self.rules, &self.wholes, &ask, size));
        given(py, &pieces)
    }

    /// pick() on a worker, for the view of that number: finished() has it once it's done. False while its last is under way
    #[allow(clippy::too_many_arguments)]
    fn pick_later(
        &self,
        view: i64,
        state: &str,
        eye: &Bound<'_, PyAny>,
        reach: f64,
        thin: f64,
        least: f64,
        size: f64,
    ) -> PyResult<bool> {
        let key = (self.owner, ENGINE, view);
        if pool().pending(key) {
            return Ok(false);
        }
        let (ask, size) = self.ask(state, point(eye, "eye")?, reach, thin, least, size)?;
        let (rules, wholes) = (self.rules.clone(), self.wholes.clone());
        let work = move || -> Outcome { Ok(Box::new(picked(&rules, &wholes, &ask, size))) };
        pool().submit(key, FIRST, Box::new(work));
        Ok(true)
    }

    /// What pick_later() has done since the last call: [(the view's number, what pick() gives)]. RuntimeError for one that
    /// failed
    fn finished<'py>(&self, py: Python<'py>) -> PyResult<Vec<(i64, PiecesOut<'py>)>> {
        let mut out = Vec::new();
        for done in pool().finished(self.owner, ENGINE) {
            let pieces = done.result.map_err(PyRuntimeError::new_err)?;
            if let Ok(pieces) = pieces.downcast::<Pieces>() {
                out.push((done.key.2, given(py, &pieces)?));
            }
        }
        Ok(out)
    }

    /// Whether a view's pick is waiting or under way
    fn picking(&self, view: i64) -> bool {
        pool().pending((self.owner, ENGINE, view))
    }
}

impl Drop for CopiesMap {
    fn drop(&mut self) {
        pool().forget(self.owner);
    }
}
