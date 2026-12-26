//! subdivide.json: a few faces of a mesh split by their scheme's rules, against the add-on's own (its
//! subdivision.LocalMesh and LoopMesh, recorded by record_engine_subdivide.py, see spec/vectors.md): every face's
//! control points, every whole vertex's limit point and every split, to the last digit; in floats within rounding.

use dashu::integer::{IBig, UBig};
use dashu::rational::RBig;
use eternal_return_engine::subdivide::{Control, LocalMesh};
use eternal_return_engine::weights::Weights;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

fn whole(v: &Value) -> IBig {
    v.as_str().expect("a whole number in decimal").parse().expect("a whole number")
}

fn index(v: &Value) -> usize {
    v.as_u64().expect("an index") as usize
}

fn mesh_of(sides: usize, m: &Value) -> LocalMesh<IBig> {
    let points: HashMap<usize, Vec<IBig>> = m["points"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(x, p)| (x.parse().unwrap(), p.as_array().unwrap().iter().map(whole).collect()))
        .collect();
    let valence: HashMap<usize, usize> =
        m["valence"].as_object().unwrap().iter().map(|(x, n)| (x.parse().unwrap(), index(n))).collect();
    let loops: Vec<Vec<usize>> =
        m["loops"].as_array().unwrap().iter().map(|l| l.as_array().unwrap().iter().map(index).collect()).collect();
    let boundary: BTreeSet<(usize, usize)> =
        m["boundary"].as_array().unwrap().iter().map(|e| (index(&e[0]), index(&e[1]))).collect();
    LocalMesh::new(sides, points, valence, loops, whole(&m["scale"]), boundary)
}

/// A regular patch's control points as the add-on had them: none for a piece on an open edge ([`Control::Past`])
fn as_recorded(control: Option<Vec<Control>>) -> Option<Vec<usize>> {
    control?.into_iter().map(|c| if let Control::At(x) = c { Some(x) } else { None }).collect()
}

/// A mesh's answers against the recorded ones
fn answers(name: &str, mesh: &LocalMesh<IBig>, m: &Value) {
    for (t, want) in m["control"].as_array().unwrap().iter().enumerate() {
        let want: Option<Vec<usize>> = want.as_array().map(|c| c.iter().map(index).collect());
        assert_eq!(as_recorded(mesh.control(t)), want, "{name}: face {t}'s control points");
    }
    let regular: BTreeSet<usize> = m["regular"].as_array().unwrap().iter().map(index).collect();
    let mut limits = 0;
    for x in mesh.points.keys() {
        let on_edge = mesh.boundary.iter().any(|&(a, b)| a == *x || b == *x);
        assert_eq!(mesh.regular(*x) && !on_edge, regular.contains(x), "{name}: whether vertex {x} is regular");
        let want = m["limit"].get(x.to_string());
        assert_eq!(mesh.complete(*x), want.is_some(), "{name}: whether vertex {x} has its whole ring");
        if let Some(want) = want {
            let want: Vec<RBig> = want
                .as_array()
                .unwrap()
                .iter()
                .map(|c| RBig::from_parts(whole(&c[0]), UBig::try_from(whole(&c[1])).unwrap()))
                .collect();
            assert_eq!(mesh.limit(*x), want, "{name}: vertex {x}'s limit point");
            limits += 1;
        }
    }
    assert!(limits > 0, "{name}: no limit point checked");
}

/// Two meshes the same: points, valences, faces, scale and boundary
fn same(name: &str, got: &LocalMesh<IBig>, want: &LocalMesh<IBig>) {
    assert_eq!(got.scale, want.scale, "{name}: the scale");
    assert_eq!(got.loops, want.loops, "{name}: the faces");
    assert_eq!(got.valence, want.valence, "{name}: the valences");
    assert_eq!(got.boundary, want.boundary, "{name}: the boundary");
    assert_eq!(got.points.len(), want.points.len(), "{name}: how many points");
    for (x, p) in &want.points {
        assert_eq!(got.points.get(x), Some(p), "{name}: point {x}");
    }
}

fn children_of(m: &Value) -> Vec<[Option<usize>; 4]> {
    m["children"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let row: Vec<Option<usize>> =
                row.as_array().unwrap().iter().map(|c| c.as_u64().map(|c| c as usize)).collect();
            [row[0], row[1], row[2], row[3]]
        })
        .collect()
}

#[test]
fn splits_match_the_add_on() {
    let text =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/engine/subdivide.json")).unwrap();
    let data: Value = serde_json::from_str(&text).unwrap();
    let cases = data["cases"].as_array().unwrap();
    assert!(cases.len() >= 7);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let sides = index(&case["sides"]);
        let mesh = mesh_of(sides, &case["mesh"]);
        answers(name, &mesh, &case["mesh"]);
        let (once, children) = mesh.subdivide();
        assert_eq!(children, children_of(&case["mesh"]), "{name}: the split's children");
        let want_once = mesh_of(sides, &case["once"]);
        same(&format!("{name}, split"), &once, &want_once);
        answers(&format!("{name}, split"), &once, &case["once"]);
        let (twice, children) = once.subdivide();
        assert_eq!(children, children_of(&case["once"]), "{name}: the second split's children");
        same(&format!("{name}, split twice"), &twice, &mesh_of(sides, &case["twice"]));
        answers(&format!("{name}, split twice"), &twice, &case["twice"]);
        // The faces round the split's first face, a mesh of their own (some of its vertices without their rings)
        let (near, at) = once.around(index(&case["around"]["of"]), 2);
        assert_eq!(at, index(&case["around"]["at"]), "{name}: the face's place among those round it");
        same(&format!("{name}, round a face"), &near, &mesh_of(sides, &case["around"]["mesh"]));
        answers(&format!("{name}, round a face"), &near, &case["around"]["mesh"]);
        assert_eq!(near.subdivide().1, children_of(&case["around"]["mesh"]), "{name}: the children round a face");
        // In floats: the same split, within rounding
        let floats: LocalMesh<f64> = LocalMesh::new(
            sides,
            mesh.points.iter().map(|(x, p)| (*x, p.iter().map(|c| c.to_f64().value()).collect())).collect(),
            mesh.valence.clone(),
            mesh.loops.clone(),
            IBig::ONE,
            mesh.boundary.clone(),
        );
        let (split, _) = floats.subdivide();
        let want = case["floats"].as_object().unwrap();
        assert_eq!(split.points.len(), want.len(), "{name}: how many points in floats");
        for (x, p) in want {
            let got = &split.points[&x.parse::<usize>().unwrap()];
            for (g, w) in got.iter().zip(p.as_array().unwrap()) {
                let w = f64::from_bits(w.as_u64().unwrap());
                assert!((g - w).abs() <= 1e-12 * w.abs().max(1.0), "{name}: point {x} in floats, {g} for {w}");
            }
        }
    }
}

/// The schemes' regular patches against the ones the add-on gives the core's smooth chart (smooth.json's cases)
#[test]
fn patches_match_the_add_on() {
    use eternal_return_engine::subdivide::{catmull_clark_patch, loop_patch};
    let text =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/engine/smooth.json")).unwrap();
    let data: Value = serde_json::from_str(&text).unwrap();
    let float = |v: &Value| f64::from_bits(v.as_u64().unwrap());
    let mut checked = 0;
    for case in data["cases"].as_array().unwrap() {
        let order = index(&case["order"]);
        for (name, patch, own) in
            [("quad", catmull_clark_patch(), 4), ("triangle", loop_patch().expect("the Loop patch"), 5)]
        {
            let Some(want) = case[name].as_array() else { continue };
            let (m, d, controls) = patch;
            assert_eq!(d.to_f64().value(), float(&want[1]), "{name}: the patch's denominator");
            let recorded: Vec<f64> = want[0].as_array().unwrap().iter().map(float).collect();
            assert_eq!(recorded.len(), order * order * controls, "{name}: the recorded patch's size");
            // (the chart's order may be more than the scheme's own: its patch padded with zeros)
            for a in 0..order {
                for b in 0..order {
                    for i in 0..controls {
                        let mine =
                            if a < own && b < own { m[(a * own + b) * controls + i].to_f64().value() } else { 0.0 };
                        assert_eq!(mine, recorded[(a * order + b) * controls + i], "{name}: M[{a}][{b}][{i}]");
                    }
                }
            }
            checked += 1;
        }
    }
    assert!(checked >= 4);
}

fn key_of(sides: usize, k: &Value) -> eternal_return_engine::subdivide::ShapeKey {
    let loops =
        k["loops"].as_array().unwrap().iter().map(|l| l.as_array().unwrap().iter().map(index).collect()).collect();
    let valence = k["valence"].as_array().unwrap().iter().map(index).collect();
    let boundary = k["boundary"].as_array().unwrap().iter().map(|e| (index(&e[0]), index(&e[1]))).collect();
    (sides, loops, valence, boundary)
}

fn rows_close(name: &str, got: &Weights, want: &Value) {
    let (got, columns, want) = (got.full(), got.from(), want.as_array().unwrap());
    assert_eq!(got.len(), want.len() * columns, "{name}: how many rows");
    for (g, w) in got.chunks_exact(columns).zip(want) {
        let w: Vec<f64> = w.as_array().unwrap().iter().map(|x| f64::from_bits(x.as_u64().unwrap())).collect();
        assert_eq!(g.len(), w.len(), "{name}: a row's length");
        for (a, b) in g.iter().zip(&w) {
            assert!((a - b).abs() <= 1e-14, "{name}: {a} for {b}");
        }
    }
}

/// A shape against the recorded one, and its children's down the levels recorded
fn shape_matches(name: &str, sides: usize, shape: &eternal_return_engine::subdivide::Shape, want: &Value) -> usize {
    assert_eq!(shape.key, key_of(sides, &want["key"]), "{name}: the shape's key");
    assert_eq!(shape.n, index(&want["n"]), "{name}: the shape's vertices");
    let control: Option<Vec<usize>> = want["control"].as_array().map(|c| c.iter().map(index).collect());
    assert_eq!(as_recorded(shape.control.clone()), control, "{name}: the shape's control points");
    rows_close(&format!("{name}: limits"), &shape.limits(), &want["limits"]);
    let mut checked = 1;
    for (c, (child, told)) in shape.children().iter().zip(want["children"].as_array().unwrap()).enumerate() {
        assert_eq!(child.is_some(), !told.is_null(), "{name}: whether child {c} can be worked out");
        let Some((key, matrix, _)) = child else { continue };
        assert_eq!(key, &key_of(sides, &told["key"]), "{name}: child {c}'s key");
        rows_close(&format!("{name}: child {c}'s matrix"), matrix, &told["matrix"]);
        if !told["shape"].is_null() {
            let below = eternal_return_engine::subdivide::Shape::new(key.clone());
            checked += shape_matches(&format!("{name}, child {c}"), sides, &below, &told["shape"]);
        }
    }
    checked
}

#[test]
fn shapes_match_the_add_on() {
    use eternal_return_engine::subdivide::{Shape, canonical};
    let text =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/engine/subdivide.json")).unwrap();
    let data: Value = serde_json::from_str(&text).unwrap();
    let mut checked = 0;
    for case in data["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let sides = index(&case["sides"]);
        let mesh = mesh_of(sides, &case["mesh"]);
        let (about, at) = mesh.around(0, 2);
        let (key, order) = canonical(&about, at).expect("the faces round a face are joined");
        let shape = Shape::new(key);
        let want_order: Vec<usize> = case["shapes"]["order"].as_array().unwrap().iter().map(index).collect();
        assert_eq!(order, want_order, "{name}: the vertices' order");
        checked += shape_matches(name, sides, &shape, &case["shapes"]["root"]);
    }
    assert!(checked > 12, "only {checked} shapes checked");
}

/// A piece on an open edge, its corners there ones of two quads or three triangles, is a polynomial as any inside is,
/// its control points past the edge told from those beside it: at each of its quarter points what the mesh split twice
/// has there, exactly. On sheets of quads, of triangles and of both, their points anywhere.
#[test]
fn a_piece_on_an_open_edge_is_its_polynomial() {
    use eternal_return_engine::smooth::Kind;
    use eternal_return_engine::subdivide::{SchemePatch, catmull_clark_patch, loop_patch};
    const N: usize = 6;
    let at = |i: usize, j: usize| j * (N + 1) + i;
    let (quads, triangles) = (catmull_clark_patch(), loop_patch().unwrap());
    for (sides, quads_from) in [(4, 0), (3, N), (0, N / 2)] {
        // (a row of quads from there on, of triangles before)
        let mut loops = Vec::new();
        for (i, j) in (0..N).flat_map(|j| (0..N).map(move |i| (i, j))) {
            let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            if j >= quads_from { loops.push(vec![a, b, c, d]) } else { loops.extend([vec![a, b, d], vec![b, c, d]]) }
        }
        let mut faces: HashMap<(usize, usize), usize> = HashMap::new();
        for face in &loops {
            for s in 0..face.len() {
                let (a, b) = (face[s], face[(s + 1) % face.len()]);
                *faces.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        let boundary: BTreeSet<(usize, usize)> = faces.into_iter().filter(|(_, n)| *n == 1).map(|(e, _)| e).collect();
        let place = |x: usize| {
            (0..3).map(|k| IBig::from(((x * x * 7919 + 104729 * (k + 1) * (x + 3)) % 2003) as i64 - 1001)).collect()
        };
        let mesh = LocalMesh::new(
            sides,
            (0..(N + 1) * (N + 1)).map(|x| (x, place(x))).collect(),
            (0..(N + 1) * (N + 1)).map(|x| (x, loops.iter().filter(|face| face.contains(&x)).count())).collect(),
            loops,
            IBig::ONE,
            boundary,
        );
        let (finer, halves) = mesh.subdivide();
        let (finest, quarters) = finer.subdivide();
        let mut on_edge = 0;
        for (t, face) in mesh.loops.iter().enumerate() {
            let Some(control) = mesh.control(t) else { continue };
            on_edge += control.iter().any(|c| matches!(c, Control::Past(..))) as usize;
            let points: Vec<Vec<IBig>> = control.iter().map(|c| c.of_whole(|x| &mesh.points[&x])).collect();
            let (kind, (m, d, controls)): (Kind, &SchemePatch) =
                if face.len() == 4 { (Kind::Quad, &quads) } else { (Kind::Triangle, &triangles) };
            let order = (m.len() / controls).isqrt();
            let polynomial = |u: &RBig, v: &RBig, k: usize| -> RBig {
                let power = |x: &RBig, n: usize| (0..n).fold(RBig::ONE, |out, _| out * x);
                (0..order * order)
                    .map(|ab| {
                        let sum: IBig = (0..*controls).map(|i| &m[ab * controls + i] * &points[i][k]).sum();
                        RBig::from(sum) / RBig::from(d.clone()) * power(u, ab / order) * power(v, ab % order)
                    })
                    .fold(RBig::ZERO, |a, b| a + b)
            };
            let two = RBig::from(2);
            let whole = |x: f64| RBig::from(x as i64);
            for (c, d) in (0..4).flat_map(|c| (0..4).map(move |d| (c, d))) {
                let piece = quarters[halves[t][c].unwrap()][d].unwrap();
                for (corner, x) in kind.corners().iter().zip(&finest.loops[piece]) {
                    let (mut u, mut v) = (whole(corner.0), whole(corner.1));
                    for child in [d, c] {
                        let ((ou, ov), turn) = kind.children()[child];
                        (u, v) = ((whole(ou) + whole(turn) * u) / &two, (whole(ov) + whole(turn) * v) / &two);
                    }
                    let want = finest.limit(*x);
                    for (k, want) in want.iter().enumerate() {
                        assert_eq!(&polynomial(&u, &v, k), want, "sides {sides}: face {t} at {u} {v}");
                    }
                }
            }
        }
        // (all round but the pieces at the sheet's corners, and by the quads' and triangles' side)
        assert!(on_edge >= 4 * (N - 2) - 4, "sides {sides}: {on_edge} pieces on the open edge");
    }
}
