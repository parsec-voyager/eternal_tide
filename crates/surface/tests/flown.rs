//! A map flown as a host with no window flies it (flown.rs): every build made in the tick.

mod common;

use common::{cells, cube, made};
use eternal_return_surface::floor::Look;
use eternal_return_surface::flown::{Ask, Flown, Tick};
use std::collections::BTreeSet;
use std::sync::Arc;

const TOP: &str = "0 0 4 0 0";

fn look() -> Look {
    Look { focal: 960.0, half_width: 0.05, outline: 0.2, radius: 12.0, min_bar_px: 1.5, fade: vec![1.5, 3.0] }
}

/// A tick over the box's top, so high over its middle, with so long for what only betters a level
fn tick(map: &mut Flown, height: f64, aside: f64, first: bool, budget: f64) -> Tick {
    let look = look();
    let camera = [1.0 + aside, 1.0, height];
    let now = 0.0;
    map.tick(&Ask {
        text: TOP,
        camera,
        view: 1e5 * height,
        window: 1.25,
        cells: 4.0,
        look: Some(&look),
        now,
        first,
        workers: false,
        budget,
    })
    .unwrap()
}

fn levels(places: &[(i64, common::V3, f64)]) -> BTreeSet<i64> {
    places.iter().map(|(d, ..)| *d).collect()
}

/// A start draws every level there; the drone moved, what's no longer covered is built again whatever the time, and
/// what a new build would only better waits with none (what the add-on's missing_view.py settles a map by)
#[test]
fn no_time_builds_what_is_missing() {
    let new = || Flown::new(Arc::new(made(cells(&cube(), "bilinear", TOP, 2))));
    let mut map = new();
    let start = tick(&mut map, 0.05, 0.0, true, 60.0);
    assert!(start.plain.is_some());
    let drawn = start.levels.unwrap();
    let all = levels(&drawn.places);
    assert!(all.len() > 5, "{all:?}");
    assert_eq!(drawn.written.iter().map(|(d, ..)| *d).collect::<BTreeSet<_>>(), all);
    // Still: nothing to do, with or without time
    for budget in [60.0, -1.0] {
        assert!(tick(&mut map, 0.05, 0.0, false, budget).levels.unwrap().written.is_empty());
    }
    // Twice as low and a height aside: finer levels come in
    let mut rushed = tick(&mut map, 0.025, 0.05, false, -1.0).levels.unwrap();
    let mut whole = new();
    tick(&mut whole, 0.05, 0.0, true, 60.0);
    let bettered = tick(&mut whole, 0.025, 0.05, false, 60.0).levels.unwrap();
    assert_eq!(levels(&rushed.places), levels(&bettered.places));
    assert!(levels(&rushed.places).last() > all.last());
    assert!(!rushed.written.is_empty() && rushed.written.len() <= bettered.written.len());
    // ... and with time, what waited is built
    let waited = bettered.written.len() - rushed.written.len();
    assert!(waited > 0);
    rushed = tick(&mut map, 0.025, 0.05, false, 60.0).levels.unwrap();
    assert_eq!(rushed.written.len(), waited);
}
