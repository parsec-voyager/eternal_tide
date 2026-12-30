//! Whether a followed drone has jumped or flown between two of its pilot's states (jumped()): by how far it is from
//! where it was, in the bigger of its two sizes, and by how much its size changed. Till 29 December 2026 only by how
//! far: one 40 levels straight down or up counted for flown.

use eternal_return_core::features::Pose;
use eternal_return_flight::drone::{DRONE_HEIGHT, jumped};

fn pose(position: [f64; 3], scale: f64) -> Pose {
    Pose { position, orientation: [1.0, 0.0, 0.0, 0.0], frame: [1.0, 0.0, 0.0, 0.0], scale }
}

#[test]
fn a_followed_drone_far_off_or_of_another_size_has_jumped() {
    let was = Some(([1.0, 2.0, 5.0], 1.0));
    assert!(jumped(None, &pose([1.0, 2.0, 5.0], 1.0)), "the first state");
    assert!(!jumped(was, &pose([1.0, 2.0, 5.0], 1.0)), "at rest");
    assert!(!jumped(was, &pose([1.0, 2.0 + 0.9 * DRONE_HEIGHT, 5.0], 1.0)), "along the surface, its height away");
    assert!(jumped(was, &pose([1.0, 2.0 + 1.1 * DRONE_HEIGHT, 5.0], 1.0)), "further");
    // (the fastest dives' states, and the climb back out of one)
    for scale in [2f64.powi(-8), 2f64.powi(8)] {
        assert!(!jumped(was, &pose([1.0, 2.0, 5.0 * scale.min(1.0)], scale)), "{scale} times as big: flown");
    }
    for scale in [2f64.powi(-40), 2f64.powi(40), 0.0, f64::INFINITY, f64::NAN] {
        assert!(jumped(was, &pose([1.0, 2.0, 5.0 * scale], scale)), "{scale} times as big: no flight");
    }
}
