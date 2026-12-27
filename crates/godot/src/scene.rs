//! A Blender scene of objects flown in Godot: the node ErScene loads what the add-on's tools/export_scene.py wrote
//! (the meshes as glTF, each object's place and color, the triangles, the scene's flight) and flies the engine's drone
//! through it (drone::Drone: the core's physics and flight features) as ErSurfaceMap flies a map's, the same calls for
//! the fly script.
//!
//! The objects hang under one stage node, each placed about a base point in f64; the stage moves about the camera every
//! frame, and the base moves to the camera only when it's gone REBASE clip starts from it (the objects placed again
//! then), so a frame writes one transform however many objects there are, and a tiny object stays steady beside one
//! 10^15 times its size. The nearest geometry (auto scale's, tidal lock's and gravity's with their Mesh settings) is
//! the triangles' nearest point (closest::Triangles), and a step through a surface is the first triangle a ray along it
//! hits (stop at surface). Auto scale measures to the selected object: its origin, or with the scene's Mesh setting
//! the nearest point of its own surface (Around::measure()); orbit and zoom turn and scale about its origin; the click selects what the
//! view points at (the first triangle a ray from the camera hits). Each object takes its color (the palette's for its size's power of two) with
//! dark outlines. The drone stops SURFACE_FLOOR of an object's size off its surface: a mesh's corners are float32 in
//! its own units, so a face of an object 10^15 across can't be drawn a hair from the camera (nearer, the screen went
//! black).
//!
//! Objects can share a mesh (the exporter gives those alike one), whose levels of detail are made once (shapes.rs): a
//! flat-shaded one's over one corner a place, or it has none to speak of (flat.rs). In a scene of more than LINED_MOST
//! triangles a big mesh is also kept in parts (parts.rs), drawn in its place from near by (Cut), and what nobody can see
//! is left out: far sides, and what's behind a wall (seen.rs).

mod closed;
mod flat;
mod parts;
mod seen;
mod shapes;

use crate::drone::GodotDrone;
use crate::drone::{self, Drone, godot_axes, map_axes, overrides};
use crate::edges;
use crate::map::{Configs, Live, Sky, color, configs, field, floats, sky};
use eternal_return_core::Quat;
use eternal_return_core::features::{Surroundings, Target};
use eternal_return_engine::chart::V3;
use eternal_return_engine::closest::Triangles;
use godot::classes::file_access::ModeFlags;
use godot::classes::{
    ArrayMesh, DirAccess, FileAccess, GltfDocument, GltfState, INode3D, MeshInstance3D, Node, Node3D, PackedScene,
    ResourceLoader, ResourceSaver, Shader, ShaderMaterial,
};
use godot::prelude::*;
use seen::{Coats, Drawn, Seen};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

/// Select Nearest: how often the nearest object is looked for (s), and how much nearer than the selected one another has
/// to be to take over (a share of its distance), as the add-on's (flight.py's NEAREST_EVERY, NEAREST_MARGIN)
const NEAREST_EVERY: f64 = 0.1;
const NEAREST_MARGIN: f64 = 0.1;
/// The most triangles of objects selected before kept ready to be searched, in all (some 100 bytes each)
const OWN_KEPT: usize = 500_000;

/// How near the drone comes to a surface, in its object's sizes: float32 corners are about 6e-8 of the object's size
/// apart at worst, so a face this near is still drawn where it is
const SURFACE_FLOOR: f64 = 1e-5;

/// The objects are placed again about the camera when it's this many clip starts from where they were placed about:
/// the stage's offset (float32, good to 6e-8 of itself) is then never more than a ten-thousandth of a clip start off
const REBASE: f64 = 1e3;

/// OBJECT lit by a MatCap instead (look.gdshaderinc's er_look_with(): unshaded, the color times the MatCap's diffuse
/// layer plus its specular one, the sun's term where the scene has a sun). By the mesh's own normal, a face seen from
/// behind too, as Blender 5.2's Solid view lights it (a plane drawn there from both sides, 23 December 2026): Godot
/// turns a back face's toward the camera, and OBJECT a flat one's, so there it's turned back
fn looked_object() -> String {
    OBJECT
        .replacen("render_mode ", "render_mode unshaded, ", 1)
        .replacen(
            "#include \"res://fog.gdshaderinc\"",
            "#include \"res://fog.gdshaderinc\"\n#include \"res://look.gdshaderinc\"\nuniform sampler2D matcap_diffuse : filter_linear, repeat_disable;\nuniform sampler2D matcap_shine : filter_linear, repeat_disable;\nuniform float matcap_specular = 0.0;",
            1,
        )
        .replacen(
            "    ALBEDO = object_color.rgb * fog.tint;",
            "    NORMAL = FRONT_FACING ? NORMAL : -NORMAL;\n    ALBEDO = er_look_with(object_color.rgb, NORMAL, VERTEX, INV_VIEW_MATRIX, matcap_diffuse, matcap_shine, matcap_specular) * fog.tint;",
            1,
        )
        // (an unshaded material's roughness is free to say which object it is: util.rs's numbered())
        .replacen("    ROUGHNESS = 0.45;\n", "", 1)
}

/// The objects' material: the object's color (Blender's Solid mode's, as the export has it), a little metallic and
/// glossy, a little of its own light, both sides (flown inside an object, its inside shows, shaded: Blender's Solid mode,
/// no backface culling); the fog in it (the Godot project's fog.gdshaderinc). The render modes as a
/// StandardMaterial3D's (Godot's defaults for a shader differ: up to 14 levels darker or lighter on some faces)
const OBJECT: &str = "shader_type spatial;
render_mode blend_mix, depth_draw_opaque, cull_disabled, diffuse_burley, specular_schlick_ggx;
#include \"res://fog.gdshaderinc\"
uniform vec4 object_color : source_color;
uniform float glow = 0.18;
// (which object it is, for the outlines: util.rs's numbered())
uniform float object_number = 0.0;
// A flat-shaded object: each face's own normal (from how the position changes across the pixel), toward the camera:
// its coarser levels of detail share the full mesh's vertices, whose normals are other faces'. Not where the vertices
// are black: a level that stands for faces smaller than a pixel, which its own normals go from one to the other of
// (shapes.rs)
uniform bool flat_faces = false;
void fragment() {
    if (flat_faces && COLOR.r > 0.5) {
        vec3 face = normalize(cross(dFdx(VERTEX), dFdy(VERTEX)));
        NORMAL = dot(face, VERTEX) > 0.0 ? -face : face;
    }
    ErMaterialFog fog = er_material_fog(VERTEX, INV_VIEW_MATRIX);
    ALBEDO = object_color.rgb * fog.tint;
    METALLIC = 0.25;
    ROUGHNESS = 0.45;
    EMISSION = object_color.rgb * glow * fog.tint;
    FOG = fog.fog;
}
";

/// A scene of more triangles than this has none of the lines its material would draw by itself (edges.rs): finding
/// their sides takes 3 s a million as it loads, and twice the memory of its corners
const LINED_MOST: usize = 1_000_000;

/// The objects' material with the lines at their edges drawn by itself (edges.rs), and where a rounded one turns
fn edged(code: &str) -> String {
    let at = "(MODELVIEW_MATRIX * vec4(VERTEX, 1.0)).xyz - EYE_OFFSET";
    // (an object may be stretched one way: each normal made a unit long by itself)
    let own = "normalize(MODELVIEW_NORMAL_MATRIX * NORMAL)";
    let turned = "normalize(MODELVIEW_NORMAL_MATRIX * $)";
    let each =
        "vec3(length(MODELVIEW_MATRIX[0].xyz), length(MODELVIEW_MATRIX[1].xyz), length(MODELVIEW_MATRIX[2].xyz))";
    let apart = format!("inversesqrt(dot($ / {each}, $ / {each}))");
    let code = edges::edged(code, at, own, turned, "length(MODELVIEW_MATRIX[1].xyz)", &apart);
    code.replacen("er_lit, 0.0);", "er_lit, flat_faces ? 0.0 : er_edge_round(NORMAL));", 1)
}

/// The outlines: each object's back faces drawn again a few pixels wider, unlit, a hair behind the object's own faces;
/// the fog in them
const OUTLINE: &str = "shader_type spatial;
render_mode unshaded, cull_front;
#include \"res://fog.gdshaderinc\"
uniform vec4 color : source_color = vec4(0.0, 0.0, 0.0, 1.0);
uniform float width = 1.5;
void vertex() {
    vec4 clip = PROJECTION_MATRIX * MODELVIEW_MATRIX * vec4(VERTEX, 1.0);
    vec3 normal = normalize((MODELVIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
    vec2 offset = (PROJECTION_MATRIX * vec4(normal, 0.0)).xy;
    float length_ = length(offset);
    if (length_ > 0.0) {
        clip.xy += offset / length_ * width * 2.0 / VIEWPORT_SIZE * clip.w;
    }
    // A hair behind the object's own faces (Godot's depth is reversed: smaller is farther), which are drawn from both
    // sides: inside an object, its inner faces show, as in Blender's Solid mode, not this shell's black back faces
    clip.z *= 0.999;
    POSITION = clip;
}
void fragment() {
    ErMaterialFog fog = er_material_fog(VERTEX, INV_VIEW_MATRIX);
    ALBEDO = color.rgb * fog.tint;
    FOG = fog.fog;
}
";

/// What draws nothing: every corner at one point
const UNSEEN: &str = "shader_type spatial;
render_mode unshaded;
void vertex() {
    POSITION = vec4(0.0, 0.0, 0.0, 1.0);
}
";

#[derive(GodotClass)]
#[class(base=Node3D)]
pub struct ErScene {
    /// The exported scene (its .scene.json)
    #[export]
    map_path: GString,
    name: String,
    /// The stage the objects hang under, each object's node and its place (Blender's world units and axes, f64), and
    /// the point they're placed about
    stage: Option<Gd<Node3D>>,
    objects: Vec<(Gd<Node3D>, V3)>,
    /// Those drawn in parts from near by
    cut: Vec<Cut>,
    /// What of it is left out, as nobody can see it: of a scene of more than LINED_MOST triangles
    seen: Option<Seen>,
    /// Each object's material, and the outlines' (its next pass while they're drawn: set_own_outlines())
    materials: Vec<Gd<ShaderMaterial>>,
    outlines: Option<Gd<ShaderMaterial>>,
    /// The meshes whose outlines are a surface of their own (shapes.rs), and what that has when they aren't drawn
    outlined: Vec<Gd<MeshInstance3D>>,
    unseen: Option<Gd<ShaderMaterial>>,
    origin: Option<V3>,
    triangles: Option<Triangles>,
    /// Each triangle's object (its place in `sizes`), and each object's size, origin (world units) and name
    owners: Vec<usize>,
    sizes: Vec<f64>,
    origins: Vec<V3>,
    rotations: Vec<Quat>,
    names: Vec<String>,
    /// The selected object, and which selection it is (another starts auto scale over)
    selected: Option<usize>,
    selection: u64,
    /// Select Nearest: the time until it looks for the nearest object again (s)
    nearest_wait: f64,
    /// Each object's triangles (where they start in the file, how many), scaling config and the object a click on it
    /// selects instead (its scaling target); the selected object's own triangles (its surface: the Mesh settings, stop
    /// at surface), and those of the ones selected before (OWN_KEPT of them at most); the scene's default config and
    /// configs' frame; a selection the scene pins
    ranges: Vec<(usize, usize)>,
    configs: Vec<Option<Value>>,
    targets: Vec<Option<usize>>,
    own: Option<Arc<Triangles>>,
    owns: BTreeMap<usize, Arc<Triangles>>,
    config_frame: Configs,
    pinned: Option<usize>,
    /// Let go by Auto Deselect, the scene's default config applied (a flight state's "released": a follower's too)
    released: bool,
    /// The flight's settings as they are now and the flight from them
    live: Live,
    /// The host's clip start (drone meters; None: the scene's: set_clip_start())
    host_clip_start: Option<f64>,
    drone: Drone,
    /// Whether the scene follows a pilot's flight (follow(): the spectator view): nothing flies the drone here
    following: bool,
    /// The nearest geometry to the camera shown: its point, how far, and its object's size
    nearest: Option<(V3, f64, f64)>,
    background: Color,
    /// The scene's sky and fog (None: the background color)
    sky: Option<Sky>,
    spent: f64,
    ticks: u64,
    /// The time that leaving out what isn't seen took (s)
    looked: f64,
    base: Base<Node3D>,
}

#[godot_api]
impl INode3D for ErScene {
    fn init(base: Base<Node3D>) -> Self {
        ErScene {
            map_path: GString::new(),
            name: String::new(),
            stage: None,
            objects: Vec::new(),
            cut: Vec::new(),
            seen: None,
            materials: Vec::new(),
            outlines: None,
            outlined: Vec::new(),
            unseen: None,
            origin: None,
            triangles: None,
            owners: Vec::new(),
            sizes: Vec::new(),
            origins: Vec::new(),
            rotations: Vec::new(),
            names: Vec::new(),
            selected: None,
            selection: 0,
            nearest_wait: 0.0,
            ranges: Vec::new(),
            configs: Vec::new(),
            targets: Vec::new(),
            own: None,
            owns: BTreeMap::new(),
            config_frame: configs(None),
            pinned: None,
            released: false,
            live: Live::none(),
            host_clip_start: None,
            drone: Drone::default(),
            following: false,
            nearest: None,
            background: Color::from_rgba(0.0, 0.0, 0.0, 1.0),
            sky: None,
            spent: 0.0,
            ticks: 0,
            looked: 0.0,
            base,
        }
    }

    fn ready(&mut self) {
        if let Err(error) = self.load() {
            drone::refused(&mut self.base_mut(), "ErScene", &error);
        }
    }

    fn process(&mut self, _delta: f64) {
        let began = Instant::now();
        let shown = self.drone.shown();
        self.nearest = self.nearest_at(shown.position);
        let reach = REBASE * self.drone.features.clip_start;
        let far = |a: V3, b: V3| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
        // Placed again when far, or when the distance isn't a number at all
        if self.origin.is_none_or(|o| far(o, shown.position) > reach || far(o, shown.position).is_nan()) {
            let origin = shown.position;
            for (node, at) in self.objects.iter_mut() {
                node.set_position(godot_axes([at[0] - origin[0], at[1] - origin[1], at[2] - origin[2]]));
            }
            self.origin = Some(origin);
        }
        if let (Some(stage), Some(o)) = (self.stage.as_mut(), self.origin) {
            stage.set_position(godot_axes([
                o[0] - shown.position[0],
                o[1] - shown.position[1],
                o[2] - shown.position[2],
            ]));
        }
        if let Some(seen) = &mut self.seen {
            for cut in &mut self.cut {
                cut.shown_from(shown.position, seen);
            }
        }
        self.spent += began.elapsed().as_secs_f64();
        self.ticks += 1;
    }
}

/// A Godot node's name for an object of a map exported until 25 December 2026, which doesn't say its node (Godot's
/// importer turns the characters a node name can't have, as Blender's ".001", into "_")
fn node_name(name: &str) -> String {
    name.chars().map(|c| if matches!(c, '.' | ':' | '@' | '/' | '"' | '%') { '_' } else { c }).collect()
}

/// The nodes among these that hang in another object's taken out of it, right under the scene's root, where they stand:
/// each object's place is the world's (process()), in its parent's node it would be put there from the parent's own.
/// (Maps exported until 25 December 2026 have an object that's parented to another in the other's node.)
fn unparented(root: &Gd<Node>, objects: &mut [(Gd<Node3D>, V3)]) {
    let nested: Vec<(usize, Transform3D)> = objects
        .iter()
        .enumerate()
        .filter_map(|(k, (node, _))| {
            let (mut place, mut above) = (node.get_transform(), node.get_parent()?);
            if above == *root {
                return None;
            }
            while above != *root {
                if let Ok(parent) = above.clone().try_cast::<Node3D>() {
                    place = parent.get_transform() * place;
                }
                above = above.get_parent()?;
            }
            Some((k, place))
        })
        .collect();
    let mut root = root.clone();
    for (k, place) in nested {
        let node = &mut objects[k].0;
        if let Some(mut parent) = node.get_parent() {
            // (its owner is the scene it was read as part of, for saving it, which it's no more)
            node.set_owner(Gd::null_arg());
            parent.remove_child(&*node);
            root.add_child(&*node);
            node.set_transform(place);
        }
    }
}

/// The mark of a node that's a part of the mesh of the node over it
const PART: &str = "part";
/// The mark of a node whose mesh is of a closed one, its faces looking out, with no hole in it (seen.rs)
const CLOSED: &str = "closed";
/// The middle of such a one's holes (its own axes), and how far they reach from there
const HOLE: &str = "hole";
/// The mark of a node whose mesh is drawn whole from this far off, for each 1 it reaches from its middle, and by its
/// parts from nearer; the parts of one without it are drawn from everywhere
const WHOLE_FROM: &str = "whole_from";

/// The parts of a node's mesh: nodes under it
fn parts_of(node: &Gd<MeshInstance3D>) -> Vec<Gd<MeshInstance3D>> {
    let under = node.get_children();
    under.iter_shared().filter(|n| n.has_meta(PART)).filter_map(|n| n.try_cast().ok()).collect()
}

/// A mesh's axes, and its middle, in those of what's over `top` (over all it hangs in, without one), but for where `top`
/// itself is
fn axes_of(mesh: &Gd<MeshInstance3D>, top: Option<&Gd<Node3D>>) -> Transform3D {
    let (mut place, mut node) = (Transform3D::IDENTITY, Some(mesh.clone().upcast::<Node3D>()));
    while let Some(own) = node {
        if top == Some(&own) {
            return Transform3D::new(own.get_transform().basis, Vector3::ZERO) * place;
        }
        place = own.get_transform() * place;
        node = own.get_parent().and_then(|n| n.try_cast().ok());
    }
    place
}

/// An object whose mesh is drawn in parts from near by and whole from farther off, where its far side is about as far
/// as its near one: one draw then, and fewer triangles (its parts' edges stay as they are at every level of detail)
struct Cut {
    /// The whole's and the parts' places among the meshes drawn (Seen's)
    whole: usize,
    parts: std::ops::Range<usize>,
    /// Its middle (Blender's world units and axes)
    middle: V3,
    /// From how far off its middle it's whole
    from: f64,
    /// Which are shown now
    near: bool,
}

impl Cut {
    /// Shown for a camera there
    fn shown_from(&mut self, camera: V3, seen: &mut Seen) {
        let off = (0..3).map(|k| (camera[k] - self.middle[k]).powi(2)).sum::<f64>().sqrt();
        let near = off < self.from;
        if near != self.near {
            self.show(near, seen);
        }
    }

    fn show(&mut self, near: bool, seen: &mut Seen) {
        self.near = near;
        for i in self.parts.clone().chain([self.whole]) {
            let drawn = seen.drawn(i);
            drawn.near = near != (i == self.whole);
            drawn.show();
        }
    }
}

/// Where the maps' meshes with their levels of detail are kept (making them took the headset 12.6 s for
/// vr_drone_simple's 4.3M triangles, each time it loaded)
const MESH_CACHE: &str = "user://map_meshes";
/// How they're made: another text here when that changes, so those kept from before aren't read
const MESHES_MADE: &str = "in parts, flat ones by their places, coarser smooth 4, closed ones and holes told";

/// How a glTF is read: its corners where they are (EditorSceneFormatImporter's IMPORT_FORCE_DISABLE_MESH_COMPRESSION).
/// As it reads one by itself, Godot puts each on a grid of 65,536 steps across its mesh, as it did here until 27
/// December 2026: a tree's thinnest twigs were bent flat
const UNSQUEEZED: u32 = 64;

/// The map's meshes (a node each, by its object's name) as they're drawn, with their levels of detail: from the cache,
/// else read from its glTF, made ready (shapes.rs) and cached (the one before of this map removed). The cached file is
/// named for the glTF's length and the scene file's text: a new export makes it again, and so does a glTF newer than it
/// (a shape edited with every count and size as it was; in the headset's APK a file has no time). Also whether it was
/// cached. `cut`: big ones in parts too, nodes under their object's; `flat`: whether a node's object is flat-shaded;
/// `looks_out`: whether its faces look out of it, if it's closed.
fn meshes(
    name: &str,
    glb: &str,
    text: &str,
    cut: bool,
    flat: impl Fn(&Gd<MeshInstance3D>) -> bool,
    looks_out: impl Fn(&Gd<MeshInstance3D>) -> bool,
) -> Result<(Gd<Node>, bool), String> {
    // FNV-1a over the scene file's text: the same text, the same name on every device and run (and MESHES_MADE's)
    let hash = text
        .bytes()
        .chain(MESHES_MADE.bytes())
        .fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    // (opened for its length: FileAccess::get_size is -1 for a file packed in the headset's APK)
    let length = FileAccess::open(glb, ModeFlags::READ).map_or(0, |f| f.get_length());
    let file = format!("{name}.{length}.{hash:016x}.scn");
    let cache = format!("{MESH_CACHE}/{file}");
    if FileAccess::file_exists(&cache) && FileAccess::get_modified_time(&cache) >= FileAccess::get_modified_time(glb) {
        let scene = ResourceLoader::singleton().load(&cache).and_then(|r| r.try_cast::<PackedScene>().ok());
        if let Some(root) = scene.and_then(|s| s.instantiate()) {
            return Ok((root, true));
        }
        godot_warn!("ErScene: {cache} unreadable: the meshes made again");
    }
    let mut document = GltfDocument::new_gd();
    let state = GltfState::new_gd();
    let error = document.append_from_file_ex(glb, &state).flags(UNSQUEEZED).done();
    if error != godot::global::Error::OK {
        return Err(format!("{glb}: {error:?}"));
    }
    let root = document.generate_scene(&state).ok_or("the glTF made no scene")?;
    // (objects can share a mesh: it's made once)
    let mut nodes: Vec<(Gd<MeshInstance3D>, usize)> = Vec::new();
    let mut wanted: Vec<shapes::Wanted> = Vec::new();
    let mut seen: BTreeMap<(InstanceId, bool), usize> = BTreeMap::new();
    let mut stack: Vec<Gd<Node>> = vec![root.clone()];
    while let Some(node) = stack.pop() {
        stack.extend(node.get_children().iter_shared());
        let Ok(node) = node.try_cast::<MeshInstance3D>() else { continue };
        let Some(mesh) = node.get_mesh().and_then(|m| m.try_cast::<ArrayMesh>().ok()) else { continue };
        let flat = flat(&node);
        let at = *seen.entry((mesh.instance_id(), flat)).or_insert_with(|| {
            wanted.push(shapes::Wanted { mesh, flat });
            wanted.len() - 1
        });
        nodes.push((node, at));
    }
    let mut made = shapes::shapes(&wanted, cut);
    let mut asked = vec![false; made.len()];
    for (mut node, at) in nodes {
        let shape = &mut made[at];
        let (whole, parts) = &mut shape.closed;
        if (*whole || parts.contains(&true)) && !std::mem::replace(&mut asked[at], true) && !looks_out(&node) {
            (*whole, *parts) = (false, vec![false; parts.len()]);
        }
        if shape.closed.0 {
            node.set_meta(CLOSED, &true.to_variant());
        }
        if let Some((middle, reach)) = shape.hole {
            node.set_meta(HOLE, &Vector4::new(middle.x, middle.y, middle.z, reach).to_variant());
        }
        node.set_mesh(shape.whole.as_ref());
        if !shape.parts.is_empty() && shape.whole.is_some() {
            node.set_meta(WHOLE_FROM, &shape.from.to_variant());
        }
        for (part, &closed) in shape.parts.iter().zip(&shape.closed.1) {
            let mut other = MeshInstance3D::new_alloc();
            other.set_mesh(part);
            other.set_meta(PART, &true.to_variant());
            if closed {
                other.set_meta(CLOSED, &true.to_variant());
            }
            node.add_child(&other);
            other.set_owner(&root);
        }
    }
    let mut packed = PackedScene::new_gd();
    let saved = if packed.pack(&root) == godot::global::Error::OK {
        DirAccess::make_dir_recursive_absolute(MESH_CACHE);
        for old in DirAccess::get_files_at(MESH_CACHE).as_slice() {
            // (this map's alone, "<name>.<length>.<hash>.scn": by its start alone, map "a" dropped "a.b"'s too)
            let old_name = old.to_string();
            let parts: Vec<&str> =
                old_name.strip_prefix(&format!("{name}.")).map_or(Vec::new(), |rest| rest.split('.').collect());
            if parts.len() == 3 && parts[0].bytes().all(|b| b.is_ascii_digit()) && parts[2] == "scn" {
                DirAccess::remove_absolute(&format!("{MESH_CACHE}/{old}"));
            }
        }
        ResourceSaver::singleton().save_ex(&packed).path(&cache).done()
    } else {
        godot::global::Error::FAILED
    };
    if saved != godot::global::Error::OK {
        godot_warn!("ErScene: the meshes not cached ({cache}: {saved:?})");
    }
    Ok((root, false))
}

/// The triangles in a file, each three corners of three f64s: read some at a time, since a scene of millions has
/// hundreds of megabytes of them, and whole they'd be in memory three times over
fn triangles_of(path: &str) -> Result<Vec<[V3; 3]>, String> {
    const BYTES: usize = 72;
    let mut file = FileAccess::open(path, ModeFlags::READ).ok_or_else(|| format!("{path}: no such file"))?;
    let length = file.get_length() as usize;
    let mut triangles = Vec::with_capacity(length / BYTES);
    while triangles.len() < length / BYTES {
        let read = file.get_buffer((BYTES * (length / BYTES - triangles.len()).min(1 << 16)) as i64);
        if read.is_empty() {
            return Err(format!("{path}: {:?}", file.get_error()));
        }
        triangles.extend(read.as_slice().as_chunks::<BYTES>().0.iter().map(|t| {
            let number = |at: usize| f64::from_le_bytes(std::array::from_fn(|k| t[8 * at + k]));
            std::array::from_fn(|corner| std::array::from_fn(|k| number(3 * corner + k)))
        }));
    }
    Ok(triangles)
}

/// What the drone flies through, for the core's features: the triangles (each one's object; the selected object's
/// own), the objects' sizes, origins and rotations, and the selected object
struct Around<'a> {
    triangles: &'a Triangles,
    own: Option<&'a Triangles>,
    owners: &'a [usize],
    sizes: &'a [f64],
    origins: &'a [V3],
    rotations: &'a [Quat],
    selected: Option<usize>,
    selection: u64,
}

impl Surroundings for Around<'_> {
    /// The selected object from p: its origin and rotation, and the nearest point of its own surface (the add-on's
    /// mesh mode measures to the selected object's mesh); None with nothing selected
    fn measure(&mut self, p: V3) -> Option<Target> {
        let o = self.selected?;
        Some(Target {
            origin: self.origins[o],
            nearest: self.own.and_then(|t| t.nearest(p)).map(|(point, _)| point),
            surface_only: false,
            rotation: self.rotations[o],
            selection: self.selection,
        })
    }

    /// The first face of the selected object the move from a to b passes through (the add-on ray casts its mesh): the
    /// signed distances of a and b from its plane, if they lie on its two sides
    fn crossing(&mut self, a: V3, b: V3) -> Option<(f64, f64)> {
        let own = self.own?;
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let (along, t) = own.ray(a, d)?;
        if along > 1.0 {
            return None;
        }
        let [p, q, r] = own.triangle(t);
        let (u, v) = ([q[0] - p[0], q[1] - p[1], q[2] - p[2]], [r[0] - p[0], r[1] - p[1], r[2] - p[2]]);
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if length == 0.0 {
            return None;
        }
        let side = |x: V3| ((x[0] - p[0]) * n[0] + (x[1] - p[1]) * n[1] + (x[2] - p[2]) * n[2]) / length;
        let (s, e) = (side(a), side(b));
        ((s > 0.0 && e <= 0.0) || (s < 0.0 && e >= 0.0)).then_some((s, e))
    }

    /// SURFACE_FLOOR of the nearest object's size off its surface, selected or not: float32 corners can't draw a face
    /// nearer
    fn floor(&mut self, p: V3) -> Option<(V3, f64)> {
        let (point, _, t) = self.triangles.nearest_triangle(p)?;
        let size = self.owners.get(t).and_then(|&o| self.sizes.get(o)).copied().unwrap_or(0.0);
        Some((point, size * SURFACE_FLOOR))
    }
}

impl crate::drone::Reloaded for ErScene {
    fn is_loaded(&self) -> bool {
        self.stage.is_some()
    }

    fn map_name(&self) -> &str {
        &self.name
    }

    /// (an object that's gone, or has another name now, is let go: the one the scene pins, or none)
    fn carried(&mut self, from: &Self, mut state: Value) -> Result<Value, String> {
        let gone = crate::map::selection_of(&state).0.is_some_and(|name| !self.names.iter().any(|n| n == name));
        // (the same selection to the flight's features, or another)
        self.selection = from.selection + u64::from(gone);
        if gone {
            state["selected"] = self.pinned.map(|o| self.names[o].as_str()).into();
        }
        Ok(state)
    }
}

impl ErScene {
    fn load(&mut self) -> Result<(), String> {
        // Read through Godot's files (crate::read_file(): inside the APK on the Quest), its other files beside it
        let path = self.map_path.to_string();
        let folder = match path.rfind('/') {
            Some(i) => path[..=i].to_string(),
            None => String::new(),
        };
        let text = String::from_utf8(crate::read_file(&path)?).map_err(|e| format!("{path}: {e}"))?;
        let data: Value = serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
        self.name = field(&data, "name")?.as_str().unwrap_or("scene").to_string();
        let colors = field(&data, "colors")?;
        let (outline, background) = (color(field(colors, "outline")?)?, color(field(colors, "background")?)?);
        self.background = Color::from_rgba(background[0], background[1], background[2], background[3]);
        let camera: V3 = floats(&data, "camera")?.try_into().map_err(|_| "the camera: not three numbers")?;
        self.live = Live::new(
            data.get("scene").filter(|s| s.is_object()).cloned(),
            data.get("rig").cloned().unwrap_or(Value::Null),
            configs(data.get("configs")),
            false,
        );
        if let Err(problem) = &self.live.flight {
            godot_warn!("ErScene: no drone to fly ({problem}): free flight only");
        }
        let scale = self.live.flight.as_ref().map_or(1.0, |f| f.drone_scale);
        self.drone = Drone::new(self.live.flight.as_ref().ok(), camera, scale);
        self.drone.set_host_clip_start(self.host_clip_start);
        // The objects: their places and colors by their nodes' names
        // (with which each is in the map's order of them)
        let mut wanted: BTreeMap<String, (V3, [f32; 4], bool, usize)> = BTreeMap::new();
        let order = field(&data, "order")?.as_array().ok_or("order: not a list")?;
        let places: BTreeMap<&str, usize> =
            order.iter().enumerate().filter_map(|(k, name)| Some((name.as_str()?, k))).collect();
        let objects = field(&data, "objects")?.as_object().ok_or("objects: not a table")?;
        for (name, entry) in objects {
            let at: V3 =
                floats(entry, "location")?.try_into().map_err(|_| format!("{name}: a location not three numbers"))?;
            let flat = entry.get("flat").and_then(|f| f.as_bool()).unwrap_or(false);
            let node = entry.get("node").and_then(|n| n.as_str()).map_or_else(|| node_name(name), String::from);
            let place = *places.get(name.as_str()).ok_or_else(|| format!("{name}: not in the order"))?;
            wanted.insert(node, (at, color(field(entry, "color")?)?, flat, place));
        }
        // Each triangle's object, the objects' triangles in turn as the file has them
        let mut target_names = Vec::new();
        for (k, name) in order.iter().enumerate() {
            let entry = name.as_str().and_then(|n| objects.get(n)).ok_or("order: an object the scene hasn't")?;
            let count =
                entry.get("triangles").and_then(|c| c.as_u64()).ok_or("an object's count of triangles")? as usize;
            self.sizes.push(entry.get("size").and_then(|s| s.as_f64()).unwrap_or(0.0));
            self.origins.push(floats(entry, "location")?.try_into().map_err(|_| "an object's location")?);
            let rotation: Vec<f64> =
                entry.get("rotation").map(|_| floats(entry, "rotation")).transpose()?.unwrap_or_default();
            self.rotations.push(rotation.try_into().unwrap_or([1.0, 0.0, 0.0, 0.0]));
            self.names.push(name.as_str().unwrap_or("").to_string());
            self.ranges.push((self.owners.len(), count));
            self.owners.extend(std::iter::repeat_n(k, count));
            self.configs.push(entry.get("config").filter(|c| c.is_object()).cloned());
            target_names.push(entry.get("target").and_then(|t| t.as_str()).map(String::from));
        }
        let names = self.names.clone();
        let index = |name: &str| names.iter().position(|n| n == name);
        self.targets = target_names.iter().map(|t| t.as_deref().and_then(index)).collect();
        self.config_frame = configs(data.get("configs"));
        self.sky = data.get("sky").filter(|s| !s.is_null()).and_then(sky);
        self.pinned = self.live.flight.as_ref().ok().and_then(|f| f.pinned.as_deref()).and_then(index);
        // Selected at the start: the one the scene pins, else the export's choice (its config is in the flight already)
        self.selected = self.pinned.or(data.get("selected").and_then(|n| n.as_str()).and_then(index));
        let triangles =
            triangles_of(&format!("{folder}{}", field(&data, "triangles")?.as_str().ok_or("the triangles' file")?))
                .map_err(|e| format!("the triangles: {e}"))?;
        if triangles.len() != self.owners.len() {
            return Err(format!("{} triangles for objects of {}", triangles.len(), self.owners.len()));
        }
        self.triangles = Some(Triangles::new(triangles));
        self.owns.clear();
        self.own = self.own_triangles();
        // The meshes, under the stage
        let glb = format!("{folder}{}", field(&data, "glb")?.as_str().ok_or("the glTF's file")?);
        let lods_started = std::time::Instant::now();
        let many = self.triangles.as_ref().map_or(0, |t| t.len()) > LINED_MOST;
        // (an object's node: the mesh's own, or its parent's if that's the one named for it)
        let entry_of = |mesh: &Gd<MeshInstance3D>| {
            let parent = mesh.get_parent().and_then(|p| p.try_cast::<Node3D>().ok());
            match wanted.get(&mesh.get_name().to_string()) {
                Some(entry) => Some((mesh.clone().upcast::<Node3D>(), *entry)),
                None => parent.and_then(|p| Some((p.clone(), *wanted.get(&p.get_name().to_string())?))),
            }
        };
        let flat = |mesh: &Gd<MeshInstance3D>| entry_of(mesh).is_some_and(|(_, (_, _, flat, _))| flat);
        // (an object whose axes are mirrored has its triangles turned over)
        let looks_out = |mesh: &Gd<MeshInstance3D>| {
            let (Some((_, (_, _, _, place))), Some(all)) = (entry_of(mesh), self.triangles.as_ref()) else {
                return false;
            };
            let (start, count) = self.ranges[place];
            seen::looks_out(all, start, count, axes_of(mesh, None).basis.determinant() < 0.0)
        };
        let (root, cached) = meshes(&self.name, &glb, &text, many, flat, looks_out)?;
        let mut stage = Node3D::new_alloc();
        stage.add_child(&root);
        self.base_mut().add_child(&stage);
        self.stage = Some(stage);
        let mut outline_material = ShaderMaterial::new_gd();
        let mut shader = Shader::new_gd();
        shader.set_code(OUTLINE);
        outline_material.set_shader(&shader);
        outline_material.set_shader_parameter(
            "color",
            &Color::from_rgba(outline[0], outline[1], outline[2], outline[3]).to_variant(),
        );
        self.outlines = Some(outline_material.clone());
        self.materials.clear();
        self.outlined.clear();
        // The objects' look: the scene's own, as its file's view shows it in Blender (the map's "look": the MatCap of
        // its Solid view, with its specular layer if the view has Specular Highlights; or the Rendered look's of a
        // scene with the fog); a map file that doesn't say is lit as before, as its glTF's materials
        let look = data.get("look").filter(|l| !l.is_null()).and_then(|l| {
            let name = l.get("matcap")?.as_str()?;
            let texture = |path: String| {
                ResourceLoader::singleton().load(&path).and_then(|r| r.try_cast::<godot::classes::Texture2D>().ok())
            };
            let diffuse = texture(format!("res://look/{name}.exr"))?;
            let shine = l.get("specular").and_then(|v| v.as_bool()).unwrap_or(false);
            let shine = if shine { texture(format!("res://look/{name}_specular.exr")) } else { None };
            Some((diffuse, shine))
        });
        if data.get("look").is_some_and(|l| !l.is_null()) && look.is_none() {
            godot_warn!(
                "ErScene {}: its look's MatCap isn't among the project's (res://look): lit as a glTF's materials",
                self.name
            );
        }
        let mut object_shader = Shader::new_gd();
        let code = if look.is_some() { looked_object() } else { OBJECT.to_string() };
        let lines = edges::own() && !many;
        let code = if lines { edged(&code) } else { code };
        let code = crate::numbered(&crate::material_code(&code), "object_number");
        object_shader.set_code(&code);
        // (the same without the faces turned away: seen.rs)
        let mut front_shader = Shader::new_gd();
        front_shader.set_code(&code.replacen("cull_disabled", "cull_back", 1));
        let mut found = 0;
        // The meshes drawn, each with its object's node and place; the objects that lie exactly on another
        let mut drawn: Vec<(Drawn, Gd<Node3D>, V3)> = Vec::new();
        let mut coats: Vec<Coats> = Vec::new();
        let looks = wanted.values().map(|&(_, c, flat, place)| (place, (c, flat))).collect();
        let doubled = self.doubled(&looks);
        // (the meshes with their lines, by the mesh and whether its faces are flat: objects can share one)
        let mut lined: BTreeMap<(InstanceId, bool), Gd<ArrayMesh>> = BTreeMap::new();
        let mut stack: Vec<Gd<Node>> = vec![root.clone()];
        while let Some(node) = stack.pop() {
            stack.extend(node.get_children().iter_shared().filter(|n| !n.has_meta(PART)));
            let Ok(mut mesh) = node.clone().try_cast::<MeshInstance3D>() else { continue };
            let Some((placed, (at, c, flat, place))) = entry_of(&mesh) else { continue };
            if doubled.contains(&place) {
                mesh.set_mesh(Gd::null_arg());
                parts_of(&mesh).into_iter().for_each(|part| part.free());
                self.objects.push((placed, at));
                found += 1;
                continue;
            }
            if lines && let Some(shape) = mesh.get_mesh().and_then(|m| m.try_cast::<ArrayMesh>().ok()) {
                mesh.set_mesh(
                    &*lined.entry((shape.instance_id(), flat)).or_insert_with(|| edges::object(&shape, flat)),
                );
            }
            let mut material = ShaderMaterial::new_gd();
            material.set_shader(&object_shader);
            material.set_shader_parameter("object_color", &Color::from_rgba(c[0], c[1], c[2], c[3]).to_variant());
            material.set_shader_parameter("flat_faces", &flat.to_variant());
            material.set_shader_parameter("object_number", &(0.618034 * found as f64).fract().to_variant());
            if let Some((diffuse, shine)) = &look {
                material.set_shader_parameter("matcap_diffuse", &diffuse.to_variant());
                material.set_shader_parameter("matcap_shine", &shine.as_ref().unwrap_or(diffuse).to_variant());
                material.set_shader_parameter(
                    "matcap_specular",
                    &(if shine.is_some() { 1.0f32 } else { 0.0 }).to_variant(),
                );
            }
            material.set_next_pass(&outline_material);
            self.materials.push(material.clone());
            let parts = parts_of(&mesh);
            if !many {
                mesh.set_material_override(&material);
                self.objects.push((placed, at));
                found += 1;
                continue;
            }
            // (one without the pass that draws the outlines, for those whose outlines are a surface of their own)
            let pair = |material: Gd<ShaderMaterial>| {
                let mut bare: Gd<ShaderMaterial> = material.duplicate_resource();
                bare.set_next_pass(Gd::null_arg());
                [material, bare]
            };
            let all: Vec<_> = [&mesh].into_iter().chain(&parts).cloned().collect();
            let closed = |node: &Gd<MeshInstance3D>| node.has_meta(CLOSED);
            let open = (all.iter().any(closed) && !all.iter().all(closed)).then(|| {
                let open: Gd<ShaderMaterial> = material.duplicate_resource();
                self.materials.push(open.clone());
                pair(open)
            });
            let hole = mesh.has_meta(HOLE).then(|| {
                let (axes, hole) = (axes_of(&mesh, Some(&placed)), mesh.get_meta(HOLE).to::<Vector4>());
                let middle = map_axes(axes * Vector3::new(hole.x, hole.y, hole.z));
                let long = [axes.basis.col_a(), axes.basis.col_b(), axes.basis.col_c()].map(|way| way.length());
                let reach = f64::from(hole.w) * f64::from(long.into_iter().fold(0.0, f32::max));
                (std::array::from_fn(|k| at[k] + middle[k]), reach)
            });
            let mut coat = Coats::new(place, pair(material), open, hole);
            let first = drawn.len();
            for mut node in all {
                let shape = node.get_mesh().and_then(|m| m.try_cast().ok());
                let outlined = shape.is_some_and(|m| shapes::outlined(&m));
                let mut one = Drawn::new(node.clone(), coats.len(), closed(&node), outlined);
                coat.count(&mut one);
                if outlined {
                    node.set_surface_override_material(1, &outline_material);
                    self.outlined.push(node.clone());
                }
                drawn.push((one, placed.clone(), at));
            }
            coats.push(coat);
            if let Some(from) = mesh.has_meta(WHOLE_FROM).then(|| mesh.get_meta(WHOLE_FROM).to::<f64>()) {
                let (start, count) = self.ranges[place];
                let (middle, reach) = self.triangles.as_ref().map_or(([0.0; 3], 0.0), |all| all.about(start, count));
                let parts = first + 1..first + 1 + parts.len();
                self.cut.push(Cut { whole: first, parts, middle, from: from * reach, near: false });
            }
            self.objects.push((placed, at));
            found += 1;
        }
        unparented(&root, &mut self.objects);
        if let (true, Some(triangles)) = (many, self.triangles.as_ref()) {
            let drawn = drawn.into_iter().map(|(mut one, object, at)| {
                one.place(at, axes_of(&one.node, Some(&object)));
                one
            });
            let shaders = [object_shader, front_shader];
            let owners = (&self.owners[..], self.sizes.len());
            let mut seen = Seen::new(drawn.collect(), coats, &mut outline_material, shaders, triangles, owners);
            for cut in &mut self.cut {
                cut.show(false, &mut seen);
            }
            self.seen = Some(seen);
        }
        godot_print!(
            "ErScene: {} ({found} objects of {}, {} triangles; the meshes {} in {:.1} s)",
            self.name,
            wanted.len(),
            self.triangles.as_ref().map_or(0, |t| t.len()),
            if cached { "from the cache" } else { "read, levels of detail made and cached" },
            lods_started.elapsed().as_secs_f64()
        );
        Ok(())
    }

    /// The objects that lie exactly on another of their looks (a color, and whether it's flat-shaded, by their places in
    /// the map's order), triangle on triangle: copies left where they were made. One scene has an object of
    /// 49,152 triangles 29 times, and with it drawn once it looks as it did
    fn doubled(&self, looks: &BTreeMap<usize, ([f32; 4], bool)>) -> BTreeSet<usize> {
        let Some(triangles) = self.triangles.as_ref() else { return BTreeSet::new() };
        let near = |a: V3, b: V3, off: f64| (0..3).all(|k| (a[k] - b[k]).abs() <= off);
        let alike = |a: usize, b: usize| {
            let ((from, count), (start, same), size) = (self.ranges[a], self.ranges[b], self.sizes[a]);
            let off = 1e-6 * size;
            count == same
                && count > 0
                && looks.get(&a).is_some()
                && looks.get(&a) == looks.get(&b)
                && (self.sizes[b] - size).abs() <= off
                && near(self.origins[a], self.origins[b], off)
                && (0..count).all(|t| {
                    let (p, q) = (triangles.triangle(from + t), triangles.triangle(start + t));
                    (0..3).all(|k| near(p[k], q[k], off))
                })
        };
        let mut found = BTreeSet::new();
        for b in 1..self.ranges.len() {
            if (0..b).any(|a| !found.contains(&a) && alike(a, b)) {
                found.insert(b);
            }
        }
        found
    }

    fn own_outlines(&self) -> bool {
        self.materials.first().is_some_and(|material| material.get_next_pass().is_some())
    }

    fn height_now(&self) -> f64 {
        self.nearest.map_or(1.0, |(_, d, _)| d.max(1e-300))
    }

    /// The geometry nearest p: its point, how far, and its object's size
    fn nearest_at(&self, p: V3) -> Option<(V3, f64, f64)> {
        let (point, d, t) = self.triangles.as_ref()?.nearest_triangle(p)?;
        Some((point, d, self.owners.get(t).and_then(|&o| self.sizes.get(o)).copied().unwrap_or(0.0)))
    }

    /// A frame of dt: the drone flown by the raw axes and the keyboard's overrides (Drone::frame())
    fn fly_frame(&mut self, axes: &[f64], keys: &BTreeMap<String, f64>, dt: f64) {
        if self.following {
            return;
        }
        self.select_nearest(dt);
        let (Ok(flight), Some(triangles)) = (self.live.flight.as_ref(), self.triangles.as_ref()) else { return };
        let mut around = Around {
            triangles,
            own: self.own.as_deref(),
            owners: &self.owners,
            sizes: &self.sizes,
            origins: &self.origins,
            rotations: &self.rotations,
            selected: self.selected,
            selection: self.selection,
        };
        self.drone.frame(flight, &flight.features, axes, &|name: &str| keys.get(name).copied(), dt, &mut around);
    }

    /// The selected object's own triangles, searched for its surface (None: nothing selected). Made on the frame's thread
    /// the first time (its first frame needs them), then kept: Select Nearest goes back and forth between neighbors
    fn own_triangles(&mut self) -> Option<Arc<Triangles>> {
        let selected = self.selected?;
        if let Some(own) = self.owns.get(&selected) {
            return Some(own.clone());
        }
        let (all, (start, count)) = (self.triangles.as_ref()?, *self.ranges.get(selected)?);
        let own = Arc::new(Triangles::new((start..start + count).map(|t| all.triangle(t)).collect()));
        if self.owns.values().map(|kept| kept.len()).sum::<usize>() + count > OWN_KEPT {
            self.owns.clear();
        }
        if count <= OWN_KEPT {
            self.owns.insert(selected, own.clone());
        }
        Some(own)
    }

    /// Another selection (None: nothing): auto scale starts over, its own triangles found
    fn select(&mut self, selected: Option<usize>) {
        if selected != self.selected {
            self.selected = selected;
            self.selection += 1;
            self.own = self.own_triangles();
        }
    }

    /// Select Nearest (the add-on's select_nearest()): every NEAREST_EVERY s, the object whose surface is nearest the
    /// camera selected as a click on it selects it (its scaling target in its place, its scaling config applied), once
    /// it's NEAREST_MARGIN nearer than the selected object's surface; a selection the scene pins stays
    fn select_nearest(&mut self, dt: f64) {
        if !self.live.flight.as_ref().is_ok_and(|f| f.select_nearest) || self.pinned.is_some() {
            self.nearest_wait = 0.0;
            return;
        }
        self.nearest_wait -= dt;
        if self.nearest_wait > 0.0 {
            return;
        }
        self.nearest_wait = NEAREST_EVERY;
        let c = self.drone.shown().position;
        let Some((_, distance, t)) = self.triangles.as_ref().and_then(|tr| tr.nearest_triangle(c)) else { return };
        let Some(&owner) = self.owners.get(t) else { return };
        let best = self.targets[owner].unwrap_or(owner);
        if Some(best) == self.selected {
            return;
        }
        if let Some((_, held)) = self.own.as_ref().and_then(|own| own.nearest(c))
            && !(distance < (1.0 - NEAREST_MARGIN) * held)
        {
            return;
        }
        self.select(Some(best));
        self.released = false;
        self.apply_config(self.configs[best].clone());
    }

    /// A scaling config applied to the flight's settings, as the add-on applies one on a click
    fn apply_config(&mut self, config: Option<Value>) {
        if let Some(config) = config {
            self.live.apply_config(&config);
        }
    }

    /// Where the drone's pose of a flight state is in another's space (flight_between()): a scene's world never changes,
    /// its loops and wraps jump the drone in it (scene_jump(), by the selected object and its settings now)
    fn placing(&mut self, from: &Value, to: &Value, seconds: f64) -> Option<crate::drone::Placing> {
        let features = &self.live.flight.as_ref().ok()?.features;
        let mut measure = |p: V3| {
            let o = self.selected?;
            let nearest = self.own.as_deref().and_then(|own| own.nearest(p)).map(|(point, _)| point);
            let (origin, rotation) = (self.origins[o], self.rotations[o]);
            Some(Target { origin, nearest, surface_only: false, rotation, selection: self.selection })
        };
        crate::drone::scene_jump(features, from, to, seconds, &mut measure)
    }

    /// follow(), its errors as text
    fn follow_state(&mut self, text: &str) -> Result<(), String> {
        let state = crate::drone::read_state(text, "scene", &self.name)?;
        // (selected as the pilot is, the object's config applied as a click applies it, or let go as the pilot's Auto
        // Deselect let go: what the scene pins selected, the scene's default config applied as it was there)
        let (selected, released) = crate::map::selection_of(&state);
        let selected = match selected {
            Some(name) => Some(self.names.iter().position(|n| n == name).ok_or_else(|| format!("no object {name}"))?),
            None => None,
        };
        // (a state is taken whole or not at all, as a surface map's: ErSurfaceMap's follow_state(). The drone was moved
        // before the selected object was looked for, and stayed there with the state refused)
        self.drone.follow(state.get("drone").ok_or("no drone")?)?;
        self.following = true;
        if (selected, released) != (self.selected, self.released) {
            self.select(selected);
            self.released = released;
            match (released, selected) {
                (true, _) => self.apply_config(self.config_frame.default.clone()),
                (false, Some(o)) => self.apply_config(self.configs[o].clone()),
                (false, None) => (),
            }
        }
        Ok(())
    }
}

// (and the flight #[func]s every map class has alike: drone::flight_funcs!)
crate::drone::flight_funcs!(ErScene);

#[godot_api]
impl ErScene {
    /// The drone flown for dt by the controller's raw axes and the keyboard's overrides (a control's name to its
    /// effect, -1 to 1: ErSurfaceMap.fly_controls())
    #[func]
    fn fly_controls(&mut self, axes: PackedFloat64Array, keys: VarDictionary, dt: f64) {
        self.fly_frame(axes.as_slice(), &overrides(&keys), dt);
    }

    /// Free flight: the camera moved by delta (Godot's axes, world units), then a frame of dt with the controls at rest
    /// (auto scale and stop at surface still at work)
    #[func]
    fn fly(&mut self, delta: Vector3, dt: f64) {
        if self.following {
            return;
        }
        self.drone.moved(map_axes(delta));
        self.fly_frame(&[], &BTreeMap::new(), dt);
    }

    /// The flight as drawn now, for a follower (the spectator view): one line of JSON (drone::flight_state()). A
    /// scene's world never changes (null): its loops are jumps of the drone's pose (the core's, by its scale's limits),
    /// in the pose already, and the stage is placed about wherever the camera is. Besides the pose, what the frame
    /// draws differently by is the selected object: its scaling config (the HUD's horizon and what it's level with)
    #[func]
    fn flight_state(&self) -> GString {
        let selected = (self.selected.map(|o| self.names[o].as_str()), self.released);
        GString::from(crate::drone::flight_state("scene", &self.name, &self.drone, Value::Null, selected).as_str())
    }

    /// The click pressed (the add-on's click()): the object the view points at selected (the first triangle a ray from
    /// the camera along the view hits before the clip end; an object's scaling target in its place), its scaling config applied; nothing
    /// hit, nothing selected. A selection the scene pins stays, its config applied again. A follower's selection is its
    /// pilot's (follow()): nothing.
    #[func]
    fn select_center(&mut self) {
        let (Some(triangles), Ok(_)) = (self.triangles.as_ref(), self.live.flight.as_ref()) else { return };
        if self.following {
            return;
        }
        // (as far as the view reaches: what's past the clip end isn't drawn, and the add-on's click picks only what
        // is, as the other map classes' do. It had no reach: the code review of 17 December 2026)
        let reach = self.drone.shown_clip().1;
        let hit = triangles.ray(self.drone.shown().position, self.drone.view()).filter(|(along, _)| *along <= reach);
        let owner = hit.and_then(|(_, t)| self.owners.get(t).copied());
        let selected = self.pinned.or(owner.map(|o| self.targets[o].unwrap_or(o)));
        self.select(selected);
        self.released = false;
        if let Some(o) = selected {
            self.apply_config(self.configs[o].clone());
        }
    }

    /// The click let go (the add-on's click(), released): with Auto Deselect, nothing selected (unless the scene pins a
    /// selection) and the scene's default config applied; a follower's, nothing
    #[func]
    fn click_released(&mut self) {
        if self.live.flight.as_ref().is_ok_and(|f| f.auto_deselect) && !self.following {
            self.select(self.pinned);
            self.released = true;
            self.apply_config(self.config_frame.default.clone());
        }
    }

    /// The selected object's name ("" for none)
    #[func]
    fn selected_name(&self) -> GString {
        GString::from(self.selected.map_or("", |o| self.names[o].as_str()))
    }

    /// How far the camera is from the nearest geometry (world units)
    #[func]
    fn height(&self) -> f64 {
        self.height_now()
    }

    /// Away from the nearest geometry (Godot's axes); zero before the first frame
    #[func]
    fn up(&self) -> Vector3 {
        let Some((point, d, _)) = self.nearest else { return Vector3::ZERO };
        if d <= 0.0 || d.is_nan() {
            return Vector3::ZERO;
        }
        let c = self.drone.shown().position;
        godot_axes([(c[0] - point[0]) / d, (c[1] - point[1]) / d, (c[2] - point[2]) / d])
    }

    /// The scene's background color
    #[func]
    fn background(&self) -> Color {
        self.background
    }

    /// Where the eyes are the picture is drawn from this frame, as it's about to be drawn (main.gd's frames_look()): what
    /// they can't see of a scene of many triangles is left out (seen.rs). None: everything is drawn
    #[func]
    fn frames_look(&mut self, eyes: Array<Transform3D>, lenses: Array<Projection>, slack: f64) {
        let began = Instant::now();
        let (map, shown) = (self.base().get_global_transform(), self.drone.shown().position);
        let (Some(seen), Some(triangles)) = (self.seen.as_mut(), self.triangles.as_ref()) else { return };
        // (the map's drawn so many times its size about the drone's camera)
        let size = f64::from(map.basis.col_a().length());
        let ways = [map.basis.col_a(), map.basis.col_b(), map.basis.col_c()];
        let to_scene = |p: Vector3| {
            let off = p - map.origin;
            let own = ways.map(|way| f64::from(way.dot(off)) / size / size);
            [shown[0] + own[0], shown[1] - own[2], shown[2] + own[1]]
        };
        let eyes: Vec<_> = (eyes.iter_shared().zip(lenses.iter_shared()))
            .map(|(eye, lens)| seen::eye_of(eye, lens, to_scene, size))
            .collect();
        seen.look(&eyes, slack / size, triangles, &self.owners);
        self.looked += began.elapsed().as_secs_f64();
    }

    /// A test's: how many of the biggest triangles things were looked for behind last frame, how many meshes were behind
    /// them, and how many of those drawn were drawn from the front only
    #[func]
    fn seen_stats(&self) -> PackedInt32Array {
        self.seen.as_ref().map_or(PackedInt32Array::new(), |seen| seen.told.iter().map(|&n| n as i32).collect())
    }

    /// The scene's own outlines (each object's back faces drawn wider) drawn or not: not while the host draws Blender's
    #[func]
    fn set_own_outlines(&mut self, on: bool) {
        let Some(outlines) = self.outlines.clone().filter(|_| on != self.own_outlines()) else { return };
        for material in &mut self.materials {
            if on {
                material.set_next_pass(&outlines);
            } else {
                material.set_next_pass(Gd::null_arg());
            }
        }
        if self.outlined.is_empty() {
            return;
        }
        let unseen = self.unseen.get_or_insert_with(|| {
            let (mut shader, mut material) = (Shader::new_gd(), ShaderMaterial::new_gd());
            shader.set_code(UNSEEN);
            material.set_shader(&shader);
            material
        });
        let drawn = if on { &outlines } else { &*unseen };
        for mesh in &mut self.outlined {
            mesh.set_surface_override_material(1, drawn);
        }
    }

    /// Settings the map was exported without, at defaults (JSON, group -> property -> value: the settings schema's);
    /// the map's own are kept (map::Live::fill())
    #[func]
    fn fill_settings(&mut self, defaults: GString) {
        if let Ok(defaults) = serde_json::from_str(&defaults.to_string()) {
            self.live.fill(&defaults);
        }
    }

    /// One setting changed (the settings panel's): group's property prop to value (JSON); "" if it's taken, else why not
    #[func]
    fn set_setting(&mut self, group: GString, prop: GString, value: GString) -> GString {
        let result = serde_json::from_str(&value.to_string())
            .map_err(|e| e.to_string())
            .and_then(|v| self.live.set(&group.to_string(), &prop.to_string(), v));
        GString::from(result.err().unwrap_or_default().as_str())
    }

    /// What the HUD's horizon is level with (Godot's axes; zero while hidden): the selected object's origin, or its
    /// own surface with Horizon's Mesh, else the drone's gravity
    #[func]
    fn horizon_down(&self) -> Vector3 {
        self.horizon_down_from(Vector3::ZERO)
    }

    /// The horizon's down from the camera moved by eyes (world units, Godot's axes: the headset's eyes off the drone's
    /// camera): toward the selected object's origin as the eyes see it (it turns as the head moves about it), or with
    /// Horizon's Mesh to its surface's nearest point to the eyes (the head moving over it moves that point, the horizon
    /// staying square to the surface)
    #[func]
    fn horizon_down_from(&self, eyes: Vector3) -> Vector3 {
        let Ok(flight) = self.live.flight.as_ref() else { return Vector3::ZERO };
        let e = crate::drone::map_axes(eyes);
        let c = self.drone.shown().position;
        let at = [c[0] + e[0], c[1] + e[1], c[2] + e[2]];
        // (its surface searched only where the horizon is shown and level with it: horizon_down() reads it nowhere else)
        let own = self.own.as_ref().filter(|_| flight.features.horizon && flight.features.horizon_mesh);
        let target = self.selected.map(|o| (self.origins[o], own.and_then(|t| t.nearest(at)).map(|(p, _)| p)));
        self.drone.horizon_down(flight, &flight.features, target, e).map_or(Vector3::ZERO, godot_axes)
    }

    /// The scene's sky and fog for main.gd (empty: the background color)
    #[func]
    fn sky(&self) -> VarDictionary {
        self.sky.as_ref().map(crate::sky_dictionary).unwrap_or_default()
    }

    /// How far the fog's distances reach now (world units): the scene's fog distance at the drone's scale; 0 without
    #[func]
    fn fog_distance(&self) -> f64 {
        self.sky.as_ref().and_then(|s| s.fog.as_ref()).map_or(0.0, |f| self.drone.fog_distance(f.distance))
    }

    /// The HUD's readouts (Altitude, Speed, Scale, Scale Speed: those the scene shows), a line each
    #[func]
    fn readouts(&self) -> GString {
        GString::from(self.live.flight.as_ref().map(|f| self.drone.readouts(f)).unwrap_or_default().as_str())
    }

    #[func]
    fn stats(&self) -> GString {
        let each = if self.ticks > 0 { 1000.0 / self.ticks as f64 } else { 0.0 };
        let (ms, looked) = (each * self.spent, each * self.looked);
        let mesh = self.live.flight.as_ref().map_or(true, |f| f.features.auto_scale_mesh);
        let on = self.live.flight.as_ref().is_ok_and(|f| f.features.auto_scale);
        let about = match self.selected {
            Some(o) if !on => format!("auto scale off ({} selected)", self.names[o]),
            Some(o) if !mesh => format!("auto scale about {}'s origin", self.names[o]),
            Some(o) => format!("auto scale to the nearest surface ({} selected)", self.names[o]),
            None => "nothing selected".to_string(),
        };
        let f = &self.drone.features;
        GString::from(
            format!(
                "drone x{:.3e}, nearest geometry {:.3e} away, clip {:.2e}..{:.2e}, {about}, tick {:.2} ms{}",
                self.drone.pose.scale,
                self.height_now(),
                f.clip_start,
                f.clip_end,
                ms,
                self.seen.as_ref().map_or(String::new(), |s| {
                    let [walls, behind, front] = s.told;
                    format!(", {walls} walls, {behind} meshes behind them, {front} without far sides, {looked:.2} ms")
                })
            )
            .as_str(),
        )
    }

    #[func]
    fn trace(&self) -> GString {
        let c = self.drone.shown().position;
        GString::from(
            format!(
                "camera ({:.6}, {:.6}, {:.6}) x{:.4e} nearest {:.4e}",
                c[0],
                c[1],
                c[2],
                self.drone.pose.scale,
                self.height_now()
            )
            .as_str(),
        )
    }
}
