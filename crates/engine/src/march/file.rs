//! A solid fractal as its map file lists it ([`super::steps`]): its steps, where they settle if they do, and how it's
//! colored. spec/maps-and-hosts.md has the fields.

use super::steps::{Formula, Settling, Step, Tone};
use crate::chart::V3;
use serde_json::Value;

/// The fractal of a map file's `steps`; name: what the file calls it
pub fn formula_of(name: &str, data: &Value) -> Result<Formula, String> {
    let number = |key: &str| data.get(key).and_then(Value::as_f64);
    let steps = steps_of(data)?.ok_or_else(|| format!("a fractal {name:?} without steps"))?;
    let within = number("within").filter(|w| *w > 0.0);
    if data.get("within").is_some() && within.is_none() {
        return Err(format!("\"within\" {}", data["within"]));
    }
    let mut formula = if let Some(settling) = data.get("settles") {
        Formula::group(&steps, within, settling_of(&steps, settling)?)?
    } else {
        let within = within.ok_or("steps without how far the fractal goes (\"within\")")?;
        Formula::from_file(&steps, number("bailout").unwrap_or(3.0 * within), within)?
    };
    if let Some(coloring) = data.get("coloring") {
        formula.tone = tone_of(coloring)?;
    }
    Ok(formula)
}

fn steps_of(data: &Value) -> Result<Option<Vec<Step>>, String> {
    let Some(steps) = data.get("steps") else { return Ok(None) };
    steps.as_array().ok_or_else(|| format!("steps {steps}"))?.iter().map(step_of).collect::<Result<_, _>>().map(Some)
}

/// A step: ["box", 1], ["ball", 0.5, 1], ["mirror", x, y, z, offset], ["awake", a mirror's numbers], ["sleep", two mirrors'],
/// ["turn", its nine numbers, a row at a time], ["scale", 2], ["shift", x, y, z], ["power", 8], ["add"], ["rooms", 1]
fn step_of(step: &Value) -> Result<Step, String> {
    let wrong = || format!("a step {step}");
    let (name, n) = named(step).ok_or_else(wrong)?;
    Ok(match (name, n.as_slice()) {
        ("box", &[side]) => Step::Box(side),
        ("ball", &[inner, outer]) if 0.0 < inner && inner < outer => Step::Ball(inner, outer),
        ("mirror", &[x, y, z, offset]) if [x, y, z] != [0.0; 3] => Step::Mirror([x, y, z], offset),
        ("awake", &[x, y, z, offset]) if [x, y, z] != [0.0; 3] => Step::Awake([x, y, z], offset),
        ("sleep", &[x, y, z, offset, a, b, c, other]) if [x, y, z] != [0.0; 3] && [a, b, c] != [0.0; 3] => {
            Step::Sleep([([x, y, z], offset), ([a, b, c], other)])
        }
        ("turn", &[a, b, c, d, e, f, g, h, i]) => Step::Turn([[a, b, c], [d, e, f], [g, h, i]]),
        ("scale", &[by]) if by != 0.0 => Step::Scale(by),
        ("shift", &[x, y, z]) => Step::Shift([x, y, z]),
        ("power", &[n]) if n.fract() == 0.0 && (2.0..=16.0).contains(&n) => Step::Power(n as u32),
        ("add", []) => Step::Add,
        ("rooms", &[side]) if side > 0.0 => Step::Rooms(side),
        _ => return Err(wrong()),
    })
}

/// A list of a name and numbers
fn named(list: &Value) -> Option<(&str, Vec<f64>)> {
    let list = list.as_array()?;
    let numbers = list.get(1..)?.iter().map(|x| x.as_f64().filter(|x| x.is_finite()));
    Some((list[0].as_str()?, numbers.collect::<Option<_>>()?))
}

/// Where the orbits of steps that only mirror and turn balls inside out settle: {"marks": points of the fractal there,
/// "steps": further mirrors that a settled point is put through first}
fn settling_of(steps: &[Step], settling: &Value) -> Result<Settling, String> {
    let mark = |mark: &Value| -> Option<V3> {
        let numbers = mark.as_array()?.iter().map(Value::as_f64).collect::<Option<Vec<f64>>>()?;
        numbers.try_into().ok()
    };
    let marks = settling.get("marks").and_then(Value::as_array);
    let marks = marks.and_then(|marks| marks.iter().map(mark).collect::<Option<Vec<V3>>>());
    let marks = marks.ok_or("steps that settle without marks of three numbers each")?;
    let mirrors = steps_of(settling)?.unwrap_or_default();
    if let Some(other) = mirrors.iter().find(|step| !matches!(step, Step::Mirror(..))) {
        return Err(format!("steps for where others settle, with one that's no mirror ({other:?})"));
    }
    Ok(Settling::new(steps, &mirrors, marks))
}

/// How it's colored ([`Tone`]): ["inside", radius], ["grown", by] or ["around"]
fn tone_of(coloring: &Value) -> Result<Tone, String> {
    let wrong = || format!("a coloring {coloring}");
    let (name, n) = named(coloring).ok_or_else(wrong)?;
    Ok(match (name, n.as_slice()) {
        ("inside", &[within]) if within > 0.0 => Tone::Inside(within),
        ("grown", &[by]) if by >= 1.0 => Tone::Grown(by),
        ("around", []) => Tone::Around,
        _ => return Err(wrong()),
    })
}
