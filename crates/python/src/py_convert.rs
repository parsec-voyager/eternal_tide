//! Conversions between Python's values and the core's: checked numbers, vectors per axis, arrays through the
//! buffer protocol and back as bytearrays, exact numbers (big integers, rationals, Q(sqrt 5)).

use super::*;

pub(crate) const AXIS_NAMES: [&str; 4] = ["throttle", "yaw", "pitch", "roll"];
pub(crate) const ROTATION_AXIS_NAMES: [&str; 3] = ["yaw", "pitch", "roll"];

pub(crate) fn value_error(error: InvalidInput) -> PyErr {
    PyValueError::new_err(error.0)
}

pub(crate) fn type_name(value: &Bound<'_, PyAny>) -> String {
    value.get_type().name().map(|name| name.to_string()).unwrap_or_else(|_| "?".to_owned())
}

/// Reads exactly `N` floats from any sequence or iterable (tuple, list, Blender's `mathutils.Vector` and
/// `mathutils.Quaternion`, which is also (w, x, y, z)). Stops after `N + 1` items, so an endless iterator gives
/// a clean error instead of a hang.
pub(crate) fn floats<const N: usize>(value: &Bound<'_, PyAny>, name: &str) -> PyResult<[f64; N]> {
    let wrong_type =
        || PyTypeError::new_err(format!("{name} must be a sequence of {N} numbers, got {}", type_name(value)));
    // Strings are iterable but never vectors.
    if value.is_instance_of::<PyString>() || value.is_instance_of::<PyBytes>() {
        return Err(wrong_type());
    }
    let items = value.try_iter().map_err(|_| wrong_type())?;
    let mut out = [0.0; N];
    let mut count = 0;
    for item in items {
        let item = item?;
        if count == N {
            return Err(PyValueError::new_err(format!("{name} must have exactly {N} numbers, got more")));
        }
        out[count] = item
            .extract::<f64>()
            .map_err(|_| PyTypeError::new_err(format!("{name}[{count}] must be a number, got {}", type_name(&item))))?;
        count += 1;
    }
    if count != N {
        return Err(PyValueError::new_err(format!("{name} must have exactly {N} numbers, got {count}")));
    }
    Ok(out)
}

/// Python's own repr of a tuple of floats, so reprs read the way Python prints numbers (`1e-05`, `nan`).
pub(crate) fn tuple_repr(py: Python<'_>, values: &[f64]) -> PyResult<String> {
    Ok(PyTuple::new(py, values)?.repr()?.to_string())
}

/// Calls `apply(axis, value)` for every entry of a per-axis mapping (a dict or any object with `.items()`),
/// rejecting axis names outside `allowed` so a typo like `"rol"` doesn't silently fall back to the default.
pub(crate) fn per_axis(
    mapping: Option<&Bound<'_, PyAny>>,
    name: &str,
    allowed: &[&str],
    mut apply: impl FnMut(&str, &Bound<'_, PyAny>) -> PyResult<()>,
) -> PyResult<()> {
    let Some(mapping) = mapping else { return Ok(()) };
    if mapping.is_none() {
        return Ok(());
    }
    let items = mapping.call_method0("items").map_err(|_| {
        PyTypeError::new_err(format!("{name} must be a dict keyed by axis name, got {}", type_name(mapping)))
    })?;
    for item in items.try_iter()? {
        let (axis, value): (String, Bound<'_, PyAny>) = item?
            .extract()
            .map_err(|_| PyTypeError::new_err(format!("{name} must be a dict with axis-name (str) keys")))?;
        if !allowed.contains(&axis.as_str()) {
            return Err(PyValueError::new_err(format!(
                "unknown axis {axis:?} in {name}; expected one of {}",
                allowed.join(", ")
            )));
        }
        apply(&axis, &value)?;
    }
    Ok(())
}

pub(crate) fn number(value: &Bound<'_, PyAny>, name: &str) -> PyResult<f64> {
    value
        .extract::<f64>()
        .map_err(|_| PyTypeError::new_err(format!("{name} must be a number, got {}", type_name(value))))
}

pub(crate) fn boolean(value: &Bound<'_, PyAny>, name: &str) -> PyResult<bool> {
    value
        .extract::<bool>()
        .map_err(|_| PyTypeError::new_err(format!("{name} must be a bool, got {}", type_name(value))))
}

// ----- The endless-map engine -----
//
// Its builds take and give flat arrays. They come in through Python's buffer protocol (a numpy array, read without
// numpy's own C interface, which the stable ABI this wheel is built for has no part in) and go back as bytearrays
// for `numpy.frombuffer` to wrap, writable and uncopied. While a build runs, Python's lock is let go: builds are
// called from worker threads, and the flight's own thread must not wait for them.

/// A flat array of numbers from anything with a buffer of them (a C-contiguous numpy array of the right dtype).
pub(crate) fn numbers<T: Element + Copy>(value: &Bound<'_, PyAny>, name: &str, kind: &str) -> PyResult<Vec<T>> {
    let wrong = |_| PyTypeError::new_err(format!("{name} must be an array of {kind}, got {}", type_name(value)));
    let buffer = PyUntypedBuffer::get(value).map_err(wrong)?;
    // An empty array may say it's anywhere: Python's array.array gives a constant's address, by its build on a T's
    // boundary or off it, and into_typed() refuses what's off it
    if buffer.item_count() == 0 && buffer.item_size() == size_of::<T>() && T::is_compatible_format(buffer.format()) {
        return Ok(Vec::new());
    }
    buffer.into_typed::<T>().map_err(wrong)?.to_vec(value.py())
}

pub(crate) fn bytearray_of<'py, const N: usize, T: Copy>(
    py: Python<'py>,
    values: &[T],
    bytes: impl Fn(T) -> [u8; N],
) -> PyResult<Bound<'py, PyByteArray>> {
    // Written straight into the bytearray's own memory: a level's points are megabytes
    PyByteArray::new_with(py, values.len() * N, |raw| {
        for (chunk, &value) in raw.as_chunks_mut::<N>().0.iter_mut().zip(values) {
            *chunk = bytes(value);
        }
        Ok(())
    })
}

pub(crate) fn floats_out<'py>(py: Python<'py>, values: &[f64]) -> PyResult<Bound<'py, PyByteArray>> {
    bytearray_of(py, values, f64::to_ne_bytes)
}

// ----- a map's surface, made once, and what's asked of it -----

/// A whole number of any size as a Python int.
pub(crate) fn int_out<'py>(py: Python<'py>, value: &IBig) -> PyResult<Bound<'py, PyAny>> {
    let (sign, size) = value.clone().into_parts();
    let text = format!("{}{:x}", if sign == dashu::base::Sign::Negative { "-" } else { "" }, size);
    py.import("builtins")?.getattr("int")?.call1((text, 16))
}
