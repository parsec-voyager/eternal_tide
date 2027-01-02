//! A solid fractal flown in Godot: the node ErMarch draws the Mandelbulb, the Menger sponge or a list of steps (the
//! Mandelbox) by marching each pixel's ray through it on the GPU (march_bulb.gdshaderinc, march_folds.gdshaderinc, or
//! one written from the list as the map loads: no mesh, nothing built, no files) and flies the engine's drone about it
//! (drone::Drone: the core's physics and flight features), the same calls for the fly script as the other maps' nodes.
//! What it is, how deep it goes and what it was written from: the engine's march module.
//!
//! A map point p is at center + unit p in the fractal, kept exactly (the engine's Place). The drone's pose is float64
//! and auto scale keeps its size in step with how far the surface is, so a dive zooms in; whenever the drone's scale has
//! left the loops' range (the engine's place module) the world is scaled about the drone, its pose and the place
//! together, so the numbers stay near 1 however deep it flies, and nothing in view moves.
//!
//! Each frame, right before it's drawn, the engine works out the fractal about the drone's camera (View::new(): some
//! 10 to 100 microseconds to 60 decades down, a list's up to a few milliseconds) in the drawn world's units, and the
//! shader marches by it. The next frame's flight measures by the same View: what auto scale, tidal lock and the horizon
//! go by is the surface drawn. The Mandelbox's has two sorts of steps along a ray, and a ray of the view tried both ways
//! each frame, some 70 microseconds, says which it takes (the engine's march::arcs::Tried).
//!
//! What a pixel costs is the same at any depth, and too much for every pixel of a big screen: the map's "resolution"
//! (or a run's --resolution=<share>) has the fractal drawn at a share of the view's pixels across and down, in a picture
//! of its own that's laid over the view (march_low.rs), on a headset as on a screen. In a headset the share is what the
//! headset can keep up with (march_share.rs), felt for as the map opens, unless the map's "auto_resolution" is off or the
//! share is a run's.
//!
//! The fractal is selected as a surface map's is (map::Selection): a click whose ray meets it selects it, one at the sky
//! lets go of it; let go, nothing is measured and the drone flies free at its size, through it too.
//!
//! A follower (the spectator view) takes a pilot's place, pose and selection each frame (flight_state(), follow()).
//!
//! Off unless asked for: no map in the list is one. tools/march_map.py writes them (<name>.march.json).

use crate::drone::GodotDrone;
use crate::drone::{self, DRONE_HEIGHT, Drone, map_axes};
use crate::map::{Live, Selection, Sky, field, floats};
use crate::march_land::{Ground, Rings};
use crate::march_low::{self, Low, Shaders, Smooth};
use crate::march_share::{Share, Told};
use crate::solid::{FINEST, flight, pixel};
use crate::sphere::passes::{headset, headset_refresh};
use crate::xr_region::drawn_part;
use eternal_tide_engine::chart::V3;
use eternal_tide_engine::mandelbrot::shifted;
use eternal_tide_engine::march::arcs::{SHORT, Tried};
use eternal_tide_engine::march::land::Land;
use eternal_tide_engine::march::land::point::Knobs;
use eternal_tide_engine::march::shader::{Pass, Sort};
use eternal_tide_engine::march::steps::{self, Formula};
use eternal_tide_engine::march::waves::{self, Waves};
use eternal_tide_engine::march::{Kind, SHELLS, Seen, View, buds, bulb, cubes, file, folds, koch, shader};
use eternal_tide_engine::place::{Place, Wide};
use eternal_tide_engine::surface::Surface;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::image::Format;
use godot::classes::{
    INode3D, Image, ImageTexture, Marshalls, MeshInstance3D, Node3D, QuadMesh, RenderingServer, Shader, ShaderMaterial,
    SubViewport, Viewport,
};
use godot::prelude::*;
use serde_json::Value;
use std::cell::OnceCell;
use std::sync::Arc;
use std::time::Instant;

/// The colors (sRGB) a map without its own has: lapis, turquoise, saffron, rose
const PALETTE: [[f64; 3]; 4] = [[0.16, 0.28, 0.66], [0.20, 0.71, 0.70], [0.95, 0.70, 0.22], [0.86, 0.36, 0.45]];

/// The fractal a map file is of: by its name (a Mandelbox with its "scale", and the "inner" radius of its ball fold), or
/// for any other name by its "steps", each a list of its name and numbers, and "within", how far from its middle it goes
fn kind_of(name: &str, data: &Value) -> Result<Kind, String> {
    if let Some(kind) = Kind::named(name) {
        return Ok(kind);
    }
    let number = |key: &str| data.get(key).and_then(Value::as_f64);
    if name == "mandelbox" {
        let (scale, inner) = (number("scale").unwrap_or(2.0), number("inner").unwrap_or(0.5));
        if !((steps::SLOWEST..100.0).contains(&scale.abs()) && inner > 0.0 && inner < 1.0) {
            return Err(format!("a Mandelbox of scale {scale}, inner radius {inner}"));
        }
        return Ok(Kind::Steps(Arc::new(Formula::mandelbox(scale, inner))));
    }
    if name == "gyroid" {
        let (ratio, wall) = (number("ratio").unwrap_or(6.0), number("wall").unwrap_or(1.15));
        let (soft, within) = (number("soft").unwrap_or(0.5), number("within").unwrap_or(6.0));
        return Ok(Kind::Waves(Arc::new(Waves::new(ratio as i64, wall, soft, within)?)));
    }
    if name == "land" {
        return Ok(Kind::Land(Arc::new(land_of(data)?)));
    }
    Ok(Kind::Steps(Arc::new(file::formula_of(name, data)?)))
}

/// A land as a map file has it: its "island", the heights of its grid's points over the sea (in 1/256 of the distance between
/// two, a row at a time) and how near each is to a river's line (-127) or a ridge's (127), 16 and 8 bits each in base64;
/// "cut", how steep its gullies' sides are where it slopes by 1; "hold", how much of its slope a bench of rock keeps; and
/// "seed"
fn land_of(data: &Value) -> Result<Land, String> {
    let bytes = |key: &str| {
        let told = data.get("island").and_then(|island| island.get(key)).and_then(Value::as_str);
        let told = told.ok_or_else(|| format!("a land without its island's {key:?}"))?;
        Ok::<_, String>(Marshalls::singleton().base64_to_raw(told).to_vec())
    };
    let (high, lines) = (bytes("high")?, bytes("lines")?);
    let high: Vec<i32> = high.chunks_exact(2).map(|x| i16::from_le_bytes([x[0], x[1]]) as i32).collect();
    let lines: Vec<i8> = lines.iter().map(|x| *x as i8).collect();
    let share = |key: &str, one: f64, or: f64| {
        let share = data.get(key).and_then(Value::as_f64).unwrap_or(or);
        if (0.0..=1.0).contains(&share) { Ok((share * one).round() as i32) } else { Err(format!("{key} {share}")) }
    };
    let seed = data.get("seed").map_or(Some(1), |seed| seed.as_u64().and_then(|seed| u32::try_from(seed).ok()));
    let seed = seed.ok_or("a land's \"seed\" that's no whole number from 0 to 4294967295")?;
    Land::new(&high, &lines, Knobs { cut: share("cut", 1024.0, 0.35)?, hold: share("hold", 4096.0, 0.95)?, seed })
}

/// Rows of numbers as a shader's vec4s
fn vectors(rows: impl Iterator<Item = [f64; 4]>) -> Variant {
    let rows: Vec<Vector4> = rows.map(|r| Vector4::new(r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32)).collect();
    PackedVector4Array::from(rows.as_slice()).to_variant()
}

/// What a tube's states' cells hold, as march_cubes.gdshaderinc has it: a row a state, a byte a cell
fn cells_picture() -> Result<Gd<ImageTexture>, String> {
    let rules = cubes::Rules::hilbert();
    let bytes: Vec<u8> = rules
        .cells
        .iter()
        .flatten()
        .map(|cell| cell.map_or(Ok(0), |state| u8::try_from(state + 1)))
        .collect::<Result<_, _>>()
        .map_err(|e| format!("too many states: {e}"))?;
    let (across, down) = (rules.cells[0].len() as i32, rules.cells.len() as i32);
    let image = Image::create_from_data(across, down, false, Format::R8, &PackedByteArray::from(bytes.as_slice()));
    ImageTexture::create_from_image(&image.ok_or("the tube's cells: no picture")?)
        .ok_or("the tube's cells: no texture".into())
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

/// The smaller picture holding what the panel's Cavity and Outlines go by as well, and laid over the view as a solid
/// thing they find it by, or neither (march_lined.gdshaderinc)
fn fit_lines(low: &mut Low, picture: &mut Gd<ShaderMaterial>, lined: bool) -> Result<(), String> {
    let laid = if lined { "solid" } else { "picture" };
    let smooth = if low.corners().is_some() { "_smooth" } else { "" };
    picture.set_shader(&march_low::shader(&format!("res://march_{laid}{smooth}.gdshader"))?);
    low.hold_alpha(lined);
    for drawing in &mut low.drawings {
        for material in drawing.colored() {
            material.set_shader_parameter("lined", &lined.to_variant());
        }
    }
    Ok(())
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
    /// How far the surface is from the drone's camera (shown), the height the scripts read, and the way to its nearest
    /// point (None inside the fractal)
    closest: Option<(f64, V3)>,
    material: Option<Gd<ShaderMaterial>>,
    sky: Option<Sky>,
    /// The share of the view's pixels drawn, across and down; and once there's one (pictured()), the picture drawn at it
    /// and the material that lays it over the view
    resolution: f64,
    /// In a headset the share follows what it can keep up with (the map's "auto_resolution"): as it stands, and when the
    /// last frame was drawn by it (None: at the map's own share still)
    auto_resolution: bool,
    auto: Option<(Share, Instant)>,
    low: Option<(Low, Gd<ShaderMaterial>)>,
    /// The one before it and what lays that over the view, shown till this one has been drawn (set_smoothed())
    before: Option<(Low, Gd<ShaderMaterial>, Gd<Node>)>,
    /// The panel's Cavity or Outlines is on (lines.gd): they go by the way each pixel's surface faces, which only the
    /// picture it's drawn into first can hold
    lined: bool,
    /// The panel's Smooth Edges is on: its picture's are smoothed (march_corners.gdshaderinc)
    smoothed: bool,
    /// That picture couldn't be made: it's marched over the view itself
    unpictured: bool,
    /// Followed this frame to take another node's place (carried()): the smaller picture is drawn before it's shown, or
    /// its first frame there would have every pixel of the view marched
    brought: bool,
    /// Which of its two sorts of steps a list's rays take (try_ray()), or a test's: whether by arcs
    tried: Tried,
    held: Option<bool>,
    /// A land's points on the graphics chip
    ground: Option<Ground>,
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
            auto_resolution: true,
            auto: None,
            low: None,
            before: None,
            lined: false,
            smoothed: false,
            unpictured: false,
            brought: false,
            tried: Tried::default(),
            held: None,
            ground: None,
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
            drone::refused(&mut self.base_mut(), "ErMarch", &error);
        }
    }

    /// After the frame's flight (the fly script's)
    fn process(&mut self, _delta: f64) {
        self.keep_in_range();
        if !std::mem::take(&mut self.drawn) {
            self.look();
        }
        self.measure_shown();
    }
}

impl crate::drone::Reloaded for ErMarch {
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
        self.auto = from.auto.clone().filter(|_| self.auto_resolution);
        self.tried = from.tried.clone();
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
        self.kind = kind_of(fractal, &data)?;
        // The center as decimal strings, exact to their last digit
        let center = field(&data, "center")?;
        let part = |k: usize| center.get(k).and_then(Value::as_str).ok_or("the center: three decimal strings");
        let unit = field(&data, "unit")?.as_f64().ok_or("the unit: not a number")?;
        let place = Place::new([part(0)?, part(1)?, part(2)?], unit)?;
        let camera: V3 = floats(&data, "camera")?.try_into().map_err(|_| "the camera: not three numbers")?;
        self.resolution = data.get("resolution").and_then(Value::as_f64).unwrap_or(1.0);
        self.auto_resolution = data.get("auto_resolution").and_then(Value::as_bool).unwrap_or(true);
        for argument in crate::user_args() {
            if let Some(share) = argument.strip_prefix("--resolution=").and_then(|x| x.parse::<f64>().ok()) {
                self.set_resolution(share);
            }
        }
        (self.sky, self.selected, self.live) = flight(&data, "ErMarch");
        // The drone sized for how far the surface is: DRONE_HEIGHT of its meters (auto scale keeps it there)
        let first = Seen::new(&self.kind, &place, camera, 1.0, 1.0e6);
        let (far, _) = first.measure(camera, FINEST).ok_or("the camera is inside the fractal")?;
        self.drone = Drone::new(self.live.flight.as_ref().ok(), camera, far / DRONE_HEIGHT);
        self.drone.set_host_clip_start(self.host_clip_start);
        (self.place, self.seen) = (Some(place), Some(first));
        let mut material = ShaderMaterial::new_gd();
        material.set_shader(&self.shader(Pass::Main, Sort::Either)?);
        let own = data.get("palette").and_then(Value::as_array);
        let colors = (0..4).map(|k| {
            let color = own.and_then(|colors| colors.get(k)).map(|c| [0, 1, 2].map(|i| c[i].as_f64().unwrap_or(0.0)));
            let [r, g, b] = color.unwrap_or(PALETTE[k]).map(|x| x as f32);
            let linear = Color::from_rgb(r, g, b).srgb_to_linear();
            [linear.r as f64, linear.g as f64, linear.b as f64, 1.0]
        });
        material.set_shader_parameter("palette", &vectors(colors));
        if self.kind == Kind::Cubes {
            material.set_shader_parameter("cells", &cells_picture()?.to_variant());
        }
        if let Kind::Land(land) = &self.kind {
            self.ground = Ground::new(land)?;
        }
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
        self.seen = Some(Seen::new(&self.kind, place, eye, size, reach));
        let spent = began.elapsed().as_secs_f64();
        self.view_time = [spent, self.view_time[1].max(spent), self.view_time[2] + spent];
        self.views += 1;
    }

    /// The fractal's shader that marches over the view, into a smaller picture or for that one's first pass: a list of
    /// steps' own is written out of it, for one sort of steps along a ray or both
    fn shader(&self, pass: Pass, sort: Sort) -> Result<Gd<Shader>, String> {
        let name = match &self.kind {
            Kind::Bulb => "march_bulb",
            Kind::Folds => "march_folds",
            Kind::Buds => "march_buds",
            Kind::Waves(_) => "march_waves",
            Kind::Cubes => "march_cubes",
            Kind::Koch => "march_koch",
            Kind::Land(_) => "march_land",
            Kind::Steps(formula) => {
                let mut shader = Shader::new_gd();
                shader.set_code(&shader::write(formula, pass, sort));
                return Ok(shader);
            }
        };
        let of = match pass {
            Pass::Main => "",
            Pass::Low => "_low",
            Pass::First => "_first",
        };
        march_low::shader(&format!("res://{name}{of}.gdshader"))
    }

    /// What the shaders are called that can smooth its picture's edges: the sponge's and the bulb's. (Not a list of steps':
    /// the Mandelbox is the heaviest of them, and rough down to the pixel)
    fn smoother(&self) -> Option<&'static str> {
        match self.kind {
            Kind::Bulb => Some("march_bulb"),
            Kind::Folds => Some("march_folds"),
            _ => None,
        }
    }

    /// The smaller picture and what lays it over the view, made when they're first asked for
    fn make_low(&mut self) -> Result<(), String> {
        // (a drawing for each sort of steps there is, by balls first: by())
        let sorts = if self.sorted() { &[Sort::Balls, Sort::Arcs][..] } else { &[Sort::Balls] };
        let shaders = sorts.iter().map(|&sort| {
            let (picture, first) = (self.shader(Pass::Low, sort)?, self.shader(Pass::First, sort)?);
            let Some(name) = self.smoother().filter(|_| self.smoothed) else {
                return Ok(Shaders { picture, first, smooth: None });
            };
            let of = |pass: &str| march_low::shader(&format!("res://{name}_{pass}.gdshader"));
            Ok(Shaders {
                picture: of("lit")?,
                first,
                smooth: Some(Smooth { far: of("far")?, corners: of("corners")? }),
            })
        });
        let mut low = Low::new(&shaders.collect::<Result<Vec<_>, String>>()?);
        if let Some(material) = self.material.as_ref() {
            // (and what a tube's cells hold, which its first pass goes by too)
            let given = ["palette", "cells"].map(|name| (name, material.get_shader_parameter(name)));
            for drawing in low.drawings.iter_mut().flat_map(|drawing| drawing.all()) {
                for (name, value) in given.iter().filter(|(_, value)| !value.is_nil()) {
                    drawing.set_shader_parameter(*name, value);
                }
            }
        }
        self.base_mut().add_child(low.root());
        // (in a headset the GPU's time tells how big the picture may be: share())
        if let Some(view) = self.base().get_viewport().filter(|_| headset().is_some()) {
            for view in [view.get_viewport_rid()].into_iter().chain(low.viewports()) {
                RenderingServer::singleton().viewport_set_measure_render_time(view, true);
            }
        }
        let mut picture = ShaderMaterial::new_gd();
        fit_lines(&mut low, &mut picture, self.lined())?;
        for (name, viewport) in [("picture", Some(low.viewport())), ("corners", low.corners())] {
            if let Some(drawn) = viewport.and_then(|viewport| viewport.get_texture()) {
                picture.set_shader_parameter(name, &drawn.to_variant());
            }
        }
        let laid = over_view("picture", &mut picture);
        self.base_mut().add_child(&laid);
        self.low = Some((low, picture));
        Ok(())
    }

    /// Whether the fractal is drawn into a picture first, not marched over the view itself: only that has a first pass
    /// before it, which spares it a third to a half of its time. Not in a headset held at full resolution, where the head
    /// turns a hair between the two, and a picture as fine as the view would be blurred by as much.
    fn pictured(&self) -> bool {
        !self.unpictured && (self.auto_resolution || self.resolution < 1.0 || headset().is_none())
    }

    /// The share of the pixels a view is drawn in to draw the frame about to be drawn at, and the most it can come to
    fn share(&mut self, view: &Gd<Viewport>) -> (f64, f64) {
        let headset = headset().filter(|_| self.auto_resolution);
        let (Some(xr), Some((low, _))) = (headset, self.low.as_ref()) else {
            return (self.resolution, self.resolution);
        };
        let views = [view.get_viewport_rid()].into_iter().chain(low.viewports());
        let time = |view| RenderingServer::singleton().viewport_get_measured_render_time_gpu(view);
        let now = Instant::now();
        let first = if low.opens() { Share::new } else { Share::of };
        let (share, last) = self.auto.get_or_insert_with(|| (first(self.resolution), now));
        let [across, down] = drawn_part(xr.get_render_target_size());
        if low.on() {
            share.frame(Told {
                after: (now - *last).as_secs_f64(),
                refresh: 1.0 / headset_refresh(),
                part: across.min(down),
                busy: 1.0e-3 * views.map(time).sum::<f64>(),
            });
        }
        *last = now;
        (share.now(), 1.0)
    }

    /// Whether the panel's Cavity or Outlines is drawn on this fractal: on the sponge and the bulb, not on a list of steps
    /// (the user's pick from pictures, 23 December 2026). The Mandelbox is rough down to the pixel: close to it they were
    /// grain, and the picture shook 44% more as the view turned. So is the land of pyramids.
    fn lined(&self) -> bool {
        self.lined && !matches!(self.kind, Kind::Steps(_) | Kind::Koch | Kind::Land(_))
    }

    /// The smaller picture aimed for the frame about to be drawn, or not drawn, with every pixel of the view's asked for
    /// or the map hidden (and not about to be shown)
    fn aim_low(&mut self, about: Vector3) {
        let brought = std::mem::take(&mut self.brought);
        let wanted = self.pictured() && (brought || self.base().is_visible_in_tree());
        if wanted
            && self.low.is_none()
            && let Err(error) = self.make_low()
        {
            godot_error!("ErMarch: {error}");
            self.unpictured = true;
            self.let_go(true);
            return;
        }
        if !wanted || self.low.as_ref().is_some_and(|(low, _)| low.on()) {
            self.let_go(!wanted);
        }
        let view = self.base().get_viewport().filter(|_| wanted);
        let (share, most) = view.as_ref().map_or((1.0, 1.0), |view| self.share(view));
        let by = self.by();
        let (Some((low, picture)), Some(material)) = (self.low.as_mut(), self.material.as_mut()) else { return };
        match view {
            Some(view) => {
                picture.set_shader_parameter("drawn_from", &about.to_variant());
                low.aim(&view, about, [share, most], by, material, picture);
                // (the last one to tell the view's own rays to stand aside)
                if let Some((before, picture, _)) = self.before.as_mut() {
                    picture.set_shader_parameter("drawn_from", &about.to_variant());
                    before.aim(&view, about, [share, most], by, material, picture);
                }
            }
            None => low.stop(&mut [material, picture]),
        }
    }

    /// The smaller picture before this one let go of, if there's one still (bare: with nothing in its stead, so that the
    /// view is marched)
    fn let_go(&mut self, bare: bool) {
        let Some((mut low, mut picture, laid)) = self.before.take() else { return };
        if bare {
            low.stop(&mut self.material.iter_mut().chain([&mut picture]).collect::<Vec<_>>());
        }
        for mut node in [low.root().clone().upcast(), laid] {
            self.base_mut().remove_child(&node);
            node.queue_free();
        }
    }

    /// Whether its rays have two sorts of steps: a list's that folds at a box and a ball
    fn sorted(&self) -> bool {
        matches!(&self.kind, Kind::Steps(formula) if formula.cube.is_some())
    }

    /// The smaller picture's drawing (make_low()) that the frame is drawn by: 0 by balls, 1 by arcs
    fn by(&self) -> usize {
        (self.sorted() && self.held.unwrap_or(self.tried.arcs())) as usize
    }

    /// A ray of the view about to be drawn tried by both sorts of steps, to tell which of them the picture's take
    fn try_ray(&mut self) {
        let Some(seen) = self.seen.as_ref().filter(|seen| matches!(seen.view, View::Steps(_))) else { return };
        let Some(view) = self.base().get_viewport() else { return };
        let Some(camera) = view.get_camera_3d() else { return };
        let [x, y] = self.tried.place().map(|x| x as f32);
        let way = map_axes(camera.project_ray_normal(view.get_visible_rect().size * Vector2::new(x, y)));
        let (pixel, reach) = (pixel(&self.base()) / self.resolution(), self.drone.shown_clip().1 / seen.size);
        self.tried.frame(&seen.view, way, pixel, reach);
    }

    /// The frame about to be drawn: the fractal worked out for it and handed to the shaders
    fn draw(&mut self) {
        self.look();
        self.try_ray();
        self.drawn = true;
        let from = self.base().get_global_transform().origin;
        self.aim_low(from);
        let reach = self.drone.shown_clip().1;
        let by = self.by();
        let pixel = pixel(&self.base()) / self.resolution();
        let (Some(seen), Some(material)) = (self.seen.as_ref(), self.material.as_mut()) else { return };
        let lows = self.low.iter_mut().map(|(low, _)| low).chain(self.before.iter_mut().map(|(low, ..)| low));
        let mut low: Vec<_> = lows.flat_map(|low| low.drawings[by].all()).collect();
        let mut set = |name: &str, value: Variant| {
            material.set_shader_parameter(name, &value);
            for low in &mut low {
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
                let ends = view.shells.iter().flat_map(|s| [s.cells.down, s.cells.up]);
                set("ends", vectors(ends.map(|[x, y, z]| [x, y, z, 0.0])));
                // (none: 0, else 1 more than which of the palette's four colors the level's walls have)
                let bits = |cut: &Option<i64>| cut.map_or(0, |level| 1 + level.rem_euclid(4) as i32);
                let cut_by = view.shells.iter().flat_map(|s| {
                    let slab =
                        |x: usize| s.cells.cut[9 * x..][..9].iter().rev().fold(0, |all, cut| all << 3 | bits(cut));
                    [slab(0), slab(1), slab(2), 0]
                });
                set("cut_by", cut_by.collect::<PackedInt32Array>().to_variant());
            }
            View::Bulb(view) => {
                set("rows", vectors(view.shells.iter().flat_map(|s| s.turn.map(|r| [r[0], r[1], r[2], 0.0]))));
                set("shells", vectors(view.shells.iter().map(|s| [s.start as f64, s.stretch, s.tone, 0.0])));
                let curves = view.shells.iter().flat_map(|s| {
                    let bent = &s.bent;
                    let more = [bent.start as f64, bent.stretch, bent.even, (bent.start - s.start) as f64];
                    let by = |term: usize| bent.offset.map(|c| c.by[term]);
                    (0..9).map(move |term| (by(term), more.get(term).copied().unwrap_or(0.0)))
                });
                set("curves", vectors(curves.map(|([x, y, z], more)| [x, y, z, more])));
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
            View::Buds(view) => {
                // (a shader's numbers end at some 1e38, and it squares them)
                let most = |x: f64, most: f64| x.clamp(-most, most);
                let group = |g: &buds::Group| [g.first as f64, g.count as f64, most(g.off, 1e18)];
                let cone = |n: &buds::Node| {
                    let [side, foot, rim] = n.hull.map(|x| most(x, 1e18));
                    let more = [most(n.out, 1e18), side, foot];
                    ([0, 1, 2].map(|k| [n.ways[k][0], n.ways[k][1], n.ways[k][2], more[k]]), rim)
                };
                set(
                    "shells",
                    vectors(view.shells.iter().map(|s| {
                        let [first, count, off] = group(&s.group);
                        [first, count, off, most(s.sure, 1e18)]
                    })),
                );
                let mut nodes: Vec<[f64; 4]> = Vec::with_capacity(5 * buds::MOST_NODES);
                for n in &view.nodes {
                    let (rows, rim) = cone(n);
                    nodes.extend(rows);
                    nodes.extend(match &n.inside {
                        buds::Inside::Bud { size, angle: [c, s], tone, tones: [x, y, z] } => {
                            [[rim, most(*size, 1e15), *c, *s], [*x, *y, *z, *tone]]
                        }
                        buds::Inside::Buds(inner) => {
                            let [first, count, off] = group(inner);
                            [[rim, 0.0, 0.0, 0.0], [first, count, off, 0.0]]
                        }
                    });
                }
                nodes.resize(5 * buds::MOST_NODES, [0.0; 4]);
                set("nodes", vectors(nodes.into_iter()));
                let [ones, sixteens] = buds::turns();
                set("turns", vectors((0..16).map(|k| [ones[k][0], ones[k][1], sixteens[k][0], sixteens[k][1]])));
            }
            View::Waves(view) => {
                let view = view.drawn();
                let rows = view.balls.iter().flat_map(|ball| {
                    let b = &ball.wall.by;
                    [[b[0], b[1], b[2], ball.wall.at], [b[3], b[4], b[5], ball.first as f64], [b[6], b[7], b[8], 0.0]]
                });
                set("rows", vectors(rows));
                set("shells", vectors(view.balls.iter().map(|ball| ball.color)));
                let [x, y, z, w] = view.waves.numbers().map(|x| x as f32);
                set("wave", Vector4::new(x, y, z, w).to_variant());
                let mut phases: Vec<[f64; 4]> = (view.phases.iter().enumerate())
                    .map(|(k, [x, y, z])| [x + 1.0, y + 1.0, z + 1.0, view.scale_of(k)])
                    .collect();
                phases.resize(waves::MOST_SIZES, [0.0; 4]);
                set("phases", vectors(phases.into_iter()));
                set("sizes", (view.phases.len() as i32).to_variant());
                set("first_color", ((2 * view.size).rem_euclid(4) as i32).to_variant());
                let [x, y, z] = view.top.unwrap_or_default().map(|x| x as f32);
                let within = if view.top.is_some() { view.waves.within as f32 } else { 0.0 };
                set("middle", Vector4::new(x, y, z, within).to_variant());
            }
            View::Cubes(view) => {
                let view = view.drawn();
                let rows = view.balls.iter().flat_map(|ball| {
                    let row = |v: V3, more: f64| [v[0], v[1], v[2], more];
                    let level = ball.level.rem_euclid(4) as f64;
                    [row(ball.between, ball.side), row(ball.low, level), row(ball.high, ball.whole as u8 as f64)]
                });
                set("rows", vectors(rows));
                let bits = |gaps: [bool; 3]| (0..3).map(|a| (gaps[a] as i32) << a).sum::<i32>() as f64;
                set(
                    "shells",
                    vectors(view.balls.iter().map(|ball| [bits(ball.gaps[0]), bits(ball.gaps[1]), 0.0, 0.0])),
                );
                set("starts", vectors(view.balls.iter().flat_map(|ball| ball.starts.map(|[x, y, z]| [x, y, z, 0.0]))));
                let states = view.balls.iter().flat_map(|ball| ball.states);
                set("states", states.collect::<PackedInt32Array>().to_variant());
            }
            View::Koch(view) => {
                let balls = view.balls.iter().map(|ball| {
                    [ball.first as f64, (ball.first + ball.count).min(koch::MOST_FIRST) as f64, ball.radius, 0.0]
                });
                set("shells", vectors(balls));
                let rows = view.firsts.iter().flat_map(|first| {
                    std::array::from_fn::<_, 3, _>(|k| {
                        let [x, y, z] = first.turned[k];
                        [x, y, z, first.at[k]]
                    })
                });
                let mut rows: Vec<[f64; 4]> = rows.collect();
                rows.resize(3 * koch::MOST_FIRST, [0.0; 4]);
                set("faces", vectors(rows.into_iter()));
                let mut kinds: Vec<i32> = (view.firsts.iter())
                    .map(|first| {
                        // (the palette's colors from the last to the first, one a level)
                        let color = if first.stood == 0 { 0 } else { 4 - (first.stood - 1).rem_euclid(4) as i32 };
                        first.face as i32 + 4 * color + 32 * first.level.rem_euclid(4) as i32
                    })
                    .collect();
                kinds.resize(koch::MOST_FIRST, 0);
                set("kinds", kinds.into_iter().collect::<PackedInt32Array>().to_variant());
            }
            View::Steps(view) => {
                set("most_short", if by == 0 { SHORT as i32 } else { 0 }.to_variant());
                let layout = shader::Layout::new(&view.formula);
                let mut numbers = shader::numbers(view, &layout);
                numbers.orbit.resize(layout.stride() * steps::MOST_KEPT, [0.0; 4]);
                numbers.splits.resize(2 * steps::MOST_SPLITS, [0.0; 4]);
                numbers.starts.resize(4 * shader::MOST_STARTS, [0.0; 4]);
                set("orbit", vectors(numbers.orbit.into_iter()));
                set("splits", vectors(numbers.splits.into_iter()));
                set("starts", vectors(numbers.starts.into_iter()));
                set("shells", vectors(numbers.shells.into_iter()));
                set("orbit_length", (view.orbit.len() as i32).to_variant());
                let [x, y, z] = view.at.map(|x| x as f32);
                set("at_camera", Vector3::new(x, y, z).to_variant());
                set("unit", (view.unit as f32).to_variant());
                set("from_first", (view.skipped == 0).to_variant());
            }
            View::Land(view) => {
                let (Some(ground), Kind::Land(land)) = (self.ground.as_mut(), &self.kind) else { return };
                let mut rings = ground.follow(land, view, pixel);
                set("rings", (rings.eye.len() as i32).to_variant());
                rings.fill();
                let Rings { eye, whole, held, level } = rings;
                set("ring_eye", vectors(eye.into_iter()));
                set("ring_held", vectors(held.into_iter()));
                set("ring_whole", PackedInt32Array::from(whole).to_variant());
                set("ring_level", PackedInt32Array::from(level).to_variant());
                for (name, picture) in ground.shown() {
                    set(name, picture);
                }
                let [x, y, z] = view.over_sea().map(|x| x as f32);
                set("over_sea", Vector3::new(x, y, z).to_variant());
                set("land_seed", (land.knobs.seed as i32).to_variant());
                set("cut", (land.knobs.cut as f32 / 1024.0).to_variant());
            }
        }
    }

    /// Their surfaces are flown as a solid's, the sponge's too
    fn has_solids(&self) -> bool {
        true
    }

    /// The flight measures as fine as the fractal's drawn
    fn finest(&self) -> f64 {
        FINEST * self.seen.as_ref().map_or(1.0, |seen| seen.size)
    }

    /// Where a flight state's world is in another's (flight_between()): a map point p is at center + unit p in each
    fn placing(&mut self, from: &Value, to: &Value, _seconds: f64) -> Option<drone::Placing> {
        let read = |state: &Value| Place::from_state(state.get("world")?).ok();
        let (from, to) = (read(from)?, read(to)?);
        let bits = from.bits.max(to.bits);
        let offset = std::array::from_fn(|k| {
            let [a, b] = [&from, &to].map(|place| shifted(&place.center[k], bits - place.bits));
            to.unit.under(&(a - b), bits)
        });
        Some((offset, to.unit.share(from.unit) / to.unit.value))
    }

    /// Whether a click's ray meets the fractal within far: marched as its picture's are, a pixel of it as wide. (By a
    /// surface map's click, map::ray_meets(), which wants the surface within a millionth of the way in 256 steps, one at
    /// the Mandelbulb's wall ran out of them short of it 1 time in 3, and let go of it.)
    fn looks_at(&self, from: V3, way: V3, far: f64) -> bool {
        let pixel = pixel(&self.base()) / self.resolution();
        self.seen.as_ref().is_some_and(|seen| seen.meets(from, way, pixel, far).is_some())
    }

    fn unit(&self) -> Option<Wide> {
        self.place.as_ref().map(|place| place.unit)
    }

    fn world(&self) -> Option<Value> {
        self.place.as_ref().map(Place::state)
    }

    fn read_world(&self, world: &Value) -> Result<Place, String> {
        Place::from_state(world)
    }

    fn taken_to(&mut self, place: Place) {
        self.place = Some(place);
        // (what was last worked out is of the world before the pilot's loop, whose units were others)
        self.look_drawn(1.0 / self.drone.view_scale());
    }

    fn scaled(&mut self, by: f64, pivot: V3, offset: V3) {
        if let Some(place) = self.place.as_mut() {
            place.scale(by, pivot);
        }
        if let Some(seen) = self.seen.as_mut() {
            seen.rescale(by, offset);
        }
    }
}

// (and the flight #[func]s every map class has alike: drone::flight_funcs!)
crate::drone::flight_funcs!(ErMarch);
// (and those of a fractal that's one solid surface: solid::solid_funcs!)
crate::solid::solid_funcs!(ErMarch, "march", seen);

#[godot_api]
impl ErMarch {
    /// Right before a frame is drawn (the rendering server's frame_pre_draw), once every node has moved the view's camera
    #[func]
    fn sync_view(&mut self) {
        self.draw();
    }

    /// A test's: what the shaders draw (their "show"): 0 the fractal, 1 how many steps each ray took, 2 how far it went; and
    /// of a smaller picture laid over the view, 3 how far its rays are from the view's own, 4 its eyes' places
    #[func]
    fn set_show(&mut self, what: i32) {
        let mut materials: Vec<_> = self.material.iter_mut().collect();
        if let Some((low, picture)) = self.low.as_mut() {
            materials.extend(low.drawings.iter_mut().flat_map(|drawing| drawing.all()).chain([picture]));
        }
        for material in materials {
            material.set_shader_parameter("show", &what.to_variant());
        }
    }

    /// A test's: a list's rays go by balls (0), by arcs (1) or by whichever the view has (under 0)
    #[func]
    fn set_by(&mut self, by: i32) {
        self.held = (by >= 0).then_some(by > 0);
    }

    /// A test's: how many of a land's points that the flight has too are on the graphics chip, and how many of them differ;
    /// how many cells of its points are drawn by, and how many of those have another highest point than they should
    #[func]
    fn land_points(&mut self) -> PackedInt64Array {
        match (self.ground.as_mut(), self.seen.as_ref().map(|seen| &seen.view)) {
            (Some(ground), Some(View::Land(view))) => {
                let ([points, differ], [cells, wrong]) = (ground.held_against(view), ground.tops_told());
                PackedInt64Array::from([points, differ, cells, wrong])
            }
            _ => PackedInt64Array::new(),
        }
    }

    /// The panel's Cavity or Outlines switched on or off (main.gd's lines_on(): never in a headset)
    #[func]
    fn set_lined(&mut self, on: bool) {
        self.lined = on;
        let on = self.lined();
        if let Some((low, picture)) = self.low.as_mut()
            && let Err(error) = fit_lines(low, picture, on)
        {
            godot_error!("ErMarch: {error}");
        }
    }

    /// The share of the view's pixels drawn, across and down
    #[func]
    fn resolution(&self) -> f64 {
        self.auto.as_ref().map_or(self.resolution, |(share, _)| share.now())
    }

    /// The share of the view's pixels drawn from the next frame on, held there
    #[func]
    fn set_resolution(&mut self, share: f64) {
        (self.resolution, self.auto_resolution, self.auto) = (share, false, None);
    }

    /// Whether the view has just opened in a headset and how much of it can be drawn is still being felt for (Share's):
    /// it's drawn unseen meanwhile (main.gd)
    #[func]
    fn settling(&self) -> bool {
        let felt = self.auto_resolution && self.pictured() && headset().is_some();
        felt && self.auto.as_ref().is_none_or(|(share, _)| share.opening())
    }

    /// The panel's Smooth Edges: "off", the "sponge"'s alone, or "both" its and the bulb's. (The bulb's cost more and take
    /// fine detail with them: the user's pick from the headset's pictures, 2 January 2027)
    #[func]
    fn set_smooth_edges(&mut self, which: GString) {
        let which = which.to_string();
        self.set_smoothed(which == "both" || (which == "sponge" && matches!(self.kind, Kind::Folds)));
    }

    /// Its edges smoothed or not: the picture is made anew for it, as each way has passes and shaders of its own (off, none
    /// of it is in them: a GPU pays for a shader's every part, drawn or not)
    #[func]
    fn set_smoothed(&mut self, on: bool) {
        if std::mem::replace(&mut self.smoothed, on) == on || self.smoother().is_none() {
            return;
        }
        let Some((low, picture)) = self.low.take() else { return };
        let mut laid: Gd<Node> = self.base().get_node_as("picture");
        laid.set_name("picture_before");
        low.root().clone().set_name("before");
        // (the one that's shown stays till the new one has been drawn: with neither, a headset's view would be bare for a
        // frame, and a screen's marched in all its pixels)
        let shown = low.on();
        let other = self.before.take_if(|_| !shown);
        self.let_go(false);
        self.before = Some((low, picture, laid));
        if other.is_some() {
            self.let_go(false);
            self.before = other;
        }
    }

    /// A test's: whether the share follows, from where it is, what a headset can keep up with
    #[func]
    fn set_auto_resolution(&mut self, on: bool) {
        (self.resolution, self.auto_resolution, self.auto) = (self.resolution(), on, None);
    }

    /// A test's: the viewport of the smaller picture (null while the fractal isn't drawn into one)
    #[func]
    fn low_view(&self) -> Option<Gd<SubViewport>> {
        self.low.as_ref().filter(|_| self.pictured()).map(|(low, _)| low.viewport().clone())
    }

    /// A test's: the viewport of the corners between that picture's pixels (null for a fractal that has none)
    #[func]
    fn corner_view(&self) -> Option<Gd<SubViewport>> {
        self.low.as_ref().filter(|_| self.pictured()).and_then(|(low, _)| low.corners().cloned())
    }

    /// A test's: the pixels the fractal is worked out in for each eye: the smaller picture's as it was last drawn, or with
    /// none the part of the view's a headset's system has it drawn in (size: all of the view's)
    #[func]
    fn drawn_pixels(&self, size: Vector2i) -> Vector2i {
        match self.low.as_ref().filter(|_| self.pictured()) {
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

    #[func]
    fn stats(&self) -> GString {
        let bits = self.place.as_ref().map_or(0, |place| place.bits);
        let mean = if self.views > 0 { self.view_time[2] / self.views as f64 } else { 0.0 };
        GString::from(
            format!(
                "1e{:.1} down, {bits} bits, resolution {:.2}{}{}, {} loops, distance {:.3e}, drone x{:.3e}, view {:.0} us (mean \
                 {:.0}, most {:.0})",
                self.depth(),
                self.resolution(),
                if self.auto.is_some() { " auto" } else { "" },
                match self.by() {
                    _ if !self.sorted() => "",
                    0 => ", by balls",
                    _ => ", by arcs",
                },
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
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a map file says its fractal is, held to what can be drawn: a Mandelbox of a scale a hair over 1 asked for more
    /// memory than there is as it loaded, which ends the game
    #[test]
    fn a_map_file_held_to_what_can_be_drawn() {
        let of = |data: Value| kind_of(data["fractal"].as_str().unwrap_or(""), &data).is_ok();
        let mandelbox = |scale: f64| of(serde_json::json!({"fractal": "mandelbox", "scale": scale}));
        assert!([2.0, 1.5, 3.0, -1.5, -2.0, steps::SLOWEST].map(mandelbox).iter().all(|taken| *taken));
        assert!(![1.0, 1.000001, 1.01, -1.000001, 0.5, 0.0, 100.0].map(mandelbox).iter().any(|taken| *taken));
        let list = |steps: Value| of(serde_json::json!({"fractal": "mine", "steps": steps, "within": 2.0}));
        assert!(list(serde_json::json!([["box", 1], ["scale", 2], ["add"]])));
        assert!(!list(serde_json::json!([["box", 1], ["scale", 1.000001], ["add"]])));
        assert!(!list(serde_json::json!([["power", 16], ["power", 16], ["add"]])));
        assert!(!list(serde_json::json!(vec![serde_json::json!(["box", 1]); steps::MOST_STEPS + 1])));
    }
}
