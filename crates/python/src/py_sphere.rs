//! A sphere map of either layout, the cube's or the icosahedron's: its world (SphereWorld), what its floor's shader is
//! given (SpherePlan, sphere_defines), and a planet's tiles under its motif (PlanetTiles).
//!
//! Python's lock is kept throughout: a flight's tick asks all of this, and its thread, having let go of the lock, waits
//! for a worker thread to give it back, often longer than the call took.

use super::*;
use eternal_return_engine::{planet, sphere_chart as sphere, sphere_ico, sphere_plan, sphere_sierpinski};
use eternal_return_surface::on_globe;
use eternal_return_surface::sphere::{Globe, Sphere};
use std::collections::HashSet;
use std::sync::MutexGuard;

type Triple = (f64, f64, f64);

fn triple(v: [f64; 3]) -> Triple {
    (v[0], v[1], v[2])
}

fn no_place(what: &str) -> PyErr {
    PyValueError::new_err(format!("a sphere's {what} that floats can't hold"))
}

/// Loops by 2^k at a time, k from a loop factor
fn power_of(k: usize) -> PyResult<usize> {
    if k < 1 << 16 { Ok(k) } else { Err(PyValueError::new_err("a loop by more than 2^65535")) }
}

/// A sphere map's world (`sphere_world::World`, `sphere_ico::IcoWorld`) from its text, rho map units a unit: N = 2^n
/// units and the anchor, a lattice point of the cube or the icosahedron, whose place on the sphere is the origin of map
/// coordinates. Points and directions are three floats in them. recenter(), dive() and climb() move it.
#[pyclass(frozen)]
pub(crate) struct SphereWorld {
    pub(crate) kept: Arc<Mutex<Sphere>>,
}

impl SphereWorld {
    fn lock(&self) -> PyResult<MutexGuard<'_, Sphere>> {
        self.kept.lock().map_err(|_| PyValueError::new_err("the sphere's lock was poisoned"))
    }
}

#[pymethods]
impl SphereWorld {
    #[new]
    pub(crate) fn new(text: &str, rho: f64) -> PyResult<Self> {
        let globe = Globe::from_text(text, rho);
        let globe = globe.ok_or_else(|| PyValueError::new_err(format!("no sphere's world: {text:?}")))?;
        Ok(SphereWorld { kept: Arc::new(Mutex::new(Sphere::new(globe))) })
    }

    /// "cube" or "ico"
    #[getter]
    pub(crate) fn layout(&self) -> PyResult<&'static str> {
        Ok(on_globe!(&self.lock()?.globe, _w, world, pieces => world::LAYOUT))
    }

    #[getter]
    pub(crate) fn n(&self) -> PyResult<i64> {
        Ok(on_globe!(&self.lock()?.globe, w, world, pieces => w.n))
    }

    #[getter]
    pub(crate) fn rho(&self) -> PyResult<f64> {
        Ok(on_globe!(&self.lock()?.globe, w, world, pieces => w.rho))
    }

    pub(crate) fn text(&self) -> PyResult<String> {
        Ok(on_globe!(&self.lock()?.globe, w, world, pieces => w.text()))
    }

    /// The sphere's normal at the anchor
    pub(crate) fn normal(&self) -> PyResult<Triple> {
        Ok(triple(on_globe!(&self.lock()?.globe, w, world, pieces => w.normal())))
    }

    /// How far p is over the sphere (negative inside)
    pub(crate) fn height(&self, p: &Bound<'_, PyAny>) -> PyResult<f64> {
        let p = floats::<3>(p, "p")?;
        Ok(on_globe!(&self.lock()?.globe, w, world, pieces => world::height(w, p)))
    }

    /// The unit direction from p toward the sphere's center
    pub(crate) fn down(&self, p: &Bound<'_, PyAny>) -> PyResult<Triple> {
        let p = floats::<3>(p, "p")?;
        Ok(triple(on_globe!(&self.lock()?.globe, w, world, pieces => world::down(w, p))))
    }

    /// How far along the ray c + t r the sphere is first hit (t), infinite if it isn't
    pub(crate) fn ray_hit(&self, c: &Bound<'_, PyAny>, r: &Bound<'_, PyAny>) -> PyResult<f64> {
        let (c, r) = (floats::<3>(c, "c")?, floats::<3>(r, "r")?);
        Ok(on_globe!(&self.lock()?.globe, w, world, pieces => world::ray_hit(w, c, r)))
    }

    /// Moves the anchor to the lattice point below p if p is more than reach units from it: the move of the map's
    /// origin (the drone moves by minus it), or None
    pub(crate) fn recenter(&self, p: &Bound<'_, PyAny>, reach: f64) -> PyResult<Option<Triple>> {
        let p = floats::<3>(p, "p")?;
        let mut kept = self.lock()?;
        let offset = on_globe!(&mut kept.globe, w, world, pieces => world::recenter(w, p, reach));
        if offset.is_some() {
            kept.moved();
        }
        Ok(offset.map(triple))
    }

    /// A dive loop by 2^k: the unit halved k times, everything in map units twice as big each time
    pub(crate) fn dive(&self, k: usize) -> PyResult<()> {
        let k = power_of(k)?;
        let mut kept = self.lock()?;
        on_globe!(&mut kept.globe, w, world, pieces => world::dive(w, k));
        kept.moved();
        Ok(())
    }

    /// A climb loop by 2^k, the anchor first moved to the nearest point of the 2^k times coarser lattice below p: the
    /// move of the map's origin before the loop (as recenter()'s), or None, the world as it was, for one that can't
    /// climb that far
    pub(crate) fn climb(&self, k: usize, p: &Bound<'_, PyAny>) -> PyResult<Option<Triple>> {
        let (k, p) = (power_of(k)?, floats::<3>(p, "p")?);
        let mut kept = self.lock()?;
        let offset = on_globe!(&mut kept.globe, w, world, pieces => world::climb(w, k, p));
        if offset.is_some() {
            kept.moved();
        }
        Ok(offset.map(triple))
    }

    /// What the floor's shader draws of a motif ("sierpinski" or "stars") from a camera, a SpherePlan: pixel_angle the
    /// radians a pixel spans, clip_end how far the view reaches; over a planet, handoff is its finest texel (radians)
    /// and how many of those the coarsest motif level over it has a cell across
    #[pyo3(signature = (motif, camera, pixel_angle, clip_end, handoff=None))]
    pub(crate) fn plan(
        &self,
        motif: &str,
        camera: &Bound<'_, PyAny>,
        pixel_angle: f64,
        clip_end: f64,
        handoff: Option<(f64, f64)>,
    ) -> PyResult<SpherePlan> {
        let camera = floats::<3>(camera, "camera")?;
        let handoff = handoff.map(|(finest_texel, handoff)| planet::Handoff { finest_texel, handoff });
        let over = handoff.as_ref();
        let mut kept = self.lock()?;
        // One for each layout and motif: the engine's plans are of a type each, told apart here once
        macro_rules! planned {
            ($plan:ty, $w:expr, $of:ident) => {
                <$plan>::with_planet($w, camera, pixel_angle, clip_end, over).and_then(|plan| {
                    Some(SpherePlan {
                        height: plan.height,
                        on_planet: plan.on_planet,
                        levels: plan.levels.clone(),
                        level_rows: {
                            let mut rows = $of::level_buffer(&plan)?.concat();
                            rows.resize(4 * sphere_sierpinski::LEVEL_ROWS * sphere_plan::MAX_LEVELS, 0.0);
                            rows
                        },
                        fold: $of::fold_matrix(&plan.fold),
                        rows: Box::new(move |frame| $of::sphere_rows(&plan, frame).concat()),
                    })
                })
            };
        }
        match (&mut kept.globe, motif) {
            (Globe::Cube(w), "stars") => planned!(sphere_plan::Plan<sphere_plan::CubeStars>, w, sphere_plan),
            (Globe::Cube(w), sphere_sierpinski::MOTIF) => {
                planned!(sphere_plan::Plan<sphere_sierpinski::Carpet>, w, sphere_plan)
            }
            (Globe::Ico(w), "stars") => planned!(sphere_ico::IcoPlan<sphere_ico::IcoStars>, w, sphere_ico),
            (Globe::Ico(w), sphere_sierpinski::MOTIF) => {
                planned!(sphere_ico::IcoPlan<sphere_sierpinski::Gasket>, w, sphere_ico)
            }
            _ => return Err(PyValueError::new_err(format!("no sphere's motif: {motif:?}"))),
        }
        .ok_or_else(|| no_place("view"))
    }
}

/// What a sphere's floor's shader is given for a view (`sphere_plan::Plan`, `sphere_ico::IcoPlan`): kept while the
/// camera stays about there, its rows() asked for every frame
#[pyclass(frozen)]
pub(crate) struct SpherePlan {
    /// The camera's height over the sphere
    #[pyo3(get)]
    height: f64,
    /// Whether the planet is under the levels drawn (no level of the motif covers the view)
    #[pyo3(get)]
    on_planet: bool,
    /// The levels drawn per pixel, coarse to fine
    #[pyo3(get)]
    levels: Vec<usize>,
    level_rows: Vec<f32>,
    fold: [f32; 16],
    #[allow(clippy::type_complexity)]
    rows: Box<dyn Fn(&sphere_plan::Frame) -> Vec<f32> + Send + Sync>,
}

#[pymethods]
impl SpherePlan {
    /// The level buffer's rows, LEVEL_ROWS of 4 float32 a level
    pub(crate) fn level_rows<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyByteArray>> {
        bytearray_of(py, &self.level_rows, f32::to_ne_bytes)
    }

    /// The anchor's fold as the shader's matrix, 16 float32
    pub(crate) fn fold<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyByteArray>> {
        bytearray_of(py, &self.fold, f32::to_ne_bytes)
    }

    /// The sphere buffer's rows for a frame, 4 float32 each, named by SPHERE_ROWS (the planet's as without one): the
    /// camera, a pixel's size in clip coordinates, the fog's five rows, the way to the sun, the main pass's size and
    /// the tile pass's, and whether the sphere's depth is behind everything
    pub(crate) fn rows<'py>(
        &self,
        py: Python<'py>,
        camera: &Bound<'py, PyAny>,
        pixel_size: &Bound<'py, PyAny>,
        fog: &Bound<'py, PyAny>,
        sun_direction: &Bound<'py, PyAny>,
        tiles: &Bound<'py, PyAny>,
        behind: bool,
    ) -> PyResult<Bound<'py, PyByteArray>> {
        let mut fog_rows = [[0.0; 4]; 5];
        for (row, out) in fog_rows.iter_mut().enumerate() {
            *out = floats::<4>(&fog.get_item(row)?, "a row of fog")?;
        }
        let frame = sphere_plan::Frame {
            camera: floats::<3>(camera, "camera")?,
            pixel_size: floats::<2>(pixel_size, "pixel_size")?,
            fog: fog_rows,
            sun_direction: floats::<3>(sun_direction, "sun_direction")?,
            tiles: floats::<4>(tiles, "tiles")?,
            behind,
        };
        bytearray_of(py, &(self.rows)(&frame), f32::to_ne_bytes)
    }
}

/// The numbers of a sphere's shader by the names its source has them by: whole numbers, floats, vectors (tuples), and
/// SERIES_TABLE, the chart's series' coefficients from the first (a list). ICO_VERTICES (a list of vectors, the
/// icosahedron's stars') and MAX_LEVELS, the most levels a plan draws, are for the source's own making
#[pyfunction]
pub(crate) fn sphere_defines<'py>(py: Python<'py>, layout: &str, motif: &str) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new(py);
    let vector = |name: &str, v: &[f64]| out.set_item(name, PyTuple::new(py, v)?);
    out.set_item("LEVEL_ROWS", sphere_sierpinski::LEVEL_ROWS)?;
    out.set_item("MAX_LEVELS", sphere_plan::MAX_LEVELS)?;
    out.set_item("PAGE", planet::PAGE)?;
    out.set_item("PAGE_APART", planet::PAGE_APART)?;
    out.set_item("POLE_GUARD", planet::POLE_GUARD)?;
    out.set_item("LAT_GUARD", planet::LAT_GUARD)?;
    let is_ico = match layout {
        sphere_ico::LAYOUT => true,
        eternal_return_engine::sphere_world::LAYOUT => false,
        _ => return Err(PyValueError::new_err(format!("no sphere's layout: {layout:?}"))),
    };
    let walls = if is_ico {
        let chart = sphere_ico::chart_defines();
        out.set_item("SERIES_TABLE", chart.series_table)?;
        out.set_item("TERMS", chart.terms)?;
        out.set_item("FOLD_STEPS", chart.fold_steps)?;
        out.set_item("ROOT3_HALF", chart.root3_half)?;
        out.set_item("INV_ROOT3", chart.inv_root3)?;
        chart.walls
    } else {
        out.set_item("SERIES_TABLE", sphere::A_RANCIC[1..sphere_plan::GPU_TERMS].to_vec())?;
        out.set_item("TERMS", sphere_plan::GPU_TERMS)?;
        out.set_item("FOLD_STEPS", sphere::FOLD_STEPS)?;
        for (name, z) in [("MOBIUS_DET", sphere::MOBIUS_DET), ("CC", sphere::CC), ("I13", sphere::I13)] {
            vector(name, &[z.re, z.im])?;
        }
        sphere::WALLS
    };
    for (k, wall) in walls.iter().enumerate() {
        vector(&format!("WALL{k}"), wall)?;
    }
    match motif {
        sphere_sierpinski::MOTIF => {
            let d = sphere_sierpinski::defines();
            for (name, value) in [
                ("SHOW_FROM", d.show_from),
                ("SHOW_FULL", d.show_full),
                ("OUTLINE", d.outline),
                ("OUTLINE_SKEW", d.outline_skew),
                ("OUTLINE_MIN", d.outline_min),
                ("OUTLINE_MAX", d.outline_max),
            ] {
                out.set_item(name, value)?;
            }
            vector("INK", &d.ink)?;
        }
        "stars" => {
            let d = sphere_plan::defines();
            for (name, value) in [
                ("STAR", d.star),
                ("S_HALF", d.s_half),
                ("LINE", d.line),
                ("GAP", d.gap),
                ("RING", d.ring),
                ("RING_DIAGONAL", d.ring_diagonal),
                ("SUN_OUTER", d.sun_outer),
                ("SUN_INNER", d.sun_inner),
                ("FINEST_PIXELS", d.finest_pixels),
                ("HALF_RING", d.half_ring),
                ("STAR_HALF_WIDTH", d.star_half_width),
                ("SUN_POINTS", d.sun_points),
            ] {
                out.set_item(name, value)?;
            }
            for k in 0..4 {
                vector(&format!("SQUARE{k}"), &d.square[k])?;
                vector(&format!("TIP{k}"), &d.tip[k])?;
            }
            vector("GOLD", &d.gold)?;
            vector("SUN", &d.sun)?;
            if is_ico {
                let d = sphere_ico::IcoStars::defines();
                for (name, value) in [
                    ("ROSETTE_OUTER", d.rosette_outer),
                    ("ROSETTE_INNER", d.rosette_inner),
                    ("BAR_SKEW", d.bar_skew),
                    ("BAR_FROM", d.bar_from),
                    ("TILE_REACH", d.tile_reach),
                ] {
                    out.set_item(name, value)?;
                }
                vector("N15", &d.n15)?;
                vector("INNER15", &d.inner15)?;
                for (k, v) in d.v_domain.iter().enumerate() {
                    vector(&format!("V_DOMAIN{k}"), v)?;
                }
                let vertices: Vec<Triple> = sphere::ico_geometry().vertices.iter().map(|&v| triple(v)).collect();
                out.set_item("ICO_VERTICES", vertices)?;
            }
        }
        _ => return Err(PyValueError::new_err(format!("no sphere's motif: {motif:?}"))),
    }
    Ok(out)
}

type TileKey = (i64, i64, i64);

/// A planet's image as tiles (`planet::Grid`) and which of them are in which of an atlas's slots (`planet::Slots`): a
/// tile's size in texels, level 0's columns and rows, the levels, and the atlas's slots each way. A tile is (level,
/// row, column).
#[pyclass(frozen)]
pub(crate) struct PlanetTiles {
    grid: planet::Grid,
    across: usize,
    slots: Mutex<planet::Slots>,
}

impl PlanetTiles {
    fn lock(&self) -> PyResult<MutexGuard<'_, planet::Slots>> {
        self.slots.lock().map_err(|_| PyValueError::new_err("the planet's lock was poisoned"))
    }
}

#[pymethods]
impl PlanetTiles {
    #[new]
    pub(crate) fn new(tile: i64, columns: i64, rows: i64, levels: i64, across: usize) -> PyResult<Self> {
        let fits = (1..=1 << 20).contains(&tile)
            && (1..=1 << 10).contains(&columns)
            && (1..=1 << 10).contains(&rows)
            && (1..=20).contains(&levels)
            && (1..=1 << 10).contains(&across);
        let grid = planet::Grid { tile, columns, rows, levels };
        let slots = if fits { planet::Slots::new(grid, across * across) } else { None };
        let slots = slots.ok_or_else(|| PyValueError::new_err("a planet's tiles that fit no atlas"))?;
        Ok(PlanetTiles { grid, across, slots: Mutex::new(slots) })
    }

    /// The finest level's texel, in radians
    #[getter]
    pub(crate) fn finest_texel(&self) -> f64 {
        self.grid.finest_texel()
    }

    /// The page table's entries across, and down for each level (`planet::PAGE`)
    #[getter]
    pub(crate) fn page(&self) -> usize {
        planet::PAGE
    }

    /// How many tiles have been placed
    #[getter]
    pub(crate) fn loads(&self) -> PyResult<u64> {
        Ok(self.lock()?.loads)
    }

    /// The tiles a view needs (`planet::view_tiles`), coarse levels first, each level's from the view's middle out: on
    /// a SphereWorld from a camera, its rays by columns (a pixel at clip coordinates (x, y) looks along x rays[0] +
    /// y rays[1] + rays[2]), a pixel's size in clip coordinates, and bias, how many levels coarser than a texel a pixel;
    /// no more than the atlas can hold (`planet::fitting`)
    pub(crate) fn view(
        &self,
        world: &Bound<'_, SphereWorld>,
        camera: &Bound<'_, PyAny>,
        rays: &Bound<'_, PyAny>,
        pixel_size: &Bound<'_, PyAny>,
        bias: f64,
    ) -> PyResult<Vec<TileKey>> {
        let camera = floats::<3>(camera, "camera")?;
        let mut columns = [[0.0; 3]; 3];
        for (k, column) in columns.iter_mut().enumerate() {
            *column = floats::<3>(&rays.get_item(k)?, "a ray")?;
        }
        let pixel_size = floats::<2>(pixel_size, "pixel_size")?;
        let (normal, kappa, rho, n) =
            on_globe!(&world.get().lock()?.globe, w, world, pieces => (w.normal(), w.kappa(), w.rho, w.n));
        let tiles =
            planet::view_tiles(&self.grid, camera, normal, kappa, rho, n, &columns, pixel_size, bias, planet::GRID);
        Ok(planet::fitting(&self.grid, tiles, self.across * self.across))
    }

    /// A new frame, whose view needs these tiles (those in are kept for it); level 0's, every one of which is always
    /// in, go first. Returns the tiles that aren't in yet, in turn
    pub(crate) fn needed(&self, view: Vec<TileKey>) -> PyResult<Vec<TileKey>> {
        let mut slots = self.lock()?;
        slots.touch(&view);
        let mut seen = HashSet::new();
        let all = slots.pinned().into_iter().chain(view);
        Ok(all.filter(|key| !slots.has(key) && seen.insert(*key)).collect())
    }

    /// Places for these tiles, one after another, [(tile, slot)], as far as slots can be spared: the least recently
    /// used given up, none that's in view
    pub(crate) fn place(&self, tiles: Vec<TileKey>, view: Vec<TileKey>) -> PyResult<Vec<(TileKey, usize)>> {
        let view: HashSet<TileKey> = view.into_iter().collect();
        let mut slots = self.lock()?;
        Ok(tiles.into_iter().map_while(|key| slots.place(key, &view).map(|slot| (key, slot))).collect())
    }

    /// The shader's page table if it has changed since it was last asked for: 4 float32 an entry, PAGE entries a row,
    /// PAGE rows a level; else None
    pub(crate) fn pages<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyByteArray>>> {
        let mut slots = self.lock()?;
        if !slots.changed {
            return Ok(None);
        }
        bytearray_of(py, slots.pages().as_flattened(), f32::to_ne_bytes).map(Some)
    }

    /// The shader's uPlanet and uPlanetGrid (`planet::planet_rows`)
    pub(crate) fn rows(&self, on_planet: bool, n: i64, bias: f64) -> [[f64; 4]; 2] {
        planet::planet_rows(&self.grid, on_planet, n, bias, self.across)
    }
}
