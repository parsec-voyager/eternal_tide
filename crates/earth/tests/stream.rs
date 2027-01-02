//! A synthetic tileset streamed from a folder: selected for a view until it's complete, its ground measured, the
//! valley level followed and the floor kept. And served over the web as Google's are, its root starting a session:
//! asked for once a run, however many times a map of it is flown.

use eternal_tide_earth::content::Form;
use eternal_tide_earth::flight::{Ground, LEAST, Settings};
use eternal_tide_earth::geo::{Globe, RADIUS, V3, across, add, ecef, length, sub, times, up_and_height};
use eternal_tide_earth::google;
use eternal_tide_earth::loader::Loader;
use eternal_tide_earth::records::GLB;
use eternal_tide_earth::session::{at_most, starts};
use eternal_tide_earth::shape::Shape;
use eternal_tide_earth::synthetic::{height, write, write_globe};
use eternal_tide_earth::tileset::{GOOGLE, Limits, Tileset, View};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const FOCUS: (f64, f64) = (46.5, 10.0);
/// The made-up tileset's root, degrees across, and how deep it goes: tiles down to a 64th of a degree. Its 5,461 files
/// are most of these tests' time where files are slow to write (GitHub's Windows: 2 minutes for 21,845, twice as wide)
const SPAN: f64 = 1.0;
const LEVELS: u32 = 6;

/// A view from camera looking along forward, 45 degrees to each side, on a screen 1000 pixels high
fn view(camera: V3, forward: V3, target: f64) -> View {
    let (side, other) = across(forward);
    let s = 0.5f64.sqrt();
    let planes = [
        add(times(forward, s), times(side, s)),
        sub(times(forward, s), times(side, s)),
        add(times(forward, s), times(other, s)),
        sub(times(forward, s), times(other, s)),
    ]
    .iter()
    .map(|n| [n[0], n[1], n[2], 0.0])
    .collect();
    View { name: String::new(), drone: true, camera, forward, planes, k: 500.0, target }
}

/// The tileset streamed for a view until its selection is complete and nothing's loading (at most 20 s)
fn settle(tiles: &mut Tileset, view: &View, around: f64) {
    let started = Instant::now();
    // (a selection is made for a moved view no sooner than a twentieth of a second after the last)
    std::thread::sleep(Duration::from_millis(60));
    let mut made = false;
    loop {
        tiles.take_results(&mut || true, &mut |_, _| {});
        made |= tiles.selection(view, around, false);
        let done = made && tiles.latest().is_some_and(|s| s.complete && s.wanted() == 0) && tiles.requests().1 == 0;
        if done || started.elapsed() > Duration::from_secs(20) {
            assert!(done, "the view never completed: {} ({:?})", tiles.info(), tiles.error_message);
            return;
        }
        std::thread::sleep(Duration::from_millis(60));
    }
}

#[test]
fn streamed_and_measured() {
    on_globe(Globe::Ellipsoid);
}

/// The same on the add-on's sphere: up, the heights and the ground are what they are on the ellipsoid
#[test]
fn streamed_and_measured_on_a_sphere() {
    on_globe(Globe::Sphere);
}

/// The same on a shape (Globe::Shape), everything half its size: a ball half the Earth's size, standing two of its radii
/// off the middle, so that up isn't away from there as it is on a globe
#[test]
fn streamed_and_measured_on_a_shape() {
    let shape: &'static Shape =
        Box::leak(Box::new(Shape::read(&ball(48, 0.5, |w| (add(w, [0.0, 2.0, 0.0]), w))).unwrap()));
    on_globe(Globe::Shape(shape));
    // From just under its ground, the ground is over it, not the ball's far side
    let globe = Globe::Shape(shape);
    let under = globe.at(0.3, 0.4, -200.0);
    let (ahead, behind) = globe.plumb(under);
    assert!(behind > 100.0 && ahead < 0.1 * RADIUS, "{ahead} ahead, {behind} behind");
}

/// The same in a hollow Earth, the ground on the inside of the ball, mirrored so that it isn't from there: up is to the
/// middle
#[test]
fn streamed_and_measured_in_a_hollow_earth() {
    let shape = Shape::read(&ball(48, 1.0, |[x, y, z]| ([y, x, z], [-y, -x, -z]))).unwrap();
    assert!(shape.inside_out);
    on_globe(Globe::Shape(Box::leak(Box::new(shape))));
}

/// The ground is what's looked down on, not a thin part's far side: a ball pressed to a wafer (9 m thick where the test
/// is), from just under its near side
#[test]
fn a_thin_shape_has_two_sides() {
    let mut file = ball(48, 1.0, |w| (w, w));
    let count = u32::from_le_bytes(file[8..12].try_into().unwrap()) as usize;
    let places = 8 + 7 * 4 + 4 * 8 + count * 24;
    let ups = places + count * 24;
    let press = 1e-6;
    for k in 0..count {
        let at = places + k * 24 + 16;
        let z = f64::from_le_bytes(file[at..at + 8].try_into().unwrap());
        file[at..at + 8].copy_from_slice(&(z * press).to_le_bytes());
        let up = [0.0f32, 0.0, if z < 0.0 { -1.0 } else { 1.0 }];
        for (a, x) in up.iter().enumerate() {
            file[ups + k * 12 + a * 4..ups + k * 12 + a * 4 + 4].copy_from_slice(&x.to_le_bytes());
        }
    }
    let globe = Globe::Shape(Box::leak(Box::new(Shape::read(&file).unwrap())));
    let folder = std::env::temp_dir().join(format!("eternal_tide_earth_thin_{}", std::process::id()));
    let root = write_globe(&folder, FOCUS, 2.0, 4).unwrap();
    let form = Form { globe, mipmaps: false, made_up: None };
    let limits = Limits { workers: 8, decoders: 2, in_flight: 16, memory: 100_000_000 };
    let mut tiles = Tileset::new(&root, None, limits, form);
    let high = globe.at(FOCUS.0.to_radians(), FOCUS.1.to_radians(), 300_000.0);
    let down = times(globe.up_and_height(high).0, -1.0);
    settle(&mut tiles, &view(high, down, 16.0), 300_000.0);
    let mut ground = Ground::new(Settings::default(), globe);
    let over = ground.ground_height(&mut tiles, high).expect("ground under the camera");
    // (looked down elsewhere between: the triangle met last is tried first)
    let beside = globe.at((FOCUS.0 + 0.5).to_radians(), FOCUS.1.to_radians(), 300_000.0);
    ground.ground_height(&mut tiles, beside).expect("ground beside it");
    let depth = ground.ground_height(&mut tiles, add(high, times(down, over + 3.0)));
    assert!(depth.is_some_and(|d| (d + 3.0).abs() < 0.1), "3 m under the near side reads {depth:?}");
    std::fs::remove_dir_all(&folder).ok();
}

/// A shape's file (tools/wrap_shape.py's) of a ball `size` times the Earth's: an octahedron's faces cut n ways, `put` saying
/// where each way from the Earth's center is (in the ball's own radii) and which way is up there
fn ball(n: u32, size: f64, put: impl Fn(V3) -> (V3, V3)) -> Vec<u8> {
    let (mut ways, mut triangles): (Vec<V3>, Vec<[u32; 3]>) = (Vec::new(), Vec::new());
    for corner in 0..8 {
        let sign = [0, 1, 2].map(|k| if corner >> k & 1 == 1 { -1.0 } else { 1.0 });
        let first = ways.len() as u32;
        let at = |i: u32, j: u32| first + i * (2 * n + 3 - i) / 2 + j;
        for (i, j) in (0..=n).flat_map(|i| (0..=n - i).map(move |j| (i, j))) {
            let v = [i as f64 * sign[0], j as f64 * sign[1], (n - i - j) as f64 * sign[2]];
            ways.push(times(v, 1.0 / length(v)));
        }
        let mut face = |a, b, c| triangles.push(if sign[0] * sign[1] * sign[2] < 0.0 { [a, c, b] } else { [a, b, c] });
        for (i, j) in (0..n).flat_map(|i| (0..n - i).map(move |j| (i, j))) {
            face(at(i, j), at(i + 1, j), at(i, j + 1));
            if i + j + 2 <= n {
                face(at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            }
        }
    }
    let mut file = b"ETSHAPE1".to_vec();
    for whole in [ways.len() as u32, triangles.len() as u32, 0, 0, 1, 1, 1] {
        file.extend(whole.to_le_bytes());
    }
    file.extend([0.0f64, 0.0, 0.0, 1.0].iter().flat_map(|x| x.to_le_bytes()));
    file.extend(ways.iter().flatten().flat_map(|x| x.to_le_bytes()));
    file.extend(ways.iter().flat_map(|w| times(put(*w).0, RADIUS * size)).flat_map(|x| x.to_le_bytes()));
    file.extend(ways.iter().flat_map(|w| put(*w).1).flat_map(|x| (x as f32).to_le_bytes()));
    file.extend(ways.iter().flat_map(|_| (size as f32).to_le_bytes()));
    file.extend(ways.iter().map(|_| 0u8));
    file.extend(triangles.iter().flatten().flat_map(|i| i.to_le_bytes()));
    file.extend([0u8; 4]);
    file
}

fn on_globe(globe: Globe) {
    let folder = std::env::temp_dir().join(format!("eternal_tide_earth_{globe:?}_{}", std::process::id()));
    // (how many times its size on Earth the ground is: 1 but on a shape)
    let size = globe.scale(globe.at(FOCUS.0.to_radians(), FOCUS.1.to_radians(), 0.0));
    let root = write(&folder, FOCUS, SPAN, LEVELS).unwrap();
    let form = Form { globe, mipmaps: false, made_up: None };
    let limits = Limits { workers: 8, decoders: 2, in_flight: 16, memory: 100_000_000 };
    let mut tiles = Tileset::new(&root, None, limits, form);
    // From 300 km up, looking straight down: the coarse tiles, the view complete
    let high = globe.at(FOCUS.0.to_radians(), FOCUS.1.to_radians(), 300_000.0);
    let down = times(globe.up_and_height(high).0, -1.0);
    settle(&mut tiles, &view(high, down, 16.0), 0.0);
    let coarse = tiles.latest().unwrap().draw.len();
    assert!(coarse >= 1, "nothing drawn from 300 km: {}", tiles.info());
    // From 2 km over the plain, 0.3 degrees north of the mountain: finer tiles, the ground where the tileset has it
    let (lat, lon) = (FOCUS.0 + 0.3, FOCUS.1);
    let low = globe.at(lat.to_radians(), lon.to_radians(), height(FOCUS, lat, lon) + 2000.0);
    let down = times(globe.up_and_height(low).0, -1.0);
    settle(&mut tiles, &view(low, down, 16.0), 2000.0 * size);
    let fine = tiles.latest().unwrap();
    assert!(fine.draw.len() > coarse, "no finer from 2 km: {} then {}", coarse, fine.draw.len());
    assert!(fine.fallbacks.is_empty(), "stand-ins in a complete view");
    let mut ground = Ground::new(Settings::default(), globe);
    let over = ground.ground_height(&mut tiles, low).expect("ground under the camera") / size;
    // (the finest tiles' cells are flat between their corners: a few meters off the bumpy ground)
    assert!((over - 2000.0).abs() < 20.0, "the ground {over} m under a camera 2000 m over it");
    let near = ground.surface_distance(&mut tiles, low).unwrap() / size;
    assert!(near <= over + 1e-6 && near > 0.9 * over, "the nearest ground {near} m, straight down {over}");
    // Under the ground: negative, and the floor moves the drone out to a floor over it
    let under = add(low, times(down, (over + 50.0) * size));
    let depth = ground.ground_height(&mut tiles, under).unwrap() / size;
    assert!(depth < 0.0 && depth > -100.0, "50 m under the ground reads {depth}");
    let moved = ground.floor_move(&mut tiles, under).expect("a move out of the ground");
    let out = add(under, moved);
    let floor = ground.floor_of(out);
    let clear = ground.ground_height(&mut tiles, out).unwrap();
    assert!(
        clear > 0.0 && (tiles.nearest_ground(out, 1e4).unwrap().0 - floor).abs() < 0.01 * floor,
        "moved {} m to {clear} m over the ground, the floor {floor}",
        length(moved)
    );
    // Far over the ground: no move
    assert!(ground.floor_move(&mut tiles, low).is_none());
    // The valley level: on the mountain's side the base comes down toward the plain's level, never over the ground
    let (lat, lon) = (FOCUS.0, FOCUS.1 + 0.03);
    let slope = globe.at(lat.to_radians(), lon.to_radians(), height(FOCUS, lat, lon) + 500.0);
    let down = times(globe.up_and_height(slope).0, -1.0);
    settle(&mut tiles, &view(slope, down, 16.0), 500.0 * size);
    ground.follow_base(&mut tiles, slope);
    let below = (globe.up_and_height(slope).1 - ground.ground_height(&mut tiles, slope).unwrap()) / size;
    let base = ground.base() / size;
    assert!(
        base <= below + 1e-6 && base < height(FOCUS, lat, lon) - 200.0 && base > 150.0,
        "the valley level {base} m, the ground below at {below}"
    );
    assert!(ground.base_height(slope) > 500.0 * size);
    // Anywhere along the mountain's side, from under the ground or too near it: out to the floor, a meter off the nearest
    // ground whichever way it lies, and a drone further off than that left alone
    let east = {
        let there = globe.at(lat.to_radians(), (lon + 0.001).to_radians(), 0.0);
        let here = globe.at(lat.to_radians(), lon.to_radians(), 0.0);
        times(sub(there, here), 1.0 / length(sub(there, here)))
    };
    for k in 0..200 {
        let over = add(slope, times(east, (k as f64 - 100.0) * 3.7 * size));
        let up = globe.up_and_height(over).0;
        let far = ground.ground_height(&mut tiles, over).expect("ground under it");
        let height = [-20.0, -0.3, 0.02, 0.6, 0.97, 3.0][k % 6] * size;
        let point = sub(over, times(up, far - height));
        let moved = ground.floor_move(&mut tiles, point);
        assert_eq!(moved.is_some(), k % 6 != 5, "{height} m over the ground: {moved:?}");
        let out = add(point, moved.unwrap_or([0.0; 3]));
        let off = tiles.nearest_ground(out, 100.0 * size).unwrap().0;
        assert!(off > 0.999 * size * LEAST && (k % 6 == 5 || off < 1.01 * size * LEAST), "{off} m off from {height}");
        assert!(ground.ground_height(&mut tiles, out).unwrap() > 0.0, "still under it");
    }
    assert_eq!(tiles.attribution(""), "Synthetic; Test");
    std::fs::remove_dir_all(&folder).ok();
}

/// Two views of a tileset (Blender's viewports), selected in turn: each keeps its own tiles, a view over the plain fine
/// ones and one from space coarse ones, and the ground is measured in the drone's, whichever was selected last
#[test]
fn two_views() {
    let folder = std::env::temp_dir().join(format!("eternal_tide_earth_views_{}", std::process::id()));
    let root = write(&folder, FOCUS, SPAN, LEVELS).unwrap();
    let limits = Limits { workers: 8, decoders: 2, in_flight: 16, memory: 100_000_000 };
    let mut tiles = Tileset::new(&root, None, limits, Form::default());
    let looking_down = |name: &str, drone: bool, over: f64| {
        let (lat, lon) = (FOCUS.0 + 0.3, FOCUS.1);
        let camera = ecef(lat.to_radians(), lon.to_radians(), height(FOCUS, lat, lon) + over);
        View { name: name.into(), drone, ..view(camera, times(up_and_height(camera).0, -1.0), 16.0) }
    };
    let (low, high) = (looking_down("low", true, 2000.0), looking_down("high", false, 300_000.0));
    let started = Instant::now();
    let done = |tiles: &Tileset| {
        ["low", "high"].iter().all(|name| tiles.shown(name).is_some_and(|s| s.complete && s.wanted() == 0))
            && tiles.requests().1 == 0
    };
    while !done(&tiles) {
        assert!(started.elapsed() < Duration::from_secs(20), "the views never completed: {}", tiles.info());
        tiles.take_results(&mut || true, &mut |_, _| {});
        tiles.selection(&low, 2000.0, false);
        tiles.selection(&high, 0.0, false);
        std::thread::sleep(Duration::from_millis(60));
    }
    let drawn = |name: &str| tiles.shown(name).unwrap().draw.clone();
    assert!(drawn("low").len() > drawn("high").len(), "{:?} from 2 km, {:?} from 300", drawn("low"), drawn("high"));
    assert_eq!(tiles.latest().unwrap().draw, drawn("low"), "the ground isn't the drone's view's");
    assert!(tiles.shown("another").is_none() && tiles.attribution("another").is_empty());
    // The other the drone's: the ground is its view's
    tiles.selection(&View { drone: false, ..low }, 0.0, false);
    tiles.selection(&View { drone: true, ..high }, 300_000.0, false);
    assert_eq!(tiles.latest().unwrap().draw, tiles.shown("high").unwrap().draw);
    std::fs::remove_dir_all(&folder).ok();
}

/// What the test's server was asked for: each file's requests, and the sessions the tiles' requests carried
#[derive(Default)]
struct Asked {
    files: BTreeMap<String, usize>,
    sessions: BTreeMap<String, usize>,
    /// Tiles still to refuse (503), as a server in trouble does
    refuse: usize,
    /// Tiles aren't answered while this is on
    hold: bool,
    /// Half of a tile comes this much later than the other
    drags: Duration,
    /// The root's answered this much later, and cut short in the middle so many times, or is no tileset's
    root_waits: Duration,
    root_cut: usize,
    root_unreadable: bool,
    /// What a request with a key is told (Google's reason for a refusal; none: the key's a good one), and the keys that came
    refused_key: Option<&'static str>,
    keys: BTreeSet<String>,
    /// The first session still served (those before it have run out), and whether a link is served only in the session it was
    /// given in
    served_from: usize,
    links_change: bool,
    /// All but the root is refused for asking too much (429), as Google does past a quota
    over_quota: bool,
    /// The tiles refused so, or for their session
    refused: usize,
}

/// A folder served over HTTP on this machine as Google's tiles are: each request for its root (tileset.json, or root.json
/// as Google has it) starts a session, whose id (its count) the root's links carry, and the links under them after them.
/// The port, and what was asked for.
fn serve(folder: PathBuf) -> (u16, Arc<Mutex<Asked>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let asked = Arc::new(Mutex::new(Asked::default()));
    let kept = asked.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (folder, asked) = (folder.clone(), kept.clone());
            std::thread::spawn(move || answer(stream, &folder, &asked));
        }
    });
    (port, asked)
}

/// A connection's requests answered, one after another (kept alive, as the loader's are)
fn answer(mut stream: TcpStream, folder: &Path, asked: &Mutex<Asked>) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header).unwrap_or(0) == 0 {
                return;
            }
            if header.trim().is_empty() {
                break;
            }
        }
        let target = line.split_whitespace().nth(1).unwrap_or("/").trim_start_matches('/').to_string();
        let (file, query) = target.split_once('?').unwrap_or((target.as_str(), ""));
        let file = if file == "root.json" { "tileset.json" } else { file };
        let mut cut = false;
        let mut body = std::fs::read(folder.join(file)).ok();
        {
            let mut asked = asked.lock().unwrap();
            *asked.files.entry(file.to_string()).or_default() += 1;
            if file == "tileset.json" {
                // A new session, carried by the root's links (the root's tile's and its children's)
                let session = asked.files["tileset.json"];
                body = body.map(|b| {
                    let text = String::from_utf8(b).unwrap();
                    let query = format!("?session={session}&edition={session}\"");
                    text.replace(".glb\"", &format!(".glb{query}"))
                        .replace(".json\"", &format!(".json{query}"))
                        .into_bytes()
                });
                cut = asked.root_cut > 0;
                asked.root_cut -= cut as usize;
                body = body.map(|b| if asked.root_unreadable { b"another format".to_vec() } else { b });
                let wait = asked.root_waits;
                drop(asked);
                std::thread::sleep(wait);
            } else {
                let session = query.split('&').find_map(|p| p.strip_prefix("session=")).unwrap_or("none");
                *asked.sessions.entry(session.to_string()).or_default() += 1;
            }
        }
        while file.ends_with(".glb") && asked.lock().unwrap().hold {
            std::thread::sleep(Duration::from_millis(5));
        }
        let run_out = file != "tileset.json" && {
            let mut asked = asked.lock().unwrap();
            let number = |name: &str| query.split('&').find_map(|p| p.strip_prefix(name)?.parse::<usize>().ok());
            let (session, edition) = (number("session="), number("edition="));
            let out = session.unwrap_or(0) < asked.served_from || (asked.links_change && edition != session);
            asked.refused += out as usize;
            out
        };
        let refused = file.ends_with(".glb") && {
            let mut asked = asked.lock().unwrap();
            let refused = asked.refuse > 0;
            asked.refuse -= refused as usize;
            refused
        };
        let over_quota = file != "tileset.json" && {
            let mut asked = asked.lock().unwrap();
            asked.refused += asked.over_quota as usize;
            asked.over_quota
        };
        let key = query.split('&').find_map(|p| p.strip_prefix("key="));
        let refused_key = {
            let mut asked = asked.lock().unwrap();
            asked.keys.extend(key.map(String::from));
            asked.refused_key.filter(|_| key.is_some())
        };
        let (status, body) = match body {
            _ if run_out => ("403 Forbidden", br#"{"error": {"message": "The session has expired."}}"#.to_vec()),
            _ if refused => ("503 Service Unavailable", Vec::new()),
            _ if over_quota => ("429 Too Many Requests", br#"{"error": {"status": "RESOURCE_EXHAUSTED"}}"#.to_vec()),
            _ if refused_key.is_some() => (
                "403 Forbidden",
                format!("[{{\"error\": {{\"details\": [{{\"reason\": \"{}\"}}]}}}}]", refused_key.unwrap())
                    .into_bytes(),
            ),
            Some(body) => ("200 OK", body),
            None => ("404 Not Found", Vec::new()),
        };
        let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n", body.len());
        let (sent, rest) = body.split_at(body.len() / 2);
        if stream.write_all(head.as_bytes()).and_then(|_| stream.write_all(sent)).is_err() || cut {
            return;
        }
        let drags = asked.lock().unwrap().drags;
        if file.ends_with(".glb") && !drags.is_zero() {
            std::thread::sleep(drags);
        }
        if stream.write_all(rest).is_err() {
            return;
        }
    }
}

#[test]
fn a_session_a_run() {
    let folder = std::env::temp_dir().join(format!("eternal_tide_earth_session_{}", std::process::id()));
    write(&folder, FOCUS, SPAN, LEVELS).unwrap();
    let (port, asked) = serve(folder.clone());
    let root = format!("http://127.0.0.1:{port}/tileset.json");
    let limits = Limits { workers: 4, decoders: 2, in_flight: 8, memory: 100_000_000 };
    let high = ecef(FOCUS.0.to_radians(), FOCUS.1.to_radians(), 300_000.0);
    let down = times(up_and_height(high).0, -1.0);
    // The map flown, then another and this one again: its tiles made anew (a new node's), the root not asked for again
    let mut first = Tileset::new(&root, None, limits, Form::default());
    settle(&mut first, &view(high, down, 16.0), 0.0);
    let shown = first.latest().unwrap().draw.len();
    drop(first);
    let tiles_once: usize = asked.lock().unwrap().sessions.values().sum();
    let mut again = Tileset::new(&root, None, limits, Form::default());
    settle(&mut again, &view(high, down, 16.0), 0.0);
    assert_eq!(again.latest().unwrap().draw.len(), shown, "flown again, a different view: {}", again.info());
    drop(again);
    {
        let asked = asked.lock().unwrap();
        let roots = asked.files.get("tileset.json");
        assert_eq!(roots, Some(&1), "the root asked for again (a new session): {:?}", asked.files);
        let tiles: usize = asked.sessions.values().sum();
        assert!(tiles > tiles_once && tiles_once > 0, "the tiles not loaded again: {tiles_once}, then {tiles} in all");
        assert_eq!(asked.sessions.keys().collect::<Vec<_>>(), ["1"], "the tiles asked for outside the first session");
    }
    // The session run out (as a tileset tells it: its tiles refused for a while): forgotten, and the next tileset
    // starts a new one
    Loader::new(None, 0, 0, Form::default()).forget_session(&root);
    let mut renewed = Tileset::new(&root, None, limits, Form::default());
    settle(&mut renewed, &view(high, down, 16.0), 0.0);
    let asked = asked.lock().unwrap();
    assert_eq!(asked.files.get("tileset.json"), Some(&2), "no new session once forgotten: {:?}", asked.files);
    assert!(asked.sessions.get("2").is_some_and(|n| *n > 0), "the tiles not in the new session: {:?}", asked.sessions);
    std::fs::remove_dir_all(&folder).ok();
}

/// A root is a session its asker pays for: three maps in a row before the first one's root is in wait for that one, and one
/// cut short isn't asked for twice at once, nor one that can't be read every few seconds
#[test]
fn a_root_on_its_way_is_waited_for() {
    let folder = std::env::temp_dir().join(format!("eternal_tide_earth_waited_{}", std::process::id()));
    write(&folder, FOCUS, SPAN, 2).unwrap();
    let (port, asked) = serve(folder.clone());
    let root = format!("http://127.0.0.1:{port}/tileset.json");
    let roots = || asked.lock().unwrap().files.get("tileset.json").copied().unwrap_or_default();
    let limits = Limits { workers: 4, decoders: 2, in_flight: 8, memory: 100_000_000 };
    let high = ecef(FOCUS.0.to_radians(), FOCUS.1.to_radians(), 300_000.0);
    let down = view(high, times(up_and_height(high).0, -1.0), 16.0);
    let fly = |tiles: &mut Tileset, seconds: f64| {
        let started = Instant::now();
        while started.elapsed().as_secs_f64() < seconds {
            tiles.take_results(&mut || true, &mut |_, _| {});
            tiles.selection(&down, 0.0, false);
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    asked.lock().unwrap().root_waits = Duration::from_millis(400);
    for _ in 0..2 {
        let mut passed = Tileset::new(&root, None, limits, Form::default());
        passed.selection(&down, 0.0, false);
        std::thread::sleep(Duration::from_millis(100));
    }
    settle(&mut Tileset::new(&root, None, limits, Form::default()), &down, 0.0);
    assert_eq!(roots(), 1, "a session for each map passed through");
    // Cut short: asked for again only when its wait (2 s) is over
    let forget = || Loader::new(None, 0, 0, Form::default()).forget_session(&root);
    forget();
    *asked.lock().unwrap() = Asked { root_cut: 1, ..Asked::default() };
    let mut cut = Tileset::new(&root, None, limits, Form::default());
    fly(&mut cut, 1.0);
    assert_eq!(roots(), 1, "a root cut short asked for twice at once ({:?})", cut.error_message);
    settle(&mut cut, &down, 0.0);
    assert_eq!(roots(), 2);
    // Whole, and nothing that can be read: not asked for again after those 2 s
    forget();
    *asked.lock().unwrap() = Asked { root_unreadable: true, ..Asked::default() };
    let mut unreadable = Tileset::new(&root, None, limits, Form::default());
    fly(&mut unreadable, 3.0);
    assert_eq!(roots(), 1, "a root that can't be read asked for again ({:?})", unreadable.error_message);
    assert!(unreadable.error_message.is_some());
    std::fs::remove_dir_all(&folder).ok();
}

/// A session that runs out is followed by another, with what's loaded still drawn and under the drone: in flight, after
/// the computer has slept, and with links the server has changed since; and by one alone
#[test]
fn a_session_run_out() {
    let folder = std::env::temp_dir().join(format!("eternal_tide_earth_run_out_{}", std::process::id()));
    write(&folder, FOCUS, SPAN, LEVELS).unwrap();
    let (port, asked) = serve(folder.clone());
    let root = format!("http://127.0.0.1:{port}/tileset.json");
    let roots = || asked.lock().unwrap().files.get("tileset.json").copied().unwrap_or_default();
    let slept = || Loader::new(None, 0, 0, Form::default()).slept(&root, Duration::from_secs(4 * 3600));
    let limits = Limits { workers: 8, decoders: 2, in_flight: 32, memory: 100_000_000 };
    let over = |lon: f64| {
        let camera = ecef(FOCUS.0.to_radians(), lon.to_radians(), height(FOCUS, FOCUS.0, lon) + 2000.0);
        (camera, view(camera, times(up_and_height(camera).0, -1.0), 16.0))
    };
    let mut tiles = Tileset::new(&root, None, limits, Form::default());
    let (start, below) = over(FOCUS.1 - 0.3);
    settle(&mut tiles, &below, 2000.0);
    let mut ground = Ground::new(Settings::default(), Globe::Ellipsoid);
    let was = ground.ground_height(&mut tiles, start).unwrap();
    // The session's run out: every tile new to the view is refused. It's young yet, so there's no other
    asked.lock().unwrap().served_from = 2;
    let refused = || asked.lock().unwrap().refused;
    // Flown on, till so much is true, over tiles that all stay
    let mut lon = FOCUS.1 - 0.3;
    let mut fly = |tiles: &mut Tileset, until: &dyn Fn(&Tileset) -> bool| {
        let started = Instant::now();
        while !until(tiles) {
            assert!(started.elapsed() < Duration::from_secs(30), "{}, {} refused", tiles.info(), refused());
            tiles.take_results(&mut || true, &mut |_, _| {});
            lon = (lon + 0.01).min(FOCUS.1 + 0.3);
            tiles.selection(&over(lon).1, 2000.0, false);
            assert!(tiles.dropped().is_empty(), "tiles thrown away for a new session");
            assert!(tiles.latest().is_some_and(|s| s.complete), "a hole in the view: {}", tiles.info());
            let height = ground.ground_height(tiles, start).expect("no ground where there was");
            assert!((height - was).abs() < 1.0, "the ground {height} m under a drone it was {was} m under");
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    fly(&mut tiles, &|_| refused() >= 48);
    assert_eq!(roots(), 1, "a session after half a minute of the last");
    // The night over, it's as old as it is: the next one's asked for, and gives the tiles the last one refused
    slept();
    fly(&mut tiles, &|tiles| tiles.latest().unwrap().wanted() == 0 && tiles.requests().1 == 0);
    assert_eq!(roots(), 2);
    // Come back to after hours elsewhere: the first refusal is enough
    drop(tiles);
    slept();
    {
        let mut asked = asked.lock().unwrap();
        (asked.served_from, asked.refused) = (3, 0);
    }
    let high = ecef(FOCUS.0.to_radians(), FOCUS.1.to_radians(), 1_000_000.0);
    let mut tiles = Tileset::new(&root, None, limits, Form::default());
    settle(&mut tiles, &view(high, times(up_and_height(high).0, -1.0), 16.0), 0.0);
    assert!(roots() == 3 && (1..=4).contains(&refused()), "{} roots, {} refused", roots(), refused());
    // Links the next session doesn't know: a tree of its own, from the root it began with
    settle(&mut tiles, &below, 2000.0);
    slept();
    {
        let mut asked = asked.lock().unwrap();
        (asked.served_from, asked.links_change) = (4, true);
    }
    settle(&mut tiles, &over(FOCUS.1 + 0.3).1, 2000.0);
    assert_eq!(roots(), 4, "more than one session");
    std::fs::remove_dir_all(&folder).ok();
}

/// A quota run out says nothing of the session, however old: the tiles refused are waited for, and come in it. (Another
/// session is a billed request.)
#[test]
fn a_full_quota_is_no_session_run_out() {
    let folder = std::env::temp_dir().join(format!("eternal_tide_earth_quota_{}", std::process::id()));
    write(&folder, FOCUS, SPAN, LEVELS).unwrap();
    let (port, asked) = serve(folder.clone());
    let root = format!("http://127.0.0.1:{port}/tileset.json");
    let limits = Limits { workers: 8, decoders: 2, in_flight: 32, memory: 100_000_000 };
    let over = |lon: f64| {
        let camera = ecef(FOCUS.0.to_radians(), lon.to_radians(), height(FOCUS, FOCUS.0, lon) + 2000.0);
        view(camera, times(up_and_height(camera).0, -1.0), 16.0)
    };
    let mut lon = FOCUS.1 - 0.3;
    let mut tiles = Tileset::new(&root, None, limits, Form::default());
    settle(&mut tiles, &over(lon), 2000.0);
    // As old as one that has run out: twice as many refusals as end it then
    Loader::new(None, 0, 0, Form::default()).slept(&root, Duration::from_secs(4 * 3600));
    asked.lock().unwrap().over_quota = true;
    let started = Instant::now();
    while asked.lock().unwrap().refused < 48 {
        assert!(started.elapsed() < Duration::from_secs(30), "{}", tiles.info());
        tiles.take_results(&mut || true, &mut |_, _| {});
        lon = (lon + 0.01).min(FOCUS.1 + 0.3);
        tiles.selection(&over(lon), 2000.0, false);
        std::thread::sleep(Duration::from_millis(20));
    }
    asked.lock().unwrap().over_quota = false;
    settle(&mut tiles, &over(lon), 2000.0);
    assert_eq!(asked.lock().unwrap().files.get("tileset.json"), Some(&1), "another session for a quota run out");
    std::fs::remove_dir_all(&folder).ok();
}

/// On a line that takes long over what's asked for, less is asked for at once, and as much as may be on a quick one
#[test]
fn a_slow_line() {
    let folder = std::env::temp_dir().join(format!("eternal_tide_earth_slow_{}", std::process::id()));
    write(&folder, FOCUS, SPAN, 1).unwrap();
    let names = std::fs::read_dir(&folder).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap());
    let tile = names.into_iter().find(|name| name.ends_with(".glb")).unwrap();
    let (port, asked) = serve(folder.clone());
    let loader = Loader::new(None, 8, 1, Form::default());
    let fetch = |tiles: usize| {
        for i in 0..tiles {
            loader.submit(
                (0, i, 0, 0),
                format!("http://127.0.0.1:{port}/{tile}?session=1"),
                GLB,
                None,
                false,
                0.0,
                false,
            );
        }
        let started = Instant::now();
        let mut came = 0;
        while came < tiles {
            assert!(started.elapsed() < Duration::from_secs(20), "{came} of {tiles} tiles");
            match loader.result() {
                Some((_, result)) => came += result.is_ok() as usize,
                None => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        loader.at_once()
    };
    asked.lock().unwrap().drags = Duration::from_millis(5200);
    let (first, slow) = (loader.at_once(), fetch(4));
    assert!(slow < first && slow > 0, "{first} at once, then {slow}");
    asked.lock().unwrap().drags = Duration::ZERO;
    assert_eq!(fetch(100), 8);
    std::fs::remove_dir_all(&folder).ok();
}

/// Google isn't asked for its tiles without a key. (Nor by this test: a loader with no fetchers asks nobody)
#[test]
fn nothing_asked_without_a_key() {
    let limits = Limits { workers: 0, decoders: 0, in_flight: 8, memory: 100_000_000 };
    let high = ecef(FOCUS.0.to_radians(), FOCUS.1.to_radians(), 300_000.0);
    let down = view(high, times(up_and_height(high).0, -1.0), 16.0);
    for (key, on_its_way) in [(None, 0), (Some("a-made-up-key"), 1)] {
        let mut tiles = Tileset::new(GOOGLE, key.map(String::from), limits, Form::default());
        tiles.selection(&down, 0.0, false);
        assert_eq!(tiles.requests(), (0, on_its_way), "key: {key:?}");
        assert_eq!(tiles.error_message.is_some(), key.is_none());
    }
}

/// Google's own (a server here in its place): nothing asked for without a key, why it says no told, a root that can't be
/// read not asked for again, a key tried without a session, and the sessions counted and held to a limit
#[test]
fn a_key_of_ones_own() {
    let folder = std::env::temp_dir().join(format!("eternal_tide_earth_key_{}", std::process::id()));
    write(&folder, FOCUS, SPAN, 2).unwrap();
    let (port, asked) = serve(folder.clone());
    assert!(google::stand_in(&format!("http://127.0.0.1:{port}/root.json")));
    let limits = Limits { workers: 4, decoders: 2, in_flight: 8, memory: 100_000_000 };
    let high = ecef(FOCUS.0.to_radians(), FOCUS.1.to_radians(), 300_000.0);
    let down = view(high, times(up_and_height(high).0, -1.0), 16.0);
    let fly = |key: Option<&str>, seconds: f64| {
        let mut tiles = Tileset::new(GOOGLE, key.map(String::from), limits, Form::default());
        let started = Instant::now();
        while started.elapsed().as_secs_f64() < seconds {
            tiles.take_results(&mut || true, &mut |_, _| {});
            tiles.selection(&down, 0.0, false);
            std::thread::sleep(Duration::from_millis(20));
        }
        (tiles.refused, tiles.error_message.clone().unwrap_or_default())
    };
    assert_eq!(fly(None, 0.5).0, Some("none"));
    assert!(asked.lock().unwrap().files.is_empty(), "asked for without a key");
    // Tried first: the question is no root
    let check = |key: &str| google::check(key.into()).recv_timeout(Duration::from_secs(10)).unwrap();
    asked.lock().unwrap().refused_key = Some("SERVICE_DISABLED");
    assert_eq!(check("a-made-up-key"), "off");
    // (longer than a tile refused waits for its next try: the root, billed, waits much longer)
    let (refused, message) = fly(Some("a-made-up-key"), 3.0);
    assert_eq!(refused, Some("off"));
    assert!(!message.contains("a-made-up-key"), "{message}");
    assert_eq!(asked.lock().unwrap().files.get("tileset.json"), Some(&1), "a refused root asked for again");
    assert_eq!((starts().run, starts().day), (0, 0), "a refused root counted");
    *asked.lock().unwrap() = Asked { root_unreadable: true, ..Asked::default() };
    assert_eq!(check("a-made-up-key"), "");
    assert_eq!(asked.lock().unwrap().files.get("tileset.json"), None, "a session to try a key");
    fly(Some("a-made-up-key"), 3.0);
    assert_eq!(asked.lock().unwrap().files.get("tileset.json"), Some(&1), "an unreadable root asked for again");
    // Good: flown, each request with the key, one session
    *asked.lock().unwrap() = Asked::default();
    let mut tiles = Tileset::new(GOOGLE, Some("a-made-up-key".into()), limits, Form::default());
    settle(&mut tiles, &down, 0.0);
    assert_eq!(tiles.refused, None);
    // Its session run out while it's flown: tiles refused, which says nothing of the key
    asked.lock().unwrap().served_from = 9;
    let low = view(ecef(FOCUS.0.to_radians(), FOCUS.1.to_radians(), 3000.0), times(up_and_height(high).0, -1.0), 16.0);
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(5) && asked.lock().unwrap().refused == 0 {
        tiles.selection(&low, 0.0, false);
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_millis(100));
    assert!(tiles.take_results(&mut || true, &mut |_, _| {}) > 0);
    assert_eq!((tiles.refused, tiles.error_message.is_some()), (None, true));
    let roots = || asked.lock().unwrap().files.get("tileset.json").copied();
    assert_eq!((roots(), asked.lock().unwrap().keys.len()), (Some(1), 1));
    // (that one, and the one that came and couldn't be read)
    assert_eq!((starts().run, starts().day), (2, 2));
    // As many as there may be: another key's root isn't asked for, and one kept is flown on
    at_most(Some(2));
    assert_eq!(fly(Some("another-made-up-key"), 1.0).0, Some("limit"));
    assert_eq!(fly(Some("a-made-up-key"), 0.5).0, None);
    assert_eq!((roots(), starts().run), (Some(1), 2), "a session over the limit");
    at_most(Some(3));
    fly(Some("another-made-up-key"), 1.0);
    assert_eq!((roots(), starts().run), (Some(2), 3), "no session with room for one");
    // No server there: none is started, however often it's asked for
    google::stand_in("http://127.0.0.1:1/root.json");
    at_most(None);
    // (until it's told: Windows takes some 2 s to say that nobody's there)
    let mut tiles = Tileset::new(GOOGLE, Some("a-made-up-key".into()), limits, Form::default());
    let started = Instant::now();
    while tiles.refused.is_none() && started.elapsed() < Duration::from_secs(20) {
        tiles.take_results(&mut || true, &mut |_, _| {});
        tiles.selection(&down, 0.0, false);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(tiles.refused, Some("offline"));
    assert_eq!(starts().run, 3, "one counted that got to nobody");
    std::fs::remove_dir_all(&folder).ok();
}

/// A tile the server refuses once is asked for again when its wait is over, with the view held still: the view
/// completes (till 19 December 2026 a failed load was only asked again by a selection, and a still view made none)
#[test]
fn a_refused_tile_asked_again() {
    let folder = std::env::temp_dir().join(format!("eternal_tide_earth_refused_{}", std::process::id()));
    write(&folder, FOCUS, SPAN, LEVELS).unwrap();
    let (port, asked) = serve(folder.clone());
    asked.lock().unwrap().refuse = 3;
    let root = format!("http://127.0.0.1:{port}/tileset.json");
    let limits = Limits { workers: 4, decoders: 2, in_flight: 8, memory: 100_000_000 };
    let high = ecef(FOCUS.0.to_radians(), FOCUS.1.to_radians(), 300_000.0);
    let down = times(up_and_height(high).0, -1.0);
    let mut tiles = Tileset::new(&root, None, limits, Form::default());
    settle(&mut tiles, &view(high, down, 16.0), 0.0);
    assert_eq!(asked.lock().unwrap().refuse, 0, "the server refused nothing: the test tests nothing");
    assert!(!tiles.latest().unwrap().draw.is_empty(), "nothing drawn: {}", tiles.info());
    std::fs::remove_dir_all(&folder).ok();
}

/// A view that stands still gets its tiles however long they take, with another view turning beside it (till 23
/// December 2026 they were thrown away as they came once the other had made a few selections, never asked for again)
#[test]
fn a_still_view_beside_a_turning_one() {
    let folder = std::env::temp_dir().join(format!("eternal_tide_earth_still_{}", std::process::id()));
    write(&folder, FOCUS, SPAN, LEVELS).unwrap();
    let (port, asked) = serve(folder.clone());
    let root = format!("http://127.0.0.1:{port}/tileset.json");
    let limits = Limits { workers: 8, decoders: 2, in_flight: 32, memory: 100_000_000 };
    let mut tiles = Tileset::new(&root, None, limits, Form::default());
    // Both views' tiles in, the still one's coarse; then it wants finer ones, and none of them comes yet
    let high = ecef(FOCUS.0.to_radians(), FOCUS.1.to_radians(), 300_000.0);
    let down = times(up_and_height(high).0, -1.0);
    let turning = view(high, down, 16.0);
    let (lat, lon) = (FOCUS.0 + 0.3, FOCUS.1);
    // (from 4 km the tiles it waits for are models, a level over the finest: those are behind tilesets of their own, and
    // one of these coming in has the still view select again)
    let low = ecef(lat.to_radians(), lon.to_radians(), height(FOCUS, lat, lon) + 4000.0);
    let still = view(low, times(up_and_height(low).0, -1.0), 16.0);
    settle(&mut tiles, &View { target: 40.0, ..still.clone() }, 0.0);
    settle(&mut tiles, &turning, 300_000.0);
    let still = View { name: "still".into(), drone: false, ..still };
    asked.lock().unwrap().hold = true;
    let (side, _) = across(down);
    let mut frames = 0;
    // A frame of both, the turning view 0.04 radians to and fro
    let mut frame = |tiles: &mut Tileset| {
        tiles.take_results(&mut || true, &mut |_, _| {});
        frames += 1;
        let angle: f64 = if frames % 2 == 0 { 0.0 } else { 0.04 };
        let forward = add(times(down, angle.cos()), times(side, angle.sin()));
        tiles.selection(&View { forward, ..turning.clone() }, 300_000.0, false);
        tiles.selection(&still, 0.0, false);
        std::thread::sleep(Duration::from_millis(60));
    };
    for _ in 0..10 {
        frame(&mut tiles);
    }
    let (first, made) = (tiles.shown("still").unwrap().number, tiles.latest().unwrap().number);
    let wanted = tiles.shown("still").unwrap().wanted();
    assert!(wanted > 0 && made > first + 5, "nothing tested: {wanted} wanted, selections {first} and {made}");
    asked.lock().unwrap().hold = false;
    // Thrown away: still wanted with nothing on its way. That, not a time, says so: a busy Windows machine on GitHub took
    // over 5 s to hand the tiles over
    let (started, mut idle) = (Instant::now(), 0);
    while tiles.shown("still").unwrap().wanted() > 0 {
        idle = if tiles.requests().1 == 0 { idle + 1 } else { 0 };
        assert!(idle < 10, "{wanted} wanted, never in: {}", tiles.info());
        assert!(started.elapsed() < Duration::from_secs(60), "{wanted} wanted, still loading: {}", tiles.info());
        frame(&mut tiles);
    }
    assert!(tiles.shown("still").unwrap().complete);
    std::fs::remove_dir_all(&folder).ok();
}

#[test]
fn a_globe_under_the_patch() {
    // The made-up tiles with the whole planet under them (write_globe()): from space every one of the eight octants
    // facing the camera is drawn, and the ground is sea level the planet round, the far side too; over the patch the
    // ground is still the patch's
    let folder = std::env::temp_dir().join(format!("eternal_tide_earth_globe_{}", std::process::id()));
    let root = write_globe(&folder, FOCUS, SPAN, LEVELS).unwrap();
    let limits = Limits { workers: 8, decoders: 2, in_flight: 16, memory: 100_000_000 };
    let mut tiles = Tileset::new(&root, None, limits, Form::default());
    let high = ecef(FOCUS.0.to_radians(), FOCUS.1.to_radians(), 8_900_000.0);
    let down = times(up_and_height(high).0, -1.0);
    settle(&mut tiles, &view(high, down, 16.0), 0.0);
    let drawn = tiles.latest().unwrap().draw.len();
    assert!(drawn >= 4, "{drawn} tiles drawn from 8,900 km: {}", tiles.info());
    let mut ground = Ground::new(Settings::default(), Globe::Ellipsoid);
    for (lat, lon) in [(10.0, 100.0), (-60.0, -120.0), (89.0, 10.0), (-89.5, 45.0), (20.0, -170.0)] {
        let over = ecef(f64::to_radians(lat), f64::to_radians(lon), 50_000.0);
        let down = times(up_and_height(over).0, -1.0);
        settle(&mut tiles, &view(over, down, 16.0), 50_000.0);
        let height = ground.ground_height(&mut tiles, over).unwrap_or_else(|| panic!("no ground at {lat}, {lon}"));
        // (a cell's triangles sag up to 1.7 km under the sphere)
        assert!((49_990.0..52_000.0).contains(&height), "the ground {height} m under 50 km at {lat}, {lon}");
    }
    let (lat, lon) = (FOCUS.0 + 0.3, FOCUS.1);
    let low = ecef(lat.to_radians(), lon.to_radians(), height(FOCUS, lat, lon) + 2000.0);
    let down = times(up_and_height(low).0, -1.0);
    settle(&mut tiles, &view(low, down, 16.0), 2000.0);
    let over = ground.ground_height(&mut tiles, low).expect("ground under the camera");
    assert!((over - 2000.0).abs() < 20.0, "the ground {over} m under a camera 2000 m over the patch");
    std::fs::remove_dir_all(&folder).ok();
}
