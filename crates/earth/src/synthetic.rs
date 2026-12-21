//! A synthetic tileset shaped like Google's, written to a folder, to test the streaming without them: a quadtree
//! over a patch of the Earth about a focus, every tile a grid of triangles over a bumpy ground (a mountain at the
//! focus, a valley beside it), untextured, y-up glTF with the tile's center in its node's matrix, oriented bounding
//! boxes, external tilesets every LINK_EVERY levels (linked by relative names, a session in the root's links), each
//! with its root's tile. With a globe (write_globe()), the rest of the planet under it: eight coarse tiles at sea
//! level, an octant each, beside the patch under one root with no model of its own.

use crate::content::encode_glb;
use crate::geo::{V3, across, dot, ecef, sub, up_and_height};
use serde_json::{Value, json};
use std::path::Path;

const GRID: usize = 8;
const LINK_EVERY: u32 = 3;
/// A globe tile's cells along a side (an octant's 90 degrees: a cell's triangles sag up to 1.7 km under the sphere
/// along its diagonal, a third of a pixel from where the whole planet is in view)
const GLOBE_GRID: usize = 48;

/// The ground's height (meters over the ellipsoid) at a latitude and longitude (degrees), for a focus: a 3000 m
/// mountain (Gaussian, 0.05 degrees wide) at the focus over a plain at 500 m, with a valley at 200 m, 0.15 degrees east
pub fn height(focus: (f64, f64), lat: f64, lon: f64) -> f64 {
    let dlat = lat - focus.0;
    let dlon = (lon - focus.1) * focus.0.to_radians().cos();
    let bump = |at: f64, width: f64| (-(dlat * dlat + (dlon - at) * (dlon - at)) / (2.0 * width * width)).exp();
    500.0 + 2500.0 * bump(0.0, 0.05) - 300.0 * bump(0.15, 0.04)
}

struct Maker<'a> {
    folder: &'a Path,
    focus: (f64, f64),
    levels: u32,
}

impl Maker<'_> {
    /// A tile (its level and place in the quadtree): its JSON, its model written; its children under it, or past
    /// LINK_EVERY levels a link to a tileset of its own
    fn tile(&self, level: u32, x: u32, y: u32, span: f64, top: bool) -> Result<Value, String> {
        let size = span / (1u32 << level) as f64;
        let (south, west) = (self.focus.0 - span / 2.0 + y as f64 * size, self.focus.1 - span / 2.0 + x as f64 * size);
        let name = format!("{level}_{x}_{y}");
        if !top && level.is_multiple_of(LINK_EVERY) {
            // A tileset of its own, whose root is this tile
            let inner = json!({"asset": {"version": "1.0"}, "geometricError": 0.0, "root": self.tile(level, x, y, span, true)?});
            std::fs::write(self.folder.join(format!("{name}.json")), inner.to_string()).map_err(|e| e.to_string())?;
            let (volume, error) = self.volume(south, west, size);
            return Ok(
                json!({"boundingVolume": {"box": volume}, "geometricError": error, "content": {"uri": format!("{name}.json")}}),
            );
        }
        let mut points: Vec<V3> = Vec::new();
        for j in 0..=GRID {
            for i in 0..=GRID {
                let (lat, lon) = (south + size * j as f64 / GRID as f64, west + size * i as f64 / GRID as f64);
                points.push(ecef(lat.to_radians(), lon.to_radians(), height(self.focus, lat, lon)));
            }
        }
        let mut triangles = Vec::new();
        for j in 0..GRID {
            for i in 0..GRID {
                let a = (j * (GRID + 1) + i) as u32;
                let (b, c, d) = (a + 1, a + GRID as u32 + 1, a + GRID as u32 + 2);
                triangles.push([a, b, d]);
                triangles.push([a, d, c]);
            }
        }
        let (volume, error) = self.volume(south, west, size);
        let center = [volume[0], volume[1], volume[2]];
        std::fs::write(
            self.folder.join(format!("{name}.glb")),
            encode_glb(center, &points, &triangles, "Synthetic; Test"),
        )
        .map_err(|e| e.to_string())?;
        let mut tile = json!({"boundingVolume": {"box": volume}, "geometricError": error, "refine": "REPLACE",
            "content": {"uri": format!("{name}.glb")}});
        if level < self.levels {
            let mut children = Vec::new();
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                children.push(self.tile(level + 1, 2 * x + dx, 2 * y + dy, span, false)?);
            }
            tile["children"] = Value::Array(children);
        }
        Ok(tile)
    }

    /// A tile's oriented box (center, then its three half axes: east, north, up) around its ground, and its geometric
    /// error (a grid cell's sag, about)
    fn volume(&self, south: f64, west: f64, size: f64) -> (Vec<f64>, f64) {
        let middle = ecef((south + size / 2.0).to_radians(), (west + size / 2.0).to_radians(), 1500.0);
        let up = up_and_height(middle).0;
        let (east, north) = across(up);
        let (mut reach, mut low, mut high) = ([0.0f64; 2], f64::INFINITY, f64::NEG_INFINITY);
        for j in 0..=GRID {
            for i in 0..=GRID {
                let (lat, lon) = (south + size * j as f64 / GRID as f64, west + size * i as f64 / GRID as f64);
                let d = sub(ecef(lat.to_radians(), lon.to_radians(), height(self.focus, lat, lon)), middle);
                reach[0] = reach[0].max(dot(d, east).abs());
                reach[1] = reach[1].max(dot(d, north).abs());
                low = low.min(dot(d, up));
                high = high.max(dot(d, up));
            }
        }
        let (mid, half) = (0.5 * (low + high), 0.5 * (high - low) + 1.0);
        let c = [middle[0] + up[0] * mid, middle[1] + up[1] * mid, middle[2] + up[2] * mid];
        let mut volume = c.to_vec();
        for (axis, length) in [(east, reach[0]), (north, reach[1]), (up, half)] {
            volume.extend(axis.iter().map(|x| x * length));
        }
        // A degree is about 111 km; a tile's cells are a GRID-th of it, their sag a fraction of that
        (volume, size * 111_000.0 / GRID as f64 * 0.25)
    }
}

/// The tileset written into folder (made if it isn't there): `levels` deep under a root tile `span` degrees across
/// about focus (latitude, longitude, degrees). Returns its root's path (tileset.json).
pub fn write(folder: &Path, focus: (f64, f64), span: f64, levels: u32) -> Result<String, String> {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let maker = Maker { folder, focus, levels };
    root_written(folder, maker.tile(0, 0, 0, span, true)?)
}

/// write()'s tileset with the whole planet under it, for what is seen from space (the sky's planet against the tiles'
/// globe: the patch alone is a speck there): a root with no model, its children the patch and the globe's eight
/// octants (globe_tile())
pub fn write_globe(folder: &Path, focus: (f64, f64), span: f64, levels: u32) -> Result<String, String> {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let maker = Maker { folder, focus, levels };
    let mut children = vec![maker.tile(0, 0, 0, span, true)?];
    for south in [-90.0, 0.0] {
        for west in [-180.0, -90.0, 0.0, 90.0] {
            children.push(globe_tile(folder, south, west, focus, span)?);
        }
    }
    root_written(
        folder,
        json!({"boundingVolume": {"sphere": [0.0, 0.0, 0.0, 6.5e6]}, "geometricError": 1.0e7, "refine": "REPLACE", "children": children}),
    )
}

fn root_written(folder: &Path, root: Value) -> Result<String, String> {
    let tileset = json!({"asset": {"version": "1.0"}, "geometricError": 1.0e7, "root": root});
    let path = folder.join("tileset.json");
    std::fs::write(&path, tileset.to_string()).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

/// An octant of the globe, 90 degrees a side from its south-west corner (degrees): a grid of triangles at sea
/// level, wound as the patch's are, with no tiles under it; at a pole, where a row's corners are one point, each
/// cell's one whole triangle; none of the cells the patch (span degrees about focus) reaches into, so the ground
/// under a point is one tile's as a real tileset's is (the patch's own over it, and round it a gap to the next cell's
/// edge, the sky's planet seen through it). Its JSON, its model written.
fn globe_tile(folder: &Path, south: f64, west: f64, focus: (f64, f64), span: f64) -> Result<Value, String> {
    let n = GLOBE_GRID;
    let at = |j: usize, i: usize| (south + 90.0 * j as f64 / n as f64, west + 90.0 * i as f64 / n as f64);
    let mut points: Vec<V3> = Vec::new();
    for j in 0..=n {
        for i in 0..=n {
            let (lat, lon) = at(j, i);
            points.push(ecef(lat.to_radians(), lon.to_radians(), 0.0));
        }
    }
    let mut triangles = Vec::new();
    for j in 0..n {
        for i in 0..n {
            let a = (j * (n + 1) + i) as u32;
            let (b, c, d) = (a + 1, a + n as u32 + 1, a + n as u32 + 2);
            let (low, high) = (at(j, i), at(j + 1, i + 1));
            let apart = |from: f64, to: f64, middle: f64| from >= middle + span / 2.0 || to <= middle - span / 2.0;
            if !apart(low.0, high.0, focus.0) && !apart(low.1, high.1, focus.1) {
                continue;
            }
            if at(j, i).0 > -90.0 {
                triangles.push([a, b, d]);
            }
            if at(j + 1, i).0 < 90.0 {
                triangles.push([a, d, c]);
            }
        }
    }
    let center = [0, 1, 2].map(|k| points.iter().map(|p| p[k]).sum::<f64>() / points.len() as f64);
    let radius = points.iter().map(|p| dot(sub(*p, center), sub(*p, center)).sqrt()).fold(0.0, f64::max);
    let name = format!("globe_{}_{}", south as i64 + 90, west as i64 + 180);
    std::fs::write(folder.join(format!("{name}.glb")), encode_glb(center, &points, &triangles, "Synthetic; Test"))
        .map_err(|e| e.to_string())?;
    // (its error a cell's sag under the sphere)
    Ok(json!({"boundingVolume": {"sphere": [center[0], center[1], center[2], radius]}, "geometricError": 1700.0,
        "refine": "REPLACE", "content": {"uri": format!("{name}.glb")}}))
}
