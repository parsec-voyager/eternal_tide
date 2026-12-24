//! Endless rooms flown in Godot: the node ErRooms draws one room mirrored across its own walls without end (the engine's
//! rooms module: in curved, hyperbolic space the right-angled dodecahedron, four rooms round every beam) and flies the
//! engine's drone through it (drone::Drone: the core's physics and flight features), the same calls for the scripts as
//! the other maps' nodes. So far only the rooms' beams are there, drawn by look.rs.
//!
//! The core flies in flat space, in steps of 0.01 s: a step is a straight move, which is one in curved space too. So the
//! drone's pose is flat, some place in map units that means nothing by itself, and this node keeps where the drone truly
//! is (the engine's Place: which room, and the pose in it), moved by each step as the core asks what's near ([`Flown`]).
//! What's near is answered from there: the straight way to the nearest beam, from the flat place the core knows. Nothing
//! else of the space reaches the core. The drone's ways (its flat x, y and z) are carried along by each move, never
//! turned.
//!
//! Auto scale keeps the drone's size in step with how far the nearest beam is, between the scene's Min and Max Scale:
//! the rooms have one size, so there's nothing to see deeper down, and the fog stays as far off as it is however small
//! the drone. The scene's loop and wrap are off, since neither goes anywhere in these rooms.
//!
//! The beams are selected as a surface map is (map::Selection); a click always selects them, whatever it points at. Let
//! go, nothing is measured and the drone flies free at its size, through the beams too.
//!
//! A follower (the spectator view) takes a pilot's place, pose and selection each frame (flight_state(), follow()). A
//! state between two of the pilot's (drone::blend_states()) has the later one's place in the rooms and a flat place
//! between the two's: the follower goes to it from the later one's, straight back along the drone's way, through a
//! window if there's one between.

mod look;

use crate::drone::GodotDrone;
use crate::drone::{self, Drone, godot_axes, map_axes, overrides};
use crate::map::{Live, Selection, Sky, color, configs, field, floats, number};
use eternal_return_core::features::{Surroundings, Target};
use eternal_return_engine::chart::V3;
use eternal_return_engine::rooms::beams::{Beams, Surface};
use eternal_return_engine::rooms::sight::Sight;
use eternal_return_engine::rooms::{Address, Place, Room, Space};
use godot::classes::{INode3D, Node3D, RenderingServer};
use godot::prelude::*;
use look::{Colors, Eye, Look};
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Instant;

/// How far the lens clip reaches over its clip start (its corners' distance, about): the drone is kept that far from the
/// beams, so the near plane never cuts them
const CLIP_CORNER: f64 = 2.3;
/// The drone this far from the flat origin (map units) has the origin moved to it: its floats' digits
const AWAY: f64 = 1.0e3;
/// Where a scene's fog hides everything, in its distances (fog.gdshaderinc)
const FOG_END: f64 = 2.17;
/// The most rooms gone through each frame for those in view
const MOST_ROOMS: usize = 100_000;

/// Where the drone is: its place in the rooms, and the flat place the core has it at
#[derive(Clone)]
struct Flown {
    place: Place,
    at: V3,
}

impl Flown {
    /// The core has it at p now: moved there, straight. unit: a length of 1 in the room's numbers, in map units
    fn go(&mut self, room: &Room, unit: f64, p: V3) {
        if p != self.at && p.iter().all(|x| x.is_finite()) {
            self.place.step(room, [0, 1, 2].map(|k| (p[k] - self.at[k]) / unit));
            self.at = p;
        }
    }
}

/// The rooms as the map has them
struct Rooms {
    room: Room,
    beams: Beams,
    sight: Sight,
    /// The bend radius in map units; in flat space a map unit
    unit: f64,
    look: Look,
}

/// What the drone flies through (the core's Surroundings): the beams, and whether they're selected
struct Around<'a> {
    rooms: &'a Rooms,
    flown: &'a mut Flown,
    /// How near a beam the drone may come (map units)
    keep: f64,
    selected: bool,
}

impl Around<'_> {
    /// The beams' nearest point from p in the core's flat space; None inside a beam, where a drone that let go of them
    /// may have flown: it flies free till it's out
    fn nearest(&mut self, p: V3) -> Option<V3> {
        self.flown.go(&self.rooms.room, self.rooms.unit, p);
        let Surface { distance, way } = self.rooms.beams.surface(&self.rooms.room, &self.flown.place);
        (self.selected && distance > 0.0).then(|| [0, 1, 2].map(|k| p[k] + self.rooms.unit * way[k]))
    }
}

impl Surroundings for Around<'_> {
    fn measure(&mut self, p: V3) -> Option<Target> {
        let nearest = self.nearest(p)?;
        Some(Target {
            origin: nearest,
            nearest: Some(nearest),
            surface_only: true,
            rotation: [1.0, 0.0, 0.0, 0.0],
            selection: 1,
        })
    }

    fn floor(&mut self, p: V3) -> Option<(V3, f64)> {
        Some((self.nearest(p)?, self.keep))
    }
}

#[derive(GodotClass)]
#[class(base=Node3D)]
struct ErRooms {
    /// The map's file (its .rooms.json)
    #[export(file = "*.json")]
    map_path: GString,
    name: String,
    rooms: Option<Rooms>,
    flown: Flown,
    /// Where the flat origin has been moved to in all (map units: process()): flat places tell of one space while it's
    /// the same
    middle: V3,
    /// Where the drone is as drawn, and the beams from there: the height the scripts read
    shown: Flown,
    closest: Option<Surface>,
    /// The eyes the frame's picture is drawn from, and how far each may be from there (frames_look())
    eyes: Vec<Eye>,
    slack: f64,
    sky: Option<Sky>,
    /// Whether the beams are selected, and the configs a click and letting go of them apply
    selected: Selection,
    live: Live,
    host_clip_start: Option<f64>,
    drone: Drone,
    following: bool,
    /// A test's: the drone held where it is
    frozen: bool,
    /// The drawing's time (s): the last frame's, the most, all of them; and how many
    draw_time: [f64; 3],
    draws: u64,
    base: Base<Node3D>,
}

#[godot_api]
impl INode3D for ErRooms {
    fn init(base: Base<Node3D>) -> Self {
        ErRooms {
            map_path: GString::new(),
            name: String::new(),
            rooms: None,
            flown: Flown { place: Place::default(), at: [0.0; 3] },
            middle: [0.0; 3],
            shown: Flown { place: Place::default(), at: [0.0; 3] },
            closest: None,
            eyes: vec![],
            slack: 0.0,
            sky: None,
            selected: Selection::new(&Value::Null),
            live: Live::none(),
            host_clip_start: None,
            drone: Drone::default(),
            following: false,
            frozen: false,
            draw_time: [0.0; 3],
            draws: 0,
            base,
        }
    }

    fn ready(&mut self) {
        if let Err(error) = self.load() {
            godot_error!("ErRooms: {error}");
        }
    }

    /// After the frame's flight (the fly script's)
    fn process(&mut self, _delta: f64) {
        let p = self.drone.pose.position;
        if !self.following && p.iter().any(|x| x.abs() > AWAY) {
            self.drone.rescale(1.0, p.map(|x| -x));
            self.flown.at = [0, 1, 2].map(|k| self.flown.at[k] - p[k]);
            self.middle = [0, 1, 2].map(|k| self.middle[k] + p[k]);
        }
        self.show();
    }
}

impl ErRooms {
    fn load(&mut self) -> Result<(), String> {
        let path = self.map_path.to_string();
        let text = String::from_utf8(crate::read_file(&path)?).map_err(|e| format!("{path}: {e}"))?;
        let data: Value = serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
        self.name = data.get("name").and_then(Value::as_str).unwrap_or("rooms").to_string();
        // The room, its lengths in bend radii from here on
        let bend = data.get("bend").and_then(Value::as_f64);
        if bend.is_some_and(|b| !(b > 0.0 && b.is_finite())) {
            return Err(format!("the bend radius: {bend:?}"));
        }
        let (space, unit) = bend.map_or((Space::Flat, 1.0), |bend| (Space::Curved, bend));
        let walls = field(&data, "walls")?.as_array().ok_or("the walls: not a list")?;
        let wall = |w: &Value| -> Option<(V3, f64)> {
            let [x, y, z, away] = [0, 1, 2, 3].map(|k| w.get(k).and_then(Value::as_f64));
            Some(([x?, y?, z?], away? / unit))
        };
        let walls = walls.iter().map(wall).collect::<Option<Vec<_>>>().ok_or("a wall: not four numbers")?;
        let room = Room::new(space, &walls)?;
        let half = number(&data, "beam")? / unit;
        let reach = number(&data, "reach")? / unit;
        if !(half > 0.0 && reach > 0.0) {
            return Err(format!("beams {half} thick drawn as far as {reach} (bend radii)"));
        }
        let sight = Sight::new(&room, reach, MOST_ROOMS)?;
        let beams = Beams::new(space, half);
        self.sky = data.get("sky").and_then(crate::map::sky);
        let fog = self.sky.as_ref().and_then(|s| s.fog.as_ref());
        let haze = fog.map_or(reach, |fog| FOG_END * fog.distance / unit);
        let colors = field(&data, "colors")?;
        let colors = Colors { beam: color(field(colors, "beam")?)?, first: color(field(colors, "first")?)? };
        // The drone, camera from the first room's middle
        let camera: V3 = floats(&data, "camera")?.try_into().map_err(|_| "the camera: not three numbers")?;
        self.flown.go(&room, unit, camera);
        if beams.surface(&room, &self.flown.place).distance <= 0.0 {
            return Err("the camera is inside a beam".into());
        }
        // (selected, as its flight was exported)
        self.selected = Selection::new(&data);
        let scene = data.get("scene").filter(|s| s.is_object()).cloned();
        let rig = data.get("rig").cloned().unwrap_or(Value::Null);
        self.live = Live::new(scene, rig, configs(data.get("configs")), false);
        if let Err(problem) = &self.live.flight {
            godot_warn!("ErRooms: no drone to fly ({problem}): free flight only");
        }
        let scale = self.live.flight.as_ref().map_or(1.0, |f| f.drone_scale);
        self.drone = Drone::new(self.live.flight.as_ref().ok(), camera, scale);
        self.drone.set_host_clip_start(self.host_clip_start);
        let mut parent = self.base().clone().upcast::<Node3D>();
        let look = Look::new(&mut parent, &room, &beams, colors, unit, reach, haze);
        godot_print!(
            "ErRooms: {} ({} walls, {} beams, {}, {} rooms within {:.1} of any place)",
            self.name,
            room.walls.len(),
            room.beams.len(),
            bend.map_or("flat space".into(), |bend| format!("a bend radius of {bend:.3}")),
            sight.count(),
            reach * unit
        );
        self.rooms = Some(Rooms { room, beams, sight, unit, look });
        self.show();
        // The rooms in view chosen once every node has moved the view's camera, right before the frame is drawn
        let draw = self.base().callable("sync_view");
        RenderingServer::singleton().connect("frame_pre_draw", &draw);
        Ok(())
    }

    /// Where the drone is as drawn: the core shows it between its last two steps, on the straight line it flew
    fn show(&mut self) {
        let Some(rooms) = self.rooms.as_ref() else { return };
        self.flown.go(&rooms.room, rooms.unit, self.drone.pose.position);
        self.shown = self.flown.clone();
        self.shown.go(&rooms.room, rooms.unit, self.drone.shown().position);
        self.closest = Some(rooms.beams.surface(&rooms.room, &self.shown.place));
    }

    /// A frame of dt: the drone flown by the raw axes and the keyboard's overrides (Drone::frame()) through the rooms
    fn fly_frame(&mut self, axes: &[f64], keys: &BTreeMap<String, f64>, dt: f64) {
        self.selected.nearest(&mut self.live);
        if let Ok(flight) = self.live.flight.as_mut() {
            // (whatever the scene or a config says: see the module's docs)
            (flight.features.loop_on, flight.features.hold_limits, flight.features.wrap.on) = (false, true, false);
        }
        let (Ok(flight), Some(rooms)) = (self.live.flight.as_ref(), self.rooms.as_ref()) else { return };
        let keep = CLIP_CORNER * self.drone.features.clip_start;
        let mut around = Around { rooms, flown: &mut self.flown, keep, selected: self.selected.on };
        self.drone.frame(flight, &flight.features, axes, &|name: &str| keys.get(name).copied(), dt, &mut around);
    }

    /// Where a flight state's world is in another's (flight_between()): by where each has the flat origin moved to
    fn placing(&mut self, from: &Value, to: &Value, _seconds: f64) -> Option<drone::Placing> {
        let read = |state: &Value| -> Option<V3> { drone::floats(state.get("world")?, "middle").ok() };
        let (from, to) = (read(from)?, read(to)?);
        Some(([0, 1, 2].map(|k| from[k] - to[k]), 1.0))
    }

    /// follow(), its errors as text
    fn follow_state(&mut self, text: &str) -> Result<(), String> {
        let Some(rooms) = self.rooms.as_ref() else { return Err("no map loaded".into()) };
        let state = drone::read_state(text, "rooms", &self.name)?;
        let middle: V3 = drone::floats(state.get("world").ok_or("no world")?, "middle")?;
        let place = state.get("place").ok_or("no place")?;
        let mut address = Address::default();
        for wall in place.get("walls").and_then(Value::as_array).ok_or("no walls crossed")? {
            let wall = wall.as_u64().filter(|&w| w < rooms.room.walls.len() as u64).ok_or("a wall there isn't")?;
            address.cross(&rooms.room, wall as usize);
        }
        let pose: [f64; 16] = drone::floats(place, "pose")?;
        let at: V3 = drone::floats(place, "at")?;
        if !pose.iter().chain(&at).chain(&middle).all(|x| x.is_finite()) {
            return Err(format!("a pose {pose:?} at {at:?} from {middle:?}"));
        }
        self.drone.follow(state.get("drone").ok_or("no drone")?)?;
        let pose = std::array::from_fn(|k| std::array::from_fn(|row| pose[4 * k + row]));
        (self.flown, self.middle) = (Flown { place: Place { address, pose }, at }, middle);
        self.following = true;
        self.selected.follow(&mut self.live, &state);
        Ok(())
    }
}

impl drone::Reloaded for ErRooms {
    fn is_loaded(&self) -> bool {
        self.rooms.is_some()
    }

    fn map_name(&self) -> &str {
        &self.name
    }

    /// (the drone's place is told in the room's own numbers: in a room of another shape they're another place's)
    fn carried(&mut self, from: &Self, state: Value) -> Result<Value, String> {
        let alike = |a: &Room, b: &Room| {
            let near = |(a, b): (&f64, &f64)| (a - b).abs() < 1e-9;
            let walls = a.walls.iter().flatten().zip(b.walls.iter().flatten());
            a.space == b.space && a.walls.len() == b.walls.len() && walls.into_iter().all(near)
        };
        let rooms = self.rooms.as_ref().zip(from.rooms.as_ref());
        if rooms.is_some_and(|(a, b)| alike(&a.room, &b.room)) {
            Ok(state)
        } else {
            Err("a room of another shape".into())
        }
    }
}

// (and the flight #[func]s every map class has alike: drone::flight_funcs!)
crate::drone::flight_funcs!(ErRooms);

#[godot_api]
impl ErRooms {
    /// The drone flown for dt by the controller's raw axes and the keyboard's overrides (ErSurfaceMap.fly_controls())
    #[func]
    fn fly_controls(&mut self, axes: PackedFloat64Array, keys: VarDictionary, dt: f64) {
        if !self.frozen && !self.following {
            self.fly_frame(axes.as_slice(), &overrides(&keys), dt);
        }
    }

    /// Free flight: the camera moved by delta (Godot's axes, map units), then a frame of dt with the controls at rest
    #[func]
    fn fly(&mut self, delta: Vector3, dt: f64) {
        if !self.frozen && !self.following {
            self.drone.moved(map_axes(delta));
            self.fly_frame(&[], &BTreeMap::new(), dt);
        }
    }

    /// The flight as drawn now, for a follower (the spectator view): one line of JSON (drone::state_frame()), its world
    /// where the flat origin has been moved to, and beside the frame the drone's place in the rooms: the walls crossed
    /// from the first room to its own, its pose there (a matrix by its columns) and the flat place that's at (exact)
    #[func]
    fn flight_state(&self) -> GString {
        let pose: Vec<Value> = self.shown.place.pose.iter().flatten().map(|&x| drone::exact(x)).collect();
        let world = serde_json::json!({"middle": self.middle.map(drone::exact)});
        let selected = self.selected.state(&self.name);
        let mut state = drone::state_frame("rooms", &self.name, &self.drone, world, selected);
        state["place"] = serde_json::json!({
            "walls": self.shown.place.address.walls(), "pose": pose, "at": self.shown.at.map(drone::exact),
        });
        GString::from(state.to_string().as_str())
    }

    /// The eyes this frame's picture is drawn from (each one's transform in the world and its projection), for the rooms
    /// outside their view to be left out; slack, how far an eye may be from where it's said to be (the world's units). No
    /// eyes: everything is drawn (another camera draws this world too).
    #[func]
    fn frames_look(&mut self, eyes: Array<Transform3D>, lenses: Array<Projection>, slack: f64) {
        let views = eyes.iter_shared().zip(lenses.iter_shared()).map(|(eye, lens)| Eye::new(eye, lens));
        self.eyes = views.collect::<Option<Vec<_>>>().unwrap_or_default();
        self.slack = slack;
    }

    /// Right before a frame is drawn (the rendering server's frame_pre_draw), once every node has moved the view's
    /// camera: the rooms in view placed about the drone
    #[func]
    fn sync_view(&mut self) {
        let began = Instant::now();
        let map = self.base().get_global_transform();
        let Some(rooms) = self.rooms.as_mut() else { return };
        rooms.look.draw(&rooms.room, &rooms.sight, &self.shown.place, map, &self.eyes, self.slack);
        let spent = began.elapsed().as_secs_f64();
        self.draw_time = [spent, self.draw_time[1].max(spent), self.draw_time[2] + spent];
        self.draws += 1;
    }

    /// A test's: the drone held where it is (true), so every frame draws the same view
    #[func]
    fn set_frozen(&mut self, on: bool) {
        self.frozen = on;
    }

    /// A test's: the drone put so far along a straight line from the first room's middle (Godot's axes, map units),
    /// standing still
    #[func]
    fn put(&mut self, by: Vector3) {
        let Some(rooms) = self.rooms.as_ref() else { return };
        self.flown.place = Place::default();
        self.flown.place.step(&rooms.room, map_axes(by).map(|x| x / rooms.unit));
        self.drone.rescale_about_camera(1.0);
        self.show();
    }

    /// The click pressed: the beams selected, wherever the view points (no ray is traced through the rooms yet), their
    /// scaling config applied again. A follower's selection is its pilot's (follow()): nothing.
    #[func]
    fn select_center(&mut self) {
        if !self.following {
            self.selected.click(&mut self.live, true);
        }
    }

    /// The click let go: with Auto Deselect, the beams let go and the scene's default config applied; a follower's,
    /// nothing
    #[func]
    fn click_released(&mut self) {
        if !self.following {
            self.selected.release(&mut self.live);
        }
    }

    /// The selected object's name: the map's while the beams are selected, else ""
    #[func]
    fn selected_name(&self) -> GString {
        GString::from(self.selected.name(&self.name).unwrap_or_default())
    }

    /// How far the nearest beam is (map units; negative inside one)
    #[func]
    fn height(&self) -> f64 {
        self.closest.zip(self.rooms.as_ref()).map_or(0.0, |(c, rooms)| c.distance * rooms.unit)
    }

    /// The way up from the camera (Godot's axes): away from the nearest beam
    #[func]
    fn up(&self) -> Vector3 {
        let Some(c) = self.closest.filter(|c| c.distance != 0.0) else { return Vector3::ZERO };
        godot_axes(c.way.map(|x| -x / c.distance))
    }

    /// The background's color without a sky of the scene's: the sky's color (sRGB), else a plain one
    #[func]
    fn background(&self) -> Color {
        let [r, g, b] = self.sky.as_ref().map_or([0.114, 0.352, 0.913], |s| s.color).map(|c| c as f32);
        Color::from_rgba(r, g, b, 1.0).linear_to_srgb()
    }

    #[func]
    fn fill_settings(&mut self, defaults: GString) {
        if let Ok(defaults) = serde_json::from_str(&defaults.to_string()) {
            self.live.fill(&defaults);
        }
    }

    #[func]
    fn set_setting(&mut self, group: GString, prop: GString, value: GString) -> GString {
        let result = serde_json::from_str(&value.to_string())
            .map_err(|e| e.to_string())
            .and_then(|v| self.live.set(&group.to_string(), &prop.to_string(), v));
        GString::from(result.err().unwrap_or_default().as_str())
    }

    /// What the HUD's horizon is level with (Godot's axes; zero while hidden): the nearest beam, else with the beams let
    /// go the drone's gravity
    #[func]
    fn horizon_down(&self) -> Vector3 {
        self.horizon_down_from(Vector3::ZERO)
    }

    /// The horizon's down from the camera moved by eyes (map units, Godot's axes: the headset's eyes off the drone's
    /// camera)
    #[func]
    fn horizon_down_from(&self, eyes: Vector3) -> Vector3 {
        let (Ok(flight), Some(rooms)) = (self.live.flight.as_ref(), self.rooms.as_ref()) else { return Vector3::ZERO };
        let c = self.drone.shown().position;
        let nearest = self.closest.map(|near| [0, 1, 2].map(|k| c[k] + rooms.unit * near.way[k]));
        let target = nearest.filter(|_| self.selected.on).map(|p| (p, Some(p)));
        let down = self.drone.horizon_down(flight, &flight.features, target, map_axes(eyes));
        down.map_or(Vector3::ZERO, godot_axes)
    }

    /// The scene's sky (main.gd's sky and fog: crate::sky_dictionary()); empty without one
    #[func]
    fn sky(&self) -> VarDictionary {
        self.sky.as_ref().map(crate::sky_dictionary).unwrap_or_default()
    }

    /// How far you see (map units), whatever the drone's size: the lens clip alone moves it. 0 without the scene's fog
    #[func]
    fn fog_distance(&self) -> f64 {
        let fog = self.sky.as_ref().and_then(|s| s.fog.as_ref());
        fog.map_or(0.0, |f| f.distance * self.drone.lens_clip())
    }

    /// How the rooms are drawn nearer than they are (Look::bent())
    #[func]
    fn drawn_bent(&self) -> Vector3 {
        self.rooms.as_ref().map_or(Vector3::ZERO, |rooms| rooms.look.bent())
    }

    #[func]
    fn readouts(&self) -> GString {
        GString::from(self.live.flight.as_ref().map(|f| self.drone.readouts(f)).unwrap_or_default().as_str())
    }

    /// Whether the view has all it needs: nothing is built in flight
    #[func]
    fn settled(&self) -> bool {
        true
    }

    /// The walls crossed from the first room to the drone's: as many as the fewest windows between them
    #[func]
    fn windows(&self) -> PackedInt32Array {
        self.shown.place.address.walls().iter().map(|&w| w as i32).collect()
    }

    /// A test's: the straight way from the drone to the middle of the window in a wall of its room (Godot's axes, map
    /// units)
    #[func]
    fn window(&self, wall: i64) -> Vector3 {
        let Some(rooms) = self.rooms.as_ref().filter(|r| (0..r.room.walls.len() as i64).contains(&wall)) else {
            return Vector3::ZERO;
        };
        godot_axes(self.shown.place.way(&rooms.room, &rooms.room.window(wall as usize)).map(|x| rooms.unit * x))
    }

    #[func]
    fn stats(&self) -> GString {
        let Some(rooms) = self.rooms.as_ref() else { return GString::new() };
        let [last, most, all] = self.draw_time.map(|t| 1000.0 * t);
        GString::from(
            format!(
                "{} windows from the first room, {} rooms in view, {}k triangles, a beam {:.3} m off, drone x{:.3e}, \
                 drawing {last:.2} ms (mean {:.2}, most {most:.2})",
                self.shown.place.address.walls().len(),
                rooms.look.drawn.0,
                rooms.look.drawn.1 / 1000,
                self.height(),
                self.drone.pose.scale,
                all / self.draws.max(1) as f64,
            )
            .as_str(),
        )
    }

    #[func]
    fn trace(&self) -> GString {
        let (at, shown) = (self.shown.place.pose[3], self.drone.shown());
        let way = shown.position;
        GString::from(
            format!(
                "room {:?} at ({:.6}, {:.6}, {:.6}), flat ({:.4}, {:.4}, {:.4}) x{:.4e}",
                self.shown.place.address.walls(),
                at[0],
                at[1],
                at[2],
                way[0],
                way[1],
                way[2],
                shown.scale
            )
            .as_str(),
        )
    }
}
