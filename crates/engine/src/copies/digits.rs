//! The endless digit fractals' map files (`.fractal.json`: the Sierpinski tetrahedron, the Cantor cubes, as the add-on
//! exports them) read as copies maps: the same fractal, the same size, seen from the same place ([`copies_map`]). What
//! says how its cells open up as they're neared isn't taken over: here nothing does (cells.rs).
//!
//! There a cell is told by its digits, one a level, from an anchor in whole numbers. Here the home piece is the cell
//! that holds the map's origin some levels up, past all that's in view, so all about the start is as it is there; above
//! that the digits were made up on the climb, and are here by the seed.

use crate::fractal::{Fractal, Kind, Size, parse_anchor};
use dashu::base::{Abs, Signed};
use dashu::integer::IBig;
use dashu::rational::RBig;
use serde_json::{Value, json};

/// The home piece is so many times as big as the fractal's window (how far its cells are drawn), or more
const BIGGER: f64 = 1000.0;
/// Decimals the center is told in past those the home piece's own size takes
const DECIMALS: usize = 40;

/// The same map as `rules`, a `center` and a `unit` (spec/maps-and-hosts.md, `.copies.json`)
pub fn copies_map(data: &Value) -> Result<Value, String> {
    let fractal = Fractal::from_settings(data.get("endless").ok_or("no endless settings")?)?;
    let (whole, places) = match fractal.closed[..] {
        [shape] if shape.size == Size::Even(0.5) && shape.kind == Kind::Box => ("cube", fractal.factor),
        [shape] if shape.size == Size::Even(0.5) && shape.kind == Kind::Tetra => ("tetra", 2),
        _ => return Err("closed: neither a cube nor a tetrahedron as big as its cell".into()),
    };
    if fractal.factor != places {
        return Err(format!("a tetrahedron's copies at 1/{} of its size", fractal.factor));
    }
    let f = fractal.factor as f64;
    let copies = fractal.kept.iter().zip(&fractal.palette).map(|(digit, color)| {
        let color: [f64; 3] = std::array::from_fn(|k| screen(color[k] as f64));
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
    let colors = colors(data.pointer("/shapes/closed").ok_or("no closed shape")?, whole)?;
    // The level that's the home piece's, and where the origin is in it
    let window = fractal.window.max(fractal.step_value * fractal.factor as f64);
    let levels = (BIGGER * window / fractal.cell_value).log(f).ceil().max(1.0) as usize;
    let side = fractal.cell.clone() * RBig::from(IBig::from(fractal.factor).pow(levels));
    let anchor = parse_anchor(data.get("anchor").and_then(Value::as_str).unwrap_or(""))
        .ok_or("the anchor isn't three whole numbers")?;
    let half = RBig::from_parts(IBig::ONE, 2u8.into());
    let decimals = DECIMALS + (levels as f64 * f.log10()).ceil() as usize;
    let center = anchor.map(|steps| {
        let at = RBig::from(steps) * &fractal.step / &side;
        decimal(&(at.clone() - RBig::from(at.floor()) - &half), decimals)
    });
    let unit = 1.0 / (fractal.cell_value * f.powi(levels as i32));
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

/// The whole shape's faces' colors, in cells.rs's order, from the closed shape's mesh: each of its faces' by which way
/// that faces
fn colors(mesh: &Value, whole: &str) -> Result<Vec<[f64; 3]>, String> {
    let list = |key: &str| mesh.get(key).and_then(Value::as_array).ok_or_else(|| format!("closed: no {key}"));
    let at = list("positions")?.iter().filter_map(Value::as_f64).collect::<Vec<f64>>();
    let shape = if whole == "cube" { super::cells::Shape::Cube } else { super::cells::Shape::Tetra };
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
