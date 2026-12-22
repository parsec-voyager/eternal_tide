//! The camera's horizontal field of view from a map's lens, against Blender 5.2's own (the camera object's
//! calc_matrix_camera(), a 20 mm lens on a 36 x 24 mm sensor, at each sensor fit, the picture wide and tall)

use eternal_return_flight::scene::{Live, configs};
use serde_json::json;

fn fov(lens: serde_json::Value) -> f64 {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/flight/scene_monkey_smooth.json");
    let mut data: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    data["rig"]["lens"] = lens;
    let live = Live::new(Some(data["scene"].clone()), data["rig"].clone(), configs(None), false);
    live.flight.as_ref().expect("a flight").fov.expect("a field of view")
}

#[test]
fn as_blender_has_it() {
    for (fit, aspect, degrees) in [
        ("AUTO", 1920.0 / 1080.0, 83.9744),
        ("AUTO", 1080.0 / 1920.0, 53.7016),
        ("HORIZONTAL", 1920.0 / 1080.0, 83.9744),
        ("HORIZONTAL", 1080.0 / 1920.0, 83.9744),
        ("VERTICAL", 1920.0 / 1080.0, 93.6952),
        ("VERTICAL", 1080.0 / 1920.0, 37.2991),
    ] {
        let found = fov(json!({"lens": 20.0, "sensor": 36.0, "sensor_height": 24.0, "fit": fit, "aspect": aspect}));
        assert!((found - degrees).abs() < 1e-3, "{fit} at {aspect}: {found}, Blender's {degrees}");
    }
}

/// A map exported before the sensor's height was written flies as it did
#[test]
fn a_map_without_the_height() {
    let found = fov(json!({"lens": 20.0, "sensor": 36.0, "fit": "AUTO", "aspect": 16.0 / 9.0}));
    assert!((found - 83.9744).abs() < 1e-3, "{found}");
}
