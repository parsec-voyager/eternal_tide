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

use dashu::integer::IBig;
use eternal_return_core::{InvalidInput, physics, rates};
use eternal_return_engine::{mesh_giants, tiling};
use pyo3::buffer::{Element, PyUntypedBuffer};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyByteArray, PyBytes, PyDict, PyString, PyTuple};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

mod py_convert;
mod py_copies;
mod py_drone;
mod py_earth;
mod py_features;
mod py_flight;
mod py_mandelbrot;
mod py_map;
mod py_sphere;

use py_convert::*;
use py_copies::*;
use py_drone::*;
use py_earth::*;
use py_features::*;
use py_flight::*;
use py_mandelbrot::*;
use py_map::*;
use py_sphere::*;

/// The Eternal Tide Core's compiled engine: drone physics and stick rates in f64.
#[pymodule]
mod _native {
    #[pymodule_export]
    use super::{
        CopiesMap, EarthGround, EarthTiles, MandelbrotOrbit, MandelbrotPlace, PlanetTiles, PyCommands, PyDrone,
        PyDroneParams, PyDroneState, PyFeatures, PyScene, PyStickSettings, PySticks, SphereFrames, SpherePlan,
        SphereWorld, SurfaceMap, actual_rate, copies_problem, euler_xyz, face_topology, flight_mode_params,
        quat_from_euler_xyz, sphere_defines, step, sticks_to_commands, surface_fitted, surface_map_file,
        surface_points,
    };

    use pyo3::prelude::*;

    #[pymodule_init]
    fn init(m: &Bound<'_, PyModule>) -> PyResult<()> {
        // The names of a sphere's shader's rows, as SpherePlan.rows() gives them
        m.add("SPHERE_ROWS", eternal_return_engine::sphere_plan::SPHERE_ROWS)?;
        m.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
