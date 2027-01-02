//! A land's ground (the engine's march::land) on the graphics chip, which works it out itself (land.glsl) and keeps it in
//! pictures a layer a level: squares of points about the drone's camera, for the rays of march_land.gdshaderinc. The
//! flight's own squares (Land::about()) are the same ground to the last digit, but far smaller: a picture wants a point a
//! pixel, and for a million points a processor's core takes some tenths of a second.
//!
//! Each frame, right before it's drawn, each level's square is moved about the camera and only what came in by that is
//! worked out (the engine's Window), the coarsest first, as each is made from the one before; so many points a frame at
//! most. The coarsest that's kept is the flight's own, handed over: all the finer ones come from it.
//!
//! The finest level has steps no bigger than a pixel is where the ground is nearest. Around it each level's square is twice
//! as wide as the last one's, so with SIZE points a side a step is about a pixel or two wherever it's seen from above,
//! and the finest are there before they're needed.

use eternal_tide_engine::march::land::point::level_seed;
use eternal_tide_engine::march::land::window::{CELL, Patch, Window};
use eternal_tide_engine::march::land::{Land, View};
use godot::classes::rendering_device::{DataFormat, ShaderStage, TextureType, TextureUsageBits, UniformType};
use godot::classes::{
    RdShaderSource, RdTextureFormat, RdTextureView, RdUniform, RenderingDevice, RenderingServer, Texture2DArrayRd,
};
use godot::prelude::*;

/// Points a side of a level's square, and how many levels are kept (the shader's MOST_RINGS)
const SIZE: i32 = 1024;
const LAYERS: usize = 16;
/// The most points worked out a frame: in flight, where the picture is LATE levels behind what it wants (the drone was put
/// somewhere else), and as a map opens, when it may take a while
const POINTS: i64 = 1 << 18;
const LATE_POINTS: i64 = 1 << 21;
const FIRST_POINTS: i64 = 1 << 24;
const LATE: usize = 2;
/// A level whose square isn't whole yet is drawn all the same once it reaches this far
const ENOUGH: i32 = 3 * SIZE / 8;
/// The next finer level is worked out ahead from where the finest one's steps are this share of a pixel
const AHEAD: f64 = 0.75;
/// What land.glsl does (its names)
const GROW: u32 = 0;
const SEED: u32 = 1;
const OWN_TOPS: u32 = 2;
const ALL_TOPS: u32 = 3;

/// Which level a layer has, and its square
#[derive(Clone, Copy, PartialEq)]
struct Layer {
    level: usize,
    window: Window,
    /// Whether the square is as wide as it can be
    whole: bool,
}

/// One run of land.glsl over some points or cells: its Job
struct Job([u32; 16]);

impl Job {
    fn new(what: u32, area: Patch, layer: usize, other: Option<(usize, Patch)>) -> Job {
        let (other, its) = other.map_or((-1, Patch::default()), |(other, its)| (other as i32, its));
        let [wide, its_wide] = [area.wide, its.wide].map(|wide| wide.map(|w| w as u32));
        let (low, its_low) = (area.low, its.low);
        let [x, y] = low;
        Job([
            x,
            y,
            wide[0],
            wide[1],
            what,
            layer as u32,
            other as u32,
            0,
            0,
            0,
            0,
            0,
            its_low[0],
            its_low[1],
            its_wide[0],
            its_wide[1],
        ])
    }

    /// more, base, seed, cut and hold
    fn with(mut self, numbers: [u32; 5]) -> Job {
        self.0[7..12].copy_from_slice(&numbers);
        self
    }

    /// How many groups of 8 by 8 it takes
    fn groups(&self) -> [u32; 2] {
        [self.0[2].div_ceil(8), self.0[3].div_ceil(8)]
    }
}

/// A patch in cells
fn cells(patch: Patch) -> Patch {
    Patch { low: patch.low.map(|x| x / CELL as u32), wide: patch.wide.map(|w| w / CELL) }
}

/// What the shaders go by (march_land.gdshaderinc's uniforms of these names)
#[derive(Default)]
pub struct Rings {
    pub eye: Vec<[f64; 4]>,
    pub whole: Vec<i32>,
    pub held: Vec<[f64; 4]>,
    pub level: Vec<i32>,
}

impl Rings {
    /// As many as the shaders have room for
    pub fn fill(&mut self) {
        self.eye.resize(LAYERS, [0.0; 4]);
        self.whole.resize(4 * LAYERS, 0);
        self.held.resize(LAYERS, [0.0; 4]);
        self.level.resize(LAYERS, 0);
    }
}

pub struct Ground {
    device: Gd<RenderingDevice>,
    shader: Rid,
    pipeline: Rid,
    /// Heights, lines, each cell's own highest and the highest with the finer levels'
    pictures: [Rid; 4],
    seeds: Rid,
    bound: Rid,
    shown: [Gd<Texture2DArrayRd>; 3],
    layers: [Option<Layer>; LAYERS],
    /// The finest level drawn last (None: nothing yet), and all of those, the finest first
    finest: Option<usize>,
    drawn: Vec<Layer>,
}

impl Ground {
    /// None where there's no such chip to ask (a run without a screen)
    pub fn new(land: &Land) -> Result<Option<Ground>, String> {
        let Some(mut device) = RenderingServer::singleton().get_rendering_device() else { return Ok(None) };
        let mut source = RdShaderSource::new_gd();
        source.set_stage_source(ShaderStage::COMPUTE, include_str!("land.glsl"));
        let compiled = device.shader_compile_spirv_from_source(&source).ok_or("land.glsl: not compiled")?;
        let error = compiled.get_stage_compile_error(ShaderStage::COMPUTE);
        if !error.is_empty() {
            return Err(format!("land.glsl: {error}"));
        }
        let shader = device.shader_create_from_spirv(&compiled);
        let pipeline = device.compute_pipeline_create(shader);
        let pictures = [SIZE, SIZE, SIZE / CELL, SIZE / CELL].map(|size| {
            let mut format = RdTextureFormat::new_gd();
            format.set_format(DataFormat::R32_SFLOAT);
            format.set_texture_type(TextureType::TYPE_2D_ARRAY);
            format.set_width(size as u32);
            format.set_height(size as u32);
            format.set_array_layers(LAYERS as u32);
            format.set_usage_bits(
                TextureUsageBits::STORAGE_BIT
                    | TextureUsageBits::SAMPLING_BIT
                    | TextureUsageBits::CAN_COPY_FROM_BIT
                    | TextureUsageBits::CAN_COPY_TO_BIT,
            );
            let picture = device.texture_create(&format, &RdTextureView::new_gd());
            device.texture_clear(picture, Color::BLACK, 0, 1, 0, LAYERS as u32);
            picture
        });
        let seeds = device.storage_buffer_create(8 * land.island.grid.len().max(128 * 128) as u32);
        let bindings =
            pictures.iter().map(|id| (UniformType::IMAGE, id)).chain([(UniformType::STORAGE_BUFFER, &seeds)]);
        let uniforms: Array<Gd<RdUniform>> = bindings
            .enumerate()
            .map(|(binding, (kind, id))| {
                let mut uniform = RdUniform::new_gd();
                uniform.set_uniform_type(kind);
                uniform.set_binding(binding as i32);
                uniform.add_id(*id);
                uniform
            })
            .collect();
        let bound = device.uniform_set_create(&uniforms, shader, 0);
        if [shader, pipeline, seeds, bound].iter().chain(&pictures).any(|id| id.is_invalid()) {
            return Err("the land's pictures can't be made on this graphics chip".into());
        }
        let shown = [pictures[0], pictures[1], pictures[3]].map(|picture| {
            let mut shown = Texture2DArrayRd::new_gd();
            shown.set_texture_rd_rid(picture);
            shown
        });
        Ok(Some(Ground {
            device,
            shader,
            pipeline,
            pictures,
            seeds,
            bound,
            shown,
            layers: [None; LAYERS],
            finest: None,
            drawn: Vec::new(),
        }))
    }

    /// Its pictures under the names the shaders have for them
    pub fn shown(&self) -> [(&'static str, Variant); 3] {
        let [ground, lines, tops] = self.shown.each_ref().map(|shown| shown.to_variant());
        [("ground", ground), ("lines", lines), ("tops", tops)]
    }

    /// The squares moved about a view's eye, where a pixel is so many radians, and what the shaders go by then
    pub fn follow(&mut self, land: &Land, view: &View, pixel: f64) -> Rings {
        if view.outside {
            return Rings::default();
        }
        let last = view.levels.len() - 1;
        let far = view.away().unwrap_or(view.eyes[0].sea / view.eyes[0].unit).max(1e-300);
        // The coarsest whose steps are no more than a pixel where the ground is nearest
        let finer = (1.0 / (far * pixel * view.eyes[last].unit)).log2();
        let finest = (last as f64 + finer.ceil()).clamp(0.0, (last + 8) as f64) as usize;
        let ahead = ((finer - finer.ceil()).exp2() * 1.0 > AHEAD) as usize;
        let first = (finest + 2).saturating_sub(LAYERS);
        let knobs = &land.knobs;
        let mut most = match self.finest {
            None => FIRST_POINTS,
            Some(drawn) if drawn + LATE <= finest => LATE_POINTS,
            Some(_) => POINTS,
        };
        // Runs that may go side by side, each lot after the last
        let mut lots: Vec<Vec<Job>> = Vec::new();
        let mut told = Vec::new();
        for level in first..=finest + ahead {
            let (slot, eye) = (level % LAYERS, view.eye(level));
            let had = self.layers[slot].filter(|layer| layer.level == level);
            let mut layer = had.unwrap_or(Layer { level, window: Window::new(SIZE), whole: false });
            if level == first {
                let its = &view.levels[level.min(last)];
                if had.is_none() || layer.window.held != its.window.held || layer.window.base != its.window.base {
                    let bytes: Vec<u8> = its.grid.iter().flatten().flat_map(|x| x.to_le_bytes()).collect();
                    self.device.buffer_update(
                        self.seeds,
                        0,
                        bytes.len() as u32,
                        &PackedByteArray::from(bytes.as_slice()),
                    );
                    layer.window = Window { size: SIZE, ..its.window };
                    let of = Patch { low: [0; 2], wide: [its.window.size; 2] };
                    lots.push(vec![Job::new(SEED, its.window.held, slot, Some((0, of)))]);
                    told.push((slot, its.window.held, its.window.held));
                }
                layer.whole = true;
            } else {
                let parent = (level - 1) % LAYERS;
                let before = self.layers[parent].map_or(Window::new(SIZE), |layer| layer.window);
                let known = before.held.children().unwrap_or_default();
                let patches = layer.window.follow(eye.whole, Some(known), &mut most);
                layer.whole = most > 0;
                let more = before.base.wrapping_mul(2).wrapping_sub(layer.window.base);
                let numbers =
                    [more, layer.window.base, level_seed(knobs, level as u32), knobs.cut as u32, knobs.hold as u32];
                let of = cells(before.held);
                lots.push(patches.iter().map(|p| Job::new(GROW, *p, slot, Some((parent, of))).with(numbers)).collect());
                told.extend(patches.iter().map(|patch| (slot, *patch, layer.window.held)));
            }
            self.layers[slot] = Some(layer);
        }

        // Those drawn, and the highest of every cell of theirs: a coarser one's with the finer ones' in it
        let enough = |layer: &Layer| {
            let whole = view.eye(layer.level).whole;
            layer.whole || layer.window.reach([whole[0], whole[1]]) >= ENOUGH
        };
        let kept = (first..=finest).rev().filter_map(|level| self.layers[level % LAYERS]);
        // (and every one coarser than one that's drawn: its cells' highest are told by the next finer one's)
        let drawn: Vec<Layer> =
            kept.skip_while(|layer| layer.window.held.wide[0] <= 2 * CELL || !enough(layer)).collect();
        self.finest = Some(drawn.first().map_or(0, |layer| layer.level));
        // (one may be drawn at last whose points were all there before)
        let changed = !told.is_empty() || !drawn.iter().map(|d| d.level).eq(self.drawn.iter().map(|d| d.level));
        lots.push(
            told.into_iter()
                .map(|(slot, patch, held)| Job::new(OWN_TOPS, told_anew(patch, held), slot, None))
                .collect(),
        );
        let mut finer: Option<Layer> = None;
        for layer in &drawn {
            let other = finer.map(|finer| (finer.level % LAYERS, cells(finer.window.held)));
            // (the finer's base over this one's, in the finer's steps)
            let more = finer.map_or(0, |finer| finer.window.base.wrapping_sub(layer.window.base.wrapping_mul(2)));
            let of = cells(layer.window.held);
            lots.push(vec![Job::new(ALL_TOPS, of, layer.level % LAYERS, other).with([more, 0, 0, 0, 0])]);
            finer = Some(*layer);
        }
        if changed {
            self.run(&lots);
        }

        self.drawn = drawn;
        let mut rings = Rings::default();
        for layer in &self.drawn {
            let (eye, held) = (view.eye(layer.level), layer.window.held);
            let over = eye.whole[2].wrapping_sub(layer.window.base) as i32 as f64 + eye.part[2];
            rings.eye.push([eye.part[0], eye.part[1], over, eye.unit]);
            rings.whole.extend(eye.whole.map(|x| x as i32));
            rings.whole.push((layer.level % LAYERS) as i32);
            // (but for a cell at each edge: what's beside a place in it is there too)
            let edge = |k: usize, past: i32| {
                let at = held.low[k].wrapping_add_signed(past).wrapping_sub(eye.whole[k]) as i32;
                (at as f64 - eye.part[k]) / eye.unit
            };
            let [wide, high] = held.wide;
            rings.held.push([edge(0, CELL), edge(1, CELL), edge(0, wide - CELL), edge(1, high - CELL)]);
            rings.level.push(layer.level as i32);
        }
        rings
    }

    fn run(&mut self, lots: &[Vec<Job>]) {
        let list = self.device.compute_list_begin();
        self.device.compute_list_bind_compute_pipeline(list, self.pipeline);
        self.device.compute_list_bind_uniform_set(list, self.bound, 0);
        for lot in lots.iter().filter(|lot| !lot.is_empty()) {
            for job in lot {
                let bytes: Vec<u8> = job.0.iter().flat_map(|x| x.to_le_bytes()).collect();
                self.device.compute_list_set_push_constant(list, &PackedByteArray::from(bytes.as_slice()), 64);
                let [x, y] = job.groups();
                self.device.compute_list_dispatch(list, x, y, 1);
            }
            self.device.compute_list_add_barrier(list);
        }
        self.device.compute_list_end();
    }

    /// A test's: how many of the cells there are to draw by, and how many of them have another highest point than theirs
    /// and the finer levels' are
    pub fn tops_told(&mut self) -> [i64; 2] {
        let (mut count, mut wrong) = (0, 0);
        let side = (SIZE / CELL) as u32;
        let in_grid = |x: u32, y: u32, size: u32| ((y & (size - 1)) * size + (x & (size - 1))) as usize;
        let mut finer: Option<(Layer, PackedFloat32Array)> = None;
        for layer in self.drawn.clone() {
            let [high, tops] = [0, 3].map(|k| {
                self.device.texture_get_data(self.pictures[k], (layer.level % LAYERS) as u32).to_float32_array()
            });
            let held = cells(layer.window.held);
            // (but for those at the edges, which no ray goes by)
            for (x, y) in (1..held.wide[1] - 1).flat_map(|y| (1..held.wide[0] - 1).map(move |x| (x, y))) {
                let [x, y] = [held.low[0].wrapping_add_signed(x), held.low[1].wrapping_add_signed(y)];
                let points = (0..=CELL as u32).flat_map(|j| (0..=CELL as u32).map(move |i| (i, j)));
                let own = points.map(|(i, j)| {
                    high[in_grid((x * CELL as u32).wrapping_add(i), (y * CELL as u32).wrapping_add(j), SIZE as u32)]
                });
                let mut top = own.fold(f32::MIN, f32::max);
                if let Some((its, tops)) = &finer {
                    let held = cells(its.window.held);
                    let more = its.window.base.wrapping_sub(layer.window.base.wrapping_mul(2)) as i32 * 256;
                    for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| (2 * x + i, 2 * y + j)) {
                        let there =
                            |at: u32, k: usize| at.wrapping_sub(held.low[k]) & 0x1FFF_FFFF < held.wide[k] as u32;
                        if there(x, 0) && there(y, 1) {
                            top = top.max(0.5 * (tops[in_grid(x, y, side)] + more as f32));
                        }
                    }
                }
                count += 1;
                wrong += (tops[in_grid(x, y, side)] != top) as i64;
            }
            finer = Some((layer, tops));
        }
        [count, wrong]
    }

    /// A test's: how many of the points that the flight has too there are, and how many of them differ
    pub fn held_against(&mut self, view: &View) -> [i64; 2] {
        let (mut count, mut wrong) = (0, 0);
        for (level, its) in view.levels.iter().enumerate() {
            let slot = level % LAYERS;
            let Some(layer) = self.layers[slot].filter(|layer| layer.level == level) else { continue };
            let [high, lines] =
                [0, 1].map(|k| self.device.texture_get_data(self.pictures[k], slot as u32).to_float32_array());
            let (held, own) = (its.window.held, layer.window.held);
            let more = its.window.base.wrapping_sub(layer.window.base) as i32 as i64 * 256;
            for (x, y) in (0..held.wide[1]).flat_map(|y| (0..held.wide[0]).map(move |x| (x, y))) {
                let at = [held.low[0].wrapping_add_signed(x), held.low[1].wrapping_add_signed(y)];
                if (0..2).any(|k| at[k].wrapping_sub(own.low[k]) >= own.wide[k] as u32) {
                    continue;
                }
                let in_grid = |size: i32| {
                    let [x, y] = at.map(|x| x as usize & (size as usize - 1));
                    y * size as usize + x
                };
                let [told, line] = its.grid[in_grid(its.window.size)];
                let slot = in_grid(SIZE);
                count += 1;
                wrong += (high[slot] as i64 != told as i64 + more || lines[slot] as i32 != line) as i64;
            }
        }
        [count, wrong]
    }
}

/// The cells that have points of a patch, those whose far edge they are too, of those that are there
fn told_anew(patch: Patch, held: Patch) -> Patch {
    let (patch, held) = (cells(patch), cells(held));
    let before = [0, 1].map(|k| (patch.low[k] != held.low[k]) as i32);
    Patch {
        low: [0, 1].map(|k| patch.low[k].wrapping_sub(before[k] as u32) & 0x1FFF_FFFF),
        wide: [0, 1].map(|k| patch.wide[k] + before[k]),
    }
}

impl Drop for Ground {
    fn drop(&mut self) {
        for shown in &mut self.shown {
            shown.set_texture_rd_rid(Rid::Invalid);
        }
        for id in [self.bound, self.pipeline, self.shader, self.seeds].into_iter().chain(self.pictures) {
            self.device.free_rid(id);
        }
    }
}
