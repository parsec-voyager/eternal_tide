//! A surface map as the add-on's tools/export_map.py writes it, loaded: what the engine's floor and frames need and
//! never change in flight. A cells map (format 1: flat-faced or smooth, its chart made from the mesh), or a
//! substitution rule's (format 2: Penrose, Darb-i Imam; flat-faced), whose rule, faces, motif and the lattice its
//! frames stand on are its [`RuleFloor`].

use eternal_return_engine::chart::V3;
use eternal_return_engine::settle::Tunables;
use eternal_return_engine::sub_pieces;
pub use eternal_return_surface::{AskedTally, FRESH, OwnedBars, asked_tally, field, floats, number, triples};
use eternal_return_surface::{RuleFloor, Surface};
use serde_json::Value;
use std::ops::Deref;

/// The map's colors (linear RGBA): the floor's, the outlines', the share of a bar its outline strips cover, the
/// palette (a level's color, cycling), and each motif paint's own colors if it has them
pub struct Colors {
    pub floor: [f32; 4],
    pub outline: [f32; 4],
    pub share: f32,
    pub palette: Vec<[f32; 4]>,
    pub paints: Option<Vec<Option<Vec<[f32; 4]>>>>,
}

/// The floor's settings: px per unit on screen (focal), a bar's half width, its outline strip (in bars), tiles to a
/// level's window (radius), the finest bars drawn (px), the sight (clip ends) and the fade band (px)
pub struct Settings {
    pub focal: f64,
    pub half_width: f64,
    pub outline: f64,
    pub radius: f64,
    pub min_bar_px: f64,
    pub window: f64,
    pub fade: Vec<f64>,
}

/// --id-levels, read once on the main thread as a map loads (ErSurfaceMap::ready()): level_colors() gives every level a
/// hue of its own. Read by the build workers too, which may not ask Godot for the command line (a worker that did
/// panicked, and every build with it).
pub(crate) static ID_LEVELS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The scene's flight (moved to eternal_return_flight::scene, shared with Blender's add-on)
pub use eternal_return_flight::scene::*;

/// A scene's sky as the add-on's Solid mode draws it (the exporter's sky()): the fog color everywhere (linear), and the
/// sun's disc and glow over it
#[derive(Clone, Debug)]
pub struct Sky {
    pub color: [f64; 3],
    pub sun: Option<Sun>,
    pub fog: Option<Fog>,
}

/// The scene's fog (the add-on's Rendered fog, tools/fog_look.py): how far you see at scale 1 (world units), and each
/// channel's extinction (a surface's light fades to 1/e) and airlight (the sky's light builds up to 1 - 1/e)
/// distances, in fog distances
#[derive(Clone, Debug)]
pub struct Fog {
    pub distance: f64,
    pub extinction: [f64; 3],
    pub airlight: [f64; 3],
}

/// The sky's sun: toward it (the map's axes), its color, the cosines of the angle where its disc is whole and where it
/// starts, its brightness over the sky, and its glow's (strength, width) terms, each strength exp((cos angle - 1) / width)
#[derive(Clone, Debug)]
pub struct Sun {
    pub direction: V3,
    pub color: [f64; 3],
    pub whole: f64,
    pub starts: f64,
    pub brightness: f64,
    pub glow: Vec<(f64, f64)>,
    /// How much the sun lights the surfaces (the scene's sun_light, 0 to 1: the look's k, look.gdshaderinc); a map
    /// written before it was said has the add-on's default
    pub light: f64,
}

/// The add-on's sun_light where a scene doesn't say (tools/fog_look.py's SUN_LIGHT)
const SUN_LIGHT: f64 = 0.5;

pub fn sky(value: &Value) -> Option<Sky> {
    let three =
        |v: &Value| -> Option<[f64; 3]> { Some([v.get(0)?.as_f64()?, v.get(1)?.as_f64()?, v.get(2)?.as_f64()?]) };
    let sun = value.get("sun").filter(|s| !s.is_null()).and_then(|s| {
        Some(Sun {
            direction: three(s.get("direction")?)?,
            color: three(s.get("color")?)?,
            whole: s.get("whole")?.as_f64()?,
            starts: s.get("starts")?.as_f64()?,
            brightness: s.get("brightness")?.as_f64()?,
            glow: s
                .get("glow")?
                .as_array()?
                .iter()
                .filter_map(|g| Some((g.get(0)?.as_f64()?, g.get(1)?.as_f64()?)))
                .collect(),
            light: s.get("light").and_then(|l| l.as_f64()).unwrap_or(SUN_LIGHT),
        })
    });
    let fog = value.get("fog").filter(|f| !f.is_null()).and_then(|f| {
        Some(Fog {
            distance: f.get("distance")?.as_f64()?,
            extinction: three(f.get("extinction")?)?,
            airlight: three(f.get("airlight")?)?,
        })
    });
    Some(Sky { color: three(value.get("color")?)?, sun, fog })
}

pub fn color(value: &Value) -> Result<[f32; 4], String> {
    let c: Vec<f64> = value.as_array().ok_or("a color: not a list")?.iter().filter_map(|x| x.as_f64()).collect();
    if c.len() != 4 {
        return Err("a color: not four numbers".into());
    }
    Ok([c[0] as f32, c[1] as f32, c[2] as f32, c[3] as f32])
}

fn colors(value: &Value) -> Result<Vec<[f32; 4]>, String> {
    value.as_array().ok_or("colors: not a list")?.iter().map(color).collect()
}

/// The builds' tunables a map's constants hold, as this host takes them
pub fn tunables(constants: &Value) -> Result<Tunables, String> {
    Ok(ours(eternal_return_surface::tunables(constants)?))
}

/// The builds' tunables with this host's own
fn ours(tunables: Tunables) -> Tunables {
    Tunables {
        // (the host's own: no budget. The add-on writes a level's mesh, or its colors anew for a step of its fade, in
        // the tick, and holds a tick to so many faces; here a build's mesh is uploaded before the floor is handed it
        // (take_builds(), a few surfaces a tick) and a fade's step is a number of its shader's, so a write costs
        // nothing, and under the add-on's budget one level's fade step used up a tick's faces: on the triangles'
        // strapwork, whose levels are 30,000 faces and more, 28 finished builds stood waiting to be written in a
        // dive, coarse levels landing seconds late over the tint, 13% of the picture in a frame; 11 December 2026)
        write_faces: i64::MAX,
        // (the host's own: the add-on's maps were exported before the dive led a rebuild)
        dive_lead: 1.0,
        ..tunables
    }
}

/// A map as this host draws it: its [`Surface`] (the mesh, chart, faces, rule and motif, shared with the builders; read
/// as the map's own), and what's drawn and flown by
pub struct Map {
    pub surface: Surface,
    pub name: String,
    pub colors: Colors,
    pub settings: Settings,
    pub camera: Option<V3>,
    /// The scene's settings groups (None: no drone to fly; the map is drawn either way) and its drone rig
    pub scene: Option<Value>,
    pub rig: Value,
    /// The scene's sky (None: the host's own)
    pub sky: Option<Sky>,
    /// The map's scaling config (applied again when a click selects it) and the scene's configs
    pub config: Option<Value>,
    pub configs: Configs,
    /// The map's 3D frames (None: it has none)
    pub frames: Option<crate::frames::FramesMap>,
}

impl Deref for Map {
    type Target = Surface;

    fn deref(&self) -> &Surface {
        &self.surface
    }
}

impl Map {
    /// A map from its file, a smooth one's trees still to be given (give_floats()): the file (the add-on's tools/export_map.py), read through Godot's files (read_file(): inside the
    /// APK on the Quest, where res:// isn't a folder)
    pub fn load(path: &str) -> Result<Map, String> {
        Map::read(path, crate::read_file(path)?)
    }

    /// load(), of the file's bytes: nothing of Godot's is asked, so any thread may (reloaded.rs's read_ahead())
    pub fn read(path: &str, bytes: Vec<u8>) -> Result<Map, String> {
        let text = String::from_utf8(bytes).map_err(|e| format!("{path}: {e}"))?;
        let data: Value = serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
        let format = data.get("format").and_then(|f| f.as_i64()).unwrap_or(1);
        if !(1..=2).contains(&format) {
            return Err(format!("{path}: a map of format {format} (this host reads 1 and 2)"));
        }
        let mut surface = Surface::from_data(&data)?;
        surface.tunables = ours(surface.tunables);
        // (the levels' push: none here, they're ordered by the stencil (util.rs's stenciled()), so a bar is cut by
        // its stray from the surface alone (the engine's Measures): the push's room cut a coarse level's bars finer
        // and made its build due again as the drone came down by it, work for a push the levels no longer have)
        surface.constants.measures[1] = 0.0;
        let c = field(&data, "colors")?;
        let paints = field(c, "paints")?;
        let colors = Colors {
            floor: color(field(c, "floor")?)?,
            outline: color(field(c, "outline")?)?,
            share: number(c, "share")? as f32,
            palette: colors(field(c, "palette")?)?,
            paints: if paints.is_null() {
                None
            } else {
                Some(
                    paints
                        .as_array()
                        .ok_or("paints: not a list")?
                        .iter()
                        .map(|p| if p.is_null() { Ok(None) } else { colors(p).map(Some) })
                        .collect::<Result<_, String>>()?,
                )
            },
        };
        let s = field(&data, "settings")?;
        let settings = Settings {
            focal: number(s, "focal")?,
            half_width: number(s, "half_width")?,
            outline: number(s, "outline")?,
            radius: number(s, "radius")?,
            min_bar_px: number(s, "min_bar_px")?,
            window: number(s, "window")?,
            fade: floats(s, "fade")?,
        };
        let camera = field(&data, "camera")?;
        let mut frames = crate::frames::load(&data)?;
        // A rule's map with frames: the levels that have them
        if let (Some(RuleFloor { rule, .. }), Some(frames)) = (surface.rule_floor.as_ref(), frames.as_mut()) {
            frames.step = sub_pieces::level_step(rule);
        }
        // A giant level's beams bend with the floor as the instanced levels' do (a smooth chart's: a flat one's bends
        // are 0): drawn straight, a coarse beam stood off the floor by its bend, some 8% of its length on the smooth
        // knot, wherever its level was drawn as a giant one, and jumped to the floor and back as a loop made the
        // level instanced and giant in turn (the user's flight of 10 December 2026: "it changed positions in real
        // time, back and forth")
        if let Some(frames) = frames.as_mut() {
            frames.giant.shape.bend = surface.smooth.is_some().then_some(eternal_return_engine::pieces::Bend::Curve);
        }
        Ok(Map {
            surface,
            name: field(&data, "name")?.as_str().unwrap_or("map").to_string(),
            colors,
            settings,
            camera: if camera.is_null() { None } else { triples(&floats(&data, "camera")?).first().copied() },
            sky: data.get("sky").and_then(sky),
            config: data.get("config").filter(|c| c.is_object()).cloned(),
            configs: configs(data.get("configs")),
            frames,
            scene: data.get("scene").filter(|s| s.is_object()).cloned(),
            rig: data.get("rig").cloned().unwrap_or(Value::Null),
        })
    }

    /// The map as this thread's, the frame's, whichever read it (Surface::framed_here())
    pub fn framed_here(self) -> Map {
        Map { surface: self.surface.framed_here(), ..self }
    }

    /// The map's flight as it starts: its scene's settings (a surface map's)
    pub fn live(&self) -> Live {
        Live::new(self.scene.clone(), self.rig.clone(), self.configs.clone(), true)
    }

    /// Level d's colors by bar code (the add-on's face_colors() fully shown): each paint's color (the palette's for the
    /// level, or the paint's own), the outline, and their mix as a bar with outline strips shows it. With --id-levels
    /// (ID_LEVELS) every paint is a hue of the level's own and its strips that hue darkened, so a test's pictures say
    /// which level is which.
    pub fn level_colors(&self, d: i64) -> Vec<[f32; 4]> {
        let c = &self.colors;
        let cycle = |colors: &[[f32; 4]]| colors[d.rem_euclid(colors.len() as i64) as usize];
        let paints: Vec<[f32; 4]> = match &c.paints {
            None => vec![cycle(&c.palette)],
            Some(paints) => paints.iter().map(|p| cycle(p.as_deref().unwrap_or(&c.palette))).collect(),
        };
        let id = ID_LEVELS.load(std::sync::atomic::Ordering::Relaxed);
        let paints = if id {
            // (each level a step of the golden ratio round the hues from the last, so neighbors are far apart)
            let h = (d as f32 * 0.618_034).rem_euclid(1.0) * 6.0;
            let f = |n: f32| (((n + h) % 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0);
            vec![[f(0.0), f(4.0), f(2.0), 1.0]; paints.len()]
        } else {
            paints
        };
        let mut table = Vec::with_capacity(paints.len() * 3);
        // (told apart, a level's strips are its hue darkened, not the outline's color every level shares)
        let outline =
            |color: [f32; 4]| if id { [0.35 * color[0], 0.35 * color[1], 0.35 * color[2], 1.0] } else { c.outline };
        for color in paints {
            let outline = outline(color);
            let mix: [f32; 4] = std::array::from_fn(|i| color[i] + (outline[i] - color[i]) * c.share);
            table.extend([color, outline, mix]);
        }
        table
    }
}
