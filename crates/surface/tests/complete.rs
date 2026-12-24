//! What the engine works out of a map's mesh and settings (complete.rs, labeled.rs, the engine's supply_fit.rs), held
//! against what each is meant to be.

mod common;

use common::{Dice, Mesh, cells, cube, house, length, less, made, octahedron, prism, regular, sheet};
use eternal_return_surface::complete::{complete, fitted, vertex_points};
use eternal_return_surface::{Surface, shape};
use serde_json::{Value, json};

const CHARTS: [(&str, fn() -> Mesh); 10] = [
    ("bilinear", cube),
    ("bilinear", house),
    ("catmull_clark", cube),
    ("catmull_clark", open),
    ("loop", octahedron),
    ("stam_loop", house),
    ("bilinear", pentagons),
    ("catmull_clark", pentagons),
    ("stam_loop", cup),
    ("bilinear", cup),
];

fn open() -> Mesh {
    sheet(4)
}

fn pentagons() -> Mesh {
    prism(&regular(5), false)
}

/// Six-sided, open at the bottom
fn cup() -> Mesh {
    prism(&regular(6), true)
}

/// A step of a face's (u, v) moves its point by as much as the mesh's measures say it may, and never leaves the ball
/// round the face: what the point below's search and every walk over the faces trust
#[test]
fn faces_measures_hold() {
    let mut dice = Dice::new(1);
    for (chart, mesh) in CHARTS {
        let mesh = mesh();
        let mut data = cells(&mesh, chart, "0 0 0 0 0", 2);
        complete(&mut data).unwrap();
        let bound = |name: &str| -> Vec<f64> { serde_json::from_value(data["mesh"][name].clone()).unwrap() };
        let (lo, hi) = (bound("sigma_lo"), bound("sigma_hi"));
        let map = made(data);
        for _ in 0..400 {
            let f = dice.below(map.corners.len());
            let (mut u, mut v) = (0.001 + 0.99 * dice.roll(), 0.001 + 0.99 * dice.roll());
            if map.corners[f].len() == 3 && u + v > 0.999 {
                (u, v) = (0.999 - u * 0.99, 0.999 - v * 0.99);
                (u, v) = (u.max(0.0), v.max(0.0));
            }
            let (step, turn) = (1e-5, dice.roll() * std::f64::consts::TAU);
            let (du, dv) = (step * turn.cos(), step * turn.sin());
            let (du, dv) = (if u + du < 0.0 { -du } else { du }, if v + dv < 0.0 { -dv } else { dv });
            let at = map.points(&[f as i64; 2], &[u, u + du], &[v, v + dv]).unwrap();
            let moved = length(less(at[1], at[0])) / step;
            let (lo, hi) = (lo[f], hi[f]);
            assert!(lo > 0.0 && lo <= moved * 1.001 && moved <= hi * 1.001, "{chart} face {f}: {lo} {moved} {hi}");
            let out = length(less(at[0], map.search.middle[f]));
            assert!(out <= map.search.radius[f] * (1.0 + 1e-9), "{chart} face {f}: {out} from its middle");
        }
    }
}

/// A box's corner on its Catmull-Clark surface: (9 (1, 1, 1) + 4 (1, 1, 1) - (1, 1, 1)) / 24, halfway in
#[test]
fn a_boxs_smooth_corner() {
    let (points, faces) = cube();
    for (at, p) in vertex_points(&faces, &points, "catmull_clark").unwrap().iter().zip(&points) {
        assert!(length(less(*at, p.map(|x| x / 2.0))) < 1e-12, "{at:?}");
    }
    assert_eq!(vertex_points(&faces, &points, "bilinear").unwrap(), points);
}

/// A mesh fitted has its smooth surface go through the points it was given
#[test]
fn fitted_through_the_points() {
    for (chart, mesh) in CHARTS.into_iter().filter(|(chart, _)| *chart != "bilinear") {
        let (points, faces) = mesh();
        let fit = fitted(faces.clone(), &points).unwrap();
        assert!(fit.miss <= 1e-9 && fit.rounds > 0, "{chart}: {} after {}", fit.miss, fit.rounds);
        for (at, wanted) in vertex_points(&faces, &fit.points, chart).unwrap().iter().zip(&points) {
            assert!(length(less(*at, *wanted)) < 1e-8, "{chart}: {at:?} for {wanted:?}");
        }
    }
}

/// A map's data written out whole is left as it is, and flown as it is: what tools/export_map.py writes for Godot
#[test]
fn whole_data_stays() {
    for (chart, mesh) in CHARTS {
        let mut data = cells(&mesh(), chart, "0 0 0 0 0", 2);
        data["frames"] = json!({"settings": {}, "pieces": []});
        complete(&mut data).unwrap();
        // (through text, as a file is)
        let read: Value = serde_json::from_str(&data.to_string()).unwrap();
        let mut again = read.clone();
        complete(&mut again).unwrap();
        assert!(again == read, "{chart}");
        assert_eq!(data["format"], 1);
        Surface::from_data(&again).unwrap().give_floats().unwrap();
    }
}

/// What can't be flown is refused with a reason, not drawn wrong
#[test]
fn refused() {
    let refused = |data: Value| Surface::completed(data).err().expect("refused");
    assert!(refused(cells(&house(), "stam_loop", "0 0 0 0 0", 3)).contains("2 x 2"));
    // (a world kept from before the mesh was edited: a corner, an edge, a face or a place it hasn't)
    for text in ["0 0 99 0 0", "1 1 c 1 0", "1 2 6 1 1", "1 2 0 3 1", "1 2 0 -1 1", "-1 0 0 0 0", "0 3 0 0 0", ""] {
        assert!(refused(cells(&cube(), "bilinear", text, 2)).contains("world"), "{text}");
    }
    assert!(refused(cells(&octahedron(), "loop", "2 2 0 3 3", 2)).contains("world"));
    let mut penrose = cells(&house(), "bilinear", "0 0 0 0 0", 2);
    penrose["rule"] = json!({"name": "penrose"});
    penrose["faces"] = json!({"rhomb_kind": [1, 1, 1, 1, 1, 1, 1, 1, 1]});
    assert!(refused(penrose.clone()).contains("quads only"));
    penrose["mesh"] = cells(&pentagons(), "bilinear", "0 0 0 0 0", 2)["mesh"].clone();
    assert!(refused(penrose).contains("quads only: face 5"));
}

/// A Penrose rhomb labeled as a rhomb, and as a piece of the tiling's plane wherever that has it: moved and turned
/// there, a face's own frame and what's drawn in it stay the same, and only where it is in the plane says otherwise
#[test]
fn labels_turned() {
    let (points, faces) = cube();
    let rule = eternal_return_engine::rule::Rule::shared("penrose").unwrap();
    let ring = &rule.ring;
    let label = |given: Value| {
        let mut data = cells(&(points.clone(), faces.clone()), "bilinear", "0 0 0 0 0", 2);
        data["rule"] = json!({"name": "penrose"});
        data["motif"] = json!({"style": "hankin54", "half_width": 0.03, "outline": 0.2});
        data["faces"] = given;
        complete(&mut data).unwrap();
        data["faces"].clone()
    };
    let rhombs = label(json!({"rhomb_kind": [1, 0, 1, 0, 1, 0]}));
    assert_eq!(rhombs["tiles_of"], json!([0, 1, 0, 1, 0, 1]));
    let whole =
        |z: &Value| z.as_array().unwrap().iter().map(|x| x.as_str().unwrap().parse().unwrap()).collect::<Vec<i64>>();
    // A triangle's half of a thick rhomb: its corners and its tile as the rhomb's face has them
    let tile = &rhombs["tile_sets"][0][0];
    let half = |turn: i64, moved: [i64; 4]| {
        let place = |z: &eternal_return_engine::numbers::Element| {
            let z = ring.rot(z, turn);
            (0..4).map(|k| i64::try_from(z[k].clone()).unwrap() + moved[k]).collect::<Vec<_>>()
        };
        let element = |z: Vec<i64>| -> eternal_return_engine::numbers::Element { [0, 1, 2, 3].map(|k| z[k].into()) };
        // (corner 0 the half's apex, then its B and C)
        let far = ring.power(2);
        let zero = ring.sub(&far, &far);
        let corners = [ring.power(0), ring.add(&ring.power(0), &far), zero].map(|z| place(&z));
        let tau = place(&element(whole(&tile[3])));
        let row = [
            vec![tile[0].as_i64().unwrap(), (tile[1].as_i64().unwrap() + turn).rem_euclid(10)],
            vec![i64::from(tile[2].as_bool().unwrap())],
            tau,
        ]
        .concat();
        let (mesh, count) = (octahedron(), 8);
        let mut data = cells(&mesh, "bilinear", "0 0 0 0 0", 2);
        data["rule"] = json!({"name": "penrose"});
        data["motif"] = json!({"style": "hankin54", "half_width": 0.03, "outline": 0.2});
        data["faces"] = json!({"ideal": vec![corners.concat(); count], "tiles": vec![row; count]});
        complete(&mut data).unwrap();
        data["faces"].clone()
    };
    let still = half(0, [0; 4]);
    for (turn, moved) in [(3, [0; 4]), (0, [5, -2, 0, 7]), (7, [1, 1, -4, 2])] {
        let found = half(turn, moved);
        for name in ["sigma", "sigma_hi", "shapes", "shape_of", "tile_sets", "tiles_of", "middle", "radius"] {
            assert_eq!(found[name], still[name], "{name} turned {turn}, moved {moved:?}");
        }
        assert_eq!(found["turn"][0].as_i64().unwrap(), (still["turn"][0].as_i64().unwrap() + turn).rem_euclid(10));
    }
}

/// The frames' pieces as a map's data has them, and what can't be read as one
#[test]
fn frames_pieces() {
    let beam = json!({"on": "edge", "axes": "yz", "polygon": [[-0.1, 0.3], [0.1, 0.3], [0.1, 0.5], [-0.1, 0.5]],
                      "low": 0.0, "high": 1.0, "open": ["-x", "+x"]});
    let read = shape::pieces(&json!([beam])).unwrap();
    assert_eq!((read[0].kind, read[0].a, read[0].b, read[0].open.len()), (1, 1, 2, 2));
    assert!(shape::halved(&read, true).shape.bend.is_some() && shape::halved(&read, false).shape.bend.is_none());
    assert!(shape::pieces(&json!([{"polygon": [[0.0, 0.0], [1.0, 0.0]]}])).is_err());
    assert!(shape::pieces(&json!([{"polygon": [[0, 0], [1, 0], [1, 1]], "axes": "xx"}])).is_err());
}
