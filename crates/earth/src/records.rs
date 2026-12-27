//! A tileset's JSON flattened: its tiles breadth first, so each one's children are in a row, with each one's content
//! link resolved against the tileset's own URL (and its session, as Google's are) and its bounding volume as a sphere
//! and a box. Made on the loader's threads.

use crate::geo::{
    Globe, IDENTITY, M4, RADIUS, V3, add, cross, dot, length, matrix_from_columns, multiply, outward, times,
    transform_point, transform_vector, unit,
};
use serde_json::Value;
use std::collections::VecDeque;

/// A node's kind: no content, a model, or a tileset of its own (whose root becomes its child once loaded)
pub const NONE: u8 = 0;
pub const GLB: u8 = 1;
pub const JSON: u8 = 2;

/// A tileset's tiles: each one's parent (an index into these, or -1 for the root, whose parent is the node that
/// linked to the tileset), its first child and how many it has, its depth under the root, content URL, kind, whether
/// it adds to its parent (ADD) or replaces it, geometric error, cumulative transform, and bounding sphere and box
/// (unit axes as rows, half lengths along them)
#[derive(Default, Debug)]
pub struct Records {
    pub parents: Vec<i32>,
    pub first_child: Vec<i32>,
    pub child_count: Vec<i32>,
    pub depths: Vec<i32>,
    pub urls: Vec<Option<String>>,
    pub kinds: Vec<u8>,
    pub adds: Vec<bool>,
    pub errors: Vec<f64>,
    pub transforms: Vec<Option<M4>>,
    pub centers: Vec<V3>,
    pub radii: Vec<f64>,
    pub axes: Vec<[V3; 3]>,
    pub halves: Vec<V3>,
}

impl Records {
    pub fn len(&self) -> usize {
        self.urls.len()
    }

    pub fn is_empty(&self) -> bool {
        self.urls.is_empty()
    }
}

pub fn content_kind(url: &str) -> u8 {
    let path = url.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
    if path.ends_with(".json") { JSON } else { GLB }
}

pub fn is_web(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

/// A tileset's address without what can hold a key to it, whatever a provider calls it, for what's printed: its query and
/// fragment, and a name and password before its host. A path is as it was (export_earth.py's public_address() is the
/// same for the map's file)
pub fn public_address(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else { return url.to_string() };
    let rest = rest.split(['?', '#']).next().unwrap_or("");
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    format!("{scheme}://{}{path}", host.rsplit('@').next().unwrap_or(""))
}

/// A URL split: (what's before its path: scheme and host, "" for a plain path; its path; its query, without the "?")
fn split(url: &str) -> (&str, &str, &str) {
    let url = url.split('#').next().unwrap_or("");
    let (rest, query) = url.split_once('?').unwrap_or((url, ""));
    if let Some(at) = rest.find("://") {
        let path_at = rest[at + 3..].find('/').map_or(rest.len(), |k| at + 3 + k);
        (&rest[..path_at], &rest[path_at..], query)
    } else {
        ("", rest, query)
    }
}

/// A path's "." and ".." parts worked out
fn normalized(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "." => {}
            ".." => {
                if parts.len() > 1 {
                    parts.pop();
                }
            }
            _ => parts.push(part),
        }
    }
    parts.join("/")
}

/// A tile's content URI resolved against the URL of the tileset it's in, which may be a path from the host alone
/// (Google's), with the base's query parameters it doesn't have itself (a session, as clients of 3D Tiles keep them)
pub fn resolve(base: &str, uri: &str) -> String {
    let (host, path, query) = split(base);
    let joined = if uri.contains("://") {
        uri.to_string()
    } else if uri.starts_with('/') && !host.is_empty() {
        format!("{host}{uri}")
    } else if uri.starts_with('/') {
        uri.to_string()
    } else {
        let folder = &path[..path.rfind('/').map_or(0, |k| k + 1)];
        let (own_path, own_query) = uri.split_once('?').unwrap_or((uri, ""));
        let whole = normalized(&format!("{folder}{own_path}"));
        if own_query.is_empty() { format!("{host}{whole}") } else { format!("{host}{whole}?{own_query}") }
    };
    if query.is_empty() {
        return joined;
    }
    let joined = joined.split('#').next().unwrap_or("").to_string();
    let own = joined.split_once('?').map_or("", |(_, q)| q);
    let names: Vec<&str> =
        own.split('&').filter(|p| !p.is_empty()).map(|p| p.split('=').next().unwrap_or("")).collect();
    let missing: Vec<&str> =
        query.split('&').filter(|p| !p.is_empty() && !names.contains(&p.split('=').next().unwrap_or(""))).collect();
    if missing.is_empty() {
        joined
    } else if own.is_empty() {
        format!("{}?{}", joined.trim_end_matches('?'), missing.join("&"))
    } else {
        format!("{joined}&{}", missing.join("&"))
    }
}

/// The session a link carries (its query's "session", as Google's do), if it does
pub fn session_of(url: &str) -> Option<&str> {
    split(url).2.split('&').find_map(|p| p.strip_prefix("session=")).filter(|id| !id.is_empty())
}

/// A link asked for in another session than the one it carries; one that carries none, as it is
pub fn in_session(url: &str, session: &str) -> String {
    match session_of(url) {
        Some(old) if old != session => {
            // (split()'s parts are the URL's own: where the id begins in it)
            let at = old.as_ptr() as usize - url.as_ptr() as usize;
            format!("{}{session}{}", &url[..at], &url[at + old.len()..])
        }
        _ => url.to_string(),
    }
}

fn numbers(value: &Value) -> Vec<f64> {
    value.as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default()
}

/// A tile's boundingVolume (box, sphere or region) as a sphere and a box around its points on the globe: center,
/// radius, unit axes (rows) and half lengths, and the most its ground is scaled by there. Other volumes than boxes: cubes
/// around their spheres.
fn volume(volume: &Value, transform: Option<&M4>, globe: Globe) -> Result<(V3, f64, [V3; 3], V3, f64), String> {
    let cube = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    if let Some(b) = volume.get("box") {
        let b = numbers(b);
        if b.len() != 12 {
            return Err("a bounding box not twelve numbers".into());
        }
        let mut center = [b[0], b[1], b[2]];
        let mut rows = [[b[3], b[4], b[5]], [b[6], b[7], b[8]], [b[9], b[10], b[11]]];
        if let Some(t) = transform {
            center = transform_point(t, center);
            for row in rows.iter_mut() {
                *row = transform_vector(t, *row);
            }
        }
        let radius = rows.iter().map(|r| dot(*r, *r)).sum::<f64>().sqrt();
        let lengths = [length(rows[0]), length(rows[1]), length(rows[2])];
        let mut units = [unit(rows[0]), unit(rows[1]), unit(rows[2])];
        // A flat box's missing axis (zero length): any unit vector across the other two
        for k in 0..3 {
            if lengths[k] < 1e-9 {
                let (a, b) = (units[(k + 1) % 3], units[(k + 2) % 3]);
                let normal = cross(a, b);
                units[k] = if length(normal) > 1e-9 { unit(normal) } else { cube[k] };
            }
        }
        return Ok(globe.volume(center, radius, units, lengths));
    }
    if let Some(s) = volume.get("sphere") {
        let s = numbers(s);
        if s.len() != 4 {
            return Err("a bounding sphere not four numbers".into());
        }
        let (mut center, mut radius) = ([s[0], s[1], s[2]], s[3]);
        if let Some(t) = transform {
            center = transform_point(t, center);
            let stretch = (0..3).map(|j| length([t[0][j], t[1][j], t[2][j]])).fold(0.0, f64::max);
            radius *= stretch;
        }
        return Ok(globe.volume(center, radius, cube, [radius; 3]));
    }
    if let Some(r) = volume.get("region") {
        let r = numbers(r);
        if r.len() != 6 {
            return Err("a bounding region not six numbers".into());
        }
        let (west, south, mut east, north, low, high) = (r[0], r[1], r[2], r[3], r[4], r[5]);
        if east < west {
            east += std::f64::consts::TAU;
        }
        if let Globe::Shape(shape) = globe {
            let ways: Vec<V3> = (0..49)
                .map(|k| {
                    outward(south + (north - south) * (k / 7) as f64 / 6.0, west + (east - west) * (k % 7) as f64 / 6.0)
                })
                .collect();
            return Ok(shape.bounds(&ways, low, high, (east - west).max(north - south) / 6.0));
        }
        if (east - west).max(north - south) > 0.5 {
            let radius = RADIUS + high + 30000.0;
            return Ok(([0.0; 3], radius, cube, [radius; 3], 1.0));
        }
        let mut points = Vec::with_capacity(50);
        for h in [low, high] {
            for i in 0..5 {
                for j in 0..5 {
                    points.push(globe.at(
                        south + (north - south) * i as f64 / 4.0,
                        west + (east - west) * j as f64 / 4.0,
                        h,
                    ));
                }
            }
        }
        // (a box as its ground lies, east, north and up: a cube as wide as the region is high, thousands of meters round a
        // small tile in the mountains, put the camera inside every tile near it, and each was refined to the last)
        let (up, north) = globe.up_and_north(0.5 * (south + north), 0.5 * (west + east));
        let axes = [cross(north, up), north, up];
        let (mut least, mut most) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for p in &points {
            for k in 0..3 {
                least[k] = least[k].min(dot(*p, axes[k]));
                most[k] = most[k].max(dot(*p, axes[k]));
            }
        }
        // (1% and a meter for the curve between the points)
        let halves = [0, 1, 2].map(|k| 0.505 * (most[k] - least[k]) + 1.0);
        let center = (0..3).fold([0.0; 3], |c, k| add(c, times(axes[k], 0.5 * (least[k] + most[k]))));
        return Ok((center, length(halves), axes, halves, 1.0));
    }
    Err("a bounding volume that's no box, sphere or region".into())
}

/// A tileset's JSON (linked from a node with this transform, refinement (add: ADD) and error) as Records, its volumes on
/// the globe
pub fn flatten(
    tileset: &Value,
    url: &str,
    transform: Option<M4>,
    add: bool,
    error: f64,
    globe: Globe,
) -> Result<Records, String> {
    let root = tileset.get("root").ok_or("a tileset without a root")?;
    let mut records = Records::default();
    // Breadth first: a tile's children are given their places as it's taken, the next ones free, in a row
    let mut waiting: VecDeque<(&Value, i32, Option<M4>, bool, f64, i32)> = VecDeque::new();
    waiting.push_back((root, -1, transform, add, error, 0));
    let mut placed = 1i32;
    while let Some((tile, parent, above_transform, above_add, above_error, depth)) = waiting.pop_front() {
        let mut tile_transform = above_transform;
        if let Some(local) = tile.get("transform").and_then(|t| matrix_from_columns(&numbers(t))) {
            tile_transform = Some(match above_transform {
                Some(above) => multiply(&above, &local),
                None => local,
            });
        }
        // (the identity is none at all)
        if tile_transform == Some(IDENTITY) {
            tile_transform = None;
        }
        let content = tile.get("content").or_else(|| tile.get("contents").and_then(|c| c.get(0)));
        let uri = content.and_then(|c| c.get("uri").or_else(|| c.get("url"))).and_then(|u| u.as_str());
        let content_url = uri.map(|u| resolve(url, u));
        let index = records.urls.len() as i32;
        records.parents.push(parent);
        records.kinds.push(content_url.as_deref().map_or(NONE, content_kind));
        records.urls.push(content_url);
        let tile_add = match tile.get("refine").and_then(|r| r.as_str()) {
            Some(refine) => refine.eq_ignore_ascii_case("ADD"),
            None => above_add,
        };
        let tile_error = tile.get("geometricError").and_then(|e| e.as_f64()).unwrap_or(above_error);
        records.adds.push(tile_add);
        records.depths.push(depth);
        records.transforms.push(tile_transform);
        let (center, radius, axes, halves, scale) = volume(
            tile.get("boundingVolume").ok_or("a tile without a bounding volume")?,
            tile_transform.as_ref(),
            globe,
        )?;
        // (a tile blown up is as much coarser)
        records.errors.push(tile_error * scale);
        records.centers.push(center);
        records.radii.push(radius);
        records.axes.push(axes);
        records.halves.push(halves);
        let children = tile.get("children").and_then(|c| c.as_array()).map(|c| c.as_slice()).unwrap_or(&[]);
        records.first_child.push(placed);
        records.child_count.push(children.len() as i32);
        placed += children.len() as i32;
        for child in children {
            waiting.push_back((child, index, tile_transform, tile_add, tile_error, depth + 1));
        }
    }
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::sub;

    /// An address as it's printed has no key in it, wherever a provider wants it but in the path
    #[test]
    fn an_address_without_its_key() {
        for (address, printed) in [
            ("https://tiles.example/v1/root.json?key=SECRET", "https://tiles.example/v1/root.json"),
            ("https://tiles.example/root.json?v=1&access_token=SECRET#SECRET", "https://tiles.example/root.json"),
            ("http://me:SECRET@tiles.example:81/a/root.json", "http://tiles.example:81/a/root.json"),
            ("http://me:SEC@RET@tiles.example", "http://tiles.example"),
            ("https://tiles.example/@2x/root.json", "https://tiles.example/@2x/root.json"),
            ("https://tiles.example?key=SECRET/x@y", "https://tiles.example"),
            ("/home/me/tiles?/root@2.json", "/home/me/tiles?/root@2.json"),
            ("google", "google"),
        ] {
            assert_eq!(public_address(address), printed);
        }
    }

    /// A region's box holds all of it, and is as high as the region is, not as wide as it's high: a tile 60 m wide in the
    /// mountains, its region 5 km high, isn't within a kilometer of a camera 3 km beside it
    #[test]
    fn a_region_in_its_box() {
        for globe in [Globe::Ellipsoid, Globe::Sphere] {
            for (lat, lon, size) in
                [(46.0f64, 7.7f64, 0.0005f64), (-33.0, -179.9, 0.02), (71.0, 100.0, 3.0), (2.0, 30.0, 25.0)]
            {
                let (low, high) = (-60.0, 5000.0);
                let (south, west, wide) = (lat.to_radians(), lon.to_radians(), size.to_radians());
                let region = serde_json::json!({"region": [west, south, west + wide, south + wide, low, high]});
                let (center, radius, axes, halves, _) = volume(&region, None, globe).unwrap();
                for k in 0..21 * 21 * 2 {
                    let (i, j, h) = (k % 21, k / 21 % 21, [low, high][k / 441]);
                    let p = globe.at(south + wide * i as f64 / 20.0, west + wide * j as f64 / 20.0, h);
                    let off = sub(p, center);
                    assert!(length(off) <= radius, "{size} degrees at {lat}: out of its sphere");
                    for a in 0..3 {
                        assert!(dot(off, axes[a]).abs() <= halves[a], "{size} degrees at {lat}: out of its box");
                    }
                }
                if size < 0.001 {
                    assert!(halves[0] < 40.0 && halves[1] < 40.0 && halves[2] < 2600.0, "{halves:?}");
                }
            }
        }
    }

    #[test]
    fn links() {
        let base = "https://tile.googleapis.com/v1/3dtiles/root.json";
        assert_eq!(
            resolve(base, "/v1/3dtiles/datasets/a/files/b.json?session=S"),
            "https://tile.googleapis.com/v1/3dtiles/datasets/a/files/b.json?session=S"
        );
        let inner = "https://tile.googleapis.com/v1/3dtiles/datasets/a/files/b.json?session=S";
        assert_eq!(
            resolve(inner, "/v1/3dtiles/datasets/a/files/c.glb"),
            "https://tile.googleapis.com/v1/3dtiles/datasets/a/files/c.glb?session=S"
        );
        assert_eq!(resolve(inner, "c.glb"), "https://tile.googleapis.com/v1/3dtiles/datasets/a/files/c.glb?session=S");
        assert_eq!(
            resolve(inner, "../c.glb?x=1"),
            "https://tile.googleapis.com/v1/3dtiles/datasets/a/c.glb?x=1&session=S"
        );
        assert_eq!(resolve("/tmp/tiles/tileset.json", "0/1.glb"), "/tmp/tiles/0/1.glb");
        assert_eq!(
            resolve("http://127.0.0.1:8766/tileset.json?session=S", "sub/t.json"),
            "http://127.0.0.1:8766/sub/t.json?session=S"
        );
        assert_eq!(content_kind("https://h/a/b.JSON?session=1"), JSON);
        assert_eq!(content_kind("https://h/a/b.glb"), GLB);
    }

    #[test]
    fn flattened() {
        let tileset: Value = serde_json::from_str(
            r#"{"root": {"boundingVolume": {"box": [0,0,0, 10,0,0, 0,10,0, 0,0,1]}, "geometricError": 100, "refine": "REPLACE",
                "children": [
                    {"boundingVolume": {"sphere": [5,5,0, 3]}, "geometricError": 50, "content": {"uri": "a.glb"},
                     "children": [{"boundingVolume": {"box": [5,5,0, 1,0,0, 0,1,0, 0,0,0]}, "content": {"uri": "/x/deep.json"}}]},
                    {"boundingVolume": {"box": [-5,-5,0, 5,0,0, 0,5,0, 0,0,1]}, "geometricError": 50, "refine": "ADD",
                     "content": {"uri": "b.glb"}}]}}"#,
        )
        .unwrap();
        let r = flatten(&tileset, "http://h/t/tileset.json?session=S", None, false, 0.0, Globe::Ellipsoid).unwrap();
        assert_eq!(r.len(), 4);
        assert_eq!(r.parents, vec![-1, 0, 0, 1]);
        assert_eq!(r.first_child, vec![1, 3, 4, 4]);
        assert_eq!(r.child_count, vec![2, 1, 0, 0]);
        assert_eq!(r.kinds, vec![NONE, GLB, GLB, JSON]);
        assert_eq!(r.adds, vec![false, false, true, false]);
        assert_eq!(r.errors, vec![100.0, 50.0, 50.0, 50.0]);
        assert_eq!(r.urls[3].as_deref(), Some("http://h/x/deep.json?session=S"));
        assert_eq!(r.urls[1].as_deref(), Some("http://h/t/a.glb?session=S"));
        // The flat box's missing axis is across the other two
        assert!((r.axes[3][2][2].abs() - 1.0).abs() < 1e-12 && r.halves[3][2] == 0.0);
    }
}
