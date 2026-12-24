//! The 3D frames' pieces as a map's data gives them, read: each stands on a vertex of a level's lattice (a post) or
//! along an edge (a beam, an arch), a polygon extruded.

use crate::field;
use eternal_return_engine::mesh_giants::GiantShape;
use eternal_return_engine::pieces::Bend;
use eternal_return_engine::solids::Piece;
use serde_json::Value;

/// The pieces of a list: "on" ("vertex" or "edge"), "polygon" (corners in the plane of its two "axes"), extruded along
/// the third from "low" to "high", its caps but the "open" ones
pub fn pieces(list: &Value) -> Result<Vec<Piece>, String> {
    list.as_array().ok_or("frames' pieces: not a list")?.iter().map(piece).collect()
}

fn piece(piece: &Value) -> Result<Piece, String> {
    let axes = piece.get("axes").and_then(|a| a.as_str()).unwrap_or("xy");
    let axis = |ch: Option<char>| "xyz".find(ch.unwrap_or('x')).unwrap_or(0);
    let (a, b) = (axis(axes.chars().next()), axis(axes.chars().nth(1)));
    let polygon: Vec<[f64; 2]> = field(piece, "polygon")?
        .as_array()
        .ok_or("a piece's polygon: not a list")?
        .iter()
        .map(|p| [p[0].as_f64().unwrap_or(0.0), p[1].as_f64().unwrap_or(0.0)])
        .collect();
    if polygon.len() < 3 || a == b {
        return Err("a piece's polygon: under three corners, or one axis twice".into());
    }
    Ok(Piece {
        kind: usize::from(piece.get("on").and_then(|o| o.as_str()) == Some("edge")),
        a,
        b,
        polygon,
        low: piece.get("low").and_then(|v| v.as_f64()).unwrap_or(0.0),
        high: piece.get("high").and_then(|v| v.as_f64()).unwrap_or(1.0),
        open: piece
            .get("open")
            .and_then(|o| o.as_array())
            .map(|o| o.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default(),
    })
}

/// The pieces' solids as the builds take them, for a host that draws a bent piece as two straight halves (Blender: it
/// can only place its instances): with `bent`, the pieces along edges follow a floor that bends between their posts
pub fn halved(pieces: &[Piece], bent: bool) -> GiantShape {
    let mut giant = GiantShape::of(pieces);
    giant.shape.bend = bent.then_some(Bend::Halves);
    giant
}
