//! A surface map as every host flies it: its data ([`Surface`]), read from the text the add-on writes
//! (tools/export_map.py's file for Godot, the same text handed over in memory in Blender) and never changed in flight,
//! with the questions asked of it from the frame's thread and the builders' alike: a smooth chart's, whose trees are
//! given as they ask ([`Surface::asked`]), and where another world's map is in today's ([`Surface::place`]).
//!
//! Out of the Godot host's map.rs, whose Map is this and what only Godot draws by (its colors, sky and scene).

pub mod complete;
pub mod constants;
pub mod corner_ahead;
pub mod floor;
pub mod flown;
pub mod frames;
pub mod frames_ground;
pub mod labeled;
pub mod laid;
pub mod place;
pub mod plain;
pub mod polygons;
pub mod pool;
pub mod shape;
pub mod sphere;

use dashu::integer::{IBig, UBig};
use dashu::rational::RBig;
use eternal_tide_engine::bars::Bars;
use eternal_tide_engine::below::{Below, Search, World};
use eternal_tide_engine::cell_floor::BuildConstants;
use eternal_tide_engine::chart::{Bilinear, Chart, V3};
use eternal_tide_engine::faces::Faces;
use eternal_tide_engine::inside::{Bars as Pieces, CellMotif};
use eternal_tide_engine::keep::Frames;
use eternal_tide_engine::levels;
use eternal_tide_engine::mesh::{Key, Mesh};
use eternal_tide_engine::motif::rule_motifs;
use eternal_tide_engine::near;
use eternal_tide_engine::numbers::{Element, Q5, quotient};
use eternal_tide_engine::rule::{Rule, Tile};
use eternal_tide_engine::settle::Tunables;
use eternal_tide_engine::smooth::{Giver, Need, Smooth, Stop};
use eternal_tide_engine::sub_floor::Drawing;
use eternal_tide_engine::sub_pieces::{self, Labels};
use eternal_tide_engine::supply::{Downward, Supplier};
use eternal_tide_engine::tick::Pinched;
use eternal_tide_engine::turns::{Turn, Turns};
use serde_json::Value;
use std::cell::Cell;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

/// A build still waiting is handed in again round its new middle only once that has moved this share of its reach,
/// else it's rated again where it waits (for a map exported before it was)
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

pub fn number(value: &Value, name: &str) -> Result<f64, String> {
    field(value, name)?.as_f64().ok_or_else(|| format!("{name}: not a number"))
}

pub fn triples(flat: &[f64]) -> Vec<V3> {
    flat.chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect()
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

/// What a thread's questions of a smooth chart cost it since it last looked (Surface::asked()): how many times they
/// lacked something of its trees, how many of its dearest nodes those had worked out (Supplier::crowds_asked), and the
/// time spent waiting for the supplier's lock and in its gives (s). Each thread its own, so the frame's thread sees what
/// it paid itself, not the builds' threads.
#[derive(Clone, Copy, Default)]
pub struct AskedTally {
    pub gives: u64,
    pub crowds: u64,
    pub waited: f64,
    pub given: f64,
}

/// How a thread's question of a smooth chart is given what it lacks: with what's likely to be asked for next or not
/// (Surface::asked()), in the supplier's next turn or not (the frame's own), and the time it's left off at, if it's
/// to be, and the gives it has at least (Surface::asked_within())
#[derive(Clone, Copy)]
struct Asking {
    ahead: bool,
    first: bool,
    until: Option<Instant>,
    least: usize,
}

thread_local! {
    static ASKED: Cell<AskedTally> = const { Cell::new(AskedTally { gives: 0, crowds: 0, waited: 0.0, given: 0.0 }) };
    static ASKING: Cell<Option<Asking>> = const { Cell::new(None) };
}

/// This thread's tally since it last looked, started again
pub fn asked_tally() -> AskedTally {
    ASKED.with(|a| a.replace(AskedTally::default()))
}

/// The worlds placed in a today (Surface::place()): today's, and each world with its place there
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

/// How many worlds the map's own surface was last built in keep their offsets (Surface::surface_built_in()): its two
/// builders, the whole surface's and the near one's, are a few loops apart in a fast dive, and the drone standing still
/// asks for one world's again and again
const SURFACE_WORLDS: usize = 4;

/// What works out a smooth map's chart's trees from the mesh (eternal_tide_engine::supply) as points are asked of the
/// chart, for one question at a time, the frame's the next whenever it has one
#[derive(Debug)]
struct Gives(Turns<Supplier>);

impl Gives {
    /// The supplier, in the frame's turn (`first`) or a builder's
    fn supplier(&self, first: bool) -> Turn<'_, Supplier> {
        if first { self.0.first() } else { self.0.after() }
    }

    /// Nodes straight down toward a corner of many faces worked out, a level at a time as `next` has the supplier tell
    /// them, each without the supplier, so that the frame's own questions needn't wait for it (2 to 4 ms): whether there
    /// was one
    fn downward(&self, next: impl Fn(&mut Supplier) -> Option<Downward>) -> bool {
        let mut any = false;
        loop {
            let Some(mut found) = next(&mut self.supplier(false)) else { return any };
            if !found.work_out() {
                return any;
            }
            self.supplier(false).keep(found);
            any = true;
        }
    }
}

impl Giver for Gives {
    fn give(&self, chart: &Smooth, need: Need) -> Result<(), Stop> {
        // (whoever asks outside Surface::asked() gives for itself)
        let Some(mut asking) = ASKING.get() else { return Err(Stop::Need(need)) };
        if asking.least == 0 && asking.until.is_some_and(|until| Instant::now() > until) {
            return Err(Stop::Need(need));
        }
        asking.least = asking.least.saturating_sub(1);
        ASKING.set(Some(asking));
        if !asking.first {
            self.downward(|supplier| supplier.next_for(&need));
        }
        let began = Instant::now();
        let mut supplier = self.supplier(asking.first);
        let mut locked = began.elapsed().as_secs_f64();
        let crowds = supplier.crowds_asked;
        let mut ahead = if asking.ahead {
            supplier.give_ahead_from(chart, &need)?
        } else {
            supplier.give(chart, &need)?;
            None
        };
        let crowds = supplier.crowds_asked - crowds;
        drop(supplier);
        // (what's ahead of an exact node given a split at a time, a turn each: a question of the frame's waited 37 ms
        // behind a give ahead held whole, the headset's soak of 20 December 2026)
        if let Some(ahead) = ahead.as_mut() {
            loop {
                let asked = Instant::now();
                let mut supplier = self.supplier(asking.first);
                locked += asked.elapsed().as_secs_f64();
                if !supplier.give_ahead_step(chart, ahead) {
                    break;
                }
            }
        }
        let mut tally = ASKED.get();
        tally.gives += 1;
        tally.crowds += crowds;
        tally.waited += locked;
        tally.given += began.elapsed().as_secs_f64() - locked;
        ASKED.set(tally);
        Ok(())
    }
}

/// A smooth map's chart, and what gives its trees what they lack
pub struct SmoothChart {
    pub chart: Smooth,
    gives: Arc<Gives>,
}

impl SmoothChart {
    /// A mesh's smooth surface: its vertices' places and its faces' corners
    pub fn of(positions: &[V3], corners: &[Vec<usize>]) -> Result<SmoothChart, String> {
        let supplier = Supplier::new(positions.to_vec(), corners.to_vec())?;
        let mut chart = supplier.chart().map_err(|e| format!("the smooth chart: {e:?}"))?;
        // (nearest points near extraordinary corners searched the robust way)
        chart.vertex_fix = true;
        let gives = Arc::new(Gives(Turns::new(supplier)));
        chart.giver = Some(gives.clone());
        Ok(SmoothChart { chart, gives })
    }

    /// The supplier, in a builder's turn: after the frame's
    pub(crate) fn supplier(&self) -> Turn<'_, Supplier> {
        self.gives.supplier(false)
    }

    /// Face f's corner k's nodes straight down till so many levels worked out, the last one's split too, if it's a corner
    /// of many faces and they aren't kept: whether there was one to work out. On any thread but the frame's.
    pub(crate) fn toward(&self, f: usize, k: usize, level: usize) -> bool {
        self.gives.downward(|supplier| supplier.next_toward(f, k, level))
    }

    /// Each face's corners' points on the surface, a vertex's worked out once, exactly, and rounded
    pub(crate) fn corner_points(&self, corners: &[Vec<usize>], vertices: usize) -> Result<Vec<Vec<V3>>, String> {
        let mut supplier = self.supplier();
        let mut found: Vec<Option<V3>> = vec![None; vertices];
        let mut out = Vec::with_capacity(corners.len());
        for (f, face) in corners.iter().enumerate() {
            let mut points = Vec::with_capacity(face.len());
            for (k, &x) in face.iter().enumerate() {
                if found[x].is_none() {
                    let point = supplier.corner(f, &[], k).map_err(|e| format!("the smooth chart: {e:?}"))?;
                    found[x] = Some(point.map(|c| quotient(c.numerator(), &IBig::from(c.denominator().clone()))));
                }
                points.extend(found[x]);
            }
            out.push(points);
        }
        Ok(out)
    }

    /// A question of the chart asked, its trees given what it lacks as it comes to it ([`Surface::asked`])
    pub(crate) fn asked<T>(&self, ahead: bool, ask: impl FnOnce() -> Result<T, Stop>) -> Result<T, Stop> {
        asking(Asking { ahead, first: false, until: None, least: 0 }, ask)
    }
}

/// A question asked, this thread's gives made so until it's answered (then as they were: one question may ask another)
fn asking<T>(how: Asking, ask: impl FnOnce() -> T) -> T {
    struct Before(Option<Asking>);
    impl Drop for Before {
        fn drop(&mut self) {
            ASKING.set(self.0);
        }
    }
    let _before = Before(ASKING.replace(Some(how)));
    ask()
}

/// The builds' tunables a map's constants hold (the engine's settle::Tunables, in its order), which a sphere map's
/// frames read too. A map written before a dive led its rebuilds has twelve: led.
pub fn tunables(constants: &Value) -> Result<Tunables, String> {
    let t = floats(constants, "tunables")?;
    if !(12..=13).contains(&t.len()) {
        return Err("tunables: not twelve or thirteen".into());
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
        write_faces: t[11] as i64,
        dive_lead: t.get(12).copied().unwrap_or(1.0),
        // (no map says: every host's. A bar may lie bar_flatness under the surface, 0.2% of its distance from where its
        // level was cut, and the Godot host draws the map's own surface PLAIN_BEHIND, 2% of its distance, behind: a bar
        // under the drone can be hidden by it from ten of the drone's heights aside on, where it's cut for a drone at half
        // that distance, five times higher. So a fifth. A tenth, 20 heights, left a wide bar missing at 6 of 144 places
        // 18.5 heights past a dive's end on the smooth knot, up to 3.4% of the floor's picture; a fifth, at 9.5 heights,
        // at none. In flights that are mostly fast level flight a tenth costs 10% more building time than none and a
        // fifth 20%, in slow dives neither costs any. 24 December 2026)
        aside_follow: 0.2,
        // (no map says either)
        ahead: 1.0,
    })
}

/// A world's text: its levels, then its anchor's key (kind, a, b, c) in hex. World::from_text() reads it.
pub fn world_text(levels: i64, key: &Key) -> String {
    match key {
        Key::Vertex(v) => format!("{levels} 0 {v:x} 0 0"),
        Key::Edge(e, t) => format!("{levels} 1 {e:x} {t:x} 0"),
        Key::Face(f, i, j) => format!("{levels} 2 {f:x} {i:x} {j:x}"),
    }
}

/// The map's world as a tick has it: its text, the world, how many levels of the map deep it is, and the point of the
/// surface below the drone
#[derive(Debug, Clone)]
pub struct Today {
    pub text: String,
    pub world: Arc<World>,
    pub levels: i64,
    pub below: Below,
}

/// A surface map's data (see the crate's notes): what the point below, the floor's builds and tick, and the 3D frames
/// read of it. Shared by the frame's thread and the builders' in an `Arc`.
pub struct Surface {
    pub corners: Vec<Vec<usize>>,
    /// Which face of the host's mesh each is of, where they were cut from it ([`polygons`]; None: they're its own)
    pub from: Option<Vec<i64>>,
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
    /// A substitution map's builds still waiting are rated again, not handed in again, while their middle is within
    /// this share of their reach of the new one ([`FRESH`])
    pub fresh: f64,
    pub tunables: Tunables,
    pub fade_grain: f64,
    pub fade_steps: f64,
    /// A recenter when the drone is further from the anchor than so many units, or heights
    pub recenter_units: f64,
    pub recenter_heights: f64,
    pub constants: BuildConstants,
    /// The worlds placed in today's, kept through loops (place())
    /// Each thread's places (the frames' giant levels are placed in their builds' todays on their own thread, and
    /// one cache between them was a new today at every turn, its places let go or moved and worked out again)
    places: Mutex<std::collections::HashMap<std::thread::ThreadId, WorldPlaces>>,
    /// The worlds the map's own surface was last built in, the newest last (surface_built_in())
    surface_worlds: Mutex<VecDeque<Weak<World>>>,
    /// The frame's thread (Godot's or Blender's main thread, which ticks the map: the one that made it, or took it from
    /// the thread that did, framed_here()), whose questions of a smooth chart give only what they asked for (asked())
    frame: std::thread::ThreadId,
}

impl Surface {
    /// Which color a face has: the host's mesh's face it is, or is cut from
    pub fn look(&self, face: i64) -> u32 {
        self.from.as_ref().map_or(face, |from| from[face as usize]) as u32
    }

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

    /// How pinched the surface is where the drone is, for the frames of a substitution map's levels
    pub fn pinched(&self, world: &World, levels: i64, below: &Below) -> Pinched {
        Pinched::at(&self.mesh, &self.corner_edges, &world.n, levels, world.rho, &levels::under(below))
    }

    /// Level d's cells' size where the drone is, on a substitution map (map units): its tiles' edge on a face whose own
    /// is `edge` ([`sub_pieces::cell_size`]), as pinched as the surface is there. By a corner of three faces, told by the
    /// face's edge alone, they were taken for eight times their size and more: a far-off level, laid out so many cells
    /// round the drone, held 1,151 of the 2,521 pieces that reach its window, and took 245 ms to build (24 December
    /// 2026).
    pub fn rule_cell(&self, rule: &Rule, pinched: &Pinched, rho: f64, edge: f64, levels: i64, d: i64) -> f64 {
        pinched.size(&self.mesh, sub_pieces::cell_size(rule, rho, edge, levels, d))
    }

    /// How long a substitution map's level d's tiles' sides are where the point below is `below` (map units), as
    /// pinched as the surface is there ([`sub_pieces::tile_side`]); none on another map
    pub fn tile_side(&self, world: &World, levels: i64, below: &Below, d: i64) -> Result<Option<f64>, Stop> {
        let Some(floor) = &self.rule_floor else { return Ok(None) };
        let edge = self.asked(|| self.chart().edge_size(below.face))?;
        let cell = self.rule_cell(floor.rule, &self.pinched(world, levels, below), world.rho, edge, levels, d);
        Ok(Some(sub_pieces::tile_side(&floor.faces.frames, below.face, cell)))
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

    /// The map's own surface was built in this world (World::face_about()), on whichever thread: the last
    /// SURFACE_WORLDS such worlds keep the offsets their builds worked out, the ones before let go of theirs. A dive
    /// makes a world a loop, and each is held as long as anything built in it is drawn, a far-off frames level for
    /// hundreds of loops: a thousand loops down The Knot 600 worlds held half a million offsets, some 200 MB of the
    /// process's 700, none asked for again a second after its build (26 December 2026).
    pub fn surface_built_in(&self, world: &Arc<World>) {
        let mut worlds = self.surface_worlds.lock().expect("the surface's worlds");
        worlds.retain(|w| w.strong_count() > 0 && !std::ptr::eq(w.as_ptr(), Arc::as_ptr(world)));
        worlds.push_back(Arc::downgrade(world));
        let past = worlds.len().saturating_sub(SURFACE_WORLDS);
        let old: Vec<_> = worlds.drain(..past).collect();
        drop(worlds);
        old.iter().filter_map(Weak::upgrade).for_each(|w| w.let_go_offsets());
    }

    /// The map as this thread's, the frame's, whichever read it
    pub fn framed_here(self) -> Surface {
        Surface { frame: std::thread::current().id(), ..self }
    }

    /// A question of the chart asked: what a smooth chart's trees lack is worked out by the supplier as it comes to it (a
    /// flat map's chart lacks nothing). On a builder's thread with what's likely to be asked for next
    /// (Supplier::give_ahead()), the frame's own questions too; on the frame's thread no more than it asks for
    /// (asked_apart()), as a give ahead there held the frame up to 40 ms (the headset's soaks of 20 December 2026: 39 to
    /// 40 ms twice in 19 minutes, a few of 6 to 9 ms, 20 to 25 ms in each one's first second)
    pub fn asked<T>(&self, ask: impl FnOnce() -> Result<T, Stop>) -> Result<T, Stop> {
        self.asked_by(self.ahead(), None, ask)
    }

    /// asked(), given no more than it asks for each time the supplier is locked (Supplier::give()): the frame's own
    /// questions, and a thread that asks ahead of the frame (the chart's warmer)
    pub fn asked_apart<T>(&self, ask: impl FnOnce() -> Result<T, Stop>) -> Result<T, Stop> {
        self.asked_by(false, None, ask)
    }

    /// asked(), left off (None) where it lacks something once it has gone on for most seconds: what it was given stays
    /// given, so asked again a frame later it comes further
    pub fn asked_within<T>(&self, most: f64, ask: impl FnOnce() -> Result<T, Stop>) -> Result<Option<T>, Stop> {
        // (a time past what the clock holds is no time at all)
        let until = Duration::try_from_secs_f64(most).ok().and_then(|most| Instant::now().checked_add(most));
        match self.asked_by(self.ahead(), until, ask) {
            Err(Stop::Need(_)) => Ok(None),
            other => other.map(Some),
        }
    }

    /// Whether this thread's questions are given what's likely to be asked for next: any but the frame's
    fn ahead(&self) -> bool {
        std::thread::current().id() != self.frame
    }

    fn asked_by<T>(
        &self,
        ahead: bool,
        until: Option<Instant>,
        ask: impl FnOnce() -> Result<T, Stop>,
    ) -> Result<T, Stop> {
        // (left off after two gives at least, however long the supplier was waited for)
        asking(Asking { ahead, first: !self.ahead(), until, least: 2 }, ask)
    }

    /// A smooth map's float trees given whole, before anything asks the chart a question, as the add-on's chart has
    /// them once made (it samples its faces): asked for as the tick and the builds walk them, the first tick's point
    /// below took a second giving them (the smooth Darb-i Imam torus's 1,976 roots and their shapes) and each build
    /// started over at every one (a level's build on a cold chart: 7,000 times, half a minute). Off the frame's thread
    /// (the host's: Godot's ErSurfaceMap::ready()): given in its load(), they stopped the app 2.5 s in the headset on
    /// that map. A question asked meanwhile waits for all of it (the supplier is this one's).
    pub fn give_floats(&self) -> Result<(), String> {
        let Some(smooth) = self.smooth.as_ref() else { return Ok(()) };
        smooth.supplier().give_floats(&smooth.chart).map_err(|e| format!("the smooth chart's trees: {e:?}"))
    }

    /// A map from its data (the text the add-on writes, read), a smooth one's trees still to be given
    /// ([`Surface::give_floats`]): its mesh, world, faces, rule, motif and constants. Its settings, colors and frames
    /// are the host's to read.
    pub fn from_data(data: &Value) -> Result<Surface, String> {
        Surface::flown_on(data, None)
    }

    /// A map from its data as a host has it, what it leaves out worked out ([`complete`]), its trees given
    pub fn completed(mut data: Value) -> Result<Surface, String> {
        let smooth = complete::complete(&mut data)?;
        let map = Surface::flown_on(&data, smooth)?;
        map.give_floats()?;
        Ok(map)
    }

    /// from_data(), with the mesh's smooth chart if it's been made
    fn flown_on(data: &Value, smooth: Option<SmoothChart>) -> Result<Surface, String> {
        let m = field(data, "mesh")?;
        let corners = complete::corners(m)?;
        let positions = triples(&floats(m, "positions")?);
        let mut mesh = Mesh::new(corners.clone(), floats(m, "sigma_lo")?, floats(m, "sigma_hi")?, floats(m, "bend")?)
            .map_err(|e| e.0)?;
        let chart = Bilinear::new(&positions, &corners).map_err(|e| format!("{e:?}"))?;
        let from = m.get("from").map(|_| ints(m, "from")).transpose()?;
        if from.as_ref().is_some_and(|from| from.len() != corners.len()) {
            return Err("from: not one for each face".into());
        }
        // A smooth map: its chart made from the mesh itself
        let smooth = match m.get("chart").and_then(|c| c.as_str()).unwrap_or("bilinear") {
            "bilinear" => None,
            _ => {
                mesh.subdivided();
                Some(smooth.map_or_else(|| SmoothChart::of(&positions, &corners), Ok)?)
            }
        };
        // (a smooth chart's search goes by its faces' polynomials, the export's)
        let fitted = data.get("search").filter(|s| s.is_object());
        let search = Search {
            middle: triples(&floats(m, "middle")?),
            radius: floats(m, "radius")?,
            order: fitted.and_then(|s| s.get("order")).and_then(|o| o.as_u64()).unwrap_or(0) as usize,
            patches: fitted.map(|s| floats(s, "patches")).transpose()?,
            far: Default::default(),
            bent: Default::default(),
        };
        let w = field(data, "world")?;
        let world_text = field(w, "text")?.as_str().ok_or("the world's text")?.to_string();
        let (rho, k) = (number(w, "rho")?, number(w, "k")? as i64);
        if k < 2 {
            return Err("levels split fewer than 2 ways".into());
        }
        World::from_text(&world_text, rho, k, &mesh).ok_or("a world the mesh can't make")?;
        let faces = field(data, "faces")?;
        let rule = field(data, "rule")?;
        // (along a border between quads and triangles the surface has exact points only where a split puts a vertex, at
        // halves, quarters and so on: a 3 x 3 lattice's, or a rule's, aren't there)
        if smooth.as_ref().is_some_and(|s| s.chart.border) && (k & (k - 1) != 0 || rule.get("name").is_some()) {
            return Err("a smooth surface with borders takes levels split 2 x 2 (or 4 x 4, 8 x 8 ...) only".into());
        }
        // A substitution rule's map (its rule by name): its own faces and motif; no cells' tables, bars or pieces
        let mut rule_floor = match rule.get("name").and_then(|n| n.as_str()) {
            Some(name) => Some(rule_floor(name, faces, field(data, "motif")?, corners.len())?),
            None => None,
        };
        // (a rule drawn on faces it can't be: a rhomb rule's data on a triangle is refused, not drawn wrong)
        if let Some(floor) = &rule_floor {
            floor.faces.fits(&mesh)?;
        }
        let cells = rule_floor.is_none();
        let none = Value::Null;
        let b = if cells { field(data, "bars")? } else { &none };
        let cores = if cells { field(b, "cores")? } else { &none };
        let mut motif = CellMotif::default();
        for item in if cells { field(data, "pieces")?.as_array().ok_or("pieces: not a list")?.as_slice() } else { &[] }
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
        let k_ = field(data, "constants")?;
        let tunables = tunables(k_)?;
        let measures = floats(k_, "measures")?;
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
        // A rule's map with frames: the lattice they stand on, made once
        if let Some(floor) = rule_floor.as_mut().filter(|_| data.get("frames").is_some_and(|f| !f.is_null())) {
            let made = sub_pieces::lattice(floor.rule, &mesh, &floor.faces, floor.labels.as_ref())
                .map_err(|e| format!("the frames' lattice: {}", e.0))?;
            floor.lattice = Some(made);
        }
        Ok(Surface {
            places: Default::default(),
            surface_worlds: Default::default(),
            frame: std::thread::current().id(),
            corners,
            from,
            mesh,
            chart,
            smooth,
            search,
            text: world_text,
            rho,
            k,
            corner_edges: floats(data, "corner_edges")?,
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
            tunables,
            fade_grain: number(k_, "fade_grain")?,
            fade_steps: number(k_, "fade_steps")?,
            recenter_units: number(k_, "recenter_units")?,
            recenter_heights: number(k_, "recenter_heights")?,
            constants,
            rule_floor,
        })
    }
}
