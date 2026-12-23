//! ErSurfaceMap's readouts and what tests ask of it and set: the stats line and the trace, the floor's and the surface's
//! state as drawn (draw order, builds, rays), the frames' state, a tick's cost, and the test switches; a second
//! #[godot_api] block of the class's. Out of lib.rs (the code review's split of 16 December 2026), moved as it was.

use super::*;

#[godot_api(secondary)]
impl ErSurfaceMap {
    /// A test's (fly.gd's --replay-fly): a followed flight flown on from here, the drone this map's to fly again from the
    /// pose and velocity followed last. Its features start over (a followed drone's are held): a step at rest first
    /// has them measure from here, as the pilot's had from the step before, or the first step at the pilot's speed
    /// would be made whole, no nearer the surface than its share and never stopped at it (approach_share(),
    /// stop_at_surface(): from the last step's measure). The start menu's too (menu.gd)
    #[func]
    fn take_flight(&mut self) {
        self.following = false;
        self.drone.start_over();
        let velocity = self.drone.velocity();
        self.drone.set_velocity([0.0; 3]);
        self.fly_frame(&[], &BTreeMap::new(), eternal_return_core::features::STEP);
        self.drone.set_velocity(velocity);
    }

    /// Which side of the surface as it's drawn a ray from the camera that way (Godot's axes) meets first: 1 the side
    /// its polygons face (their corners counterclockwise), -1 the other, 0 if it meets none within the clip end. A
    /// test's: the side seen from where a flight starts, and after it (tests/fast_at_what_you_see.gd)
    #[func]
    fn side_met(&self, way: Vector3) -> i64 {
        let w = map_axes(way);
        let length = (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt();
        let Some(shown) = self.plain.rays.as_ref().filter(|shown| shown.scale > 0.0 && length > 0.0) else { return 0 };
        let from = self.drone.shown().position;
        let o = [0, 1, 2].map(|a| (from[a] - shown.base[a]) / shown.scale);
        let way = [w[0] / length, w[1] / length, w[2] / length];
        match shown.rays.first_facing(o, way, self.drone.features.clip_end / shown.scale) {
            Some((_, true)) => 1,
            Some((_, false)) => -1,
            None => 0,
        }
    }

    /// How far the camera is from the nearest point of the surface as it's drawn (map units; -1 with none drawn): a
    /// test's measure of how near any part of the body is (tests/nearest_part.gd)
    #[func]
    fn nearest_drawn(&self) -> f64 {
        let Some(shown) = self.plain.rays.as_ref().filter(|shown| shown.scale > 0.0) else { return -1.0 };
        let from = self.drone.shown().position;
        let o = [0, 1, 2].map(|a| (from[a] - shown.base[a]) / shown.scale);
        shown.rays.nearest(o, f64::INFINITY).map_or(-1.0, |(near, _)| near * shown.scale)
    }

    /// The map's own surface's builds so far: [how many, their time in all (ms), the longest (ms), the supplier's
    /// giving in them (ms)] (a test's: tests/frames_glide.gd)
    #[func]
    fn surface_builds(&self) -> PackedFloat64Array {
        let b = self.plain.builds;
        PackedFloat64Array::from(&[b.0 as f64, 1000.0 * b.1, 1000.0 * b.2, 1000.0 * b.3])
    }

    /// The floor levels shown now as the nodes have them, flat: each level's number, the log of its node's scale over
    /// k to its number (how many levels back its world is, times ln k, less its number's: a test tells from it which
    /// levels are kept from earlier worlds) and its material's draw order (render_priority), read off the nodes (a
    /// test's: the draw order must grow as the numbers fall, finest first)
    #[func]
    fn floor_drawn(&self) -> PackedFloat64Array {
        let ln_k = self.map.as_ref().map_or(0.0, |m| (m.k as f64).ln());
        let mut flat = Vec::new();
        for (d, node) in self.nodes.iter() {
            if !node.is_visible() {
                continue;
            }
            let order = patches::order_of(node.get_material_override());
            flat.extend([*d as f64, (node.get_scale().x as f64).ln() - *d as f64 * ln_k, order]);
        }
        // (and the levels drawn with no builds, patches.rs)
        for (d, order, size) in self.patches.drawn().into_iter().chain(self.sub_patches.drawn()) {
            flat.extend([d as f64, size.ln() - d as f64 * ln_k, order]);
        }
        PackedFloat64Array::from(flat.as_slice())
    }

    /// How far the drone has come down since each floor level drawn from a build was asked, in loops, flat as [level,
    /// loops]: log k of its height then, in today's map units (the node's scale), over its height now. A build's bars
    /// are cut for the drone SPLIT_AHEAD of the height it was asked at, so one drawn far past that is too coarse near
    /// the drone, and a jump is it swapped for a newer build (the triangles monkey's slow dive, 18 December 2026):
    /// tests/xr_loops.gd's XR LOOPS AGE reads it every frame, steadier than the jumps counted. A build made to hold
    /// (workers::held()) was asked at the lower height it's cut for: it starts as many loops under 0 as it's held
    /// (10 at most, k 2), and is due again a loop and a half to two over only if the drone keeps its course
    #[func]
    fn floor_ages(&self) -> PackedFloat64Array {
        let ln_k = self.map.as_ref().map_or(2f64.ln(), |m| (m.k as f64).ln());
        let mut flat = Vec::new();
        for (d, node) in self.nodes.iter() {
            if !node.is_visible() || self.patched.contains(d) {
                continue;
            }
            if let Some(from) = self.built_from.get(d) {
                let asked = from.ask.height * node.get_scale().x as f64;
                if asked > 0.0 && self.height > 0.0 {
                    flat.extend([*d as f64, (asked / self.height).ln() / ln_k]);
                }
            }
        }
        PackedFloat64Array::from(flat.as_slice())
    }

    /// The map's own surface's draw order (render_priority: the most of its whole and near parts; -1 with neither):
    /// after the floor's ordered levels, as tests/floor_order.gd holds it
    #[func]
    fn surface_priority(&self) -> i64 {
        [self.plain.whole.node.as_ref(), self.plain.near.node.as_ref()]
            .into_iter()
            .flatten()
            .filter_map(|node| node.get_material_override())
            .filter_map(|depth| depth.get_next_pass())
            .map(|lit| lit.get_render_priority() as i64)
            .max()
            .unwrap_or(-1)
    }

    /// How many triangles the map's own surface was last built with (-1 with none built): 0 is a surface that isn't
    /// there (a test's check: tests/surface_under_design.gd)
    #[func]
    fn surface_triangles(&self) -> i64 {
        self.plain.rays.as_ref().map_or(-1, |shown| shown.rays.triangles() as i64)
    }

    /// Whether the camera is under the surface (inside the body), as of the last point below found
    #[func]
    fn under(&self) -> bool {
        self.under
    }

    /// Whether a ray from the camera that way (Godot's axes) meets the map's surface within the clip end: what a click
    /// with the view that way would select (tests/click_what_you_see.gd holds it to the picture)
    #[func]
    fn points_at(&self, way: Vector3) -> bool {
        let w = map_axes(way);
        let length = (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt();
        length > 0.0 && self.meets([w[0] / length, w[1] / length, w[2] / length])
    }

    /// Where the view was a tick ago, seen from where it is now: [x, y, z, size], the camera's place then from its
    /// place now (Godot's axes, map units) and the drone's size then (map units of the world now a drone meter), both
    /// carried through any loop or recenter since (exactly: the world's own placing). Empty before a second tick, and
    /// across a world that couldn't be placed. A test draws the frame again from there (tests/xr_loops.gd): what
    /// differs from the frame before is what the map changed, the view's own motion taken out.
    #[func]
    fn view_before(&self) -> PackedFloat64Array {
        let (Some((before, size)), Some((now, _))) = (self.view_before, self.view_last) else {
            return PackedFloat64Array::new();
        };
        // (Godot's axes from the map's, as drone::godot_axes(), in doubles)
        let d = [0, 1, 2].map(|a| before[a] - now[a]);
        PackedFloat64Array::from(&[d[0], d[2], -d[1], size][..])
    }

    /// The frames' chunks a side (frames::set_grid(): a test's --frames-grid), for the maps loaded after, a sphere's
    /// too
    #[func]
    fn set_frames_grid(chunks: i64) {
        frames::set_grid(chunks.max(1) as usize);
    }

    /// How many of the frames' coarsest levels are kept whole, where they're small enough (1: the coarsest alone, as
    /// the add-on has it): the levels after it stand all over the body from the start, not only round the drone
    /// (a test's now: the panel's Whole Frame Levels till Piece Size, 16 December 2026, when one, the coarsest, became
    /// the rule; in the headset the next level whole had cost no frames, 7 December 2026, a third took up the budget in
    /// a dive and the finer levels reached next to nothing)
    #[func]
    fn set_frames_whole(&mut self, levels: i64) {
        self.frames_whole = levels.max(1);
    }

    /// Whether the frames are cut at their ground seen from under the surface (a test's: off shows what the cut is
    /// for, the frames drawn whole from there too)
    #[func]
    fn set_frames_cut(&mut self, cut: bool) {
        if let Some(frames) = self.frames.as_mut() {
            frames.set_cut(cut);
        }
    }

    /// The frames' level of detail in pixels of a headset's eye (a test's --frames-lod, in place of Plainer Far
    /// Arches'): how far a coarser solid's surface may be off from the full one's; 0 every piece in full
    #[func]
    fn set_frames_lod(&mut self, pixels: f64) {
        self.frames_host.set_lod(pixels);
    }

    /// The last tick in a line: world level, camera (map units), height, levels placed, where it stopped short
    #[func]
    fn trace(&self) -> GString {
        let c = self.drone.shown().position;
        GString::from(
            format!(
                "n {} camera ({:.4}, {:.4}, {:.4}) h {:.4} placed {} {}",
                self.levels, c[0], c[1], c[2], self.height, self.placed, self.stopped
            )
            .as_str(),
        )
    }

    /// The last tick's time (ms): the flight log's every frame (main.gd), without tick_cost()'s dictionary
    #[func]
    fn tick_ms(&self) -> f64 {
        1000.0 * self.cost.total
    }

    /// The last tick's cost (ms; tests/dive_cost.gd): its total, its parts (below, decide, finish, surface, world,
    /// writes, frames, ground) and the stretches between them no part timed (untimed_<its place in the tick>_<the
    /// part it came before>), the levels written and their triangles and time, the corners uploaded and their time (their
    /// bytes copied, taken by the renderer) and those left, the frames' writes, the drone's last frame (fly),
    /// and the frame thread's questions of a smooth chart asked again (retries) and their waits for the supplier's
    /// lock and its gives
    #[func]
    fn tick_cost(&self) -> VarDictionary {
        let c = &self.cost;
        let mut out = VarDictionary::new();
        out.set("total", 1000.0 * c.total);
        for (name, value) in crate::PARTS.iter().zip(c.parts) {
            out.set(*name, 1000.0 * value);
        }
        // (the stretches no part timed, each named for its place in the tick and the part it came before)
        for (k, (before, gap)) in c.untimed[..c.laps].iter().enumerate() {
            let name = crate::PARTS.get(*before as usize).copied().unwrap_or("end");
            out.set(format!("untimed_{k}_{name}").as_str(), 1000.0 * gap);
        }
        // (the ground part's own, on a substitution floor: its rungs cut, its near cuts, its supertiles placed)
        out.set("sub_rungs", 1000.0 * c.sub_cuts[0]);
        out.set("sub_near", 1000.0 * c.sub_cuts[1]);
        out.set("sub_placing", 1000.0 * self.sub_patches.placing);
        out.set("sub_meshes", 1000.0 * self.sub_patches.meshing);
        out.set("sub_meshes_at_once", self.sub_patches.meshed as f64);
        // (and a cells floor's: its near cuts, its patches placed, their meshes made)
        out.set("cells_near", 1000.0 * self.patches.spent);
        out.set("cells_placing", 1000.0 * self.patches.placing);
        out.set("cells_meshes", 1000.0 * self.patches.meshing);
        out.set("cells_meshes_at_once", self.patches.meshed as f64);
        out.set("written", c.written as i64);
        out.set("triangles", c.triangles as i64);
        out.set("write_set", 1000.0 * c.set);
        out.set("uploaded", c.uploaded as i64);
        out.set("upload", 1000.0 * c.upload);
        out.set("upload_copy", 1000.0 * c.copy);
        out.set("upload_take", 1000.0 * c.take);
        out.set("upload_waiting", c.waiting as i64);
        // (surfaces the renderer waited on the GPU to take, since the app started: mesh_data::STAGING)
        out.set("upload_waits", crate::mesh_data::waits() as i64);
        out.set("fly", 1000.0 * self.fly_spent);
        out.set("fly_calls", FLY_LAST.with(|c| c.get()) as f64);
        let (instanced, giant) = self.frames.as_ref().map_or((0.0, 0.0), |f| f.writes_ms());
        out.set("frames_instanced", instanced);
        out.set("frames_giant", giant);
        out.set("retries", c.asked.retries as i64);
        out.set("lock_wait", 1000.0 * c.asked.waited);
        out.set("give", 1000.0 * c.asked.given);
        out
    }

    /// The mesh layout this host writes levels in held against Godot's own conversion (mesh_data::check()): "" if
    /// they agree, else what differs
    #[func]
    fn check_mesh_data() -> GString {
        GString::from(mesh_data::check().as_str())
    }

    /// A line of what the floor is doing: levels drawn and waiting, builds waiting and under way, the tick's mean ms
    #[func]
    fn stats(&self) -> GString {
        let (drawn, ready) = self.floor.floor.records.summary();
        let (waiting, running) = self.workers.as_ref().map(|w| w.load()).unwrap_or((0, 0));
        let ms = if self.ticks > 0 { 1000.0 * self.spent / self.ticks as f64 } else { 0.0 };
        let frames = self.frames.as_ref().map_or(String::new(), |f| f.stats_text());
        // The floor's levels placed in the picture, and those drawn that show less than their colors (a level that's in
        // the picture but shows the floor's own color: the user's knot, 9 December 2026), as level:share
        let faint: Vec<String> =
            drawn.iter().filter(|l| l.1 && l.3 < 0.995).take(8).map(|l| format!("{}:{:.2}", l.0, l.3)).collect();
        let faint = if faint.is_empty() { String::new() } else { format!(" faint {}", faint.join(" ")) };
        let wanted_note = &self.wanted_note;
        // (the levels in the picture: the built ones and those drawn with no builds, or under a bar that holds the
        // view: a flight's report takes the floor for behind where the finest is short of what's wanted)
        let levels: std::collections::BTreeSet<i64> =
            drawn.iter().map(|d| d.0).chain(self.patched.iter().copied()).collect();
        // (whether the map is selected and auto scale on: a test drone that never shrank as it dived, 2 runs of 49 on
        // 12 December, said neither)
        let auto = self.live.flight.as_ref().map(|f| f.features.auto_scale).unwrap_or(false);
        // (and why not, when there's no flight or it hasn't started: the drone that never shrank, battery 31's
        // darb_torus floor dive, "selected false, auto scale off" all through with nothing more to go on)
        let why = match self.live.flight.as_ref() {
            Err(error) => format!(" (no flight: {})", if error.is_empty() { "none made" } else { error.as_str() }),
            Ok(_) if !self.started => " (not started)".to_string(),
            Ok(_) if self.following => " (following)".to_string(),
            Ok(_) => String::new(),
        };
        let selection = format!("selected {}, auto scale {}{why}", self.selected, if auto { "on" } else { "off" });
        let hidden = HIDDEN.each_ref().map(|n| n.load(std::sync::atomic::Ordering::Relaxed));
        let hidden = if hidden == [0, 0] {
            String::new()
        } else {
            format!(", hidden {} far, {} not a number", hidden[0], hidden[1])
        };
        let hidden = format!(
            "{hidden}, surfaces swapped {} whole {} near, tinted by {}",
            self.plain.whole.swaps,
            self.plain.near.swaps,
            self.tint_shown.map_or("none".to_string(), |(d, (strip, paint))| if strip {
                format!("{d}'s strip")
            } else {
                format!("{d}'s paint {paint}")
            })
        );
        let paced = self
            .pace
            .budget
            .map_or(String::new(), |ms| format!(", paced to {:.1} levels a second (budget {ms} ms)", self.pace.most));
        GString::from(format!(
            "n {} ({} loops, {} recenters), height {:.3e}, {selection}, levels {} (finest {:?}, placed {}{faint}, {wanted_note}), to write {}, builds waiting {} under way {} uploading {} ({} corners), tick {:.2} ms (below {:.2}, decide {:.2}, finish {:.2}, surface {:.2}, world {:.2}, writes {:.2}, ground {:.2}){frames}{hidden}{paced}",
            self.levels,
            self.loops,
            self.recenters,
            self.height,
            levels.len(),
            levels.last(),
            self.placed,
            ready.len(),
            waiting,
            running,
            self.uploads.len(),
            self.uploads.iter().filter_map(|p| p.upload()).map(|u| u.waiting()).sum::<usize>(),
            ms,
            1000.0 * self.parts[0] / self.ticks.max(1) as f64,
            1000.0 * self.parts[1] / self.ticks.max(1) as f64,
            1000.0 * self.parts[2] / self.ticks.max(1) as f64,
            1000.0 * self.parts[3] / self.ticks.max(1) as f64,
            1000.0 * self.parts[4] / self.ticks.max(1) as f64,
            1000.0 * self.parts[5] / self.ticks.max(1) as f64,
            1000.0 * self.parts[7] / self.ticks.max(1) as f64
        ).as_str())
    }

    /// How the frames' beams follow the floor as it's drawn, by level (tests/frames_bend.gd): for each level shown,
    /// [level, beams measured, the worst of (the middle's height over the floor less its ends' mean) over the beam's
    /// length, straight, then bent as drawn], beams within reach drone heights of the camera only
    #[func]
    fn frames_bend(&self, reach: f64) -> PackedFloat64Array {
        let mut out = Vec::new();
        let (Some(frames), Some(shown)) = (self.frames.as_ref(), self.plain.rays.as_ref().filter(|s| s.scale > 0.0))
        else {
            return PackedFloat64Array::from(out.as_slice());
        };
        let camera = self.drone.shown().position;
        let within = reach * self.height;
        let height = |at: V3| -> Option<f64> {
            let o = [0, 1, 2].map(|a| (at[a] - shown.base[a]) / shown.scale);
            shown.rays.nearest(o, f64::INFINITY).map(|(near, _)| near * shown.scale)
        };
        let mut worst: std::collections::BTreeMap<i64, (usize, f64, f64)> = std::collections::BTreeMap::new();
        for (level, length, [start, straight, bent, end]) in frames.beam_grounds() {
            let off = ((straight[0] - camera[0]).powi(2)
                + (straight[1] - camera[1]).powi(2)
                + (straight[2] - camera[2]).powi(2))
            .sqrt();
            if !(off <= within) || !(length > 0.0) {
                continue;
            }
            let (Some(a), Some(b), Some(s), Some(t)) = (height(start), height(end), height(straight), height(bent))
            else {
                continue;
            };
            let ends = 0.5 * (a + b);
            let e = worst.entry(level).or_insert((0, 0.0, 0.0));
            e.0 += 1;
            e.1 = e.1.max((s - ends).abs() / length);
            e.2 = e.2.max((t - ends).abs() / length);
        }
        for (level, (count, straight, bent)) in worst {
            out.extend([level as f64, count as f64, straight, bent]);
        }
        PackedFloat64Array::from(out.as_slice())
    }

    /// The arches drawn now to fly through, the nearest first (at most so many): those whose hole's middle is within so
    /// far of a place and whose radius is between these. Each: "at" (its middle), "through" and "up" (ways, their length
    /// 1), "radius", "level" and "color". The places are from the drone's camera, in Godot's axes and map units
    #[func]
    fn arches(&self, near: Vector3, within: f64, least: f64, most: f64, count: i64) -> Array<VarDictionary> {
        let mut out = Array::new();
        let frames = self.map.as_ref().and_then(|m| m.frames.as_ref()).zip(self.frames.as_ref());
        let Some((map, frames)) = frames else { return out };
        let camera = self.drone.shown().position;
        let from = map_axes(near);
        let near = [0, 1, 2].map(|a| camera[a] + from[a]);
        for arch in frames.arches(map, near, within, [least, most]).into_iter().take(count.max(0) as usize) {
            let phase = map.phase(arch.level);
            let color = map.colors.last().map(|c| c[phase % c.len()]).unwrap_or([0.8, 0.8, 0.8, 1.0]);
            let mut one = VarDictionary::new();
            one.set("at", godot_axes([0, 1, 2].map(|a| arch.middle[a] - camera[a])));
            one.set("through", godot_axes(arch.through).try_normalized().unwrap_or(Vector3::BACK));
            one.set("up", godot_axes(arch.up).try_normalized().unwrap_or(Vector3::UP));
            one.set("radius", arch.radius);
            one.set("level", arch.level);
            one.set("color", Color::from_rgba(color[0], color[1], color[2], 1.0));
            out.push(&one);
        }
        out
    }

    /// Places to keep hold of however far the drone goes and small it gets, in place of those before: each from the
    /// drone's camera (Godot's axes, map units) and a radius. marked_places() has them in their turn as the drone is now,
    /// in the units of now; empty if the world they were in can't be placed any more
    #[func]
    fn mark_places(&mut self, places: PackedVector4Array) {
        let camera = self.drone.shown().position;
        let placed = |p: &Vector4| {
            let from = map_axes(Vector3::new(p.x, p.y, p.z));
            ([0, 1, 2].map(|a| camera[a] + from[a]), p.w as f64)
        };
        self.marks = places.as_slice().iter().map(placed).collect();
    }

    #[func]
    fn marked_places(&self) -> PackedVector4Array {
        let camera = self.drone.shown().position;
        let from = |(place, radius): &(V3, f64)| {
            let at = godot_axes([0, 1, 2].map(|a| place[a] - camera[a]));
            Vector4::new(at.x, at.y, at.z, *radius as f32)
        };
        self.marks.iter().map(from).collect()
    }

    /// The 3D frames drawn now, as JSON (tests/sub_floor_flight.gd): each instanced level shown (its posts, beams and
    /// reach in cells: null if whole; what it was built from: its world, on a substitution map the drone's foot and the
    /// corner nearest it, and where it stands: floats as their 64 bits, which tools/sub_frames_compare.py builds again
    /// with the add-on's Python), each giant level drawn (its faces), the boundary between them, and the builds' numbers
    /// (window builds taken in, a substitution map's builds that found no corner near and are asked again, the longest
    /// build and tick in ms); null for a map with no frames
    #[func]
    fn frames_drawn(&self) -> GString {
        let drawn = self.frames.as_ref().map_or(serde_json::Value::Null, |f| f.drawn());
        GString::from(drawn.to_string().as_str())
    }

    /// The levels drawn now, as JSON (tests/sub_floor_flight.gd): the world (its text and levels), the camera and its
    /// height (map units), the clip end (map units: the sight is the map's window of it) and the Floor Detail, the builds
    /// waiting and under way, and each level drawn, coarsest first: whether it has an object, how much of its colors it
    /// shows, how many bars and triangles it drew, and what it was built from (its world's text, coarse or not, its
    /// middle and reach, the drone's height and foot, the camera it was cut for and the camera when it was asked, its
    /// outline reach). Floats as their 64 bits: the add-on's tools/sub_floor_compare.py builds the same levels again
    /// from them with its Python.
    #[func]
    fn levels_drawn(&self) -> GString {
        let bits = |p: &[f64]| p.iter().map(|x| x.to_bits()).collect::<Vec<u64>>();
        let (drawn, _ready) = self.floor.floor.records.summary();
        let (waiting, running) = self.workers.as_ref().map(|w| w.load()).unwrap_or((0, 0));
        let levels: Vec<serde_json::Value> = drawn
            .iter()
            .map(|(d, object, world, shown)| {
                let mut level = serde_json::json!({"d": d, "object": object, "world": world, "shown": shown});
                if let Some(from) = self.built_from.get(d) {
                    let a = &from.ask;
                    level["bars"] = from.bars.into();
                    level["triangles"] = from.triangles.into();
                    level["built"] = serde_json::json!({
                        "world": from.text, "coarse": a.coarse, "center": bits(&a.center), "reach": a.reach.to_bits(),
                        "height": a.height.to_bits(), "foot": bits(&a.foot), "camera": bits(&a.camera),
                        "asked_camera": bits(&from.camera), "outline_within": a.outline_within.to_bits(),
                    });
                }
                level
            })
            .collect();
        let camera = self.drone.shown().position;
        let out = serde_json::json!({
            "world": self.text, "levels": self.levels, "camera": bits(&camera), "height": self.height,
            "clip_end": self.drone.features.clip_end.to_bits(), "detail": self.detail,
            "waiting": waiting, "running": running, "drawn": levels,
        });
        GString::from(out.to_string().as_str())
    }
}
