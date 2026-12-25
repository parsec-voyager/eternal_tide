//! A map made of copies of itself flown in Godot (a tree whose branches end in trees): the node ErCopies draws the
//! engine's copies maps (eternal_return_engine::copies: what they're made of, and how a place in one is kept) as
//! triangles, and flies the engine's drone about them (drone::Drone: the core's physics and flight features), the same
//! calls for the fly script as the other maps' nodes (what it has alike with the solid fractals', ErMarch: the solid
//! module).
//!
//! Everything a pixel thick or more is drawn, nothing thinner, and nothing's built: a solid is an instance of a mesh,
//! its 16 numbers told from an eye, and the shader (copies.gdshaderinc) works its corners out from those for wherever
//! the camera is by the frame drawn. Which solids those are is picked on a thread of its own (copies/batch.rs), again
//! whenever the camera has gone a part of the way it may before something would be missing; a batch says nothing of
//! when it was picked, so a late one shows only as twigs a pixel or two thick not there yet. Of a batch only what the
//! view may see is drawn, and one's picked again when that has turned far (copies/view.rs).
//!
//! The drone's pose is float64 and the map's own unit follows its size, as the solid fractals' does (the engine's place
//! module): the world is scaled about the drone now and then, by a power of two, and no number grows however far it
//! flies. A batch keeps the exact place it was picked at, and is drawn where that is from the map's place as it is: a
//! loop, another piece holding the place or a pilot's world changes nothing drawn.
//!
//! The flight measures by the same pieces, exactly, and a click's ray meets what's drawn. Selection, the horizon, a
//! follower (the spectator view): the solid module's.
//!
//! tools/copies_map.py writes them (<name>.copies.json), and the add-on's exporter. The Sierpinski tetrahedron's and the
//! Cantor cubes' files from before 25 December 2026 (<name>.fractal.json) are read as such maps too (the engine's
//! copies/digits.rs): their kind has no solids, only copies on a lattice, and copies/cells.rs says how those are drawn.

mod batch;
mod cells;
mod mesh;
mod view;

use crate::drone::GodotDrone;
use crate::drone::{self, DRONE_HEIGHT, Drone, godot_axes, map_axes};
use crate::frames::given;
use crate::frames::view::{Lens, Turning, lens};
use crate::low_pass;
use crate::map::{Live, Selection, Sky, field, floats};
use crate::march_low::shader;
use crate::solid::{CLIP_CORNER, FINEST, flight, nearest};
use crate::sphere::passes::headset;
use crate::xr_region::drawn_part;
use batch::{Batch, Order, Picker};
use eternal_return_engine::chart::V3;
use eternal_return_engine::copies::digits::copies_map;
use eternal_return_engine::copies::{Ask, Flown, Place, Rules};
use eternal_return_engine::place::Wide;
use eternal_return_engine::surface::Surface;
use godot::classes::{INode3D, Node3D, RenderingServer, ShaderMaterial};
use godot::prelude::*;
use mesh::{LEVELS, Level, SHADERS, look_of, triangles};
use serde_json::Value;
use std::cell::OnceCell;
use std::sync::Arc;
use view::{Aim, BANDS, TURN, band_of};

/// The next batch is asked for once the camera has gone this share of how far the last one is good for: the rest is for
/// the time it takes
const MARGIN: f64 = 0.25;
/// A batch is picked for a view this many times as far as the camera's, which grows with the drone
const FARTHER: f64 = 1.25;
/// Past this many times as far as it's good for, a batch is another place's (a flight started over, a follower's pilot
/// found): the next is picked before anything's drawn
const ELSEWHERE: f64 = 64.0;
/// A pixel's angle (radians) with no view to ask
const PIXEL: f64 = 1.0e-3;

#[derive(GodotClass)]
#[class(base=Node3D)]
struct ErCopies {
    #[export(file = "*.json")]
    map_path: GString,
    name: String,
    /// The map as the flight measures it, its place in it, and that as text for a follower (made when it's asked for
    /// and the place has changed)
    flown: Option<Flown>,
    world_state: OnceCell<Value>,
    /// What's drawn, and where its map's origin is in this one's units as the place is now, and how many of them one of
    /// its units is (None: the place has changed since)
    batch: Option<Batch>,
    found: Option<(V3, f64)>,
    picker: Option<Picker>,
    levels: Vec<Level>,
    /// The pieces of each kind with a whole shape, and how many triangles one has (cells.rs)
    cells: Vec<(Level, usize)>,
    /// The levels' materials (mesh::Look): the cones', the disks', and that of what the eye may be inside of
    materials: Vec<Gd<ShaderMaterial>>,
    /// The view the host gave last (none: another camera draws the map too), the margin it needs (rad), how far an eye
    /// may be from where it was said to be (the world's units), and whether that was for the frame about to be drawn
    seen: Option<Lens>,
    turning: Turning,
    margin: f64,
    eyes_slack: f64,
    told: bool,
    /// A test's: the batch kept, whatever the drone and the view do
    kept: bool,
    /// The nearest point of the surface to the drone's camera (shown), and its distance: the height the scripts read
    /// (None right on it)
    closest: Option<(V3, f64)>,
    sky: Option<Sky>,
    /// Whether the map is selected, and the configs a click and letting go of it apply
    selected: Selection,
    live: Live,
    host_clip_start: Option<f64>,
    drone: Drone,
    following: bool,
    /// A test's: the drone held where it is
    frozen: bool,
    loops: i64,
    /// The time the batches took to pick (s), the last, the most and all of them; how many there were, and of those how
    /// many the frame had to wait for
    pick_time: [f64; 3],
    batches: u64,
    waited: u64,
    base: Base<Node3D>,
}

#[godot_api]
impl INode3D for ErCopies {
    fn init(base: Base<Node3D>) -> Self {
        ErCopies {
            map_path: GString::new(),
            name: String::new(),
            flown: None,
            world_state: OnceCell::new(),
            batch: None,
            found: None,
            picker: None,
            levels: Vec::new(),
            cells: Vec::new(),
            materials: Vec::new(),
            seen: None,
            turning: Turning::default(),
            margin: 0.0,
            eyes_slack: 0.0,
            told: false,
            kept: false,
            closest: None,
            sky: None,
            selected: Selection::new(&Value::Null),
            live: Live::none(),
            host_clip_start: None,
            drone: Drone::default(),
            following: false,
            frozen: false,
            loops: 0,
            pick_time: [0.0; 3],
            batches: 0,
            waited: 0,
            base,
        }
    }

    fn ready(&mut self) {
        if let Err(error) = self.load() {
            drone::refused(&mut self.base_mut(), "ErCopies", &error);
        }
    }

    /// After the frame's flight (the fly script's)
    fn process(&mut self, _delta: f64) {
        self.keep_in_range();
        self.pick();
        let shown = self.drone.shown();
        self.closest = self.flown.as_ref().and_then(|flown| nearest(flown, shown.position, self.finest()));
    }
}

impl crate::drone::Reloaded for ErCopies {
    fn is_loaded(&self) -> bool {
        self.flown.is_some()
    }

    fn map_name(&self) -> &str {
        &self.name
    }

    /// The drone where it was in the piece it's in, that piece as big beside it: a tree designed again (a branch moved,
    /// turned, made thicker) grows on round it, however far in it is. A piece is known by its copies' ids: without one
    /// of them the flight starts over.
    fn carried(&mut self, from: &Self, mut state: Value) -> Result<Value, String> {
        let (Some(flown), Some(was)) = (self.flown.as_ref(), from.flown.as_ref()) else {
            return Err("no map loaded".into());
        };
        let place = was.place().made_anew(&was.rules, &flown.rules, from.drone.pose.position)?;
        state["world"] = place.state(&flown.rules);
        // (picked as big as it's drawn, before it's shown)
        let scale = from.base().get_scale();
        self.base_mut().set_scale(scale);
        Ok(state)
    }
}

impl ErCopies {
    fn load(&mut self) -> Result<(), String> {
        let path = self.map_path.to_string();
        let text = String::from_utf8(crate::read_file(&path)?).map_err(|e| format!("{path}: {e}"))?;
        let mut data: Value = serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
        if data.get("kind").and_then(Value::as_str) == Some("fractal") {
            data = copies_map(&data).map_err(|e| format!("{path}: {e}"))?;
        }
        self.name = data.get("name").and_then(Value::as_str).unwrap_or("copies").to_string();
        let rules = Arc::new(Rules::from_settings(field(&data, "rules")?)?);
        // The center as decimal strings, exact to their last digit
        let center = field(&data, "center")?;
        let part = |k: usize| center.get(k).and_then(Value::as_str).ok_or("the center: three decimal strings");
        let unit = field(&data, "unit")?.as_f64().ok_or("the unit: not a number")?;
        let place = Place::new(&rules, [part(0)?, part(1)?, part(2)?], unit)?;
        let camera: V3 = floats(&data, "camera")?.try_into().map_err(|_| "the camera: not three numbers")?;
        (self.sky, self.selected, self.live) = flight(&data, "ErCopies");
        // The drone sized for how far the surface is: DRONE_HEIGHT of its meters (auto scale keeps it there)
        // (the piece it's in holding the place, however many down the start is: measured from home it'd be some rounds'
        // work, and past some hundred digits too many)
        let mut flown = Flown::new(rules.clone(), place);
        flown.hold(camera);
        let (_, far) = nearest(&flown, camera, 0.0).ok_or("the camera is on a branch's very side")?;
        if let Some(wall) = flown.inside(camera) {
            godot_warn!("ErCopies: {}: starts inside a branch, its wall {wall:.3e} map units off", self.name);
        }
        self.drone = Drone::new(self.live.flight.as_ref().ok(), camera, far / DRONE_HEIGHT);
        self.drone.set_host_clip_start(self.host_clip_start);
        self.flown = Some(flown);
        for name in SHADERS {
            // (which piece a pixel is of, for the panel's Outlines and Cavity: Shown::mark)
            let code = shader(&format!("res://{name}.gdshader"))?.get_code().to_string();
            let code = crate::numbered(&crate::material_code(&code), "INSTANCE_CUSTOM.w / 16777216.0");
            let mut material = ShaderMaterial::new_gd();
            material.set_shader(&crate::kept_shader(&code));
            // (what's drawn first: mesh.rs's Look)
            material.set_render_priority(self.materials.len() as i32 - SHADERS.len() as i32);
            self.materials.push(material);
        }
        // (one material's are drawn in the order their meshes were made: the biggest first, for the same reason)
        for level in (0..LEVELS).rev() {
            let level = Level::new(level, &self.materials[look_of(level) as usize]);
            self.base_mut().add_child(&level.node);
            self.levels.push(level);
        }
        self.levels.reverse();
        let alone = rules.kinds.iter().all(|kind| kind.solids.is_empty());
        for kind in cells::whole_kinds(&rules) {
            let Some(whole) = &rules.kinds[kind].whole else { continue };
            let (level, material) = cells::level(kind, whole, alone)?;
            self.base_mut().add_child(&level.node);
            self.cells.push((level, cells::triangles(whole.shape)));
            self.materials.push(material);
        }
        self.picker = Some(Picker::new(rules));
        // What's drawn is told where the camera is once every node has moved it, right before the frame is drawn
        let draw = self.base().callable("sync_view");
        RenderingServer::singleton().connect("frame_pre_draw", &draw);
        godot_print!("ErCopies: {} (a map unit {unit:e} of it, drone x{:.3e})", self.name, far / DRONE_HEIGHT);
        Ok(())
    }

    /// Whether anything of the map is solid, not the kinds drawn whole alone, which are dust (cells.rs)
    fn has_solids(&self) -> bool {
        self.flown.as_ref().is_some_and(|flown| flown.rules.kinds.iter().any(|kind| !kind.solids.is_empty()))
    }

    /// The flight measures as fine as the drone's shown
    fn finest(&self) -> f64 {
        FINEST * self.drone.view_scale()
    }

    /// Where a flight state's world is in another's (flight_between()), whichever pieces hold the two
    fn placing(&mut self, from: &Value, to: &Value, _seconds: f64) -> Option<drone::Placing> {
        let read = |state: &Value| self.read_world(state.get("world")?).ok();
        let (from, to) = (read(from)?, read(to)?);
        Some(to.finds(&self.flown.as_ref()?.rules, &from))
    }

    /// A pixel's angle (radians): the view's, or the headset's
    fn pixel(&self) -> f64 {
        let lens = || {
            let view = self.base().get_viewport()?;
            low_pass::lens(&view, &view.get_camera_3d()?, headset().map(|xr| xr.get_render_target_size()))
        };
        lens().map_or(PIXEL, |lens| 1.0 / lens.pixels)
    }

    /// How many radians across what's drawn is at the least: a pixel, or what the batch has
    fn thin(&self) -> f64 {
        let pixel = self.pixel();
        self.batch.as_ref().map_or(pixel, |batch| if batch.thin > batch.order.ask.thin { batch.thin } else { pixel })
    }

    /// Whether a click's ray meets what's drawn within far
    fn looks_at(&self, from: V3, way: V3, far: f64) -> bool {
        self.flown.as_ref().is_some_and(|flown| flown.meets(from, way, self.thin(), far).is_some())
    }

    fn unit(&self) -> Option<Wide> {
        self.flown.as_ref().map(|flown| flown.place().unit())
    }

    fn world(&self) -> Option<Value> {
        self.flown.as_ref().map(|flown| flown.place().state(&flown.rules))
    }

    fn read_world(&self, world: &Value) -> Result<Place, String> {
        Place::from_state(&self.flown.as_ref().ok_or("no map")?.rules, world)
    }

    fn taken_to(&mut self, place: Place) {
        if let Some(flown) = self.flown.as_mut() {
            *flown = Flown::new(flown.rules.clone(), place);
        }
        self.found = None;
    }

    fn scaled(&mut self, by: f64, pivot: V3, _offset: V3) {
        if let Some(flown) = self.flown.as_mut() {
            flown.rescale(by, pivot);
        }
        self.found = None;
    }

    /// Where the batch's eye is, and its unit, in map units as they are now
    fn batch_at(&mut self) -> Option<(V3, f64)> {
        let (flown, batch) = (self.flown.as_ref()?, self.batch.as_ref()?);
        let ask = &batch.order.ask;
        let (origin, by) = *self.found.get_or_insert_with(|| flown.place().finds(&flown.rules, &ask.place));
        Some(([0, 1, 2].map(|k| origin[k] + by * ask.eye[k]), by * batch.order.size))
    }

    /// The batch that's done taken to be drawn, and the next asked for when it's due
    fn pick(&mut self) {
        if self.kept {
            return;
        }
        match self.picker.as_mut().and_then(Picker::finished) {
            Some(Ok(batch)) => self.take(batch),
            Some(Err(error)) => godot_error!("ErCopies: {error}"),
            None => (),
        }
        let drawn = self.base().get_global_transform().basis.col_a().length() as f64;
        let (eye, reach, start) = (self.drone.shown().position, self.drone.shown_clip().1, self.drone.shown_clip().0);
        let (size, pixel) = (1.0 / drawn, self.pixel());
        if !(size > 0.0 && size.is_finite() && reach > 0.0 && reach.is_finite()) {
            return;
        }
        // (one for a view that this isn't has more drawn than there's to see)
        let aside = self.seen.is_some() && self.turned().is_none_or(|turned| turned > TURN);
        // (how far the camera has gone, of what the batch is good for: past all of it for another view)
        let gone = self.batch_at().zip(self.batch.as_ref()).map_or(f64::INFINITY, |((from, unit), batch)| {
            let by = unit / batch.order.size;
            let far = [0, 1, 2].map(|k| eye[k] - from[k]).iter().map(|x| x * x).sum::<f64>().sqrt();
            let ask = &batch.order.ask;
            // (one picked for a much finer view has more than it needs: as a flight begins, the lens isn't set yet)
            let (nearer, other) = (ask.reach * by < reach, ask.thin > 1.01 * pixel || ask.thin < 0.9 * pixel);
            (far / (by * batch.slack)).max(if nearer || other || aside { 1.0 } else { 0.0 })
        });
        let elsewhere = !(gone < ELSEWHERE);
        if gone < MARGIN || (!elsewhere && self.picker.as_ref().is_none_or(|picker| picker.busy)) {
            return;
        }
        // (the eyes as far again from the camera as they are, for a head that goes on moving)
        let aim = self.seen.as_ref().map(|seen| Aim::new(seen, 2.0 * size * self.eyes_off(seen)));
        let Some(flown) = self.flown.as_mut() else { return };
        // (the piece the drone's in by now holds the place: bookkeeping)
        if flown.hold(eye) {
            self.found = None;
        }
        let ask = Ask { place: flown.place().clone(), eye, reach: FARTHER * reach, thin: pixel, least: start };
        let order = Order { ask, size, near: CLIP_CORNER * start, aim };
        if elsewhere {
            let batch = Batch::new(&flown.rules, order);
            self.waited += 1;
            self.take(batch);
        } else if let Some(picker) = self.picker.as_mut() {
            picker.ask(order);
        }
    }

    fn take(&mut self, mut batch: Batch) {
        for (level, instances) in self.levels.iter_mut().zip(&mut batch.instances) {
            level.set(std::mem::take(instances));
        }
        for ((level, _), instances) in self.cells.iter_mut().zip(&mut batch.cells) {
            level.set(std::mem::take(instances));
        }
        self.pick_time = [batch.took, self.pick_time[1].max(batch.took), self.pick_time[2] + batch.took];
        self.batches += 1;
        self.batch = Some(batch);
        self.found = None;
    }

    /// How many triangles were drawn last
    fn triangles(&self) -> usize {
        let solids = self.levels.iter().enumerate().map(|(level, held)| triangles(level) * held.drawn);
        solids.chain(self.cells.iter().map(|(held, each)| each * held.drawn)).sum()
    }

    /// How far the view's eyes may be from the drone's camera (the world's units)
    fn eyes_off(&self, seen: &Lens) -> f64 {
        let camera = self.base().get_global_transform().origin;
        let camera = [camera.x, camera.y, camera.z].map(f64::from);
        let off = (0..3).map(|k| (seen.eye[k] - camera[k]).powi(2)).sum::<f64>().sqrt();
        off + seen.apart + self.eyes_slack
    }

    /// How far the view has turned from the one the batch was picked for (rad); None: there's no view, or was none, or
    /// the eyes have gone too far from that one's to tell by it
    fn turned(&mut self) -> Option<f64> {
        let (seen, (from, unit)) = (self.seen?, self.batch_at()?);
        let (order, eye) = (&self.batch.as_ref()?.order, self.drone.shown().position);
        let aim = order.aim.as_ref()?;
        let gone = [0, 1, 2].map(|k| (eye[k] - from[k]).powi(2)).iter().sum::<f64>().sqrt();
        let drawn = self.base().get_global_transform().basis.col_a().length() as f64;
        let near = gone + self.eyes_off(&seen) / drawn <= aim.off * unit / order.size;
        near.then(|| aim.turned(&seen))
    }

    /// The frame about to be drawn: the shaders told where the camera is by now
    fn draw(&mut self) {
        let Some((from, unit)) = self.batch_at() else { return };
        let transform = self.base().get_global_transform();
        let drawn = transform.basis.col_a().length() as f64;
        let eye = self.drone.shown().position;
        let gone = godot_axes([0, 1, 2].map(|k| (eye[k] - from[k]) / unit));
        let (reach, thin) = (self.drone.shown_clip().1 / unit, self.thin());
        for material in &mut self.materials {
            let mut set = |name: &str, value: Variant| material.set_shader_parameter(name, &value);
            set("drawn_from", transform.origin.to_variant());
            set("drawn_unit", ((unit * drawn) as f32).to_variant());
            set("gone", gone.to_variant());
            set("reach", (reach as f32).to_variant());
            set("thin", (thin as f32).to_variant());
        }
        // (a frame whose view the host hasn't said is drawn whole)
        let told = std::mem::take(&mut self.told);
        let turned = self.turned().filter(|_| told);
        let band = turned.map_or(BANDS - 1, |turned| band_of(turned + self.margin));
        for level in self.levels.iter_mut().chain(self.cells.iter_mut().map(|(level, _)| level)) {
            level.show(band);
        }
    }
}

// (and the flight #[func]s every map class has alike: drone::flight_funcs!)
crate::drone::flight_funcs!(ErCopies);
// (and those of a fractal that's one solid surface: solid::solid_funcs!)
crate::solid::solid_funcs!(ErCopies, "copies", flown);

#[godot_api]
impl ErCopies {
    /// Right before a frame is drawn (the rendering server's frame_pre_draw), once every node has moved the view's
    /// camera
    #[func]
    fn sync_view(&mut self) {
        self.draw();
    }

    /// The eyes this frame's picture is drawn from (each one's transform in the world and its projection), for the
    /// solids outside their view to be left out of what's drawn (copies/view.rs); `slack`, how far an eye may be from
    /// where it's said to be (the world's units). Called last in a frame's processing, for a frame it isn't everything's
    /// drawn. No eyes: everything is too (another camera draws this world too).
    #[func]
    fn frames_look(&mut self, eyes: Array<Transform3D>, lenses: Array<Projection>, slack: f64) {
        self.seen = lens(&given(&eyes, &lenses));
        self.margin = self.turning.margin(self.seen.as_ref());
        (self.eyes_slack, self.told) = (slack, true);
    }

    /// A test's: whether what's drawn is all there is for where the camera is, no batch under way or due
    #[func]
    fn settled(&self) -> bool {
        self.batch.is_some() && self.picker.as_ref().is_some_and(|picker| !picker.busy)
    }

    /// A test's: the part of a headset's eye the last frame was drawn in, across and down, of so many pixels
    #[func]
    fn drawn_part(&self, pixels: Vector2) -> Vector2 {
        let [across, down] = drawn_part(pixels);
        Vector2::new(across as f32, down as f32)
    }

    /// A test's: what's drawn picked again at the next tick, for just where the camera is
    #[func]
    fn pick_again(&mut self) {
        self.batch = None;
    }

    /// A test's: the batch drawn now kept till it's told otherwise, wherever the camera goes
    #[func]
    fn keep_picked(&mut self, keep: bool) {
        self.kept = keep;
    }

    /// Whether anything of the map can have the panel's Outlines and Cavity: what's solid, not the kinds drawn whole
    /// (NO_LINES in copies_cells.gdshaderinc)
    #[func]
    fn has_lines(&self) -> bool {
        self.has_solids()
    }

    /// How many times the world has been scaled down to the drone, by the loops' factor (up: under 0)
    #[func]
    fn loops(&self) -> i64 {
        self.loops
    }

    /// A test's: the solids there are to draw, and the triangles of those that were; how many batches were picked and
    /// how many of them the frame waited for (a flight's first alone); the time picking took (ms), on average and at
    /// the most; and which piece holds the place, so many up from the home piece and so many down from there
    #[func]
    fn drawn(&self) -> VarDictionary {
        let mut out = VarDictionary::new();
        out.set("solids", self.batch.as_ref().map_or(0, |batch| batch.solids as i64));
        out.set("cells", self.cells.iter().map(|(held, _)| held.count() as i64).sum::<i64>());
        out.set("triangles", self.triangles() as i64);
        out.set("batches", self.batches as i64);
        out.set("waited", self.waited as i64);
        out.set("mean", 1.0e3 * self.pick_time[2] / self.batches.max(1) as f64);
        out.set("most", 1.0e3 * self.pick_time[1]);
        let (up, down) = self.flown.as_ref().map_or((0, 0), |flown| flown.place().piece().steps());
        out.set("up", up as i64);
        out.set("down", down as i64);
        out
    }

    /// A test's: the way from the drone to where it was in another state of this map's flight (Godot's axes, map units
    /// here), however many pieces up or down that is (0: no such state)
    #[func]
    fn way_to(&self, state: GString) -> Vector3 {
        let there = || -> Result<Vector3, String> {
            let flown = self.flown.as_ref().ok_or("no map")?;
            let state = crate::drone::read_state(&state.to_string(), "copies", &self.name)?;
            let place = self.read_world(field(&state, "world")?)?;
            let mut drone = Drone::default();
            drone.follow(field(&state, "drone")?)?;
            let at = drone.pose.position;
            let (origin, by) = flown.place().finds(&flown.rules, &place);
            Ok(godot_axes([0, 1, 2].map(|k| origin[k] + by * at[k] - self.drone.pose.position[k])))
        };
        there().unwrap_or_else(|error| {
            godot_error!("ErCopies: {error}");
            Vector3::ZERO
        })
    }

    /// A test's: what the shaders draw (their "show"): 0 the map, 1 zeros, 2 how far each pixel's place is
    #[func]
    fn set_show(&mut self, what: i32) {
        for material in &mut self.materials {
            material.set_shader_parameter("show", &what.to_variant());
        }
    }

    /// A test's: how far the drawn world's ray from a place, told from the camera's, along each way (Godot's axes) goes
    /// till it meets what's drawn, by the engine's search; -1: it meets nothing
    #[func]
    fn meets(&self, from: Vector3, ways: PackedVector3Array, _pixels: PackedFloat64Array) -> PackedFloat64Array {
        let Some(flown) = self.flown.as_ref() else { return PackedFloat64Array::new() };
        let (size, eye) = (self.drone.view_scale(), self.drone.shown().position);
        let from = map_axes(from);
        let from = [0, 1, 2].map(|k| eye[k] + size * from[k]);
        let far = ways.as_slice().iter().map(|way| {
            let way = map_axes(*way);
            let length = way.iter().map(|x| x * x).sum::<f64>().sqrt();
            let far = flown.seen(from, way.map(|x| x / length), self.thin(), self.drone.shown_clip().1);
            far.map_or(-1.0, |far| far / size)
        });
        PackedFloat64Array::from(far.collect::<Vec<f64>>().as_slice())
    }

    /// A test's: how near the surface the engine has the drawn world's point far along each way from a place, told from
    /// the camera's, in drawn units
    #[func]
    fn clears(&self, from: Vector3, ways: PackedVector3Array, far: PackedFloat64Array) -> PackedFloat64Array {
        let Some(flown) = self.flown.as_ref() else { return PackedFloat64Array::new() };
        let (size, eye) = (self.drone.view_scale(), self.drone.shown().position);
        let from = map_axes(from);
        let clear = ways.as_slice().iter().zip(far.as_slice()).map(|(way, &far)| {
            let way = map_axes(*way);
            let length = way.iter().map(|x| x * x).sum::<f64>().sqrt();
            flown.step([0, 1, 2].map(|k| eye[k] + size * (from[k] + way[k] * far / length)), 0.0) / size
        });
        PackedFloat64Array::from(clear.collect::<Vec<f64>>().as_slice())
    }

    #[func]
    fn stats(&self) -> GString {
        let mean = if self.batches > 0 { self.pick_time[2] / self.batches as f64 } else { 0.0 };
        let cells = self.cells.iter().map(|(held, _)| held.count()).sum::<usize>();
        let (solids, pieces) = self.batch.as_ref().map_or((0, 0), |batch| (batch.solids, batch.pieces));
        let drawn = self.triangles();
        let (up, down) = self.flown.as_ref().map_or((0, 0), |flown| flown.place().piece().steps());
        GString::from(
            format!(
                "1e{:.1} down, {up} pieces up and {down} down from home, {} loops, distance {:.3e}, drone x{:.3e}, \
                 {solids} solids and {cells} cells of {pieces} pieces, {drawn} triangles, pick {:.0} us (mean {:.0}, most {:.0}; {} of \
                 {} waited for)",
                self.depth(),
                self.loops,
                self.height(),
                self.drone.pose.scale,
                1.0e6 * self.pick_time[0],
                1.0e6 * mean,
                1.0e6 * self.pick_time[1],
                self.waited,
                self.batches,
            )
            .as_str(),
        )
    }
}
