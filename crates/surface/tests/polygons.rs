//! Faces of more than four sides (polygons.rs): how they're cut, and that the map flown is the mesh's own

mod common;

use common::{Mesh, cells, cube, house, length, less, made, prism, regular, sheet};
use eternal_return_engine::rule::Rule;
use eternal_return_surface::Surface;
use eternal_return_surface::complete::{complete, vertex_points};
use eternal_return_surface::flown::Flown;
use eternal_return_surface::polygons::CornerTiles;
use serde_json::{Value, json};
use std::sync::Arc;

type V3 = [f64; 3];

/// An L (its last corner, 4, turns inward) with a corner in the middle of its long straight side
const BENT: [[f64; 2]; 7] = [[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0], [1.0, 2.0], [0.0, 2.0]];

/// Twice a polygon's area, along each axis
fn area(corners: &[V3]) -> V3 {
    let mut total = [0.0; 3];
    for (a, b) in corners.iter().zip(corners.iter().cycle().skip(1)) {
        for (k, sum) in total.iter_mut().enumerate() {
            *sum += a[(k + 1) % 3] * b[(k + 2) % 3] - a[(k + 2) % 3] * b[(k + 1) % 3];
        }
    }
    total
}

fn places(points: &[V3], face: &[usize]) -> Vec<V3> {
    face.iter().map(|&x| points[x]).collect()
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Flat faces' tiles cover each face once, none of them folded over, whatever its shape; and the mesh's vertices keep
/// their numbers and places
#[test]
fn flat_tiles_cover_their_faces() {
    for (polygon, tiles) in [(regular(5), 5), (regular(12), 12), (BENT.to_vec(), 11)] {
        let (points, faces) = prism(&polygon, false);
        let cut = CornerTiles::of(&faces, &points).unwrap();
        let at = cut.points(&points, false);
        assert_eq!(at[..points.len()], points);
        assert_eq!(cut.from.iter().filter(|&&f| f == 0).count(), 4, "a quad's");
        assert_eq!(cut.from.iter().filter(|&&f| f == polygon.len()).count(), tiles, "of the end's {}", polygon.len());
        for (f, face) in faces.iter().enumerate() {
            let whole = area(&places(&points, face));
            let mut covered = [0.0; 3];
            for (tile, _) in cut.tiles.iter().zip(&cut.from).filter(|(_, from)| **from == f) {
                let corners = places(&at, tile);
                for k in 0..4 {
                    let turn = area(&[corners[(k + 3) % 4], corners[k], corners[(k + 1) % 4]]);
                    assert!(dot(turn, whole) > 0.0, "a tile of face {f} folds over: {corners:?}");
                }
                let part = area(&corners);
                covered = [0, 1, 2].map(|a| covered[a] + part[a]);
            }
            assert!(length(less(covered, whole)) < 1e-12, "face {f}: {covered:?} of {whole:?}");
        }
    }
}

/// Two faces' tiles meet corner to corner: each side of a tile is one other tile's too, the other way round
#[test]
fn tiles_meet() {
    for (points, faces) in [prism(&regular(5), false), prism(&BENT, false)] {
        let cut = CornerTiles::of(&faces, &points).unwrap();
        let mut sides: Vec<[usize; 2]> =
            cut.tiles.iter().flat_map(|tile| (0..4).map(|k| [tile[k], tile[(k + 1) % 4]])).collect();
        sides.sort_unstable();
        assert!(sides.windows(2).all(|pair| pair[0] != pair[1]));
        assert!(sides.iter().all(|&[a, b]| sides.binary_search(&[b, a]).is_ok()));
    }
}

/// The smooth tiles' surface is the mesh's own: a quad mesh's tiles, which nothing needs, have the surface its quads do
/// (its corners on it, and its faces' and sides' middles), a closed one's and one's with a rim
#[test]
fn smooth_tiles_have_the_meshs_surface() {
    for (points, faces) in [cube(), sheet(3)] {
        let map = made(cells(&(points.clone(), faces.clone()), "catmull_clark", "0 0 0 0 0", 2));
        let cut = CornerTiles::of(&faces, &points).unwrap();
        let found = vertex_points(&cut.tiles, &cut.points(&points, true), "catmull_clark").unwrap();
        for (tile, &f) in cut.tiles.iter().zip(&cut.from) {
            let k = faces[f].iter().position(|&x| x == tile[0]).unwrap();
            let corners = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
            let halfway = |a: usize, b: usize| [0, 1].map(|c| (corners[a % 4][c] + corners[b % 4][c]) / 2.0);
            let wanted = [corners[k], halfway(k, k + 1), [0.5, 0.5], halfway(k + 3, k)];
            for (&x, [u, v]) in tile.iter().zip(wanted) {
                let at = map.points(&[f as i64], &[u], &[v]).unwrap()[0];
                assert!(length(less(found[x], at)) < 1e-7, "face {f} at ({u}, {v}): {:?} for {at:?}", found[x]);
            }
        }
    }
}

/// A map of a mesh with larger faces flies: its world at a vertex by the mesh's own number, its levels split any number
/// of ways (3 x 3 beside triangles too, which smooth quads and triangles together can't), its faces colored by the
/// mesh's. One with triangles and quads alone isn't cut.
#[test]
fn flown() {
    let mut mixed: Mesh = prism(&regular(5), false);
    // (a pyramid of triangles on one end: five-, four- and three-sided faces)
    let top = mixed.1.remove(5);
    mixed.0.push([0.0, 0.0, 2.0]);
    mixed.1.extend((0..5).map(|k| vec![top[k], top[(k + 1) % 5], 10]));
    let last = mixed.0.len() - 1;
    for (chart, k) in [("bilinear", 2), ("bilinear", 5), ("stam_loop", 2), ("stam_loop", 3)] {
        let map = Arc::new(made(cells(&mixed, chart, &format!("3 0 {last:x} 0 0"), k)));
        assert_eq!(map.corners.len(), 5 * 4 + 5 + 5 * 3, "{chart}");
        let looks: Vec<u32> = (0..map.corners.len()).map(|f| map.look(f as i64)).collect();
        assert_eq!(looks[..4], [0; 4], "{chart}");
        assert_eq!((looks[20], looks[24], looks[25], looks[39]), (5, 5, 6, 10), "{chart}");
        let world = Flown::new(map.clone()).anchor(&map.text).unwrap();
        assert_eq!(map.corners[world.face][0], last, "{chart}: anchored at the vertex named");
        let at = map.points(&[world.face as i64], &[0.0], &[0.0]).unwrap()[0];
        let own = vertex_points(&mixed.1, &mixed.0, chart).unwrap()[last];
        assert!(length(less(at, own)) < 1e-7, "{chart}: {at:?}, its vertex's point {own:?}");
    }
    let mut data = cells(&house(), "stam_loop", "0 0 0 0 0", 2);
    complete(&mut data).unwrap();
    assert!(data["mesh"].get("from").is_none() && data["mesh"]["chart"] == "stam_loop");
}

/// Darb-i Imam's tiles, each a face as it is (a decagon, a hexagon and a bowtie, of ten, six and six sides), are cut into
/// triangles that cover it, on a flat map and a smooth one
#[test]
fn whole_tiles() {
    let rule = Rule::shared("darb_imam").unwrap();
    for (kind, tile) in rule.prototile.iter().enumerate() {
        let n = tile.len();
        let ideal: Vec<i64> = tile.iter().flatten().map(|x| i64::try_from(x.clone()).unwrap()).collect();
        let flat: Vec<V3> = tile.iter().map(|z| rule.ring.xy_float(z)).map(|(x, y)| [x, y, 0.0]).collect();
        for chart in ["bilinear", "catmull_clark"] {
            let mut data: Value = cells(&(flat.clone(), vec![(0..n).collect()]), chart, "0 0 0 0 0", 2);
            data["rule"] = json!({"name": "darb_imam"});
            data["motif"] = json!({"style": "hankin54", "half_width": 0.03, "outline": 0.2});
            data["faces"] = json!({"ideal": [ideal], "tiles": [[kind, 0, 0, 0, 0, 0, 0]]});
            complete(&mut data).unwrap();
            let read = |name: &str| data["mesh"][name].clone();
            let corners: Vec<Vec<usize>> = serde_json::from_value(read("corners")).unwrap();
            assert!(corners.iter().all(|face| face.len() == 3), "kind {kind}, {chart}");
            assert_eq!(read("from"), json!(vec![0; corners.len()]));
            let points: Vec<f64> = serde_json::from_value(read("positions")).unwrap();
            let points: Vec<V3> = points.chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect();
            let parts: Vec<f64> = corners.iter().map(|face| area(&places(&points, face))[2]).collect();
            let whole = area(&flat)[2];
            assert!(parts.iter().all(|&part| part > 0.0), "kind {kind}: {parts:?}");
            assert!((parts.iter().sum::<f64>() - whole).abs() < 1e-5, "kind {kind}: {parts:?} of {whole}");
            // (flown smooth, a rule's map has no open side: one tile alone isn't a map)
            let open = Surface::from_data(&data);
            assert!(if chart == "bilinear" { open.is_ok() } else { read("chart") == "loop" });
        }
    }
}
