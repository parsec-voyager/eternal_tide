//! A surface map as the add-on's tools/export_map.py writes it, loaded: what the engine's floor and frames need and
//! never change in flight. A cells map (format 1: flat-faced or smooth, its chart made from the mesh), or a
//! substitution rule's (format 2: Penrose, Darb-i Imam; flat-faced), whose rule, faces, motif and the lattice its
//! frames stand on are its [`RuleFloor`].

use dashu::integer::{IBig, UBig};
use dashu::rational::RBig;
use eternal_return_engine::bars::Bars;
use eternal_return_engine::below::{Search, World};
use eternal_return_engine::cell_floor::BuildConstants;
use eternal_return_engine::chart::{Bilinear, Chart, V3};
use eternal_return_engine::faces::Faces;
use eternal_return_engine::inside::{Bars as Pieces, CellMotif};
use eternal_return_engine::keep::Frames;
use eternal_return_engine::levels;
use eternal_return_engine::mesh::Mesh;
use eternal_return_engine::motif::rule_motifs;
use eternal_return_engine::near;
use eternal_return_engine::numbers::{Element, Q5};
use eternal_return_engine::rule::{Rule, Tile};
use eternal_return_engine::settle::Tunables;
use eternal_return_engine::smooth::{Smooth, Stop};
use eternal_return_engine::sub_floor::Drawing;
use eternal_return_engine::sub_pieces::{self, Labels};
use eternal_return_engine::supply::Supplier;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// A build still waiting is handed in again round its new middle only once that has moved this share of its reach,
/// else it's rated again where it waits (the add-on's surface_substitution.FRESH, for a map exported before it was)
pub const FRESH: f64 = 0.25;

/// A kind's bars as the floor's builds take them (bars::Bars), owned
pub struct OwnedBars {
    pub kind: i64,
    pub polygons: Vec<f64>,
    pub counts: Vec<i64>,
    pub codes: Vec<i8>,
    pub width: usize,
    pub span: f64,
    pub probe: Vec<usize>,
}

impl OwnedBars {
    pub fn borrowed(&self) -> Bars<'_> {
        Bars {
            kind: self.kind,
            mirror: false,
            polygons: &self.polygons,
            counts: &self.counts,
            codes: &self.codes,
            width: self.width,
            span: self.span,
            probe: &self.probe,
        }
    }
}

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

/// A substitution map's floor as its builds and tick read it, never changed in flight: its rule (one the engine has
/// built in, by name), its faces as the rule sees them (each face's frame, level 0 tiles and ball), how its levels are
/// drawn (the rule's tables and its motif's bars of every kind and mirroring: [`Drawing`]) and the outlined motif's
/// bars a kind, which a giant level's bar under the drone is looked for among. The motifs are made here from the map's
/// settings (style, half width, outline: the engine's motif.rs, held to the add-on's), not read from the file: they're
/// the same on every map of a rule and those settings, and a rule's mirrored tiles have bars of their own.
///
/// A map with 3D frames also has the lattice they stand on (`lattice`: [`sub_pieces::lattice`], the tables
/// `near::lattice_near` needs of the mesh), made once here and read by the frames' threads: a rhomb mesh's sides, or
/// where the rule's tiles are cut to the faces (a girih mesh) the faces joined into frames of the tiling's plane by
/// their `labels` (the file's "turn" and "first").
pub struct RuleFloor {
    pub rule: &'static Rule,
    pub faces: Faces,
    pub drawing: Drawing,
    pub inside: BTreeMap<i64, Pieces>,
    pub labels: Option<Labels>,
    pub lattice: Option<near::Mesh>,
}

fn whole(value: &Value) -> Result<IBig, String> {
    value.as_str().and_then(|s| s.parse().ok()).ok_or_else(|| format!("a whole number: {value}"))
}

/// A ring point (four whole numbers)
fn element(value: &Value) -> Result<Element, String> {
    let c = value.as_array().filter(|c| c.len() == 4).ok_or("a ring point: not four numbers")?;
    Ok([whole(&c[0])?, whole(&c[1])?, whole(&c[2])?, whole(&c[3])?])
}

/// A Q(sqrt 5) pair of fractions ([numerator, denominator] each)
fn q5(value: &Value) -> Result<Q5, String> {
    let fraction = |v: &Value| -> Result<RBig, String> {
        let denominator: UBig = v[1].as_str().and_then(|s| s.parse().ok()).ok_or("a fraction's denominator")?;
        if denominator == UBig::ZERO {
            return Err("a fraction over 0".into());
        }
        Ok(RBig::from_parts(whole(&v[0])?, denominator))
    };
    Ok(Q5::new(fraction(&value[0])?, fraction(&value[1])?))
}

/// A substitution map's floor from its file (format 2): its rule by name, its faces (as tools/export_map.py's
/// rule_faces() writes them: each face's frame and tiles as one of the distinct shapes and tile sets, and where the
/// tiles are cut to the faces, each face's frame's turn and first corner's label), and its motif's settings
fn rule_floor(name: &str, faces: &Value, motif: &Value, count: usize) -> Result<RuleFloor, String> {
    let rule =
        Rule::shared(name).ok_or_else(|| format!("the rule {name}: not one this host has (penrose, darb_imam)"))?;
    let clip = field(faces, "clip")?.as_bool().ok_or("clip: not true or false")?;
    let shapes = field(faces, "shapes")?.as_array().ok_or("shapes: not a list")?;
    let of = ints(faces, "shape_of")?
        .into_iter()
        .map(|s| shapes.get(s as usize).ok_or_else(|| format!("a face's shape {s} of {}", shapes.len())))
        .collect::<Result<Vec<&Value>, String>>()?;
    let pairs = |values: Vec<f64>, name: &str| -> Result<[[f64; 2]; 4], String> {
        let v: [f64; 8] = values.try_into().map_err(|_| format!("{name}: not eight numbers"))?;
        Ok([[v[0], v[1]], [v[2], v[3]], [v[4], v[5]], [v[6], v[7]]])
    };
    let frames = Frames {
        clip,
        ev_x: of.iter().map(|s| number(s, "ev_x")).collect::<Result<_, _>>()?,
        ev_y: of.iter().map(|s| number(s, "ev_y")).collect::<Result<_, _>>()?,
        q_ev_x: of.iter().map(|s| q5(field(s, "q_ev_x")?)).collect::<Result<_, _>>()?,
        q_ev_y: of.iter().map(|s| q5(field(s, "q_ev_y")?)).collect::<Result<_, _>>()?,
        sigma: floats(faces, "sigma")?,
        sigma_hi: floats(faces, "sigma_hi")?,
        polygon: if clip {
            of.iter()
                .map(|s| field(s, "polygon")?.as_array().ok_or("polygon: not a list")?.iter().map(element).collect())
                .collect::<Result<_, String>>()?
        } else {
            Vec::new()
        },
        side_normals: if clip {
            of.iter().map(|s| pairs(floats(s, "side_normals")?, "side_normals")).collect::<Result<_, _>>()?
        } else {
            Vec::new()
        },
        side_lengths: if clip {
            of.iter()
                .map(|s| {
                    floats(s, "side_lengths")?.try_into().map_err(|_| "side_lengths: not four numbers".to_string())
                })
                .collect::<Result<_, _>>()?
        } else {
            Vec::new()
        },
    };
    let sets = field(faces, "tile_sets")?.as_array().ok_or("tile_sets: not a list")?;
    let tile = |t: &Value| -> Result<Tile, String> {
        let kind = t[0].as_u64().filter(|&k| (k as usize) < rule.kinds).ok_or("a tile's kind")? as usize;
        let rot = t[1].as_u64().filter(|&r| r < 256).ok_or("a tile's turn")? as u8;
        Ok(Tile { kind, rot, mirror: t[2].as_bool().ok_or("a tile's mirror")?, tau: element(&t[3])? })
    };
    let tiles = ints(faces, "tiles_of")?
        .into_iter()
        .map(|s| {
            sets.get(s as usize).and_then(|set| set.as_array()).ok_or("a face's tile set")?.iter().map(tile).collect()
        })
        .collect::<Result<Vec<Vec<Tile>>, String>>()?;
    // (a file exported before the labels were has none: its floor flies, but frames can't stand on its girih mesh)
    let labels = match (clip, faces.get("turn"), faces.get("first")) {
        (true, Some(_), Some(first)) => Some(Labels {
            turn: ints(faces, "turn")?,
            first: first.as_array().ok_or("first: not a list")?.iter().map(element).collect::<Result<_, _>>()?,
        }),
        _ => None,
    };
    let faces = Faces { frames, tiles, middle: triples(&floats(faces, "middle")?), radius: floats(faces, "radius")? };
    let f = &faces.frames;
    let mut sizes = vec![f.ev_x.len(), f.ev_y.len(), f.q_ev_x.len(), f.q_ev_y.len(), f.sigma.len(), f.sigma_hi.len()];
    sizes.extend([faces.tiles.len(), faces.middle.len(), faces.radius.len()]);
    if clip {
        sizes.extend([f.polygon.len(), f.side_normals.len(), f.side_lengths.len()]);
    }
    if sizes.iter().any(|&n| n != count) {
        return Err(format!("the rule's faces: not one each of the mesh's {count} faces ({sizes:?})"));
    }
    let style = field(motif, "style")?.as_str().ok_or("the motif's style")?;
    let (half_width, outline) = (number(motif, "half_width")?, number(motif, "outline")?);
    let (outlined, cores) = rule_motifs(rule, style, half_width, outline)
        .ok_or_else(|| format!("no {style} motif on the rule {name} (half width {half_width}, outline {outline})"))?;
    Ok(RuleFloor {
        rule,
        faces,
        drawing: Drawing::of(rule, &outlined, cores.as_ref()),
        inside: outlined.inside(),
        labels,
        lattice: None,
    })
}

pub struct Map {
    pub name: String,
    pub corners: Vec<Vec<usize>>,
    pub mesh: Mesh,
    pub chart: Bilinear,
    /// A smooth map's chart (its mesh's subdivision surface), made from the mesh itself, with what answers its trees'
    /// asks (None: a flat-faced map, flown on `chart`)
    pub smooth: Option<SmoothChart>,
    pub search: Search,
    /// The world the map was saved in (its text), its rho and k
    pub text: String,
    pub rho: f64,
    pub k: i64,
    pub corner_edges: Vec<f64>,
    pub sigma: Vec<f64>,
    pub sigma_hi: Vec<f64>,
    pub twist: Vec<f64>,
    /// A cells map's rule tables, motif's bars and pieces (empty on a substitution map: its rule_floor has its own)
    pub kinds: Vec<i64>,
    pub orient: Vec<f64>,
    pub middles: Vec<f64>,
    pub radii: Vec<f64>,
    pub outlined: Vec<OwnedBars>,
    pub cores: Option<Vec<OwnedBars>>,
    pub motif: CellMotif,
    /// A substitution rule's map: its floor's rule, faces and motif (None: a cells map)
    pub rule_floor: Option<RuleFloor>,
    /// A substitution map's builds still waiting are rated again, not handed in again, while their middle is within this
    /// share of their reach of the new one ([`FRESH`])
    pub fresh: f64,
    pub colors: Colors,
    pub settings: Settings,
    pub tunables: Tunables,
    /// The worlds placed in today's, kept through loops (place())
    /// Each thread's places (the frames' giant levels are placed in their builds' todays on their own thread, and
    /// one cache between them was a new today at every turn, its places let go or moved and worked out again)
    places: Mutex<std::collections::HashMap<std::thread::ThreadId, WorldPlaces>>,
    /// The frame's thread (Godot's main thread: the one that loaded the map, or took it from the thread that did,
    /// framed_here()), whose questions of a smooth chart give only what they asked for (asked())
    frame: std::thread::ThreadId,
    pub fade_grain: f64,
    pub fade_steps: f64,
    /// A recenter when the drone is further from the anchor than so many units, or heights (the add-on's surface.py's)
    pub recenter_units: f64,
    pub recenter_heights: f64,
    pub constants: BuildConstants,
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

pub fn field<'a>(value: &'a Value, name: &str) -> Result<&'a Value, String> {
    value.get(name).ok_or_else(|| format!("the map has no {name}"))
}

pub fn floats(value: &Value, name: &str) -> Result<Vec<f64>, String> {
    field(value, name)?
        .as_array()
        .ok_or_else(|| format!("{name}: not a list"))?
        .iter()
        .map(|x| x.as_f64().ok_or_else(|| format!("{name}: not a number")))
        .collect()
}

pub fn ints(value: &Value, name: &str) -> Result<Vec<i64>, String> {
    field(value, name)?
        .as_array()
        .ok_or_else(|| format!("{name}: not a list"))?
        .iter()
        .map(|x| x.as_i64().ok_or_else(|| format!("{name}: not a whole number")))
        .collect()
}

/// The builds' tunables a map's constants hold (the engine's settle::Tunables, in its order: the add-on's schedule.py's
/// and parts.py's), which a sphere map's frames read too
pub fn tunables(constants: &Value) -> Result<Tunables, String> {
    let t = floats(constants, "tunables")?;
    if t.len() != 12 {
        return Err("tunables: not twelve".into());
    }
    Ok(Tunables {
        fade_steps: t[0],
        fade_grain: t[1],
        fade_hold: t[2],
        ink: t[3],
        urgent_share: t[4],
        refresh: t[5],
        view_reach: t[6],
        urgency_time: t[7],
        build_slack: t[8],
        overbuilt: t[9],
        split_follow: t[10],
        // (the host's own: no budget. The add-on writes a level's mesh, or its colors anew for a step of its fade, in
        // the tick, and holds a tick to so many faces; here a build's mesh is uploaded before the floor is handed it
        // (take_builds(), a few surfaces a tick) and a fade's step is a number of its shader's, so a write costs
        // nothing, and under the add-on's budget one level's fade step used up a tick's faces: on the triangles'
        // strapwork, whose levels are 30,000 faces and more, 28 finished builds stood waiting to be written in a
        // dive, coarse levels landing seconds late over the tint, 13% of the picture in a frame; 11 December 2026)
        write_faces: i64::MAX,
        // (the host's own: the add-on's maps were exported before the dive led a rebuild)
        dive_lead: 1.0,
    })
}

pub fn number(value: &Value, name: &str) -> Result<f64, String> {
    field(value, name)?.as_f64().ok_or_else(|| format!("{name}: not a number"))
}

pub fn triples(flat: &[f64]) -> Vec<V3> {
    flat.as_chunks::<3>().0.to_vec()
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

fn bars(value: &Value) -> Result<Vec<OwnedBars>, String> {
    let mut out = Vec::new();
    for item in value.as_array().ok_or("bars: not a list")? {
        out.push(OwnedBars {
            kind: number(item, "kind")? as i64,
            polygons: floats(item, "polygons")?,
            counts: ints(item, "counts")?,
            codes: ints(item, "codes")?.into_iter().map(|c| c as i8).collect(),
            width: number(item, "width")? as usize,
            span: number(item, "span")?,
            probe: ints(item, "outermost")?.into_iter().map(|c| c as usize).collect(),
        });
    }
    Ok(out)
}

/// What a thread's questions of a smooth chart cost it since it last looked (Map::asked()): the questions asked
/// again for want of a tree's node, and the time spent waiting for the supplier's lock and in its gives (s). Each
/// thread its own, so the frame's thread sees what it paid itself, not the builds' threads.
#[derive(Clone, Copy, Default)]
pub struct AskedTally {
    pub retries: u64,
    pub waited: f64,
    pub given: f64,
}

thread_local! {
    static ASKED: std::cell::Cell<AskedTally> = const { std::cell::Cell::new(AskedTally { retries: 0, waited: 0.0, given: 0.0 }) };
}

/// This thread's tally since it last looked, started again
pub fn asked_tally() -> AskedTally {
    ASKED.with(|a| a.replace(AskedTally::default()))
}

/// The worlds placed in a today (Map::place()): today's, and each world with its place there
#[derive(Default)]
struct WorldPlaces {
    here: Option<Arc<World>>,
    here_levels: i64,
    /// Each world's place, and the today it was last asked in (todays' count), by the world's address (the world
    /// held with it, so it isn't another's)
    of: std::collections::HashMap<usize, (Arc<World>, ([f64; 3], f64), u64)>,
    todays: u64,
}

/// How many worlds' places are kept at most (past it those asked for longest ago are let go), and for how many todays
/// one is kept unasked. (A fast dive deep down asks for 300 and more a tick, the floor's rungs and near cuts and the
/// frames' levels each of the world it was cut or built in: with 256 kept, those asked for the tick before were let go
/// every tick and worked out again, 3,000 a second)
const PLACES_KEPT: usize = 2048;
const PLACES_UNASKED: u64 = 64;

/// A smooth map's chart and its supplier (eternal_return_engine::supply): the chart's trees ask for their nodes as
/// points are asked of them, and the supplier works them out from the mesh, one giver at a time
pub struct SmoothChart {
    pub chart: Smooth,
    supplier: Mutex<Supplier>,
}

impl Map {
    /// The chart the map is flown on: its smooth one, else its faces' flat patches
    pub fn chart(&self) -> Chart<'_> {
        match &self.smooth {
            Some(smooth) => Chart::Smooth(&smooth.chart),
            None => Chart::Flat(&self.chart),
        }
    }

    /// What a substitution map's kept levels, builds and frames read of the map, with the chart it's flown on (None: a
    /// cells map)
    pub fn levels_map<'a>(&'a self, chart: &'a Chart<'a>) -> Option<levels::Map<'a>> {
        self.rule_floor.as_ref().map(|floor| levels::Map {
            rule: floor.rule,
            mesh: &self.mesh,
            chart,
            search: &self.search,
            faces: &floor.faces,
            corner_edges: &self.corner_edges,
            overbuilt: self.tunables.overbuilt,
        })
    }

    /// Where another world's map is in today's, and how many times bigger its units are there (the engine's
    /// World::place_of()): worked out once a world, and kept through today's loops as the engine's Places keeps
    /// its own (a place doubled is the place a level down, exactly). The floor's levels cut near the drone, the
    /// frames' levels and the surface drawn are each of some world a few loops back, and each was an exact point of
    /// as many digits as the dive is deep, worked out again after every loop.
    pub fn place(
        &self,
        today: &Arc<World>,
        levels: i64,
        other: &Arc<World>,
        other_levels: i64,
    ) -> Result<([f64; 3], f64), Stop> {
        // A new today: the last one's map in it (after a loop its origin, doubled; else, the anchor moved a cell on as
        // the drone glides or a recenter, worked out once), every place kept moved by it and the last today kept at
        // its own, as the engine's Places does (each was worked out again, a third of the loops in a fast dive)
        let fresh = {
            let mut all = self.places.lock().expect("the map's places");
            let kept = all.entry(std::thread::current().id()).or_default();
            (!kept.here.as_ref().is_some_and(|here| Arc::ptr_eq(here, today)))
                .then(|| (kept.here.clone(), kept.here_levels))
        };
        if let Some((was, was_levels)) = fresh {
            let step = match was.as_ref() {
                Some(was) => match today.loops_from(was, self.k) {
                    Some(loops) if self.k == 2 => Some((None, 2f64.powi(loops))),
                    _ => {
                        let chart = self.chart();
                        self.asked(|| today.place_of(&chart, was, self.k, levels, was_levels))
                            .ok()
                            .map(|(offset, scale)| (Some(offset), scale))
                    }
                },
                _ => None,
            };
            let mut all = self.places.lock().expect("the map's places");
            let kept = all.entry(std::thread::current().id()).or_default();
            // (unless another thread's today has taken the places meanwhile)
            let same = match (&kept.here, &was) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            };
            if !kept.here.as_ref().is_some_and(|here| Arc::ptr_eq(here, today)) {
                match step.filter(|&(_, times)| same && times.is_finite() && times > 0.0) {
                    Some((moved, times)) => {
                        let was = was.expect("a step from it");
                        let todays = kept.todays;
                        kept.of.entry(Arc::as_ptr(&was) as usize).or_insert((was, ([0.0; 3], 1.0), todays));
                        for (_, (offset, scale), _) in kept.of.values_mut() {
                            *offset = match moved {
                                None => offset.map(|x| x * times),
                                Some(o) => [0, 1, 2].map(|a| o[a] + times * offset[a]),
                            };
                            *scale *= times;
                        }
                    }
                    None => kept.of.clear(),
                }
                kept.here = Some(today.clone());
                kept.here_levels = levels;
                // (kept PLACES_UNASKED todays unasked, and past PLACES_KEPT those asked for longest ago let go: they
                // were all let go every loop once there were more, and each worked out again)
                kept.todays += 1;
                let todays = kept.todays;
                kept.of.retain(|_, (_, _, asked)| *asked + PLACES_UNASKED >= todays);
                if kept.of.len() > PLACES_KEPT {
                    let mut asked: Vec<u64> = kept.of.values().map(|(_, _, asked)| *asked).collect();
                    asked.sort_unstable_by(|a, b| b.cmp(a));
                    let least = asked[PLACES_KEPT - 1];
                    kept.of.retain(|_, (_, _, asked)| *asked >= least);
                }
            }
        }
        {
            let mut all = self.places.lock().expect("the map's places");
            let kept = all.entry(std::thread::current().id()).or_default();
            let todays = kept.todays;
            if let Some((_, found, asked)) = kept.of.get_mut(&(Arc::as_ptr(other) as usize)) {
                *asked = todays;
                return Ok(*found);
            }
        }
        let chart = self.chart();
        let found = self.asked(|| today.place_of(&chart, other, self.k, levels, other_levels))?;
        let mut all = self.places.lock().expect("the map's places");
        let kept = all.entry(std::thread::current().id()).or_default();
        // (unless another thread's today has taken the places meanwhile)
        if kept.here.as_ref().is_some_and(|here| Arc::ptr_eq(here, today)) {
            let todays = kept.todays;
            kept.of.insert(Arc::as_ptr(other) as usize, (other.clone(), found, todays));
        }
        Ok(found)
    }

    /// The map as this thread's, the frame's, whichever read it
    pub fn framed_here(self) -> Map {
        Map { frame: std::thread::current().id(), ..self }
    }

    /// A question of the chart asked until it's answered: what a smooth chart's trees lack (Stop::Need) given by the
    /// supplier, and the question asked again (a flat map's chart never asks). On a builder's thread with what
    /// they'll ask for next (Supplier::give_ahead(): the question starts over at each need, and given one need at a
    /// time, a build started over thousands of times); on the frame's thread a need at a time (asked_apart()), as a
    /// give ahead there held the frame up to 40 ms (the headset's soaks of 20 December 2026: 39 to 40 ms twice in
    /// 19 minutes, a few of 6 to 9 ms, 20 to 25 ms in each one's first second)
    pub fn asked<T>(&self, ask: impl FnMut() -> Result<T, Stop>) -> Result<T, Stop> {
        self.asked_by(std::thread::current().id() != self.frame, ask)
    }

    /// asked(), a need at a time (Supplier::give(): no more than what was asked for each time the supplier is
    /// locked): the frame's own questions, and a thread that asks ahead of the frame (the chart's warmer)
    pub fn asked_apart<T>(&self, ask: impl FnMut() -> Result<T, Stop>) -> Result<T, Stop> {
        self.asked_by(false, ask)
    }

    /// asked(), left off (None) once it has gone on for most seconds and lacks something still: what it was given stays
    /// given, so asked again a frame later it goes on from there
    pub fn asked_within<T>(&self, most: f64, mut ask: impl FnMut() -> Result<T, Stop>) -> Result<Option<T>, Stop> {
        let began = std::time::Instant::now();
        let mut asks = 0;
        self.asked(|| {
            asks += 1;
            // (once at least, however long the lock before it was waited for)
            if asks > 2 && began.elapsed().as_secs_f64() > most { Ok(None) } else { ask().map(Some) }
        })
    }

    fn asked_by<T>(&self, ahead: bool, mut ask: impl FnMut() -> Result<T, Stop>) -> Result<T, Stop> {
        loop {
            match ask() {
                Err(Stop::Need(need)) => {
                    let smooth =
                        self.smooth.as_ref().ok_or_else(|| Stop::Bad("a flat chart asked for a tree".into()))?;
                    let began = std::time::Instant::now();
                    let mut supplier = smooth.supplier.lock().unwrap_or_else(|e| e.into_inner());
                    let mut locked = began.elapsed().as_secs_f64();
                    let mut ahead = if ahead {
                        supplier.give_ahead_from(&smooth.chart, &need)?
                    } else {
                        supplier.give(&smooth.chart, &need)?;
                        None
                    };
                    drop(supplier);
                    // (what's ahead of an exact node given a split at a time, the supplier let go between them: a
                    // question of the frame's waited 37 ms behind a give ahead held whole, the headset's soak of 20
                    // December 2026)
                    if let Some(ahead) = ahead.as_mut() {
                        loop {
                            let asked = std::time::Instant::now();
                            let mut supplier = smooth.supplier.lock().unwrap_or_else(|e| e.into_inner());
                            locked += asked.elapsed().as_secs_f64();
                            if !supplier.give_ahead_step(&smooth.chart, ahead) {
                                break;
                            }
                        }
                    }
                    ASKED.with(|a| {
                        let mut tally = a.get();
                        tally.retries += 1;
                        tally.waited += locked;
                        tally.given += began.elapsed().as_secs_f64() - locked;
                        a.set(tally);
                    });
                }
                other => return other,
            }
        }
    }

    /// A smooth map's float trees given whole, before anything asks the chart a question, as the add-on's chart has them
    /// once made (it samples its faces): asked for as the tick and the builds walk them, the first tick's point below
    /// took a second giving them (the smooth Darb-i Imam torus's 1,976 roots and their shapes) and each build started
    /// over at every one (a level's build on a cold chart: 7,000 times, half a minute). Off the frame's thread
    /// (ErSurfaceMap::ready()): given in load(), they stopped the app 2.5 s in the headset on that map. A question
    /// asked meanwhile waits for all of it (the supplier is this one's).
    pub fn give_floats(&self) -> Result<(), String> {
        let Some(smooth) = self.smooth.as_ref() else { return Ok(()) };
        let mut supplier = smooth.supplier.lock().unwrap_or_else(|e| e.into_inner());
        supplier.give_floats(&smooth.chart).map_err(|e| format!("the smooth chart's trees: {e:?}"))
    }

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
        let m = field(&data, "mesh")?;
        let corners: Vec<Vec<usize>> = field(m, "corners")?
            .as_array()
            .ok_or("corners: not a list")?
            .iter()
            .map(|f| {
                f.as_array()
                    .map(|c| c.iter().filter_map(|v| v.as_u64().map(|v| v as usize)).collect())
                    .ok_or("a face: not a list")
            })
            .collect::<Result<_, _>>()?;
        let positions = triples(&floats(m, "positions")?);
        let mesh = Mesh::new(corners.clone(), floats(m, "sigma_lo")?, floats(m, "sigma_hi")?, floats(m, "bend")?)
            .map_err(|e| e.0)?;
        let chart = Bilinear::new(&positions, &corners).map_err(|e| format!("{e:?}"))?;
        // A smooth map: its chart made from the mesh itself
        let smooth = match m.get("chart").and_then(|c| c.as_str()).unwrap_or("bilinear") {
            "bilinear" => None,
            _ => {
                let supplier = Supplier::new(positions.clone(), corners.clone())?;
                let mut chart = supplier.chart().map_err(|e| format!("the smooth chart: {e:?}"))?;
                // (this host isn't held to the add-on's Python question by question: its nearest points near an extraordinary
                // vertex are searched the robust way)
                chart.vertex_fix = true;
                Some(SmoothChart { chart, supplier: Mutex::new(supplier) })
            }
        };
        // (a smooth chart's search goes by its faces' polynomials, the export's)
        let fitted = data.get("search").filter(|s| s.is_object());
        let search = Search {
            middle: triples(&floats(m, "middle")?),
            radius: floats(m, "radius")?,
            order: fitted.and_then(|s| s.get("order")).and_then(|o| o.as_u64()).unwrap_or(0) as usize,
            patches: fitted.map(|s| floats(s, "patches")).transpose()?,
        };
        let w = field(&data, "world")?;
        let world_text = field(w, "text")?.as_str().ok_or("the world's text")?.to_string();
        let (rho, k) = (number(w, "rho")?, number(w, "k")? as i64);
        World::from_text(&world_text, rho, k, &mesh).ok_or("a world the mesh can't make")?;
        let faces = field(&data, "faces")?;
        let rule = field(&data, "rule")?;
        // A substitution rule's map (its rule by name): its own faces and motif; no cells' tables, bars or pieces
        let mut rule_floor = match rule.get("name").and_then(|n| n.as_str()) {
            Some(name) => Some(rule_floor(name, faces, field(&data, "motif")?, corners.len())?),
            None => None,
        };
        // (a rule drawn on faces it can't be: a rhomb rule's data on a triangle is refused, not drawn wrong)
        if let Some(floor) = &rule_floor {
            floor.faces.fits(&mesh)?;
        }
        let cells = rule_floor.is_none();
        let none = Value::Null;
        let b = if cells { field(&data, "bars")? } else { &none };
        let cores = if cells { field(b, "cores")? } else { &none };
        let mut motif = CellMotif::default();
        for item in if cells { field(&data, "pieces")?.as_array().ok_or("pieces: not a list")?.as_slice() } else { &[] }
        {
            let kind = number(item, "kind")? as i64;
            motif.bars.insert(
                kind,
                Pieces {
                    polygons: floats(item, "polygons")?,
                    reversed: Vec::new(),
                    width: number(item, "width")? as usize,
                    counts: ints(item, "counts")?,
                    edges: ints(item, "edges")?.into_iter().map(|e| e != 0).collect(),
                },
            );
            motif.paints.insert(kind, ints(item, "paints")?);
        }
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
        let k_ = field(&data, "constants")?;
        let tunables = tunables(k_)?;
        let mut measures = floats(k_, "measures")?;
        // (the levels' push: none here, they're ordered by the stencil (util.rs's stenciled()), so a bar is cut by
        // its stray from the surface alone (the engine's Measures): the push's room cut a coarse level's bars finer
        // and made its build due again as the drone came down by it, work for a push the levels no longer have)
        if let Some(push_share) = measures.get_mut(1) {
            *push_share = 0.0;
        }
        let constants = BuildConstants {
            cell_reach: number(k_, "cell_reach")? as i64,
            coarse_coef: number(k_, "coarse_coef")? as i64,
            box_corner: number(k_, "box_corner")?,
            cover_share: number(k_, "cover_share")?,
            measures: measures.try_into().map_err(|_| "measures: not six")?,
            split_ahead: number(k_, "split_ahead")?,
            split_tile: number(k_, "split_tile")?,
            split_ratio: number(k_, "split_ratio")?,
            stale_height: number(k_, "stale_height")?,
        };
        let camera = field(&data, "camera")?;
        let mut frames = crate::frames::load(&data)?;
        // A rule's map with frames: the lattice they stand on, made once, and the levels that have them
        if let (Some(floor), Some(frames)) = (rule_floor.as_mut(), frames.as_mut()) {
            let made = sub_pieces::lattice(floor.rule, &mesh, &floor.faces, floor.labels.as_ref())
                .map_err(|e| format!("the frames' lattice: {}", e.0))?;
            floor.lattice = Some(made);
            frames.step = sub_pieces::level_step(floor.rule);
        }
        // A giant level's beams bend with the floor as the instanced levels' do (a smooth chart's: a flat one's bends
        // are 0): drawn straight, a coarse beam stood off the floor by its bend, some 8% of its length on the smooth
        // knot, wherever its level was drawn as a giant one, and jumped to the floor and back as a loop made the
        // level instanced and giant in turn (the user's flight of 10 December 2026: "it changed positions in real
        // time, back and forth")
        if let Some(frames) = frames.as_mut() {
            frames.giant.shape.bend = smooth.is_some().then_some(eternal_return_engine::pieces::Bend::Curve);
        }
        Ok(Map {
            places: Default::default(),
            frame: std::thread::current().id(),
            name: field(&data, "name")?.as_str().unwrap_or("map").to_string(),
            corners,
            mesh,
            chart,
            smooth,
            search,
            text: world_text,
            rho,
            k,
            corner_edges: floats(&data, "corner_edges")?,
            sigma: floats(faces, "sigma")?,
            sigma_hi: floats(faces, "sigma_hi")?,
            twist: floats(m, "bend")?,
            kinds: if cells { ints(rule, "kinds")? } else { Vec::new() },
            orient: if cells { floats(rule, "orient")? } else { Vec::new() },
            middles: if cells { floats(rule, "middles")? } else { Vec::new() },
            radii: if cells { floats(rule, "radii")? } else { Vec::new() },
            outlined: if cells { bars(field(b, "outlined")?)? } else { Vec::new() },
            cores: if cores.is_null() { None } else { Some(bars(cores)?) },
            motif,
            fresh: k_.get("fresh").and_then(|f| f.as_f64()).unwrap_or(FRESH),
            colors,
            settings,
            tunables,
            fade_grain: number(k_, "fade_grain")?,
            fade_steps: number(k_, "fade_steps")?,
            recenter_units: number(k_, "recenter_units")?,
            recenter_heights: number(k_, "recenter_heights")?,
            constants,
            camera: if camera.is_null() { None } else { triples(&floats(&data, "camera")?).first().copied() },
            sky: data.get("sky").and_then(sky),
            config: data.get("config").filter(|c| c.is_object()).cloned(),
            configs: configs(data.get("configs")),
            frames,
            rule_floor,
            scene: data.get("scene").filter(|s| s.is_object()).cloned(),
            rig: data.get("rig").cloned().unwrap_or(Value::Null),
        })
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
