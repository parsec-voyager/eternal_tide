//! A map's data made whole: what a host that has only the mesh and the map's settings leaves out is worked out here, so
//! that every map is read one way ([`Surface::from_data`](crate::Surface::from_data)) whether it comes from a file with
//! all of it written out (Godot's) or from Blender as it is.
//!
//! What a host gives at least:
//! - "mesh": "chart" ("bilinear": the faces as they are; "catmull_clark", "loop" or "stam_loop": the mesh's smooth
//!   surface), "corners" (each face's vertices) and "positions" (the vertices' float32 coordinates, three a vertex). A
//!   mesh with a face of more than four sides is flown on one cut from it ([`crate::polygons`]), written in its place,
//!   with which of the mesh's faces each of its own is of ("from");
//! - "world": its "text", "rho" and "k";
//! - a substitution rule's map: "rule" {"name"}, "motif" {"style", "half_width", "outline"} and "faces", labeled:
//!   {"rhomb_kind": a kind a face} or {"ideal": each face's corners' ring points, "tiles": [kind, turn, mirror, four
//!   numbers of its place] a face} ([`crate::labeled`]);
//! - a cells map: "motif" {"outline", "pieces": [{"uv": a convex polygon in the cell, counterclockwise, "paint": its
//!   paint's name}], "strips": the paints of a motif's own outlines};
//! - "settings", and "frames" {"settings", "pieces"} if it has any.
//!
//! What's there already stays as it is.

use crate::labeled::{self, Label};
use crate::polygons::{self, CornerTiles};
use crate::{SmoothChart, constants, field, floats, ints, number, triples};
use dashu::integer::IBig;
use dashu::rational::RBig;
use eternal_return_engine::chart::{Bilinear, V3};
use eternal_return_engine::faces::Faces;
use eternal_return_engine::motif::{self, CELLS, Motif, Piece};
use eternal_return_engine::numbers::{Element, Q5, numpy_sum};
use eternal_return_engine::rule::{Rule, Tile};
use eternal_return_engine::smooth::{COARSE_DEPTH, Stop};
use eternal_return_engine::sub_pieces::Labels;
use eternal_return_engine::supply::Supplier;
use eternal_return_engine::supply_fit::Fit;
use serde_json::{Map, Value, json};

/// The smooth charts a mesh can have: which one is by its faces' sides, all quads, all triangles or both
const SMOOTH: [&str; 3] = ["catmull_clark", "loop", "stam_loop"];

/// A mesh as it's flown, one with faces of more than four sides cut: its faces' corners, its vertices' places and its
/// chart; and if it's been cut, which of the mesh's faces each is of and, on a labeled one, its corners' ring points
struct Tiled {
    corners: Vec<Vec<usize>>,
    places: Vec<V3>,
    chart: String,
    from: Option<Vec<usize>>,
    ideal: Option<Vec<Vec<i64>>>,
}

impl Tiled {
    /// A mesh, and if its faces are labeled as pieces of a rule's tiles, the rule and their corners' ring points
    fn of(
        corners: Vec<Vec<usize>>,
        places: Vec<V3>,
        chart: &str,
        pieces: Option<(&Rule, Vec<Vec<i64>>)>,
    ) -> Result<Tiled, String> {
        let smooth = chart != "bilinear";
        if !polygons::needed(&corners) {
            return Ok(Tiled { corners, places, chart: chart.into(), from: None, ideal: None });
        }
        if let Some((rule, ideal)) = pieces {
            // (all in triangles where it's smooth: a rule's floor takes no border between them and quads)
            let cut = polygons::tile_pieces(rule, &corners, &places, &ideal, if smooth { 3 } else { 4 })?;
            return Ok(Tiled {
                corners: cut.corners,
                places: cut.positions,
                chart: if smooth { "loop" } else { chart }.into(),
                from: Some(cut.from),
                ideal: Some(cut.ideal),
            });
        }
        let tiles = CornerTiles::of(&corners, &places)?;
        Ok(Tiled {
            places: tiles.points(&places, smooth),
            corners: tiles.tiles,
            chart: if smooth { "catmull_clark" } else { chart }.into(),
            from: Some(tiles.from),
            ideal: None,
        })
    }
}

/// A mesh as it's measured: its faces' corners, their flat patches, its smooth surface (None: flown on the patches),
/// and each face's corners' points on the one it's flown on
struct Measured {
    corners: Vec<Vec<usize>>,
    flat: Bilinear,
    smooth: Option<SmoothChart>,
    points: Vec<Vec<V3>>,
}

impl Measured {
    fn of(corners: Vec<Vec<usize>>, positions: &[V3], chart: &str) -> Result<Measured, String> {
        let flat = Bilinear::new(positions, &corners).map_err(|e| e.0)?;
        let smooth = match chart {
            "bilinear" => None,
            _ if SMOOTH.contains(&chart) => Some(SmoothChart::of(positions, &corners)?),
            _ => return Err(format!("a {chart} chart isn't one the engine makes")),
        };
        let points = match &smooth {
            None => (0..corners.len()).map(|f| flat.corners(f)[..corners[f].len()].to_vec()).collect(),
            Some(smooth) => smooth.corner_points(&corners, positions.len())?,
        };
        Ok(Measured { corners, flat, smooth, points })
    }

    /// The columns of face f's Jacobian at (u, v)s
    fn stretch(&self, f: usize, u: &[f64], v: &[f64]) -> Result<(Vec<V3>, Vec<V3>), String> {
        match &self.smooth {
            None => Ok(u.iter().zip(v).map(|(&u, &v)| self.flat.jacobian(f, u, v)).unzip()),
            Some(smooth) => {
                let face = vec![f as i64; u.len()];
                let orders = [(1, 0), (0, 1)];
                let found = smooth
                    .asked(true, || smooth.chart.evaluate(&face, u, v, &orders, Some(COARSE_DEPTH)))
                    .map_err(|e| said(&e))?;
                Ok((triples(&found[0]), triples(&found[1])))
            }
        }
    }

    /// Each vertex's edge: the mean of its faces' sizes (each the geometric mean of its sides' lengths at its first
    /// corner), 0 for a vertex on no face
    fn corner_edges(&self, vertices: usize) -> Vec<f64> {
        let far = |a: &V3, b: &V3| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
        let mut of: Vec<Vec<f64>> = vec![Vec::new(); vertices];
        for (face, at) in self.corners.iter().zip(&self.points) {
            let size = (far(&at[1], &at[0]) * far(&at[at.len() - 1], &at[0])).sqrt();
            for &x in face {
                of[x].push(size);
            }
        }
        of.iter().map(|sizes| if sizes.is_empty() { 0.0 } else { numpy_sum(sizes) / sizes.len() as f64 }).collect()
    }
}

fn said(stop: &Stop) -> String {
    format!("the smooth chart: {stop:?}")
}

/// A list of lists of whole numbers
fn rows(value: &Value, name: &str) -> Result<Vec<Vec<i64>>, String> {
    field(value, name)?
        .as_array()
        .ok_or_else(|| format!("{name}: not a list"))?
        .iter()
        .map(|row| row.as_array()?.iter().map(Value::as_i64).collect::<Option<Vec<i64>>>())
        .collect::<Option<_>>()
        .ok_or_else(|| format!("{name}: not whole numbers"))
}

/// A mesh's faces' corners
pub fn corners(mesh: &Value) -> Result<Vec<Vec<usize>>, String> {
    rows(mesh, "corners")?
        .into_iter()
        .map(|row| row.into_iter().map(|c| usize::try_from(c).map_err(|_| "corners: not a vertex".into())).collect())
        .collect()
}

/// A map's data (see the module's notes) made whole, in place. Returns the smooth chart made on the way, if it took
/// one: the map is flown on it.
pub fn complete(data: &mut Value) -> Result<Option<SmoothChart>, String> {
    let mut found = Map::new();
    let rule = data.get("rule").and_then(|r| r.get("name")).and_then(Value::as_str);
    if data.get("format").is_none() {
        found.insert("format".into(), json!(if rule.is_some() { 2 } else { 1 }));
    }
    if data.get("constants").is_none() {
        found.insert("constants".into(), constants::floor());
    }
    let mesh = field(data, "mesh")?;
    let mut smooth = None;
    if mesh.get("sigma_lo").is_none() {
        // (Blender's coordinates are float32: read from text, one can be its double's last digit off)
        let float32 = |x: f64| f64::from(x as f32);
        let positions: Vec<f64> = floats(mesh, "positions")?.into_iter().map(float32).collect();
        let chart = mesh.get("chart").and_then(Value::as_str).unwrap_or("bilinear");
        let (corners, labels) = (corners(mesh)?, data.get("faces").unwrap_or(&Value::Null));
        let pieces = match rule {
            Some(name) if labels.get("rhomb_kind").is_some() => {
                quads_only(name, &corners)?;
                None
            }
            Some(name) if polygons::needed(&corners) => Some((known(name)?, rows(labels, "ideal")?)),
            _ => None,
        };
        let tiled = Tiled::of(corners, triples(&positions), chart, pieces)?;
        // (a cut mesh's new points too: the fewer digits they have, the shorter the exact arithmetic's numbers)
        let places: Vec<V3> = tiled.places.iter().map(|p| p.map(float32)).collect();
        let shape = Measured::of(tiled.corners, &places, &tiled.chart)?;
        let (measured, search) = measures(&shape)?;
        let mut whole = mesh.as_object().ok_or("mesh: not a table")?.clone();
        whole.insert("positions".into(), json!(places.concat()));
        let mut labels = labels.clone();
        if let Some(from) = &tiled.from {
            whole.insert("chart".into(), json!(tiled.chart));
            whole.insert("corners".into(), json!(shape.corners));
            whole.insert("from".into(), json!(from));
            if let Some(ideal) = &tiled.ideal {
                let tiles = rows(&labels, "tiles")?;
                let of = from.iter().map(|&f| tiles.get(f)).collect::<Option<Vec<_>>>();
                labels = json!({"ideal": ideal, "tiles": of.ok_or("a face with no tile")?});
            }
        }
        whole.extend(measured);
        found.insert("mesh".into(), whole.into());
        found.insert("search".into(), search);
        found.insert("corner_edges".into(), json!(shape.corner_edges(places.len())));
        let faces = match rule {
            Some(name) => rule_faces(name, &labels, &shape)?,
            // (a cell's stretch is its face's: a face's (u, v) are a cell's own frame, k^d times as big)
            None => json!({"sigma": found["mesh"]["sigma_lo"], "sigma_hi": found["mesh"]["sigma_hi"]}),
        };
        found.insert("faces".into(), faces);
        smooth = shape.smooth;
    }
    if rule.is_none() && data.get("rule").is_none() {
        found.insert("rule".into(), cells());
        found.insert("motif".into(), Value::Null);
        let (bars, pieces) = cell_bars(field(data, "motif")?)?;
        found.insert("bars".into(), bars);
        found.insert("pieces".into(), pieces);
    }
    let frames = data.get("frames").filter(|f| f.is_object() && f.get("constants").is_none());
    if let Some(frames) = frames {
        let mut whole = frames.as_object().cloned().unwrap_or_default();
        whole.insert("constants".into(), constants::frames());
        found.insert("frames".into(), whole.into());
    }
    data.as_object_mut().ok_or("a map: not a table")?.extend(found);
    Ok(smooth)
}

/// A mesh's faces' measures (how far a step of a face's (u, v) moves its point at least and at most, its bend, the
/// ball round it), and a smooth one's polynomials for the search for the face below a far point (null: a flat one's)
fn measures(shape: &Measured) -> Result<(Map<String, Value>, Value), String> {
    let mut out = Map::new();
    let mut put = |name: &str, value: Value| out.insert(name.into(), value);
    let flat = |points: &[V3]| json!(points.concat());
    let Some(smooth) = &shape.smooth else {
        let chart = &shape.flat;
        put("sigma_lo", json!(chart.sigma_lo));
        put("sigma_hi", json!(chart.sigma_hi));
        put("bend", json!((0..chart.len()).map(|f| chart.twist_norm(f)).collect::<Vec<_>>()));
        put("middle", flat(&chart.middle));
        put("radius", json!(chart.radius));
        return Ok((out, Value::Null));
    };
    let bounds = smooth.supplier().bounds(&smooth.chart).map_err(|e| said(&e))?;
    put("sigma_lo", json!(bounds.sigma_lo));
    put("sigma_hi", json!(bounds.sigma_hi));
    put("bend", json!(bounds.bend));
    put("middle", flat(&bounds.middle));
    put("radius", json!(bounds.radius));
    Ok((out, json!({"order": bounds.order, "patches": bounds.search})))
}

/// The tables of a cells map's rule, a lattice's k x k split: three kinds, a cell of unit side and its halves (a
/// triangle face's), never turned, a mirrored one's turned over; each kind's middle and how far its corners are from it
fn cells() -> Value {
    let third = 1.0 / 3.0;
    let half = 5f64.sqrt() / 3.0;
    json!({
        "kinds": [0, 1, 2], "orient": [1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, -1.0],
        "middles": [0.5, 0.5, third, third, 2.0 / 3.0, 2.0 / 3.0], "radii": [0.5f64.sqrt(), half, half],
    })
}

/// A cells map's bars as its floor's builds take them ("bars": outlined, and their cores alone) and as the question of
/// which one the drone is in does ("pieces")
fn cell_bars(motif: &Value) -> Result<(Value, Value), String> {
    let none = Vec::new();
    let mut pieces = Vec::new();
    for piece in motif.get("pieces").and_then(Value::as_array).unwrap_or(&none) {
        let polygon = floats(piece, "uv")?.chunks_exact(2).map(|p| [p[0], p[1]]).collect();
        let paint = field(piece, "paint")?.as_str().ok_or("a piece's paint: not a name")?.into();
        pieces.push(Piece { polygon, paint });
    }
    let strips = motif.get("strips").and_then(Value::as_array).unwrap_or(&none);
    let strips: Vec<&str> = strips.iter().filter_map(Value::as_str).collect();
    let (outlined, cores) = motif::cell_motifs(&pieces, number(motif, "outline")?, &strips);
    let bars = |motif: &Motif| -> Value {
        let kinds = motif.kinds.iter().enumerate().map(|(kind, laid)| {
            let bars = laid.level(kind as i64, false);
            json!({"kind": kind, "polygons": bars.polygons, "width": bars.width, "counts": bars.counts,
                   "codes": bars.codes, "span": bars.span, "outermost": bars.probe})
        });
        kinds.collect()
    };
    let inside = outlined.kinds.iter().enumerate().map(|(kind, laid)| {
        json!({"kind": kind, "polygons": laid.polygons, "width": laid.width, "counts": laid.counts,
               "edges": laid.edges.iter().map(|&e| i64::from(e)).collect::<Vec<_>>(), "paints": laid.paints})
    });
    debug_assert_eq!(outlined.kinds.len(), CELLS.len());
    Ok((json!({"outlined": bars(&outlined), "cores": cores.as_ref().map(bars)}), inside.collect()))
}

/// The rule of a name
fn known(name: &str) -> Result<&'static Rule, String> {
    Rule::shared(name).ok_or_else(|| format!("the rule {name} isn't one the engine has"))
}

/// A rule's rhombs are a mesh's quads: any other face is refused
fn quads_only(name: &str, corners: &[Vec<usize>]) -> Result<(), String> {
    match corners.iter().position(|c| c.len() != 4) {
        Some(f) => Err(format!("the rule {name} has its tiles as the faces, which are quads only: face {f} isn't")),
        None => Ok(()),
    }
}

/// A labeled mesh's faces as the file has them, from its labels
fn rule_faces(name: &str, given: &Value, shape: &Measured) -> Result<Value, String> {
    let rule = known(name)?;
    let count = shape.corners.len();
    let whole = |row: &[i64]| -> Element { [0, 1, 2, 3].map(|k| IBig::from(row.get(k).copied().unwrap_or(0))) };
    let label = if given.get("rhomb_kind").is_some() {
        Label::Rhombs(ints(given, "rhomb_kind")?)
    } else {
        let tile = |row: &Vec<i64>| -> Option<Tile> {
            let kind = usize::try_from(row[0]).ok().filter(|&kind| kind < rule.kinds)?;
            let rot = u8::try_from(row[1]).ok()?;
            Some(Tile { kind, rot, mirror: row[2] != 0, tau: whole(&row[3..]) })
        };
        let (ideal, tiles) = (rows(given, "ideal")?, rows(given, "tiles")?);
        if tiles.iter().any(|row| row.len() != 7)
            || ideal.iter().zip(&shape.corners).any(|(i, c)| i.len() != 4 * c.len())
        {
            return Err("the faces' labels: not four numbers a corner and seven a face".into());
        }
        Label::Pieces {
            ideal: ideal.iter().map(|face| face.chunks_exact(4).map(whole).collect()).collect(),
            tiles: tiles.iter().map(tile).collect::<Option<_>>().ok_or("a face's tile isn't one of the rule's")?,
        }
    };
    let labeled = match &label {
        Label::Rhombs(kinds) => kinds.len(),
        Label::Pieces { ideal, tiles } => ideal.len().min(tiles.len()),
    };
    if labeled != count {
        return Err(format!("{labeled} faces labeled of {count}"));
    }
    let (u, v) = labeled::stretch_points();
    let (faces, labels) = labeled::faces(rule, &label, |f| shape.stretch(f, &u, &v), |f| shape.points[f].clone())?;
    Ok(written(&faces, labels.as_ref()))
}

/// Faces as the file has them (rule_floor() reads them): each face's frame as one of the distinct "shapes" ("shape_of")
/// and its tiles as one of the distinct "tile_sets" ("tiles_of"), whole numbers of any size as decimal strings
fn written(faces: &Faces, labels: Option<&Labels>) -> Value {
    let text = |x: &IBig| x.to_string();
    let point = |z: &Element| z.iter().map(text).collect::<Vec<_>>();
    let fraction = |x: &RBig| [x.numerator().to_string(), x.denominator().to_string()];
    let pair = |q: &Q5| [fraction(&q.a), fraction(&q.b)];
    let frames = &faces.frames;
    let shapes = distinct((0..faces.len()).map(|f| {
        let mut shape = json!({"ev_x": frames.ev_x[f], "ev_y": frames.ev_y[f], "q_ev_x": pair(&frames.q_ev_x[f]),
                               "q_ev_y": pair(&frames.q_ev_y[f])});
        if frames.clip {
            shape["polygon"] = frames.polygon[f].iter().map(point).collect();
            shape["side_normals"] = json!(frames.side_normals[f].concat());
            shape["side_lengths"] = json!(frames.side_lengths[f]);
        }
        shape
    }));
    let tiles = distinct(
        faces.tiles.iter().map(|set| set.iter().map(|t| json!([t.kind, t.rot, t.mirror, point(&t.tau)])).collect()),
    );
    let mut out = json!({
        "sigma": frames.sigma, "sigma_hi": frames.sigma_hi, "clip": frames.clip, "shapes": shapes.0,
        "shape_of": shapes.1, "tile_sets": tiles.0, "tiles_of": tiles.1, "middle": faces.middle.concat(),
        "radius": faces.radius,
    });
    if let Some(labels) = labels {
        out["turn"] = json!(labels.turn);
        out["first"] = labels.first.iter().map(point).collect();
    }
    out
}

/// The distinct ones of some values, in the order they first come, and which of them each is
fn distinct(values: impl Iterator<Item = Value>) -> (Vec<Value>, Vec<usize>) {
    let (mut found, mut at) = (Vec::new(), std::collections::HashMap::new());
    let of = values
        .map(|value| {
            *at.entry(value.to_string()).or_insert_with(|| {
                found.push(value);
                found.len() - 1
            })
        })
        .collect();
    (found, of)
}

/// The surface a mesh is flown on, for a host that asks a question of it before there's a map: each vertex's point on
/// it (a vertex on no face where it is)
pub fn vertex_points(corners: &[Vec<usize>], positions: &[V3], chart: &str) -> Result<Vec<V3>, String> {
    let tiled = Tiled::of(corners.to_vec(), positions.to_vec(), chart, None)?;
    let shape = Measured::of(tiled.corners, &tiled.places, &tiled.chart)?;
    let mut out = tiled.places;
    for (face, points) in shape.corners.iter().zip(&shape.points) {
        for (&x, point) in face.iter().zip(points) {
            out[x] = *point;
        }
    }
    out.truncate(positions.len());
    Ok(out)
}

/// The places a mesh's vertices are to have for its smooth surface to go through the ones they're given
/// ([`Supplier::fitted`])
pub fn fitted(corners: Vec<Vec<usize>>, wanted: &[V3]) -> Result<Fit, String> {
    let fit = if polygons::needed(&corners) {
        let tiles = CornerTiles::of(&corners, wanted)?;
        let points = |points: &[V3]| tiles.points(points, true);
        Supplier::new(points(wanted), tiles.tiles.clone())?.fitted_by(wanted, points)
    } else {
        Supplier::new(wanted.to_vec(), corners)?.fitted()
    };
    fit.map_err(|e| format!("the fit: {e:?}"))
}
