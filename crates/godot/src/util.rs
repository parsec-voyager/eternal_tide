//! Helpers the host's maps share (out of lib.rs: the code review's split of 16 December 2026, moved as they were,
//! re-exported at the crate's root so crate:: paths stay): the materials' look and their code for the headset, a file's
//! bytes, the run's arguments, the sky's dictionary, a world's text, Godot's floats' range, a panic's message, a
//! polygon's normal and an ArrayMesh from arrays.

use super::*;

/// A map's color (linear, as all of them are: the levels' vertex colors, the patches' tables) for a vec4 uniform: as a
/// Vector4, which Godot passes as it is. A Color set on a vec4 uniform it takes as sRGB and makes linear, source_color
/// or not (a probe, 13 December 2026: (0.5, 0.25, 0.05) set so drawn as 0.5, as a vertex color or a Vector4 as 0.74),
/// so the map's own surface tinted with a giant level's color (its bar holding the drone) was darker than the level
/// drawn a frame before, and the picture stepped as the level went from drawn to giant: 15% of it in the smooth Darb
/// torus's slow floor dive, its light 0.55 to 0.35; the level's orange (217, 171, 61) on the screen, the surface's
/// (211, 122, 21).
pub(crate) fn linear_uniform(color: [f32; 4]) -> Variant {
    Vector4::new(color[0], color[1], color[2], color[3]).to_variant()
}

/// The floor's levels ordered by the stencil, not by a push apart in depth (the default since 17 December 2026; a
/// run's `--depth-floor` the old way, a test's, till the user has flown this one): drawn finest first (render_priority,
/// lib.rs's one ranking), each marking the pixels it covers, a coarser level drawn only where no finer one has. Their
/// pushes were 0.06% of the distance a level apart, and a level's flat parts over a curved surface sag off it by more
/// (the smooth monkey's coarse patches 15 times that at loop 26): wherever a level's parts changed, a coarser one came
/// out over finer ones for a frame; and the frames' feet met a floor that wasn't where it's drawn. Godot reads the
/// stencil only in a material that doesn't write depth (it draws them after every solid thing, by render_priority,
/// lowest first: a probe, 17 December, the Mac's renderer and the headset's alike); the map's own surface still does,
/// pushed back as before, so what's behind a hill stays hidden, and the frames meet the floor by depth, at its own.
/// Drawn after every solid thing, the levels aren't in the picture a screen's fog would be taken from: their fog is
/// each material's own on the screen too (main.gd's show_fog()). Set from the run's arguments in ready(), on the main
/// thread: the levels' shaders are made there.
pub(crate) static STENCIL_FLOOR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// A floor level's shader code ordered by the stencil where STENCIL_FLOOR is on (not the map's own surface's: it keeps
/// writing depth)
pub(crate) fn stenciled(code: &str) -> String {
    if !STENCIL_FLOOR.load(std::sync::atomic::Ordering::Relaxed) {
        return code.to_string();
    }
    let Some(end) = code.find("render_mode ").and_then(|from| code[from..].find(';').map(|to| from + to)) else {
        godot_warn!("stenciled: a floor shader with no render_mode: drawn by depth");
        return code.to_string();
    };
    format!("{}, depth_draw_never;\nstencil_mode read, write, compare_not_equal, 1;{}", &code[..end], &code[end + 1..])
}

/// How many times PATCH_PIECE and the supertiles' PIECE the floor's parts are across: 4 where the levels are ordered by
/// the stencil (4096 of the drone's heights: a part's corners that far off are a float's digits of it out under the
/// drone, 0.04% of the height at most, which a push apart of 0.06% a level couldn't have and the stencil's order
/// can: the pictures the same pixel for pixel at seven held moments of three flights, 5 to 9% fewer triangles, 0.3 ms
/// of the headset's GPU a frame at the user's Penrose monkey's slow moment, 17 December 2026), 1 by depth
pub(crate) fn piece_times() -> f64 {
    if STENCIL_FLOOR.load(std::sync::atomic::Ordering::Relaxed) { 4.0 } else { 1.0 }
}

/// The map's own surface's code for its second drawing (lib.rs's surface_node()): after every level (its material's
/// render_priority), where none has marked the stencil, at the depth its first drawing wrote
pub(crate) fn after_levels(code: &str) -> String {
    let Some(end) = code.find("render_mode ").and_then(|from| code[from..].find(';').map(|to| from + to)) else {
        return code.to_string();
    };
    format!("{}, depth_draw_never;\nstencil_mode read, compare_not_equal, 1;{}", &code[..end], &code[end + 1..])
}

/// A lit material's shader code as this host draws it: in a headset (OpenXR running: the Quest's Mobile renderer, half
/// floats) without the sun's specular, whose half-float math overflowed on far pieces and, with the fog's share there
/// rounded to all of it, came out NaN: black specks on the arches the fog had all but hidden against the sky
/// (tests/xr_specks.gd: 625 specks, 0 without specular, 2026-12-02). The pieces are rough: their specular is a faint sheen.
pub(crate) fn material_code(code: &str) -> String {
    let headset = XrServer::singleton().find_interface("OpenXR").is_some_and(|openxr| openxr.is_initialized());
    if !headset {
        code.to_string()
    } else if code.contains("specular_schlick_ggx") {
        code.replacen("specular_schlick_ggx", "specular_disabled", 1)
    } else {
        code.replacen("render_mode ", "render_mode specular_disabled, ", 1)
    }
}

/// A material's code lit as Blender's Rendered look lights it (the project's look.gdshaderinc: unshaded, its color
/// times the MatCap and the sun's term), where the code says its color as "ALBEDO = <color> * fog.tint;": the frames'
/// pieces' and the floors' (the user's, 10 December 2026, Blender's picture beside the host's own: "apply the blender
/// look"; the fractal maps' cells have it in their own code; a scene map's objects are lit as before, as their glTF's
/// materials). Godot's sun and ambient light lit them before: brighter, paler. The code as it was where it isn't
/// written so, and for a run with --lit among its arguments (a test's: the old light, for what the look costs the
/// headset's GPU beside it).
pub(crate) fn looked(code: &str) -> String {
    look_code(code, "FRONT_FACING ? NORMAL : -NORMAL").unwrap_or_else(|| code.to_string())
}

/// [`looked`] for the floor's levels: lit on the side the eye sees, whichever way a polygon's normal was made. A coarse
/// level's bars cut near the drone, or a patch, take their normal from the face's lattice, and on a face whose lattice
/// runs the other way round it pointed into the body: lit from behind, a level's colors drawn a fifth as bright as the
/// map's own surface draws them, and the view behind the bars stepped that much as the level went giant and the surface
/// took its color (the cells maps' backdrop flips, torus_strapwork, 13 December 2026: 12% of the picture). The frames'
/// pieces keep [`looked`]'s: a smooth one's normals turn from the eye near its outline.
pub(crate) fn looked_floor(code: &str) -> String {
    look_code(code, "(dot(NORMAL, VIEW) < 0.0 ? -NORMAL : NORMAL)").unwrap_or_else(|| code.to_string())
}

fn look_code(code: &str, normal: &str) -> Option<String> {
    static LIT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    const FOG: &str = "#include \"res://fog.gdshaderinc\"";
    if *LIT.get_or_init(|| user_args().iter().any(|a| a == "--lit")) || code.contains("look.gdshaderinc") || !code.contains(FOG) {
        return None;
    }
    let from = code.find("    ALBEDO = ")?;
    let to = from + code[from..].find(" * fog.tint;")?;
    let color = &code[from + "    ALBEDO = ".len()..to];
    let lit = format!("    ALBEDO = er_look({color}, {normal}, INV_VIEW_MATRIX)");
    let code = format!("{}{lit}{}", &code[..from], &code[to..]);
    let code = code.replacen(FOG, &format!("{FOG}\n#include \"res://look.gdshaderinc\""), 1);
    Some(code.replacen("render_mode ", "render_mode unshaded, ", 1))
}

/// A file's bytes as Godot reads it (FileAccess: res:// in the project or the APK, user://, or a path on disk), so a
/// map's files load where res:// is no folder (the Quest: inside the APK, where std::fs can't reach)
pub(crate) fn read_file(path: &str) -> Result<Vec<u8>, String> {
    use godot::classes::FileAccess;
    let gpath = GString::from(path);
    if !FileAccess::file_exists(&gpath) {
        return Err(format!("{path}: no such file"));
    }
    let bytes = FileAccess::get_file_as_bytes(&gpath);
    if bytes.is_empty() {
        return Err(format!("{path}: {:?}", FileAccess::get_open_error()));
    }
    Ok(bytes.to_vec())
}

/// The run's own arguments as the project's scripts take them (args.gd's user(): the command line's after --, and in
/// the Quest the lines of user://launch_args too, which args.gd reads once and deletes, so a node asks args.gd, not the
/// file); the command line's alone if args.gd isn't there
pub(crate) fn user_args() -> Vec<String> {
    use godot::classes::{Os, ResourceLoader, Script};
    let words = ResourceLoader::singleton()
        .load("res://args.gd")
        .and_then(|resource| resource.try_cast::<Script>().ok())
        .and_then(|mut script| script.call("user", &[]).try_to::<PackedStringArray>().ok())
        .unwrap_or_else(|| Os::singleton().get_cmdline_user_args());
    words.as_slice().iter().map(|word| word.to_string()).collect()
}

/// A scene's sky for main.gd's sky and fog (sky.gdshader, fog.gdshader): color (linear), and with a sun its direction
/// (Godot's axes), color, whole and starts (the cosines where its disc is whole and starts), brightness, how much it
/// lights the surfaces (sun_light), and glow strengths and widths; with fog, its extinction and airlight distances (fog distances)
pub(crate) fn sky_dictionary(sky: &map::Sky) -> VarDictionary {
    let mut out = VarDictionary::new();
    let rgb = |c: [f64; 3]| Color::from_rgba(c[0] as f32, c[1] as f32, c[2] as f32, 1.0);
    let vector = |v: [f64; 3]| Vector3::new(v[0] as f32, v[1] as f32, v[2] as f32);
    out.set("color", rgb(sky.color));
    if let Some(sun) = &sky.sun {
        out.set("sun_direction", godot_axes(sun.direction));
        out.set("sun_color", rgb(sun.color));
        out.set("whole", sun.whole);
        out.set("starts", sun.starts);
        out.set("brightness", sun.brightness);
        out.set("sun_light", sun.light);
        let glow = |k: usize| -> Vector3 {
            let pick = |i: usize| sun.glow.get(i).map_or(0.0, |g| if k == 0 { g.0 } else { g.1 }) as f32;
            Vector3::new(pick(0), pick(1), pick(2))
        };
        out.set("glow_strength", glow(0));
        out.set("glow_width", glow(1));
    }
    if let Some(fog) = &sky.fog {
        out.set("fog_extinction", vector(fog.extinction));
        out.set("fog_airlight", vector(fog.airlight));
    }
    out
}

/// A stick's place in a flight's per-stick arrays (throttle, yaw, pitch, roll)
pub(crate) fn stick_index(stick: &str) -> Option<usize> {
    ["throttle", "yaw", "pitch", "roll"].iter().position(|s| *s == stick)
}

/// A world's text (the add-on's World.text(): its levels, then its anchor's key (kind, a, b, c) in hex)
pub(crate) fn world_text(levels: i64, key: &Key) -> String {
    match key {
        Key::Vertex(v) => format!("{levels} 0 {v:x} 0 0"),
        Key::Edge(e, t) => format!("{levels} 1 {e:x} {t:x} 0"),
        Key::Face(f, i, j) => format!("{levels} 2 {f:x} {i:x} {j:x}"),
    }
}






/// What the guards hid instead of handing Godot a place it refuses ("Condition !v.is_finite()" every frame): far (an
/// infinity: a level past a float's range from the camera, nowhere on the screen) and not a number (a bug upstream,
/// said once as an error, which fails the batteries), for the stats line. Unsaid, a guard could hide a bug: battery 29
/// (14 December 2026) passed with 41,151 of Godot's errors where two of them were missing.
pub(crate) static HIDDEN: [std::sync::atomic::AtomicU64; 2] = [std::sync::atomic::AtomicU64::new(0), std::sync::atomic::AtomicU64::new(0)];

/// Whether a node can be placed at these numbers (each finite as Godot's floats), what's hidden counted ([`HIDDEN`])
pub(crate) fn placeable(values: &[f32]) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    if values.iter().all(|x| x.is_finite()) {
        return true;
    }
    if values.iter().any(|x| x.is_nan()) {
        if HIDDEN[1].fetch_add(1, Relaxed) == 0 {
            godot_error!("a node placed at not a number, hidden (the first; the stats line counts them): {values:?}");
        }
    } else {
        HIDDEN[0].fetch_add(1, Relaxed);
    }
    false
}


/// A panic's message (a build caught panicking on a worker thread: said as its error, the thread going on)
pub(crate) fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_else(|| "a panic".into())
}

pub(crate) fn polygon_normal(p: &[V3]) -> Vector3 {
    if p.len() < 3 {
        return Vector3::UP;
    }
    let (a, b) = (
        [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]],
        [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]],
    );
    let n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if length > 0.0 {
        Vector3::new((n[0] / length) as f32, (n[1] / length) as f32, (n[2] / length) as f32)
    } else {
        Vector3::UP
    }
}

pub(crate) fn array_mesh(
    vertices: Vec<Vector3>,
    normals: Vec<Vector3>,
    colors: Vec<Color>,
    indices: Vec<i32>,
) -> Gd<ArrayMesh> {
    let mut arrays = VarArray::new();
    arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    arrays.set(ArrayType::VERTEX.ord() as usize, &PackedVector3Array::from(vertices.as_slice()).to_variant());
    arrays.set(ArrayType::NORMAL.ord() as usize, &PackedVector3Array::from(normals.as_slice()).to_variant());
    arrays.set(ArrayType::COLOR.ord() as usize, &PackedColorArray::from(colors.as_slice()).to_variant());
    arrays.set(ArrayType::INDEX.ord() as usize, &PackedInt32Array::from(indices.as_slice()).to_variant());
    let mut mesh = ArrayMesh::new_gd();
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
    mesh
}
