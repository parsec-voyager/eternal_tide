//! What every fractal flown as one solid surface has alike, however it's drawn (ErMarch's solid fractals, a ray a
//! pixel; ErCopies's trees, triangles): the drone flown about it, its loops, its selection, the height, the way up and
//! the horizon, a follower. Each node keeps to itself what it loads and how it's drawn.
//!
//! The surface is the engine's (eternal_return_engine::surface::Surface): what the drone's kept off, what auto scale
//! and tidal lock go by, is what's drawn.

use crate::low_pass;
use crate::map::{Live, Selection, Sky, configs};
use crate::sphere::passes::headset;
use eternal_return_core::features::{Surroundings, Target};
use eternal_return_engine::chart::V3;
use eternal_return_engine::surface::Surface;
use godot::prelude::*;
use serde_json::Value;

/// The flight measures the surface down to this share of the drone's meter: under a pixel at the clip start
pub(crate) const FINEST: f64 = 1.0e-4;

/// How far the lens clip reaches over its clip start (its corners' distance, about): the drone is kept that far from
/// the surface, so the near plane never cuts it
pub(crate) const CLIP_CORNER: f64 = 2.3;
/// A pixel's angle (radians) with no view to ask
const PIXEL: f64 = 1.0e-3;

/// A pixel's angle (radians) in the view a node's drawn in, or the headset's
pub(crate) fn pixel(node: &Gd<Node3D>) -> f64 {
    let lens = || {
        let view = node.get_viewport()?;
        low_pass::lens(&view, &view.get_camera_3d()?, headset().map(|xr| xr.get_render_target_size()))
    };
    lens().map_or(PIXEL, |lens| 1.0 / lens.pixels)
}

/// The surface's nearest point to the map point p and how far it is (map units), told down to finest; None on it, or in a
/// solid fractal
pub(crate) fn nearest(surface: &impl Surface, p: V3, finest: f64) -> Option<(V3, f64)> {
    let (far, way) = surface.measure(p, finest)?;
    Some(([0, 1, 2].map(|k| p[k] + far * way[k]), far))
}

/// What the drone flies through (the core's Surroundings): the fractal as last drawn, and whether it's selected
pub(crate) struct Around<'a, S> {
    pub surface: &'a S,
    pub finest: f64,
    /// How near the surface the drone may come (map units), if it's kept off it
    pub keep: Option<f64>,
    pub selected: bool,
}

impl<S: Surface> Surroundings for Around<'_, S> {
    /// The fractal measured from p: the nearest point of its surface, which everything measures to (zoom scales about
    /// it too). Inside it, where a drone that let go of it may have flown, nothing: the drone flies free till it's out.
    fn measure(&mut self, p: V3) -> Option<Target> {
        if !self.selected {
            return None;
        }
        let nearest = nearest(self.surface, p, self.finest)?.0;
        Some(Target {
            origin: nearest,
            nearest: Some(nearest),
            surface_only: true,
            rotation: [1.0, 0.0, 0.0, 0.0],
            selection: 1,
        })
    }

    /// Whether the move from a to b meets the surface: how far along it from each end
    fn crossing(&mut self, a: V3, b: V3) -> Option<(f64, f64)> {
        self.surface.crossing(a, b, self.finest)
    }

    /// The drone no nearer than keep to the surface while it's selected
    fn floor(&mut self, p: V3) -> Option<(V3, f64)> {
        let keep = self.keep.filter(|_| self.selected)?;
        Some((nearest(self.surface, p, self.finest)?.0, keep))
    }
}

/// A map file's flight: its sky, whether the fractal is selected (as its flight was exported) and what's flown
pub(crate) fn flight(data: &Value, class: &str) -> (Option<Sky>, Selection, Live) {
    let scene = data.get("scene").filter(|s| s.is_object()).cloned();
    let live = Live::new(scene, data.get("rig").cloned().unwrap_or(Value::Null), configs(data.get("configs")), true);
    if let Err(problem) = &live.flight {
        godot::global::godot_warn!("{class}: no drone to fly ({problem}): free flight only");
    }
    (data.get("sky").and_then(crate::map::sky), Selection::new(data), live)
}

/// The flight of a fractal that's one solid surface, written once as #[godot_api] blocks of the class's (ErMarch,
/// ErCopies), beside drone::flight_funcs!, whose fields it uses too. $kind is the class's name in a flight state, and
/// $surface the field with the surface (an Option, None till it's loaded). The class also has: a `name`, a `selected`
/// (map::Selection), a `sky`, `following` and `frozen`, its `loops`, its `closest` point of the surface and the
/// `world_state` a follower's handed (a OnceCell: let go when the place changes); and of its own
///
/// - finest(): how fine the flight measures (map units);
/// - looks_at(from, way, far): whether the ray from from along way (a unit vector) meets what's drawn within far;
/// - unit(): a map unit in the fractal's own; world(): its place as a state has it; read_world(), taken_to(): the place
///   read from a state, and taken;
/// - scaled(by, pivot, offset): everything it keeps, for the world scaled by by about pivot, a point p now at by p +
///   offset.
macro_rules! solid_funcs {
    ($class:ty, $kind:literal, $surface:ident) => {
        impl $class {
            /// The drone's scale kept near 1 and the drone near the map's origin (the engine's loop_due()): the world
            /// scaled by a power of two about the drone, which lands on the origin, its pose, the place and the fractal
            /// as last worked out together. A follower's world is its pilot's alone.
            fn keep_in_range(&mut self) {
                if self.following || self.$surface.is_none() {
                    return;
                }
                let (p, scale) = (self.drone.pose.position, self.drone.pose.scale);
                let Some(by) = eternal_return_engine::place::loop_due(scale, p) else { return };
                let offset = p.map(|x| -by * x);
                self.drone.rescale(by, offset);
                self.scaled(by, p, offset);
                self.world_state = std::cell::OnceCell::new();
                self.loops += by.log(eternal_return_engine::place::LOOP).round() as i64;
            }

            /// A frame of dt: Select Nearest's selection, then the drone flown by the raw axes and the keyboard's
            /// overrides (Drone::frame()) about the fractal
            fn fly_frame(&mut self, axes: &[f64], keys: &std::collections::BTreeMap<String, f64>, dt: f64) {
                self.selected.nearest(&mut self.live);
                let finest = self.finest();
                let (Ok(flight), Some(surface)) = (self.live.flight.as_ref(), self.$surface.as_ref()) else { return };
                // (by the lens clip as it is, but never past its rest, as the Earth's floor: held out to most of the
                // distance, it had the floor push the drone away, auto scale grow it for that and the clip with it)
                let rest = self.drone.clip_rest() * self.drone.camera_scale * self.drone.pose.scale;
                // (nor off dust, which is all round it however near: held off one speck it was at the next, auto scale
                // went by how far that was, and it grew by itself, never at rest)
                let keep =
                    self.has_solids().then(|| self.drone.features.clip_start.min(rest) * $crate::solid::CLIP_CORNER);
                let mut around = $crate::solid::Around { surface, finest, keep, selected: self.selected.on };
                self.drone.frame(
                    flight,
                    &flight.features,
                    axes,
                    &|name: &str| keys.get(name).copied(),
                    dt,
                    &mut around,
                );
            }

            /// follow(), its errors as text
            fn follow_state(&mut self, text: &str) -> Result<(), String> {
                let state = $crate::drone::read_state(text, $kind, &self.name)?;
                let world = state.get("world").filter(|w| w.is_object()).ok_or("no world")?;
                // (a state is taken whole or not at all; the place read only when it's another, at the pilot's loops)
                let place = if self.world_state.get() != Some(world) {
                    Some(self.read_world(world).map_err(|e| format!("a world unread: {e}"))?)
                } else {
                    None
                };
                self.drone.follow(state.get("drone").ok_or("no drone")?)?;
                if let Some(place) = place {
                    self.taken_to(place);
                    self.world_state = self.world().map(std::cell::OnceCell::from).unwrap_or_default();
                }
                self.following = true;
                self.selected.follow(&mut self.live, &state);
                Ok(())
            }

            /// How far down the drone is: the decades its meter is under the fractal's own unit
            fn depth(&self) -> f64 {
                let unit = self.unit().map_or(0.0, |unit| unit.log2());
                -(unit + self.drone.pose.scale.log2()) * std::f64::consts::LOG10_2
            }
        }

        #[godot_api(secondary)]
        impl $class {
            /// The drone flown for dt by the controller's raw axes and the keyboard's overrides
            /// (ErSurfaceMap.fly_controls()); a follower's never (follow())
            #[func]
            fn fly_controls(&mut self, axes: PackedFloat64Array, keys: VarDictionary, dt: f64) {
                if !self.frozen && !self.following {
                    self.fly_frame(axes.as_slice(), &$crate::drone::overrides(&keys), dt);
                }
            }

            /// Free flight: the camera moved by delta (Godot's axes, map units), then a frame of dt with the controls
            /// at rest
            #[func]
            fn fly(&mut self, delta: Vector3, dt: f64) {
                if !self.frozen && !self.following {
                    self.drone.moved($crate::drone::map_axes(delta));
                    self.fly_frame(&[], &std::collections::BTreeMap::new(), dt);
                }
            }

            /// The flight as drawn now, for a follower (the spectator view): one line of JSON (drone::flight_state()),
            /// its world the map's place in the fractal (exact, written out only when it changes)
            #[func]
            fn flight_state(&self) -> GString {
                if self.$surface.is_none() {
                    return GString::new();
                }
                let world = self.world_state.get_or_init(|| self.world().unwrap_or_default()).clone();
                let selected = self.selected.state(&self.name);
                GString::from($crate::drone::flight_state($kind, &self.name, &self.drone, world, selected).as_str())
            }

            /// A test's: the drone held where it is (true), so every frame draws the same view
            #[func]
            fn set_frozen(&mut self, on: bool) {
                self.frozen = on;
            }

            /// The click pressed (the add-on's click()): the fractal selected if the view points at it (its ray meets
            /// it within the clip end), its scaling config applied again; at the sky, nothing selected. A follower's
            /// selection is its pilot's: nothing.
            #[func]
            fn select_center(&mut self) {
                let Ok(flight) = self.live.flight.as_ref() else { return };
                if self.following || self.$surface.is_none() {
                    return;
                }
                let (from, way) = (self.drone.shown().position, self.drone.view(Some(flight)));
                let hit = self.looks_at(from, way, self.drone.features.clip_end);
                self.selected.click(&mut self.live, hit);
            }

            /// The click let go (the add-on's click(), released): with Auto Deselect, the fractal let go and the
            /// scene's default config applied; a follower's, nothing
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

            /// How far the camera is from the surface (map units); inside the fractal, where nothing's told, a drone's
            /// height (the scripts fly no drone at 0)
            #[func]
            fn height(&self) -> f64 {
                self.closest.map_or($crate::drone::DRONE_HEIGHT * self.drone.shown().scale, |c| c.1)
            }

            /// The way up from the camera (Godot's axes): away from the nearest point of the surface; inside the
            /// fractal, the camera's own
            #[func]
            fn up(&self) -> Vector3 {
                let Some((point, d)) = self.closest.filter(|c| c.1 > 0.0) else {
                    return self.drone.camera_basis(self.live.flight.as_ref().ok()).col_b();
                };
                let c = self.drone.shown().position;
                $crate::drone::godot_axes([0, 1, 2].map(|k| (c[k] - point[k]) / d))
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

            /// What the HUD's horizon is level with (Godot's axes; zero while hidden): the nearest point of the
            /// surface, else with the fractal let go the drone's gravity
            #[func]
            fn horizon_down(&self) -> Vector3 {
                self.horizon_down_from(Vector3::ZERO)
            }

            /// The horizon's down from the camera moved by eyes (map units, Godot's axes: the headset's eyes off the
            /// drone's camera)
            #[func]
            fn horizon_down_from(&self, eyes: Vector3) -> Vector3 {
                let (Ok(flight), Some(surface)) = (self.live.flight.as_ref(), self.$surface.as_ref()) else {
                    return Vector3::ZERO;
                };
                let e = $crate::drone::map_axes(eyes);
                let c = self.drone.shown().position;
                // (searched for only where the horizon is shown and level with it)
                let level = flight.features.horizon && flight.features.horizon_mesh;
                let target = self.selected.on.then(|| {
                    let from = [0, 1, 2].map(|k| c[k] + e[k]);
                    let nearest = level.then(|| $crate::solid::nearest(surface, from, self.finest())).flatten();
                    let nearest = nearest.map(|n| n.0);
                    (nearest.unwrap_or(c), nearest)
                });
                let down = self.drone.horizon_down(flight, &flight.features, target, e);
                down.map_or(Vector3::ZERO, $crate::drone::godot_axes)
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
    };
}
pub(crate) use solid_funcs;
