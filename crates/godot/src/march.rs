//! A solid fractal flown in Godot: the node ErMarch draws the Mandelbulb or the Menger sponge by marching each pixel's ray
//! through it on the GPU (march_bulb.gdshaderinc, march_folds.gdshaderinc: no mesh, nothing built, no files) and flies the
//! engine's drone about it (drone::Drone: the core's physics and flight features), the same calls for the fly script as
//! the other maps' nodes. What it is, how deep it goes and what it was written from: the engine's march module.
//!
//! A map point p is at center + unit p in the fractal, kept exactly (the engine's Place). The drone's pose is float64
//! and auto scale keeps its size in step with how far the surface is, so a dive zooms in; whenever the drone's scale
//! leaves LOW..HIGH the world is scaled by LOOP about the drone, its pose and the place together, so the numbers stay
//! near 1 however deep it flies, and nothing in view moves.
//!
//! Each frame, right before it's drawn, the engine works out the fractal about the drone's camera (View::new(): some
//! 10 to 100 microseconds to 60 decades down) in the drawn world's units, and the shader marches by it. The next frame's
//! flight measures by the same View: what auto scale, tidal lock and the horizon go by is the surface drawn.
//!
//! What a pixel costs is the same at any depth, and too much for every pixel of a big screen: the map's "resolution"
//! (or a run's --resolution=<share>) has the fractal drawn at a share of the view's pixels across and down, in a picture
//! of its own that's laid over the view (march_low.rs), on a headset as on a screen.
//!
//! The fractal is selected as a surface map's is (map::Selection): a click whose ray meets it selects it, one at the sky
//! lets go of it; let go, nothing is measured and the drone flies free at its size, through it too.
//!
//! A follower (the spectator view) takes a pilot's place, pose and selection each frame (flight_state(), follow()).
//!
//! Off unless asked for: no map in the list is one. tools/march_map.py writes them (<name>.march.json).

use crate::drone::GodotDrone;
use crate::drone::{self, DRONE_HEIGHT, Drone, godot_axes, map_axes, overrides};
use crate::map::{Live, Selection, Sky, configs, field, floats, ray_meets};
use crate::march_low::{Low, shader};
use crate::sphere::passes::headset;
use crate::xr_region::drawn_part;
use dashu::integer::IBig;
use eternal_return_core::features::{Surroundings, Target};
use eternal_return_engine::chart::V3;
use eternal_return_engine::mandelbrot::shifted;
use eternal_return_engine::march::{Kind, Place, SHELLS, View, Wide, bulb, folds};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{INode3D, MeshInstance3D, Node3D, QuadMesh, RenderingServer, ShaderMaterial, SubViewport};
use godot::prelude::*;
use serde_json::Value;
use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::time::Instant;

/// The drone's scale is kept between LOW and HIGH map units a meter by scaling the world LOOP times or 1 / LOOP times
/// about the drone
const LOW: f64 = 1.0 / LOOP;
const HIGH: f64 = LOOP;
const LOOP: f64 = 256.0;
/// A drone this many of its own meters from the map's origin has the origin moved to it (a flight let go of the
/// fractal: its floats' digits)
const AWAY: f64 = 1.0e6;
/// How far the lens clip reaches over its clip start (its corners' distance, about): the drone is kept that far from the
/// surface, so the near plane never cuts it
const CLIP_CORNER: f64 = 2.3;
/// The flight measures the surface down to this share of the drone's meter: under a pixel at the clip start
const FINEST: f64 = 1.0e-4;
/// Within this share of how far off the surface was at a move's start, the move has met it (stop at surface)
const MET: f64 = 1.0e-3;
/// The most steps a move is marched in
const MARCH_STEPS: usize = 64;
/// The colors (sRGB) a map without its own has: lapis, turquoise, saffron, rose
const PALETTE: [[f64; 3]; 4] = [[0.16, 0.28, 0.66], [0.20, 0.71, 0.70], [0.95, 0.70, 0.22], [0.86, 0.36, 0.45]];

/// The fractal as last worked out: about the map point eye, a view unit size map units
struct Seen {
    view: View,
    eye: V3,
    size: f64,
}

impl Seen {
    /// The surface nearest the map point p and how far it is (map units); None inside the fractal
    fn nearest(&self, p: V3) -> Option<(V3, f64)> {
        let (far, way) = self.view.measure([0, 1, 2].map(|k| (p[k] - self.eye[k]) / self.size), FINEST)?;
        Some(([0, 1, 2].map(|k| p[k] + self.size * far * way[k]), self.size * far))
    }

    /// How far a straight line may go from the map point p without meeting the fractal (map units)
    fn clear(&self, p: V3) -> f64 {
        self.size * self.view.step([0, 1, 2].map(|k| (p[k] - self.eye[k]) / self.size), FINEST)
    }
}

/// What the drone flies through (the core's Surroundings): the fractal as last drawn, and whether it's selected
struct Around<'a> {
    seen: &'a Seen,
    /// How near the surface the drone may come (map units)
    keep: f64,
    selected: bool,
}

impl Surroundings for Around<'_> {
    /// The fractal measured from p: the nearest point of its surface, which everything measures to (zoom scales about it
    /// too). Inside it, where a drone that let go of it may have flown, nothing: the drone flies free till it's out.
    fn measure(&mut self, p: V3) -> Option<Target> {
        if !self.selected {
            return None;
        }
        let nearest = self.seen.nearest(p)?.0;
        Some(Target {
            origin: nearest,
            nearest: Some(nearest),
            surface_only: true,
            rotation: [1.0, 0.0, 0.0, 0.0],
            selection: 1,
        })
    }

    /// Whether the move from a to b meets the surface: how far along it from each end, marched by what's clear of it
    fn crossing(&mut self, a: V3, b: V3) -> Option<(f64, f64)> {
        let by = [0, 1, 2].map(|k| b[k] - a[k]);
        let length = by.iter().map(|x| x * x).sum::<f64>().sqrt();
        let first = self.seen.clear(a);
        if !(length > 0.0) || length < first {
            return None;
        }
        let mut along = first;
        for _ in 0..MARCH_STEPS {
            if along >= length {
                return None;
            }
            let clear = self.seen.clear([0, 1, 2].map(|k| a[k] + by[k] * along / length));
            if clear <= MET * first {
                return Some((along, length - along));
            }
            along += clear;
        }
        (along < length).then_some((along, length - along))
    }

    /// The drone no nearer than keep to the surface while it's selected
    fn floor(&mut self, p: V3) -> Option<(V3, f64)> {
        if !self.selected {
            return None;
        }
        Some((self.seen.nearest(p)?.0, self.keep))
    }
}

/// The place as a follower takes it (flight_state()'s world)
fn world_of(place: &Place) -> Value {
    serde_json::json!({
        "center": place.center.each_ref().map(|c| format!("{c:x}")), "bits": place.bits,
        "unit": drone::exact(place.unit.value), "exponent": place.unit.exponent,
    })
}

fn place_of(world: &Value) -> Result<Place, String> {
    let part = |k: usize| -> Result<IBig, String> {
        let text = world.get("center").and_then(|c| c.get(k)).and_then(Value::as_str);
        let text = text.ok_or("the center: not three numbers")?;
        IBig::from_str_radix(text, 16).map_err(|_| format!("the center: {text} isn't a number"))
    };
    let whole = |key: &str| world.get(key).and_then(Value::as_i64).ok_or_else(|| format!("{key}: not a whole number"));
    let (bits, exponent, value) = (whole("bits")?, whole("exponent")?, drone::float(world, "unit")?);
    if !(0.5..1.0).contains(&value) || !(0..1 << 24).contains(&bits) {
        return Err(format!("a unit {value} 2^{exponent}, {bits} bits"));
    }
    Ok(Place { center: [part(0)?, part(1)?, part(2)?], bits, unit: Wide { value, exponent } })
}

/// Rows of numbers as a shader's vec4s
fn vectors(rows: impl Iterator<Item = [f64; 4]>) -> Variant {
    let rows: Vec<Vector4> = rows.map(|r| Vector4::new(r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32)).collect();
    PackedVector4Array::from(rows.as_slice()).to_variant()
}

/// A quad for a shader that puts it over the whole view, behind whatever else is see-through
fn over_view(name: &str, material: &mut Gd<ShaderMaterial>) -> Gd<MeshInstance3D> {
    material.set_render_priority(-128);
    let mut quad = QuadMesh::new_gd();
    quad.set_size(Vector2::new(2.0, 2.0));
    let mut drawn = MeshInstance3D::new_alloc();
    drawn.set_name(name);
    drawn.set_mesh(&quad);
    drawn.set_material_override(&*material);
    drawn.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    // (never culled: it's over the view wherever the node is)
    drawn.set_custom_aabb(Aabb::new(Vector3::splat(-1.0e15), Vector3::splat(2.0e15)));
    drawn
}

#[derive(GodotClass)]
#[class(base=Node3D)]
struct ErMarch {
    #[export(file = "*.json")]
    map_path: GString,
    name: String,
    kind: Kind,
    /// Where the map is in the fractal, and its text for a follower (made when it's asked for and the place has changed)
    place: Option<Place>,
    world_state: OnceCell<Value>,
    seen: Option<Seen>,
    /// Whether the last frame was drawn (a run without a screen draws none, and works the fractal out in its tick)
    drawn: bool,
    /// The nearest point of the surface to the drone's camera (shown), and its distance: the height the scripts read
    /// (None inside the fractal)
    closest: Option<(V3, f64)>,
    material: Option<Gd<ShaderMaterial>>,
    sky: Option<Sky>,
    /// The share of the view's pixels drawn, across and down; and once it's under 1, the picture drawn at it and the
    /// material that lays it over the view
    resolution: f64,
    low: Option<(Low, Gd<ShaderMaterial>)>,
    /// Followed this frame to take another node's place (carried()): the smaller picture is drawn before it's shown, or
    /// its first frame there would have every pixel of the view marched
    brought: bool,
    /// Whether the fractal is selected, and the configs a click and letting go of it apply
    selected: Selection,
    live: Live,
    host_clip_start: Option<f64>,
    drone: Drone,
    following: bool,
    /// A test's: the drone held where it is
    frozen: bool,
    loops: i64,
    /// The time the views took to work out (s): the last, the most and all of them
    view_time: [f64; 3],
    views: u64,
    base: Base<Node3D>,
}

#[godot_api]
impl INode3D for ErMarch {
    fn init(base: Base<Node3D>) -> Self {
        ErMarch {
            map_path: GString::new(),
            name: String::new(),
            kind: Kind::Folds,
            place: None,
            world_state: OnceCell::new(),
            seen: None,
            drawn: false,
            closest: None,
            material: None,
            sky: None,
            resolution: 1.0,
            low: None,
            brought: false,
            selected: Selection::new(&Value::Null),
            live: Live::none(),
            host_clip_start: None,
            drone: Drone::default(),
            following: false,
            frozen: false,
            loops: 0,
            view_time: [0.0; 3],
            views: 0,
            base,
        }
    }

    fn ready(&mut self) {
        if let Err(error) = self.load() {
            godot_error!("ErMarch: {error}");
        }
    }

    /// After the frame's flight (the fly script's)
    fn process(&mut self, _delta: f64) {
        self.keep_in_range();
        if !std::mem::take(&mut self.drawn) {
            self.look();
        }
        let shown = self.drone.shown();
        self.closest = self.seen.as_ref().and_then(|seen| seen.nearest(shown.position));
    }
}

impl drone::Reloaded for ErMarch {
    fn is_loaded(&self) -> bool {
        self.place.is_some()
    }

    fn map_name(&self) -> &str {
        &self.name
    }

    /// (the drone's place is told in the fractal's own numbers: in another fractal they're another place's)
    fn carried(&mut self, from: &Self, state: Value) -> Result<Value, String> {
        if self.kind != from.kind {
            return Err("another fractal".into());
        }
        // (drawn as big, before it's shown: look() works the fractal out in the drawn world's units)
        let scale = from.base().get_scale();
        self.base_mut().set_scale(scale);
        self.brought = true;
        Ok(state)
    }
}

impl ErMarch {
    fn load(&mut self) -> Result<(), String> {
        let path = self.map_path.to_string();
        let text = String::from_utf8(crate::read_file(&path)?).map_err(|e| format!("{path}: {e}"))?;
        let data: Value = serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
        self.name = data.get("name").and_then(Value::as_str).unwrap_or("march").to_string();
        let fractal = field(&data, "fractal")?.as_str().unwrap_or("");
        self.kind = Kind::named(fractal).ok_or_else(|| format!("a fractal {fractal:?}"))?;
        // The center as decimal strings, exact to their last digit
        let center = field(&data, "center")?;
        let part = |k: usize| center.get(k).and_then(Value::as_str).ok_or("the center: three decimal strings");
        let unit = field(&data, "unit")?.as_f64().ok_or("the unit: not a number")?;
        let place = Place::new([part(0)?, part(1)?, part(2)?], unit)?;
        let camera: V3 = floats(&data, "camera")?.try_into().map_err(|_| "the camera: not three numbers")?;
        self.sky = data.get("sky").and_then(crate::map::sky);
        self.resolution = data.get("resolution").and_then(Value::as_f64).unwrap_or(1.0);
        for argument in crate::user_args() {
            if let Some(share) = argument.strip_prefix("--resolution=").and_then(|x| x.parse::<f64>().ok()) {
                self.resolution = share;
            }
        }
        // (selected, as its flight was exported)
        self.selected = Selection::new(&data);
        let scene = data.get("scene").filter(|s| s.is_object()).cloned();
        self.live =
            Live::new(scene, data.get("rig").cloned().unwrap_or(Value::Null), configs(data.get("configs")), true);
        if let Err(problem) = &self.live.flight {
            godot_warn!("ErMarch: no drone to fly ({problem}): free flight only");
        }
        // The drone sized for how far the surface is: DRONE_HEIGHT of its meters (auto scale keeps it there)
        let first = Seen { view: View::new(self.kind, &place, camera, 1.0, 1.0e6), eye: camera, size: 1.0 };
        let (_, far) = first.nearest(camera).ok_or("the camera is inside the fractal")?;
        self.drone = Drone::new(self.live.flight.as_ref().ok(), camera, far / DRONE_HEIGHT);
        self.drone.set_host_clip_start(self.host_clip_start);
        (self.place, self.seen) = (Some(place), Some(first));
        let mut material = ShaderMaterial::new_gd();
        material.set_shader(&shader(&format!("res://{}.gdshader", self.shaders()))?);
        let own = data.get("palette").and_then(Value::as_array);
        let colors = (0..4).map(|k| {
            let color = own.and_then(|colors| colors.get(k)).map(|c| [0, 1, 2].map(|i| c[i].as_f64().unwrap_or(0.0)));
            let [r, g, b] = color.unwrap_or(PALETTE[k]).map(|x| x as f32);
            let linear = Color::from_rgb(r, g, b).srgb_to_linear();
            [linear.r as f64, linear.g as f64, linear.b as f64, 1.0]
        });
        material.set_shader_parameter("palette", &vectors(colors));
        let drawn = over_view("march", &mut material);
        self.base_mut().add_child(&drawn);
        self.material = Some(material);
        // The fractal worked out once every node has moved the view's camera, right before the frame is drawn
        let draw = self.base().callable("sync_view");
        RenderingServer::singleton().connect("frame_pre_draw", &draw);
        godot_print!(
            "ErMarch: {} ({fractal}, a map unit {unit:e} of it, drone x{:.3e})",
            self.name,
            far / DRONE_HEIGHT
        );
        Ok(())
    }

    /// The drone's scale kept between LOW and HIGH and the drone near the map's origin: the world scaled by a power of
    /// two about the drone, which lands on the origin, its pose, the place and the fractal as last worked out together. A
    /// follower's world is its pilot's alone.
    fn keep_in_range(&mut self) {
        let Some(place) = self.place.as_mut().filter(|_| !self.following) else { return };
        let (p, scale) = (self.drone.pose.position, self.drone.pose.scale);
        let by = if scale < LOW {
            LOOP
        } else if scale > HIGH {
            1.0 / LOOP
        } else if p.iter().any(|x| x.abs() > AWAY * scale) {
            1.0
        } else {
            return;
        };
        let offset = p.map(|x| -by * x);
        self.drone.rescale(by, offset);
        place.scale(by, p);
        self.world_state = OnceCell::new();
        if let Some(seen) = self.seen.as_mut() {
            seen.eye = [0, 1, 2].map(|k| by * seen.eye[k] + offset[k]);
            seen.size *= by;
        }
        self.loops += by.log(LOOP).round() as i64;
    }

    /// The fractal worked out about the drone's camera as it is now, in the drawn world's units (the node's own scale, a
    /// headset's too)
    fn look(&mut self) {
        let drawn = self.base().get_global_transform().basis.col_a().length() as f64;
        self.look_drawn(drawn);
    }

    /// look(), a map unit drawn so big
    fn look_drawn(&mut self, drawn: f64) {
        let Some(place) = self.place.as_ref() else { return };
        let began = Instant::now();
        let (size, reach) = (1.0 / drawn, self.drone.shown_clip().1 * drawn);
        if !(size > 0.0 && size.is_finite() && reach > 0.0 && reach.is_finite()) {
            return;
        }
        let eye = self.drone.shown().position;
        self.seen = Some(Seen { view: View::new(self.kind, place, eye, size, reach), eye, size });
        let spent = began.elapsed().as_secs_f64();
        self.view_time = [spent, self.view_time[1].max(spent), self.view_time[2] + spent];
        self.views += 1;
    }

    /// The fractal's shaders: this one marches over the view, the one of its name with _low into a smaller picture
    fn shaders(&self) -> &'static str {
        match self.kind {
            Kind::Bulb => "march_bulb",
            Kind::Folds => "march_folds",
        }
    }

    /// The smaller picture and what lays it over the view, made when they're first asked for
    fn make_low(&mut self) -> Result<(), String> {
        let mut low = Low::new(&shader(&format!("res://{}_low.gdshader", self.shaders()))?);
        if let Some(material) = self.material.as_ref() {
            low.material.set_shader_parameter("palette", &material.get_shader_parameter("palette"));
        }
        self.base_mut().add_child(low.viewport());
        let mut picture = ShaderMaterial::new_gd();
        picture.set_shader(&shader("res://march_picture.gdshader")?);
        if let Some(drawn) = low.viewport().get_texture() {
            picture.set_shader_parameter("picture", &drawn.to_variant());
        }
        let laid = over_view("picture", &mut picture);
        self.base_mut().add_child(&laid);
        self.low = Some((low, picture));
        Ok(())
    }

    /// The smaller picture aimed for the frame about to be drawn, or not drawn, with every pixel of the view's asked for
    /// or the map hidden (and not about to be shown)
    fn aim_low(&mut self, about: Vector3) {
        let brought = std::mem::take(&mut self.brought);
        let wanted = self.resolution < 1.0 && (brought || self.base().is_visible_in_tree());
        if wanted
            && self.low.is_none()
            && let Err(error) = self.make_low()
        {
            godot_error!("ErMarch: {error}");
            self.resolution = 1.0;
            return;
        }
        let view = self.base().get_viewport();
        let (Some((low, picture)), Some(material)) = (self.low.as_mut(), self.material.as_mut()) else { return };
        match view.filter(|_| wanted) {
            Some(view) => {
                picture.set_shader_parameter("drawn_from", &about.to_variant());
                low.aim(&view, about, self.resolution, &mut [material, picture]);
            }
            None => low.stop(&mut [material, picture]),
        }
    }

    /// The frame about to be drawn: the fractal worked out for it and handed to the shaders
    fn draw(&mut self) {
        self.look();
        self.drawn = true;
        let from = self.base().get_global_transform().origin;
        self.aim_low(from);
        let reach = self.drone.shown_clip().1;
        let (Some(seen), Some(material)) = (self.seen.as_ref(), self.material.as_mut()) else { return };
        let mut low = self.low.as_mut().map(|(low, _)| &mut low.material);
        let mut set = |name: &str, value: Variant| {
            material.set_shader_parameter(name, &value);
            if let Some(low) = low.as_mut() {
                low.set_shader_parameter(name, &value);
            }
        };
        set("drawn_from", from.to_variant());
        set("reach", ((reach / seen.size) as f32).to_variant());
        match &seen.view {
            View::Folds(view) => {
                let view = view.drawn();
                let rows = view.shells.iter().flat_map(|s| {
                    [0, 1, 2].map(|k| [s.scale * s.turn[k][0], s.scale * s.turn[k][1], s.scale * s.turn[k][2], s.at[k]])
                });
                set("rows", vectors(rows));
                let shells = view.shells.iter().map(|s| [1.0 / s.scale, s.level as f64, s.mirrors.len() as f64, 0.0]);
                set("shells", vectors(shells));
                let mut mirrors = vec![[0.0; 4]; SHELLS * folds::MOST_MIRRORS];
                for (k, s) in view.shells.iter().enumerate() {
                    for (slot, (n, away)) in mirrors[k * folds::MOST_MIRRORS..].iter_mut().zip(&s.mirrors) {
                        *slot = [n[0], n[1], n[2], *away];
                    }
                }
                set("mirrors", vectors(mirrors.into_iter()));
                let [x, y, z] = view.cells.at.map(|x| x as f32);
                set("cells", Vector4::new(x, y, z, view.cells.scale as f32).to_variant());
                let first = view.shells[0].level;
                let cut = view.cells.cut.iter().map(|cut| cut.unwrap_or(first) as f32);
                set("cut_by", cut.collect::<PackedFloat32Array>().to_variant());
            }
            View::Bulb(view) => {
                set("rows", vectors(view.shells.iter().flat_map(|s| s.turn.map(|r| [r[0], r[1], r[2], 0.0]))));
                set("shells", vectors(view.shells.iter().map(|s| [s.start as f64, s.stretch, s.tone, 0.0])));
                let mut orbit: Vec<[f64; 4]> = Vec::with_capacity(4 * bulb::MOST_KEPT);
                for s in &view.orbit {
                    orbit.push([s.z[0], s.z[1], s.z[2], s.rho]);
                    orbit.push([s.q[1][0], s.q[1][1], s.q[2][0], s.q[2][1]]);
                    orbit.push([s.u[0][0], s.u[0][1], s.u[1][0], s.u[1][1]]);
                    orbit.push([s.u[2][0], s.u[2][1], s.u[3][0], s.u[3][1]]);
                }
                orbit.resize(4 * bulb::MOST_KEPT, [0.0; 4]);
                set("orbit", vectors(orbit.into_iter()));
                set("orbit_length", (view.orbit.len() as i32).to_variant());
                let [x, y, z] = view.at.map(|x| x as f32);
                set("at_camera", Vector3::new(x, y, z).to_variant());
                set("unit", (view.unit as f32).to_variant());
                set("from_first", (view.skipped == 0).to_variant());
            }
        }
    }

    /// A frame of dt: Select Nearest's selection, then the drone flown by the raw axes and the keyboard's overrides
    /// (Drone::frame()) about the fractal
    fn fly_frame(&mut self, axes: &[f64], keys: &BTreeMap<String, f64>, dt: f64) {
        self.selected.nearest(&mut self.live);
        let (Ok(flight), Some(seen)) = (self.live.flight.as_ref(), self.seen.as_ref()) else { return };
        let keep = self.drone.features.clip_start * CLIP_CORNER;
        let mut around = Around { seen, keep, selected: self.selected.on };
        self.drone.frame(flight, &flight.features, axes, &|name: &str| keys.get(name).copied(), dt, &mut around);
    }

    /// Where a flight state's world is in another's (flight_between()): a map point p is at center + unit p in each
    fn placing(&mut self, from: &Value, to: &Value, _seconds: f64) -> Option<drone::Placing> {
        let read = |state: &Value| place_of(state.get("world")?).ok();
        let (from, to) = (read(from)?, read(to)?);
        let bits = from.bits.max(to.bits);
        let offset = std::array::from_fn(|k| {
            let [a, b] = [&from, &to].map(|place| shifted(&place.center[k], bits - place.bits));
            to.unit.under(&(a - b), bits)
        });
        Some((offset, to.unit.share(from.unit) / to.unit.value))
    }

    /// follow(), its errors as text
    fn follow_state(&mut self, text: &str) -> Result<(), String> {
        let state = drone::read_state(text, "march", &self.name)?;
        let world = state.get("world").filter(|w| w.is_object()).ok_or("no world")?;
        // (a state is taken whole or not at all; the place read only when it's another, at the pilot's loops)
        let place = if self.world_state.get() != Some(world) {
            Some(place_of(world).map_err(|e| format!("a world unread: {e}"))?)
        } else {
            None
        };
        self.drone.follow(state.get("drone").ok_or("no drone")?)?;
        if let Some(place) = place {
            self.world_state = OnceCell::from(world_of(&place));
            self.place = Some(place);
            // (what was last worked out is of the world before the pilot's loop, whose units were others)
            self.look_drawn(1.0 / self.drone.view_scale());
        }
        self.following = true;
        self.selected.follow(&mut self.live, &state);
        Ok(())
    }

    /// How far down the drone is: the decades its meter is under the fractal's own unit
    fn depth(&self) -> f64 {
        let unit = self.place.as_ref().map_or(0.0, |place| place.unit.log2());
        -(unit + self.drone.pose.scale.log2()) * std::f64::consts::LOG10_2
    }
}

// (and the flight #[func]s every map class has alike: drone::flight_funcs!)
crate::drone::flight_funcs!(ErMarch);

#[godot_api]
impl ErMarch {
    /// The drone flown for dt by the controller's raw axes and the keyboard's overrides (ErSurfaceMap.fly_controls());
    /// a follower's never (follow())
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

    /// The flight as drawn now, for a follower (the spectator view): one line of JSON (drone::flight_state()), its world
    /// the map's place in the fractal (world_of(): exact, written out only when it changes)
    #[func]
    fn flight_state(&self) -> GString {
        let Some(place) = self.place.as_ref() else { return GString::new() };
        let world = self.world_state.get_or_init(|| world_of(place)).clone();
        let selected = self.selected.state(&self.name);
        GString::from(crate::drone::flight_state("march", &self.name, &self.drone, world, selected).as_str())
    }

    /// Right before a frame is drawn (the rendering server's frame_pre_draw), once every node has moved the view's camera
    #[func]
    fn sync_view(&mut self) {
        self.draw();
    }

    /// A test's: the drone held where it is (true), so every frame draws the same view
    #[func]
    fn set_frozen(&mut self, on: bool) {
        self.frozen = on;
    }

    /// A test's: what the shaders draw (their "show"): 0 the fractal, 1 how many steps each ray took, 2 how far it went; and
    /// of a smaller picture laid over the view, 3 how far its rays are from the view's own, 4 its eyes' places
    #[func]
    fn set_show(&mut self, what: i32) {
        let low = self.low.as_mut().map(|(low, picture)| [&mut low.material, picture]);
        for material in self.material.iter_mut().chain(low.into_iter().flatten()) {
            material.set_shader_parameter("show", &what.to_variant());
        }
    }

    /// The share of the view's pixels drawn, across and down
    #[func]
    fn resolution(&self) -> f64 {
        self.resolution
    }

    /// A test's: the share of the view's pixels drawn from the next frame on
    #[func]
    fn set_resolution(&mut self, share: f64) {
        self.resolution = share;
    }

    /// A test's: the viewport of the smaller picture (null while there's none)
    #[func]
    fn low_view(&self) -> Option<Gd<SubViewport>> {
        self.low.as_ref().map(|(low, _)| low.viewport().clone())
    }

    /// A test's: the pixels the fractal is worked out in for each eye: the smaller picture's as it was last drawn, or with
    /// none the part of the view's a headset's system has it drawn in (size: all of the view's)
    #[func]
    fn drawn_pixels(&self, size: Vector2i) -> Vector2i {
        match self.low.as_ref().filter(|_| self.resolution < 1.0) {
            Some((low, _)) => low.each(),
            None if headset().is_some() => {
                let [across, down] = drawn_part(size.to_vector2());
                Vector2i::new((size.x as f64 * across).round() as i32, (size.y as f64 * down).round() as i32)
            }
            None => size,
        }
    }

    /// A test's: the ways that places in an eye of the smaller picture (-1 to 1 across and up) look, and last the eye's own
    /// place, from the drone's camera's (Low::ways())
    #[func]
    fn low_ways(&self, eye: i64, at: PackedVector2Array) -> PackedVector3Array {
        let low = self.low.as_ref().zip(usize::try_from(eye).ok());
        low.map_or_else(PackedVector3Array::new, |((low, _), eye)| low.ways(eye, at.as_slice()))
    }

    /// A test's: how far the drawn world's ray from a place, told from the camera's, along each way (Godot's axes) goes
    /// till it meets the fractal by the engine's own marching, a pixel there being so many radians; -1: it meets nothing
    #[func]
    fn meets(&self, from: Vector3, ways: PackedVector3Array, pixels: PackedFloat64Array) -> PackedFloat64Array {
        let Some(seen) = self.seen.as_ref() else { return PackedFloat64Array::new() };
        let from = map_axes(from);
        let reach = self.drone.shown_clip().1 / seen.size;
        let far = ways.as_slice().iter().zip(pixels.as_slice()).map(|(way, &pixel)| {
            let way = map_axes(*way);
            let length = way.iter().map(|x| x * x).sum::<f64>().sqrt();
            seen.view.meets(from, way.map(|x| x / length), pixel, reach).unwrap_or(-1.0)
        });
        PackedFloat64Array::from(far.collect::<Vec<f64>>().as_slice())
    }

    /// A test's: how near the fractal the engine has the drawn world's point far along each way from a place, told from
    /// the camera's (what a ray there may step), in drawn units
    #[func]
    fn clears(&self, from: Vector3, ways: PackedVector3Array, far: PackedFloat64Array) -> PackedFloat64Array {
        let Some(seen) = self.seen.as_ref() else { return PackedFloat64Array::new() };
        let from = map_axes(from);
        let clear = ways.as_slice().iter().zip(far.as_slice()).map(|(way, &far)| {
            let way = map_axes(*way);
            let length = way.iter().map(|x| x * x).sum::<f64>().sqrt();
            seen.view.step([0, 1, 2].map(|k| from[k] + way[k] * far / length), FINEST)
        });
        PackedFloat64Array::from(clear.collect::<Vec<f64>>().as_slice())
    }

    /// The click pressed (the add-on's click()): the fractal selected if the view points at it (its ray meets it within
    /// the clip end), its scaling config applied again; at the sky, nothing selected. A follower's selection is its
    /// pilot's: nothing.
    #[func]
    fn select_center(&mut self) {
        let (Ok(flight), Some(seen)) = (self.live.flight.as_ref(), self.seen.as_ref()) else { return };
        if self.following {
            return;
        }
        let (from, way) = (self.drone.shown().position, self.drone.view(Some(flight)));
        let hit = ray_meets(from, way, self.drone.features.clip_end, |p| Some(seen.clear(p)));
        self.selected.click(&mut self.live, hit);
    }

    /// The click let go (the add-on's click(), released): with Auto Deselect, the fractal let go and the scene's default
    /// config applied; a follower's, nothing
    #[func]
    fn click_released(&mut self) {
        if !self.following {
            self.selected.release(&mut self.live);
        }
    }

    /// The selected object's name: the map's while the fractal is selected, else ""
    #[func]
    fn selected_name(&self) -> GString {
        GString::from(self.selected.name(&self.name).unwrap_or_default())
    }

    /// How far the camera is from the surface (map units); inside the fractal, where nothing's told, a drone's height (the
    /// scripts fly no drone at 0)
    #[func]
    fn height(&self) -> f64 {
        self.closest.map_or(DRONE_HEIGHT * self.drone.shown().scale, |c| c.1)
    }

    /// The way up from the camera (Godot's axes): away from the nearest point of the surface; inside the fractal, the
    /// camera's own
    #[func]
    fn up(&self) -> Vector3 {
        let Some((point, d)) = self.closest.filter(|c| c.1 > 0.0) else {
            return self.drone.camera_basis(self.live.flight.as_ref().ok()).col_b();
        };
        let c = self.drone.shown().position;
        godot_axes([0, 1, 2].map(|k| (c[k] - point[k]) / d))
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

    /// What the HUD's horizon is level with (Godot's axes; zero while hidden): the nearest point of the surface, else
    /// with the fractal let go the drone's gravity
    #[func]
    fn horizon_down(&self) -> Vector3 {
        self.horizon_down_from(Vector3::ZERO)
    }

    /// The horizon's down from the camera moved by eyes (map units, Godot's axes: the headset's eyes off the drone's
    /// camera)
    #[func]
    fn horizon_down_from(&self, eyes: Vector3) -> Vector3 {
        let (Ok(flight), Some(seen)) = (self.live.flight.as_ref(), self.seen.as_ref()) else { return Vector3::ZERO };
        let e = map_axes(eyes);
        let c = self.drone.shown().position;
        // (searched for only where the horizon is shown and level with it)
        let level = flight.features.horizon && flight.features.horizon_mesh;
        let target = self.selected.on.then(|| {
            let nearest = level.then(|| seen.nearest([0, 1, 2].map(|k| c[k] + e[k]))).flatten().map(|n| n.0);
            (nearest.unwrap_or(c), nearest)
        });
        self.drone.horizon_down(flight, &flight.features, target, e).map_or(Vector3::ZERO, godot_axes)
    }

    /// The scene's sky (main.gd's sky and fog: crate::sky_dictionary()); empty without one
    #[func]
    fn sky(&self) -> VarDictionary {
        self.sky.as_ref().map(crate::sky_dictionary).unwrap_or_default()
    }

    /// How far you see at the drone's size (map units), 0 without the scene's fog
    #[func]
    fn fog_distance(&self) -> f64 {
        let fog = self.sky.as_ref().and_then(|s| s.fog.as_ref());
        fog.map_or(0.0, |f| self.drone.fog_distance(f.distance))
    }

    #[func]
    fn readouts(&self) -> GString {
        GString::from(self.live.flight.as_ref().map(|f| self.drone.readouts(f)).unwrap_or_default().as_str())
    }

    #[func]
    fn stats(&self) -> GString {
        let bits = self.place.as_ref().map_or(0, |place| place.bits);
        let mean = if self.views > 0 { self.view_time[2] / self.views as f64 } else { 0.0 };
        GString::from(
            format!(
                "1e{:.1} down, {bits} bits, resolution {:.2}, {} loops, distance {:.3e}, drone x{:.3e}, view {:.0} us (mean \
                 {:.0}, most {:.0})",
                self.depth(),
                self.resolution,
                self.loops,
                self.height(),
                self.drone.pose.scale,
                1.0e6 * self.view_time[0],
                1.0e6 * mean,
                1.0e6 * self.view_time[1],
            )
            .as_str(),
        )
    }

    /// A test's: the decades the drone's meter is under the fractal's own unit (zoom()'s, for a dive's log)
    #[func]
    fn zoom(&self) -> f64 {
        -self.depth()
    }

    #[func]
    fn trace(&self) -> GString {
        let c = self.drone.shown().position;
        GString::from(
            format!(
                "camera ({:.6e}, {:.6e}, {:.6e}) x{:.4e}, {} loops, 1e{:.2} down",
                c[0],
                c[1],
                c[2],
                self.drone.pose.scale,
                self.loops,
                self.depth()
            )
            .as_str(),
        )
    }
}
