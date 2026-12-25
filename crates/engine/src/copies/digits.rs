//! The endless digit fractals' map files (`.fractal.json`: the Sierpinski tetrahedron, the Cantor cubes, as the add-on
//! exported them until 24 December 2026) read as copies maps: the same fractal, the same size, seen from the same place
//! ([`copies_map`]). What says how its cells opened up as they were neared isn't taken over: here nothing does (cells.rs).
//!
//! There a cell is told by its digits, one a level, from an anchor in whole numbers. Here the home piece is the cell
//! that holds the map's origin some levels up, past all that's in view, so all about the start is as it is there; above
//! that the digits were made up on the climb, and are here by the seed.

use super::cells::Shape;
use dashu::base::{Abs, Signed};
use dashu::integer::IBig;
use dashu::rational::RBig;
use serde_json::{Value, json};

/// The home piece is so many times as big as the fractal's window (how far its cells are drawn), or more
const BIGGER: f64 = 1000.0;
/// Decimals the center is told in past those the home piece's own size takes
const DECIMALS: usize = 40;
/// The most a lattice may split a cell along an axis
const FACTOR_MOST: i64 = 64;

/// The same map as `rules`, a `center` and a `unit` (spec/maps-and-hosts.md, `.copies.json`)
pub fn copies_map(data: &Value) -> Result<Value, String> {
    let fractal = Fractal::from_settings(data.get("endless").ok_or("no endless settings")?)?;
    let (whole, places) = match fractal.closed {
        Shape::Cube => ("cube", fractal.factor),
        Shape::Tetra => ("tetra", 2),
    };
    if fractal.factor != places {
        return Err(format!("a tetrahedron's copies at 1/{} of its size", fractal.factor));
    }
    let f = fractal.factor as f64;
    let copies = fractal.kept.iter().zip(&fractal.palette).map(|(digit, color)| {
        let color = color.map(screen);
        json!({
            "id": digit.map(|d| d.to_string()).concat(),
            "kind": "cell",
            "position": digit.map(|d| (d as f64 + 0.5) / f - 0.5),
            "turn": [1.0, 0.0, 0.0, 0.0],
            "scale": 1.0 / f,
            "color": color,
        })
    });
    let copies = copies.collect::<Vec<Value>>();
    let colors = colors(data.pointer("/shapes/closed").ok_or("no closed shape")?, fractal.closed)?;
    // The level that's the home piece's, and where the origin is in it
    let window = fractal.window.max(fractal.step * f);
    let levels = (BIGGER * window / fractal.cell).log(f).ceil().max(1.0) as usize;
    let side = exact(fractal.cell) * RBig::from(IBig::from(fractal.factor).pow(levels));
    let step = exact(fractal.step);
    let anchor = parse_anchor(data.get("anchor").and_then(Value::as_str).unwrap_or(""))
        .ok_or("the anchor isn't three whole numbers")?;
    let half = RBig::from_parts(IBig::ONE, 2u8.into());
    let decimals = DECIMALS + (levels as f64 * f.log10()).ceil() as usize;
    let center = anchor.map(|steps| {
        let at = RBig::from(steps) * &step / &side;
        decimal(&(at.clone() - RBig::from(at.floor()) - &half), decimals)
    });
    let unit = 1.0 / (fractal.cell * f.powi(levels as i32));
    let mut whole = json!({"shape": whole, "colors": colors});
    if let Some(pixels) = data.pointer("/endless/fractal/pixels") {
        whole["pixels"] = pixels.clone();
    }
    let kind = json!({"whole": whole, "copies": copies});
    let mut map = data.clone();
    let fields = map.as_object_mut().ok_or("not a map")?;
    for gone in ["endless", "anchor", "horizon", "pool", "shapes", "reach", "accent"] {
        fields.remove(gone);
    }
    fields.insert("kind".into(), "copies".into());
    fields.insert("rules".into(), json!({"kinds": {"cell": kind}, "home": "cell", "endless": true, "seed": 1}));
    fields.insert("center".into(), json!(center));
    fields.insert("unit".into(), json!(unit));
    // (a fractal without a biggest piece: the drone may grow past its start)
    if let Some(settings) = map.pointer_mut("/scene/control_settings").and_then(Value::as_object_mut) {
        settings.insert("auto_scale_max_at_start".into(), false.into());
    }
    Ok(map)
}

/// What's read of a digit fractal's settings (the file's `endless`): a cell split in `factor` along each axis, over and
/// over, and of its parts those kept whose place along the axes, their digits, is one of `kept`
struct Fractal {
    factor: i64,
    kept: Vec<[i64; 3]>,
    /// A color (linear) a kept digit, or more
    palette: Vec<[f64; 3]>,
    /// The biggest cells drawn alone (level 0's), in map units
    cell: f64,
    /// What a whole number of the anchor is, in map units
    step: f64,
    /// How far off cells were drawn
    window: f64,
    /// What a cell too far to see into was drawn as, as big as itself
    closed: Shape,
}

impl Fractal {
    /// The settings, or why they aren't a fractal's
    fn from_settings(endless: &Value) -> Result<Fractal, String> {
        let factor = whole(number(endless, "factor")?).ok_or("factor: not a whole number")?;
        if !(2..=FACTOR_MOST).contains(&factor) {
            return Err(format!("factor {factor}: a cell is split in 2 to {FACTOR_MOST} along each axis"));
        }
        if endless.get("axes") != Some(&json!([0, 1, 2])) {
            return Err("axes: a fractal's anchor counts along X, Y and Z".into());
        }
        let fractal = endless.get("fractal").ok_or("no fractal settings")?;
        let list =
            |name: &str| fractal.get(name).and_then(Value::as_array).ok_or_else(|| format!("{name}: not a list"));
        let digit = |x: &Value| x.as_f64().and_then(whole).filter(|x| (0..factor).contains(x));
        let kept = list("kept")?.iter().map(|digits| three(digits, digit)).collect::<Option<Vec<_>>>();
        let kept = kept.ok_or_else(|| format!("kept: not all [x, y, z], each from 0 to {}", factor - 1))?;
        let palette = list("palette")?.iter().map(|color| three(color, Value::as_f64)).collect::<Option<Vec<_>>>();
        let palette = palette.ok_or("palette: not a list of colors")?;
        if kept.is_empty() || palette.len() < kept.len() {
            return Err(format!("{} colors for {} kept digits", palette.len(), kept.len()));
        }
        let closed = match &list("closed")?[..] {
            [shape] if shape.get("size").and_then(Value::as_f64) == Some(0.5) => shape.get("kind"),
            _ => None,
        };
        let closed = match closed.and_then(Value::as_str) {
            Some("box") => Shape::Cube,
            Some("tetra") => Shape::Tetra,
            _ => return Err("closed: neither a cube nor a tetrahedron as big as its cell".into()),
        };
        let (cell, window) = (size(fractal, "cell")?, size(fractal, "window")?);
        Ok(Fractal { factor, kept, palette, cell, step: size(endless, "step")?, window, closed })
    }
}

fn number(value: &Value, name: &str) -> Result<f64, String> {
    value.get(name).and_then(Value::as_f64).ok_or_else(|| format!("{name}: not a number"))
}

/// A setting that's a size: more than 0
fn size(value: &Value, name: &str) -> Result<f64, String> {
    let x = number(value, name)?;
    if x > 0.0 && x.is_finite() { Ok(x) } else { Err(format!("{name}: {x}, not more than 0")) }
}

/// A number that's whole, not one cut to it
fn whole(x: f64) -> Option<i64> {
    (x.fract() == 0.0 && x.abs() < 1e15).then_some(x as i64)
}

/// A list's first three, each as `read` reads it (a color may have its alpha after them)
fn three<T>(list: &Value, read: impl Fn(&Value) -> Option<T>) -> Option<[T; 3]> {
    let list = list.as_array()?;
    Some([read(list.first()?)?, read(list.get(1)?)?, read(list.get(2)?)?])
}

/// A finite setting as the exact fraction it's written as (0.035 as 7/200, Python's Fraction(repr(x))): the shortest
/// decimal that reads back as the float
fn exact(x: f64) -> RBig {
    let text = format!("{x:e}");
    let (mantissa, exponent) = text.split_once('e').expect("a power of ten");
    let (whole, decimals) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = RBig::from(format!("{whole}{decimals}").parse::<IBig>().expect("digits"));
    let power = exponent.parse::<i64>().expect("a power of ten") - decimals.len() as i64;
    let ten = RBig::from(IBig::from(10).pow(power.unsigned_abs() as usize));
    if power < 0 { digits / ten } else { digits * ten }
}

/// An anchor as the add-on stored it: whole numbers in hex (Python's hex(): "0x1f", "-0x3") or, in old maps, decimal,
/// one per axis, missing ones 0
fn parse_anchor(text: &str) -> Option<[IBig; 3]> {
    let mut anchor = [IBig::ZERO; 3];
    for (value, word) in anchor.iter_mut().zip(text.split_whitespace()) {
        let (sign, word) = word.strip_prefix('-').map_or((1, word), |rest| (-1, rest));
        let hex = word.strip_prefix("0x").or_else(|| word.strip_prefix("0X"));
        *value = IBig::from_str_radix(hex.unwrap_or(word), if hex.is_some() { 16 } else { 10 }).ok()? * sign;
    }
    Some(anchor)
}

/// The whole shape's faces' colors, in cells.rs's order, from the closed shape's mesh: each of its faces' by which way
/// that faces
fn colors(mesh: &Value, shape: Shape) -> Result<Vec<[f64; 3]>, String> {
    let list = |key: &str| mesh.get(key).and_then(Value::as_array).ok_or_else(|| format!("closed: no {key}"));
    let at = list("positions")?.iter().filter_map(Value::as_f64).collect::<Vec<f64>>();
    let mut colors = vec![None; shape.faces()];
    for (face, tint) in list("faces")?.iter().zip(list("tints")?) {
        let corners = face.as_array().ok_or("closed: a face without corners")?;
        let mut middle = [0.0; 3];
        for corner in corners {
            let first = 3 * corner.as_u64().ok_or("closed: a corner that's no number")? as usize;
            let corner = at.get(first..first + 3).ok_or("closed: a corner that isn't there")?;
            middle = std::array::from_fn(|k| middle[k] + corner[k] / corners.len() as f64);
        }
        let out = (0..shape.faces()).find(|&face| {
            let (way, far) = shape.plane(face);
            (super::dot(way, middle) - far).abs() < 1e-3
        });
        let tint = |k: usize| screen(tint.get(k).and_then(Value::as_f64).unwrap_or(1.0));
        colors[out.ok_or("closed: a face that's none of its shape's")?] = Some([0, 1, 2].map(tint));
    }
    colors.into_iter().collect::<Option<Vec<_>>>().ok_or_else(|| "closed: a face with no color".into())
}

/// A linear color's part in sRGB
fn screen(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    if x <= 0.0031308 { 12.92 * x } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }
}

/// A fraction under 1 to so many decimals
fn decimal(x: &RBig, decimals: usize) -> String {
    let scaled = (x.clone() * RBig::from(IBig::from(10).pow(decimals))).round();
    let digits = scaled.clone().abs().to_string();
    format!("{}0.{digits:0>decimals$}", if scaled.is_negative() { "-" } else { "" })
}
