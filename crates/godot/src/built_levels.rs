//! The floor's built levels (a cells map's levels where patches don't do, a substitution map's near its faces' sides):
//! each build as it lands on the workers, uploaded a few surfaces a tick, then written as a level's node and material.
//! Out of lib.rs (the code review's split of 16 December 2026), moved as it was.

use super::*;

/// A finished build on its way to the floor: its level, the world it was built in (its text), how long it ran (s),
/// and its mesh being uploaded (None if the floor no longer waits for it), record and what it was built from, or its
/// failure
pub(super) struct Pending {
    pub(super) d: i64,
    pub(super) text: String,
    pub(super) ran: f64,
    pub(super) result: Result<(Option<Upload>, eternal_return_engine::records::Built, BuiltFrom), ()>,
}

/// What a level written was built from (levels_drawn()): the build asked, the world it was built in (its text), the
/// camera when it was asked (map units then), and how many bars and triangles it drew
#[derive(Clone)]
pub(super) struct BuiltFrom {
    pub(super) ask: BuildAsk,
    pub(super) text: String,
    pub(super) camera: V3,
    pub(super) bars: usize,
    pub(super) triangles: usize,
}

impl Pending {
    pub(super) fn upload(&self) -> Option<&Upload> {
        self.result.as_ref().ok().and_then(|(upload, _, _)| upload.as_ref())
    }
}

impl ErSurfaceMap {
    /// A floor level's material (and the map's own surface's: surface_node()): the floor's shader, showing `shown` of
    /// its colors, in the floor's color
    pub(super) fn material(&self, shown: f64, floor: [f32; 4]) -> Gd<ShaderMaterial> {
        let mut material = ShaderMaterial::new_gd();
        material.set_shader(self.shader.as_ref().expect("made at ready"));
        material.set_shader_parameter("shown", &shown.to_variant());
        material.set_shader_parameter("floor_color", &linear_uniform(floor));
        material
    }

    /// Level d's finished build written as a mesh (none if it came out empty), showing shown of its colors
    /// (its mesh uploaded already, take_builds(); a level written again keeps its node and material, its colors'
    /// share set anew)
    pub(super) fn write_level(&mut self, map: &Map, d: i64, mesh: Option<Gd<ArrayMesh>>, triangles: usize, shown: f64) {
        let Some(mesh) = mesh else {
            if let Some(mut node) = self.nodes.remove(&d) {
                node.queue_free();
            }
            return;
        };
        let set = Instant::now();
        self.cost.written += 1;
        self.cost.triangles += triangles;
        let mut node = match self.nodes.get(&d) {
            Some(node) => node.clone(),
            None => {
                let mut node = MeshInstance3D::new_alloc();
                let mut material = self.material(shown, map.colors.floor);
                material.set_shader_parameter("table", &crate::patches::color_table(map, d));
                node.set_material_override(&material);
                self.base_mut().add_child(&node);
                self.nodes.insert(d, node.clone());
                node
            }
        };
        node.set_mesh(&mesh);
        self.floor_view.written(d, &mut node, &mesh);
        self.set_shown(d, shown);
        node.set_visible(false);
        self.cost.set += set.elapsed().as_secs_f64();
    }

    /// The builds finished since the last tick, handed to the floor once their meshes are uploaded (laid out on the
    /// workers, a few surfaces a tick here: the floor writes a level as soon as it has it, and a smooth map's level
    /// uploaded whole in one tick was 2 to 13 ms of it on this Mac), in the order they finished, a level's never
    /// before an earlier one of its own; those the floor still waits for (it takes in only those) kept to write
    pub(super) fn take_builds(&mut self) -> Vec<Finished> {
        self.floor_view.tick();
        let jobs: Vec<i64> = self.floor.floor.jobs.iter().map(|(d, _)| *d).collect();
        for done in self.workers.as_ref().map(|w| w.finished()).unwrap_or_default() {
            let result = match done.result {
                Ok((mesh, built, bars)) => {
                    let from =
                        BuiltFrom { ask: done.ask, text: done.text.clone(), camera: done.camera, bars, triangles: 0 };
                    let blank = self.floor_view.hands_over(self.nodes.get(&done.d), self.halved_since(done.d));
                    let upload = if blank { Upload::blank } else { Upload::new };
                    Ok((jobs.contains(&done.d).then(|| upload(mesh)), built, from))
                }
                Err(error) => {
                    godot_warn!("ErSurfaceMap: level {} failed: {error}", done.d);
                    Err(())
                }
            };
            self.uploads.push_back(Pending { d: done.d, text: done.text, ran: done.ran, result });
        }
        // A surface a tick, more while a lot waits: all of it in UPLOAD_TICKS ticks. The builds of levels that aren't
        // in the picture yet first, then the rest as they finished. In a fast dive half the levels wanted are in this
        // line at once, built again as the drone moves on, and a new fine level waited its turn behind them, ten
        // ticks: the Penrose plane at 50 levels a second was drawn 8 to 11 levels short of what it wanted, its
        // pattern gone from a fifth of the frames (the Mac battery's fast dive, 11 December 2026). (More surfaces a
        // tick stalled the renderer past two, uploads for 1.5 ms of every tick taking 10: its staging outgrown,
        // mesh_data::STAGING, since grown ahead. Tried again on 19 December 2026, all of it in 4 ticks: the smooth
        // triangles monkey's dives jumped no less, 0 of 8 over 2% either way, and its 3 heights a second dive's
        // frames were 15.2 ms where they are 12.6.)
        let began = Instant::now();
        let waiting: usize = self.uploads.iter().filter_map(|p| p.upload()).map(|u| u.waiting()).sum();
        let budget = mesh_data::CHUNK.max(waiting / UPLOAD_TICKS);
        let mut uploaded = 0;
        let mut order: Vec<usize> = (0..self.uploads.len()).collect();
        // (and before either, the ones of a surface or less: a coarse level's few bars, in at once whatever waits, where
        // one of 21 corners waited 200 ms behind a fine level's 400,000)
        order.sort_by_key(|&at| {
            let pending = &self.uploads[at];
            (
                pending.upload().is_some_and(|upload| upload.waiting() > mesh_data::CHUNK),
                self.nodes.contains_key(&pending.d),
            )
        });
        for at in order {
            let Ok((Some(upload), _, _)) = &mut self.uploads[at].result else { continue };
            while uploaded < budget {
                let (corners, copied, taken) = upload.step();
                if corners == 0 {
                    break;
                }
                uploaded += corners;
                self.cost.copy += copied;
                self.cost.take += taken;
            }
            if uploaded >= budget {
                break;
            }
        }
        self.cost.uploaded += uploaded;
        self.cost.waiting = waiting - uploaded.min(waiting);
        self.cost.upload += began.elapsed().as_secs_f64();
        let (mut finished, mut held, mut kept) = (Vec::new(), Vec::new(), std::collections::VecDeque::new());
        for pending in self.uploads.drain(..) {
            let uploaded = pending.upload().is_none_or(|u| u.finished().is_some());
            if !uploaded || held.contains(&pending.d) {
                held.push(pending.d);
                kept.push_back(pending);
                continue;
            }
            match pending.result {
                Ok((upload, built, from)) => {
                    if let Some(mut upload) = upload
                        && jobs.contains(&pending.d)
                    {
                        let triangles = upload.triangles();
                        let own = upload.finished().flatten();
                        // (a build's small pieces, for those outside the view to be left out: floor_view.rs)
                        if let (Some(own), Some(pieces)) = (&own, upload.pieces()) {
                            self.floor_view.ready(pending.d, own, pieces);
                        }
                        self.ready.insert(pending.d, (own, triangles, BuiltFrom { triangles, ..from }));
                    }
                    finished.push(Finished::Built {
                        d: pending.d,
                        world: pending.text.into(),
                        built: Box::new(built),
                        ran: Some(pending.ran),
                    });
                }
                Err(()) => finished.push(Finished::Failed { d: pending.d }),
            }
        }
        self.uploads = kept;
        finished
    }

    /// How many times the drone's height has halved since level d's build was asked, by the height it was asked for (a
    /// build made to last (workers::held()): the lower one it's cut for, so it begins under 0)
    pub(super) fn halved_since(&self, d: i64) -> Option<f64> {
        // (the node's own scale is the world's before in a tick that begins with a loop)
        let asked = self.built_from.get(&d)?.ask.height * self.floor_view.scale_of(d)?;
        (asked > 0.0 && self.height > 0.0).then(|| (asked / self.height).log2())
    }

    pub(super) fn set_shown(&mut self, d: i64, shown: f64) {
        if let Some(node) = self.nodes.get(&d)
            && let Some(material) = node.get_material_override()
        {
            material.cast::<ShaderMaterial>().set_shader_parameter("shown", &shown.to_variant());
        }
    }
}
