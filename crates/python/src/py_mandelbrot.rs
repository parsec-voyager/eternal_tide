//! A Mandelbrot floor's exact numbers (the engine's mandelbrot.rs) for the Blender add-on, which draws it: where the
//! floor is in the complex plane, kept in the map's object as text, and the reference orbit each pixel is drawn as an
//! offset from, with its search and its skip-ahead tables.

use super::*;
use eternal_return_engine::mandelbrot::{CENTER_MARGIN, Fixed, Mapping, References, frexp, needed_bits, skip_tables};
use eternal_return_engine::numbers::ldexp;

/// The most bits a center is taken with, and the furthest its scale's exponent from 0: a zoom of 1e30000
const MOST_BITS: i64 = 100_000;

/// A whole number from hex, as Python's `f"{n:#x}"` writes it ("-0x1f")
fn whole(text: &str) -> Option<IBig> {
    let (negative, rest) = text.strip_prefix('-').map_or((false, text), |rest| (true, rest));
    let size = IBig::from_str_radix(rest.strip_prefix("0x").unwrap_or(rest), 16).ok().filter(|n| *n >= IBig::ZERO)?;
    Some(if negative { -size } else { size })
}

fn hex(value: &IBig) -> String {
    let (sign, size) = value.clone().into_parts();
    format!("{}0x{size:x}", if sign == dashu::base::Sign::Negative { "-" } else { "" })
}

/// An exact c as text: "re im bits", (re + i im) / 2^bits in hex
fn text_of(c: &Fixed) -> String {
    format!("{} {} {}", hex(&c.re), hex(&c.im), c.bits)
}

fn over_0(value: f64, name: &str) -> PyResult<f64> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(PyValueError::new_err(format!("{name} must be over 0, got {value}")))
    }
}

fn point(value: &Bound<'_, PyAny>, name: &str) -> PyResult<[f64; 2]> {
    let p = floats::<2>(value, name)?;
    if p.iter().all(|x| x.is_finite()) { Ok(p) } else { Err(PyValueError::new_err(format!("{name} must be finite"))) }
}

/// Where a floor is in the complex plane, exactly: c at map point p is center + units * (p - anchor). As the map's
/// object keeps it: the center's text ("re im bits": (re + i im) / 2^bits, in hex), the anchor (x, y) and the units'
/// text ("mantissa exponent"). ValueError for texts that aren't one.
#[pyclass(frozen, module = "eternal_return_core._native")]
pub(crate) struct MandelbrotPlace {
    mapping: Mapping,
}

#[pymethods]
impl MandelbrotPlace {
    #[new]
    fn new(center: &str, anchor: &Bound<'_, PyAny>, scale: &str) -> PyResult<MandelbrotPlace> {
        let bad = |what: &str, text: &str| {
            let start: String = text.chars().take(60).collect();
            PyValueError::new_err(format!("not a Mandelbrot floor's {what}: {start:?}"))
        };
        let read_center = || {
            let mut parts = center.split_whitespace();
            let (re, im) = (whole(parts.next()?)?, whole(parts.next()?)?);
            let bits = parts.next()?.parse::<i64>().ok().filter(|bits| (0..=MOST_BITS).contains(bits))?;
            parts.next().is_none().then_some(Fixed { re, im, bits })
        };
        let read_scale = || {
            let (mantissa, exponent) = scale.trim().split_once(' ')?;
            let mantissa = mantissa.parse::<f64>().ok().filter(|m| m.is_finite() && *m > 0.0)?;
            let exponent = exponent.trim().parse::<i64>().ok().filter(|e| e.abs() <= MOST_BITS)?;
            Some((mantissa, exponent))
        };
        let center = read_center().ok_or_else(|| bad("center", center))?;
        let (mantissa, exponent) = read_scale().ok_or_else(|| bad("scale", scale))?;
        Ok(MandelbrotPlace { mapping: Mapping { center, anchor: point(anchor, "anchor")?, mantissa, exponent } })
    }

    /// A new floor's: center (re, im) at the anchor, units_per_meter complex units a meter.
    #[staticmethod]
    fn made(center: &Bound<'_, PyAny>, units_per_meter: f64, anchor: &Bound<'_, PyAny>) -> PyResult<MandelbrotPlace> {
        let (mantissa, exponent) = frexp(over_0(units_per_meter, "units_per_meter")?);
        let bits = CENTER_MARGIN + ((-units_per_meter.log2()).ceil() as i64).max(0);
        let center = Fixed { re: IBig::ZERO, im: IBig::ZERO, bits }.plus(point(center, "center")?);
        Ok(MandelbrotPlace { mapping: Mapping { center, anchor: point(anchor, "anchor")?, mantissa, exponent } })
    }

    /// (the center's text, the anchor, the units' text), what `MandelbrotPlace()` takes
    fn texts(&self) -> (String, (f64, f64), String) {
        let m = &self.mapping;
        (text_of(&m.center), m.anchor.into(), format!("{:?} {}", m.mantissa, m.exponent))
    }

    /// The place once the drone was scaled by k about pivot (a map point): the floor's scaled by k about it too, so the
    /// view stays the same through a loop.
    fn looped(&self, k: f64, pivot: &Bound<'_, PyAny>) -> PyResult<MandelbrotPlace> {
        let pivot = point(pivot, "pivot")?;
        let Mapping { center, anchor, mantissa, exponent } = &self.mapping;
        let mut mapping = Mapping { center: center.clone(), anchor: *anchor, mantissa: *mantissa, exponent: *exponent };
        mapping.scale(over_0(k, "k")?, pivot, pivot);
        if mapping.exponent.abs() > MOST_BITS || !mapping.mantissa.is_finite() || mapping.mantissa <= 0.0 {
            return Err(PyValueError::new_err("a zoom past what a Mandelbrot floor holds"));
        }
        Ok(MandelbrotPlace { mapping })
    }

    /// Complex units a meter (0 past a float's range).
    fn units(&self) -> f64 {
        ldexp(self.mapping.mantissa, self.mapping.exponent)
    }

    fn log2_units(&self) -> f64 {
        self.mapping.log2_units()
    }

    /// The complex units height meters are, in units of 2^exponent: a float at any depth.
    fn units_scaled(&self, height: f64, exponent: i64) -> f64 {
        ldexp(self.mapping.mantissa * height, self.mapping.exponent.saturating_sub(exponent))
    }

    /// The exact c at a map point, as text ("re im bits").
    fn c_at(&self, at: &Bound<'_, PyAny>) -> PyResult<String> {
        Ok(text_of(&self.mapping.c_at(point(at, "point")?)))
    }
}

/// A floor's reference orbit, kept near the point below the drone from frame to frame.
#[pyclass(frozen, module = "eternal_return_core._native")]
pub(crate) struct MandelbrotOrbit {
    references: Mutex<References>,
}

impl MandelbrotOrbit {
    fn with<T>(&self, look: impl FnOnce(&mut References) -> T) -> PyResult<T> {
        let mut held =
            self.references.lock().map_err(|_| PyValueError::new_err("the orbit was left half worked out"))?;
        Ok(look(&mut held))
    }
}

#[pymethods]
impl MandelbrotOrbit {
    #[new]
    fn new() -> MandelbrotOrbit {
        MandelbrotOrbit { references: Mutex::new(References::default()) }
    }

    /// A frame's share of the next orbit and the search for a longer-lived one: below, the map point under the drone,
    /// at units_per_height complex units a drone height, each pixel given up to iterations. True where the orbit drawn
    /// by is another one than before.
    fn update(
        &self,
        py: Python<'_>,
        place: &MandelbrotPlace,
        below: &Bound<'_, PyAny>,
        units_per_height: f64,
        iterations: usize,
    ) -> PyResult<bool> {
        let below = place.mapping.c_at(point(below, "below")?);
        over_0(units_per_height, "units_per_height")?;
        if needed_bits(units_per_height.log2()) > MOST_BITS {
            return Err(PyValueError::new_err("a zoom past what a Mandelbrot floor holds"));
        }
        py.detach(|| self.with(|held| held.update(&below, units_per_height, iterations).is_some()))
    }

    /// How many values the orbit has (0 with none yet).
    #[getter]
    fn length(&self) -> PyResult<usize> {
        self.with(|held| held.reference.as_ref().map_or(0, |orbit| orbit.values.len()))
    }

    /// The orbit's values for a texture width texels wide, a complex number a texel, its last row filled up with 0s:
    /// float32 pairs.
    fn values<'py>(&self, py: Python<'py>, width: usize) -> PyResult<Bound<'py, PyByteArray>> {
        if !(1..=1 << 16).contains(&width) {
            return Err(PyValueError::new_err(format!("width must be 1 to 65536, got {width}")));
        }
        let values = self.with(|held| {
            let orbit = held.reference.as_ref().map_or(&[][..], |orbit| &orbit.values);
            let mut out = vec![[0f32; 2]; orbit.len().div_ceil(width) * width];
            for (texel, z) in out.iter_mut().zip(orbit) {
                *texel = z.map(|x| x as f32);
            }
            out
        })?;
        bytearray_of(py, values.as_flattened(), f32::to_ne_bytes)
    }

    /// The camera's c (over a map point) from the orbit's, in units of 2^exponent: (re, im). None with no orbit yet.
    fn offset(&self, place: &MandelbrotPlace, at: &Bound<'_, PyAny>, exponent: i64) -> PyResult<Option<(f64, f64)>> {
        let here = place.mapping.c_at(point(at, "point")?);
        self.with(|held| held.reference.as_ref().map(|orbit| here.minus_scaled(&orbit.c, exponent).into()))
    }

    /// Skip-ahead tables for the orbit, for pixels whose c is up to c_max from its own: (factors, four float32 an
    /// entry; log2 of their radii, a float32 an entry; rows of 1024 entries; single steps; the span levels are packed
    /// by; levels; log2 of the biggest radius of a jump). None for an orbit too short for any.
    #[allow(clippy::type_complexity)]
    fn skip_tables<'py>(
        &self,
        py: Python<'py>,
        c_max: f64,
    ) -> PyResult<Option<(Bound<'py, PyByteArray>, Bound<'py, PyByteArray>, usize, usize, usize, usize, f64)>> {
        let tables = py.detach(|| self.with(|held| skip_tables(&held.reference.as_ref()?.values, c_max)))?;
        let Some(t) = tables else { return Ok(None) };
        let (ab, log_r) = (bytearray_of(py, &t.ab, f32::to_ne_bytes)?, bytearray_of(py, &t.log_r, f32::to_ne_bytes)?);
        Ok(Some((ab, log_r, t.rows, t.count, t.span, t.levels, t.max_log_r)))
    }
}
