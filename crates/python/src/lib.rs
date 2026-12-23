//! The Python binding of the Eternal Tide Core, imported as `eternal_return_core._native`.
//!
//! The pure-Python package `eternal_return_core` re-exports these names, so they mirror its API exactly: the same
//! classes, constructor arguments and attribute names, with vectors as tuples of floats and quaternions as
//! (w, x, y, z).
//!
//! This module runs inside Blender, where a Rust panic would take the whole application down. So every input is
//! checked here and bad ones raise `TypeError` (wrong kind of value) or `ValueError` (right kind, out of range);
//! the core's math itself never panics. All objects are immutable: a validated `DroneParams` can't be broken
//! afterwards by assigning a bad field.

#![forbid(unsafe_code)]

use dashu::integer::{IBig, UBig};
use dashu::rational::RBig;
use eternal_return_core::{InvalidInput, physics, rates};
use eternal_return_engine::numbers::{ExactPoint, Q5};
use eternal_return_engine::{
    bars, below, cell_floor, cells, chart, floor, frames, giant, giants, inside, keep, layout, level, mesh,
    mesh_giants, motion, near, patch, pieces, records, rule, settle, smooth, tick, tiling, view,
};
use pyo3::IntoPyObjectExt;
use pyo3::buffer::PyBuffer;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyByteArray, PyBytes, PyDict, PyString, PyTuple};
use std::collections::BTreeMap;
use std::sync::Mutex;

mod py_convert;
mod py_drone;
mod py_earth;
mod py_features;
mod py_flight;
mod py_floor;
mod py_levels;
mod py_pieces;
mod py_shapes;
mod py_smooth;
mod py_sphere;
mod py_surface;

use py_convert::*;
use py_drone::*;
use py_earth::*;
use py_features::*;
use py_flight::*;
use py_floor::*;
use py_levels::*;
use py_pieces::*;
use py_shapes::*;
use py_smooth::*;
use py_sphere::*;
use py_surface::*;

/// The Eternal Tide Core's compiled engine: drone physics and stick rates in f64.
#[pymodule]
mod _native {
    #[pymodule_export]
    use super::{
        CellFloor, CellGiants, CellMotif, EarthGround, EarthTiles, FloorRecords, Lattice, LevelTiles, MeshTopology,
        PiecesShape, PlanetTiles, PyCommands, PyDrone, PyDroneParams, PyDroneState, PyFeatures, PyMotion, PyScene,
        PyStickSettings, PySticks, SmoothChart, SpherePlan, SphereWorld, Surface, SurfaceWorld, actual_rate, bar_at,
        bar_at_tiles, cell_inside, cells_floor, clip_half_planes, euler_xyz, face_topology, flight_mode_params,
        floor_decide, floor_measure, frames_due, giant_level, giant_pieces, lay_out_pieces, level_bars, level_children,
        level_from_point, level_keep_near, level_lattice_given, level_lattice_near, level_place_roots,
        level_side_offsets, mesh_lattice_near, patch_derivatives, patch_evaluate, patch_newton, patch_side_newton,
        patch_taylor_steps, patch_values, quat_from_euler_xyz, ring_giant_level, sphere_defines, split_near,
        split_near_flat, split_shells, step, sticks_to_commands, surface_below, surface_cells, surface_floor,
        view_shown,
    };

    use pyo3::prelude::*;

    #[pymodule_init]
    fn init(m: &Bound<'_, PyModule>) -> PyResult<()> {
        // What the level calls take beyond their first version: a smooth chart for level_keep_near
        m.add("LEVEL_SMOOTH", true)?;
        // giant_level takes float_within
        m.add("GIANT_FLOATS", true)?;
        // The names of a sphere's shader's rows, as SpherePlan.rows() gives them
        m.add("SPHERE_ROWS", eternal_return_engine::sphere_plan::SPHERE_ROWS)?;
        m.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
