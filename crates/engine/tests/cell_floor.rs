//! A cells map's floor kept by the engine ([`eternal_return_engine::cell_floor`]): a start left to the host, the builds
//! under way in the order they were asked for, and a finished build taken in. (The whole tick was held to the bit
//! against the add-on's own Python in flight, before that went.)

use dashu::integer::IBig;
use eternal_return_engine::below::World;
use eternal_return_engine::cell_floor::{CellFloor, Finished, Job, Map, Ticked};
use eternal_return_engine::chart::{Bilinear, Chart};
use eternal_return_engine::inside::CellMotif;
use eternal_return_engine::mesh::Mesh;
use eternal_return_engine::motion::Motion;
use eternal_return_engine::records::Built;
use eternal_return_engine::settle::{Action, Tunables};
use eternal_return_engine::tick::Settings;

fn job(asked: f64, urgent: bool) -> Job {
    Job { asked, priority: 1.0, center: [0.0; 3], world: "4 2 0 8 8".into(), coarse: false, urgent }
}

#[test]
fn builds_under_way_in_the_order_they_were_asked_for() {
    let mut floor = CellFloor::default();
    floor.submitted(5, job(1.0, false));
    floor.submitted(3, job(2.0, false));
    floor.submitted(5, job(3.0, true));
    assert_eq!(
        floor.jobs.iter().map(|(d, j)| (*d, j.asked)).collect::<Vec<_>>(),
        vec![(5, 3.0), (3, 2.0)],
        "asked again: in its place"
    );
    floor.rerated(3, -2.0, true);
    floor.rerated(3, -3.0, false);
    assert_eq!((floor.jobs[1].1.priority, floor.jobs[1].1.urgent), (-3.0, true), "urgent if either was");
    floor.forget_job(5);
    floor.submitted(5, job(4.0, false));
    assert_eq!(floor.jobs.iter().map(|(d, _)| *d).collect::<Vec<_>>(), vec![3, 5], "gone and asked again: last");
}

/// `test` run over a cube's floor, the drone a quarter out from the middle of a face
fn over_a_cube(test: impl FnOnce(Map, Settings, Tunables)) {
    let positions: Vec<[f64; 3]> =
        (0..8).map(|v| [(v & 1) as f64, ((v >> 1) & 1) as f64, ((v >> 2) & 1) as f64]).collect();
    let faces = vec![
        vec![0, 2, 3, 1],
        vec![4, 5, 7, 6],
        vec![0, 1, 5, 4],
        vec![2, 6, 7, 3],
        vec![0, 4, 6, 2],
        vec![1, 3, 7, 5],
    ];
    let chart = Bilinear::new(&positions, &faces).unwrap();
    let flat = Chart::Flat(&chart);
    let mesh = Mesh::new(faces, vec![1.0; 6], vec![1.0; 6], vec![0.0; 6]).unwrap();
    let text = "4 2 0 8 8";
    let (_, world) = World::from_text(text, 1.0, 2, &mesh).unwrap();
    let motif = CellMotif::default();
    let eight = IBig::from(8);
    let map = Map {
        text,
        world: &world,
        levels: 4,
        k: 2,
        mesh: &mesh,
        chart: &flat,
        corner_edges: &[1.0; 8],
        motif: &motif,
        face: 0,
        sides: 4,
        sigma: 1.0,
        base: (&eight, &eight),
        d: [0.0, 0.0],
        height: -0.25,
        foot: [0.5, 0.5, 0.0],
    };
    let settings = Settings {
        focal: 1000.0,
        bar: 0.01,
        outline: 1.0,
        radius: 12.0,
        min_bar_px: 0.3,
        sight: 100.0,
        fade: vec![],
        fade_grain: 32.0,
        fade_steps: 8.0,
        near: 0.0,
    };
    let tunables = Tunables {
        fade_steps: 8.0,
        fade_grain: 32.0,
        fade_hold: 0.25,
        ink: 1.0,
        urgent_share: 0.1,
        refresh: 0.001,
        view_reach: 2.0,
        urgency_time: 0.5,
        build_slack: 1.4,
        overbuilt: 4.0,
        split_follow: 0.7,
        write_faces: 20000,
        dive_lead: 0.0,
        aside_follow: 0.0,
        ahead: 0.0,
    };
    test(map, settings, tunables);
}

fn built() -> Built {
    Built {
        center: [0.5, 0.5, 0.0],
        camera: None,
        window: 50.0,
        shown: 1.0,
        coarse: false,
        cover: false,
        empty: false,
        split_height: None,
        holds: None,
        urgent: None,
        faces: 4,
        held: None,
        clear: None,
    }
}

#[test]
fn a_start_is_the_hosts_and_a_finished_build_is_taken_in() {
    over_a_cube(|map, settings, tunables| {
        let (mut floor, mut motion) = (CellFloor::default(), Motion::default());
        // Nothing drawn at a start: the host builds here and now
        let ticked = floor
            .tick(&mut motion, &map, [0.5, 0.5, -0.25], settings.clone(), &tunables, 0.0, 0.0, true, true, vec![])
            .unwrap();
        assert!(matches!(ticked, Ticked::Start));
        // A build asked for and finished: kept to write, its job done, its cost learned
        floor.submitted(
            2,
            Job {
                asked: 0.0,
                priority: -1.0,
                center: [0.5, 0.5, 0.0],
                world: map.text.into(),
                coarse: false,
                urgent: true,
            },
        );
        let done = vec![
            Finished::Built { d: 2, world: map.text.into(), built: Box::new(built()), ran: Some(0.004) },
            Finished::Failed { d: 9 },
        ];
        floor.tick(&mut motion, &map, [0.5, 0.5, -0.25], settings, &tunables, 0.05, 0.05, true, true, done).unwrap();
        assert!(floor.jobs.is_empty());
        assert_eq!(motion.costs.guess("floor plain", 1.0, 0.02), 0.004);
        // The latency, from asked to collected, smoothed from its first guess: 0.1 + 0.2 (0.05 - 0.1)
        assert!((motion.wait("floor") - 0.09).abs() < 1e-12);
        let (_, ready) = floor.records.summary();
        assert_eq!(ready, vec![2]);
    });
}

#[test]
fn only_a_level_built_already_is_built_to_hold() {
    over_a_cube(|mut map, settings, tunables| {
        let (mut floor, mut motion) = (CellFloor::default(), Motion::default());
        let ask = |d| Action::Ask {
            d,
            shown: 1.0,
            coarse: false,
            priority: -1.0,
            urgent: true,
            center: [0.5, 0.5, 0.0],
            reach: 1.0,
        };
        let holds = |floor: &CellFloor, d| floor.build_ask_held(&ask(d), 1024.0).expect("after a tick").held.is_some();
        // A dive down and a little forward, level 2's build done on the way
        let mut dive = |floor: &mut CellFloor, height: f64, now: f64, done: Vec<Finished>| {
            map.height = -height;
            map.foot = [0.5 - 0.1 * height, 0.5, 0.0];
            let camera = [map.foot[0], 0.5, -height];
            floor.tick(&mut motion, &map, camera, settings.clone(), &tunables, now, now, true, true, done).unwrap();
        };
        dive(&mut floor, 0.25, 0.0, vec![]);
        floor.submitted(2, job(0.0, true));
        dive(&mut floor, 0.2, 0.05, vec![]);
        assert!(!holds(&floor, 2) && !holds(&floor, 1), "nothing built yet: as they are");
        let done = Finished::Built { d: 2, world: "4 2 0 8 8".into(), built: Box::new(built()), ran: Some(0.004) };
        dive(&mut floor, 0.16, 0.1, vec![done]);
        assert!(holds(&floor, 2), "built: the next one holds");
        assert!(!holds(&floor, 1), "level 1 still has none");
        // (asked to hold for no lower a drone: as it is, built or not)
        assert!(floor.build_ask_held(&ask(2), 1.0).unwrap().held.is_none());
    });
}

#[test]
fn a_level_whose_build_ends_short_of_the_point_below_is_as_good_as_not_built() {
    // The point below goes from one part of a body to another in a frame (here along a face), out of level 2's build
    over_a_cube(|mut map, settings, tunables| {
        let (mut floor, mut motion) = (CellFloor::default(), Motion::default());
        let ask = Action::Ask {
            d: 2,
            shown: 1.0,
            coarse: false,
            priority: -1.0,
            urgent: true,
            center: [0.5, 0.5, 0.0],
            reach: 1.0,
        };
        floor.submitted(2, job(0.0, true));
        // (whether level 2 is there, and whether a build of it asked for now holds)
        let mut dive = |x: f64, height: f64, now: f64, done: Vec<Finished>| {
            (map.foot, map.d, map.height) = ([x, 0.5, 0.0], [x - 0.5, 0.0], -height);
            let camera = [x, 0.5, -height];
            floor.tick(&mut motion, &map, camera, settings.clone(), &tunables, now, now, false, true, done).unwrap();
            let holds = floor.build_ask_held(&ask, 1024.0).expect("after a tick").held.is_some();
            (floor.is_there(2), holds)
        };
        // (down and a little forward)
        dive(0.48, 0.3, 0.0, vec![]);
        dive(0.49, 0.25, 0.05, vec![]);
        let reaching = Built { window: 0.2, ..built() };
        let done = Finished::Built { d: 2, world: "4 2 0 8 8".into(), built: Box::new(reaching), ran: Some(0.004) };
        assert_eq!(dive(0.5, 0.2, 0.1, vec![done]), (true, true), "over its middle");
        assert_eq!(dive(0.69, 0.16, 0.15, vec![]), (true, true), "just inside its end");
        assert_eq!(
            dive(0.71, 0.13, 0.2, vec![]),
            (false, false),
            "just past it: a quick build first, as a new level's"
        );
        assert_eq!(dive(0.6, 0.1, 0.25, vec![]), (true, true), "and back over it");
    });
}

#[test]
fn as_many_levels_are_renewed_at_a_time_as_the_new_ones_leave_builders() {
    over_a_cube(|mut map, settings, tunables| {
        let (mut floor, mut motion) = (CellFloor::default(), Motion::default());
        assert_eq!(floor.renewals_at_a_time(&motion, 4), 4, "before a tick");
        let mut tick = |motion: &mut Motion, height: f64, now: f64| {
            map.height = -height;
            map.foot = [0.5 - 0.1 * height, 0.5, 0.0];
            let camera = [map.foot[0], 0.5, -height];
            floor.tick(motion, &map, camera, settings.clone(), &tunables, now, now, true, true, vec![]).unwrap();
            [0.05, 0.1, 0.5, 9.0].map(|cost| {
                motion.costs.per.insert("floor plain".into(), cost);
                floor.renewals_at_a_time(motion, 4)
            })
        };
        assert_eq!(tick(&mut motion, 0.25, 0.0), [4; 4], "hovering");
        // Half as high in a tenth of a second, so a new level (its tiles half the last one's) every tenth: told from
        // the first tick of it
        assert_eq!(tick(&mut motion, 0.125, 0.1), [3, 3, 1, 1]);
        assert!(motion.descent > 0.9 * motion.rate, "not smoothed yet: {} of {}", motion.descent, motion.rate);
        // And up again
        assert_eq!(tick(&mut motion, 0.25, 0.2), [3, 3, 1, 1]);
    });
}
