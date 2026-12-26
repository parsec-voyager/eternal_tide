//! Helpers the host's maps share (out of lib.rs: the code review's split of 16 December 2026, moved as they were,
//! re-exported at the crate's root so crate:: paths stay): the materials' look and their code for the headset, a file's
//! bytes, the run's arguments, the sky's dictionary, a world's text, Godot's floats' range, a panic's message, a
//! polygon's normal and an ArrayMesh from arrays.

use super::*;
pub(crate) use eternal_return_surface::world_text;

/// A map's color (linear, as all of them are: the levels' tables) for a vec4 uniform: as a
/// Vector4, which Godot passes as it is. A Color set on a vec4 uniform it takes as sRGB and makes linear, source_color
/// or not (a probe, 13 December 2026: (0.5, 0.25, 0.05) set so drawn as 0.5, as a vertex color or a Vector4 as 0.74),
/// so the map's own surface tinted with a giant level's color (its bar holding the drone) was darker than the level
/// drawn a frame before, and the picture stepped as the level went from drawn to giant: 15% of it in the smooth Darb
/// torus's slow floor dive, its light 0.55 to 0.35; the level's orange (217, 171, 61) on the screen, the surface's
/// (211, 122, 21).
pub(crate) fn linear_uniform(color: [f32; 4]) -> Variant {
    Vector4::new(color[0], color[1], color[2], color[3]).to_variant()
}

/// A material and its uniforms as they were last set through here: one set again to what it already is isn't sent.
/// Godot doesn't look: every set goes to the renderer, which writes all the material's numbers out again before the next
/// frame, and for a texture, the same one too, makes its bindings again.
pub(crate) struct Uniforms {
    pub material: Gd<ShaderMaterial>,
    set: Vec<(&'static str, Variant)>,
}

impl Uniforms {
    pub fn new(material: Gd<ShaderMaterial>) -> Uniforms {
        Uniforms { material, set: Vec::new() }
    }

    pub fn set(&mut self, name: &'static str, value: Variant) {
        match self.set.iter_mut().find(|(known, _)| *known == name) {
            Some((_, was)) if *was == value => return,
            Some((_, was)) => *was = value.clone(),
            None => self.set.push((name, value.clone())),
        }
        self.material.set_shader_parameter(name, &value);
    }
}

/// A floor level's shader code as its level is drawn: ordered by the stencil, not by depth. The levels are drawn
/// finest first (render_priority, lib.rs's one ranking), each marking the pixels it covers, a coarser level drawn only
/// where no finer one has, every one at the surface's own depth, so the frames' feet meet the floor where they stand.
/// (Till 17 December 2026 they were pushed apart in depth, 0.06% of the distance a level, and a level's flat parts over
/// a curved surface sag off it by more, the smooth monkey's coarse patches 15 times that at loop 26: wherever a level's
/// parts changed, a coarser one came out over finer ones for a frame.) Godot reads the stencil only in a material that
/// doesn't write depth (it draws them after every solid thing, by render_priority, lowest first: a probe, the Mac's
/// renderer and the headset's alike); the map's own surface writes it for them (lib.rs's surface_node()), so what's
/// behind a hill stays hidden. Drawn after every solid thing, the levels aren't in a picture taken of the screen
/// before them: their fog is each material's own (fog.gdshaderinc).
///
/// Its price, the headset's GPU at the user's Penrose monkey flight's slowest moment: 11.5 ms a frame against 10.8 by
/// depth. Pushed apart in depth and drawn nearest first, a coarser level's hidden parts were dropped by the GPU's
/// coarse depth test before they were filled in; a level that reads and writes the stencil is filled in and refused
/// pixel by pixel (the levels writing depth as well: the same, 12.2 against 12.3 as first built). The user's choice,
/// 17 December 2026: their flights' frame rates the same on every other map.
pub(crate) fn stenciled(code: &str) -> String {
    let Some(end) = code.find("render_mode ").and_then(|from| code[from..].find(';').map(|to| from + to)) else {
        godot_warn!("stenciled: a floor shader with no render_mode: drawn by depth");
        return code.to_string();
    };
    format!("{}, depth_draw_never;\nstencil_mode read, write, compare_not_equal, 1;{}", &code[..end], &code[end + 1..])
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

/// A solid thing's material's code that also says which piece each pixel is of, for the panel's Outlines and Cavity (the
/// project's lines.gd, which draws a line where two meet): number, worked out at each corner from what the material
/// has there and alike over a piece (0 to 1, any two pieces' likely apart), kept as one of 126 in the material's
/// ROUGHNESS, which an unshaded material's light has no use for and Godot's picture of the normals carries. A lit
/// material's code, whose light it is, is left as it was, and in a headset every one's (material_code() says when that is):
/// its renderer has no such picture.
pub(crate) fn numbered(code: &str, number: &str) -> String {
    let headset = XrServer::singleton().find_interface("OpenXR").is_some_and(|openxr| openxr.is_initialized());
    if headset || crate::edges::own() || !code.contains("unshaded") {
        return code.to_string();
    }
    let at_corners = format!("varying flat float er_piece;\nvoid vertex() {{\n    er_piece = {number};");
    let code = if code.contains("void vertex() {") {
        code.replacen("void vertex() {", &at_corners, 1)
    } else {
        code.replacen("void fragment() {", &format!("{at_corners}\n}}\nvoid fragment() {{"), 1)
    };
    code.replacen(
        "void fragment() {",
        "void fragment() {\n    ROUGHNESS = (1.0 + floor(125.99 * fract(er_piece))) / 127.0;",
        1,
    )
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
    if *LIT.get_or_init(|| user_args().iter().any(|a| a == "--lit"))
        || code.contains("look.gdshaderinc")
        || !code.contains(FOG)
    {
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
        // (a file that's read whole and has nothing in it is no error of Godot's: its word for that is OK)
        let error = FileAccess::get_open_error();
        return Err(if error == godot::global::Error::OK {
            format!("{path}: it's empty")
        } else {
            format!("{path}: {error:?}")
        });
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

/// A scene's sky for main.gd's sky and fog (sky.gdshader, fog.gdshaderinc): color (linear), and with a sun its direction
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

/// What the guards hid instead of handing Godot a place it refuses ("Condition !v.is_finite()" every frame): far (a
/// level past a float's range from the camera as drawn, nowhere on the screen) and not a number (a bug upstream,
/// said once as an error, which fails the batteries), for the stats line. Unsaid, a guard could hide a bug: battery 29
/// (14 December 2026) passed with 41,151 of Godot's errors where two of them were missing.
pub(crate) static HIDDEN: [std::sync::atomic::AtomicU64; 2] =
    [std::sync::atomic::AtomicU64::new(0), std::sync::atomic::AtomicU64::new(0)];

/// The map's drawn scale for this tick's placings (f32 bits): main.gd's render_scale, 1 / the drone's view scale, which
/// Godot multiplies every placing under the map by ([`set_drawn_scale`])
static DRAWN_SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);

/// The most a placing may come to drawn: Godot's floats' range less 2^16. The renderer goes on to add a mesh's own
/// size to it (its bounds), and a node hidden keeps its last placing while the drone's scale grows till its next loop
/// (a loop factor or so, far under 2^16). Nothing that far is seen: the view ends some 300 km off at most (xr.gd's
/// FAR_MOST).
const DRAWN_MOST: f32 = f32::MAX / 65536.0;

/// The map's drawn scale for the tick's placings, set once its loop or recenter is done: 1 / view_scale, the drone's,
/// as main.gd's scale_view() works render_scale out after the tick (1 where it isn't a positive number, as there)
pub(crate) fn set_drawn_scale(view_scale: f64) {
    let drawn = if view_scale > 0.0 && view_scale.is_finite() { 1.0 / view_scale } else { 1.0 };
    DRAWN_SCALE.store((drawn as f32).to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// Whether a number of a placing is within Godot's floats' range drawn ([`DRAWN_MOST`] at the map's drawn scale)
pub(crate) fn drawn_within(x: f32) -> bool {
    (x * f32::from_bits(DRAWN_SCALE.load(std::sync::atomic::Ordering::Relaxed))).abs() <= DRAWN_MOST
}

/// Whether a node can be placed at these numbers: each within Godot's floats' range once the map's drawn scale
/// multiplies it ([`DRAWN_MOST`]); what's hidden counted ([`HIDDEN`]). The numbers alone in range weren't enough: a
/// frames level built some 125 levels up, placed at 4 x 10^37 at a drawn scale of 2.2, was past the range drawn, and
/// stayed so hidden, since Godot places a hidden node too; "Condition !v.is_finite()" every frame for seconds in the
/// headset's dives of the smooth Darb torus (21 December 2026).
pub(crate) fn placeable(values: &[f32]) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    if values.iter().all(|&x| drawn_within(x)) {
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
    payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic".into())
}

/// A polygon's normal, by all its corners (Newell's sum): a bar cut where it bends has corners along its side, its
/// first three in a line or a hair the other way round, and by those alone it was dark, or lit from below
pub(crate) fn polygon_normal(p: &[V3]) -> Vector3 {
    if p.len() < 3 {
        return Vector3::UP;
    }
    // (each corner from the first: its own two terms are nothing)
    let from = |q: &V3| [q[0] - p[0][0], q[1] - p[0][1], q[2] - p[0][2]];
    let mut n = [0.0; 3];
    let mut a = from(&p[1]);
    for q in &p[2..] {
        let b = from(q);
        n = [n[0] + a[1] * b[2] - a[2] * b[1], n[1] + a[2] * b[0] - a[0] * b[2], n[2] + a[0] * b[1] - a[1] * b[0]];
        a = b;
    }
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
    sided_mesh(&vertices, &normals, &colors, None, &indices)
}

/// array_mesh() with each corner's face's sides, for a material that draws the lines at them (edges.rs)
pub(crate) fn sided_mesh(
    vertices: &[Vector3],
    normals: &[Vector3],
    colors: &[Color],
    sides: Option<&[edges::Sides]>,
    indices: &[i32],
) -> Gd<ArrayMesh> {
    let mut arrays = VarArray::new();
    arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    arrays.set(ArrayType::VERTEX.ord() as usize, &PackedVector3Array::from(vertices).to_variant());
    arrays.set(ArrayType::NORMAL.ord() as usize, &PackedVector3Array::from(normals).to_variant());
    arrays.set(ArrayType::COLOR.ord() as usize, &PackedColorArray::from(colors).to_variant());
    arrays.set(ArrayType::INDEX.ord() as usize, &PackedInt32Array::from(indices).to_variant());
    let mut mesh = ArrayMesh::new_gd();
    if let Some(sides) = sides {
        edges::put(&mut arrays, sides);
        let flags = godot::classes::mesh::ArrayFormat::from_ord(edges::format());
        mesh.add_surface_from_arrays_ex(PrimitiveType::TRIANGLES, &arrays).flags(flags).done();
    } else {
        mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bar cut where it bends, seen from above: whichever of its corners is first, and with one along its side a hair
    /// inside the line or outside it
    #[test]
    fn a_corner_along_a_bars_side_leaves_its_normal() {
        for off in [-1e-6, -1e-12, 0.0, 1e-12, 1e-6] {
            let mut bar = vec![[0.0, 0.0, 0.0], [5.0, off, 0.0], [9.0, 0.0, 0.0], [9.0, 0.4, 0.0], [0.0, 0.4, 0.0]];
            for first in 0..bar.len() {
                assert!(
                    polygon_normal(&bar).dot(Vector3::new(0.0, 0.0, 1.0)) > 0.999,
                    "{off} off, from corner {first}"
                );
                bar.rotate_left(1);
            }
        }
        assert_eq!(polygon_normal(&[[0.0; 3]; 4]), Vector3::UP);
    }

    #[test]
    fn a_placing_is_checked_as_drawn() {
        set_drawn_scale(1.0);
        assert!(placeable(&[-6.3e32, 1.0, 4.2e30]));
        assert!(!placeable(&[-6.3e36, 1.0, 4.2e30]));
        // (the headset's Darb dive, 21 December 2026: a frames level built far up, its numbers in range alone, past it
        // at the drawn scale of 2.16)
        set_drawn_scale(1.0 / 2.16);
        assert!(!placeable(&[-6.3e36, -1.1e38, 1.8e38, 4.3e37]));
        assert!(placeable(&[-6.3e3, -1.1e3, 1.8e3, 4.3e2]));
        // (a drone grown huge draws the map small: what was past the range drawn comes into it)
        set_drawn_scale(1e10);
        assert!(placeable(&[-6.3e36, -1.1e38, 1.8e38, 4.3e37]));
        assert!(!placeable(&[f32::INFINITY]));
        set_drawn_scale(1.0);
    }

    /// Godot writes a shader's constants out with 14 decimals, so one smaller is 0 on the GPU and a guard made of it,
    /// max(x, 1.0e-30), guards nothing (22 December 2026: 25 of them): tiny.gdshaderinc's TINY is one that holds. (A
    /// number with all its digits written is worked out, its smallness a rounding error's: as good as 0.)
    #[test]
    fn no_shader_has_a_constant_godot_makes_0() {
        fn files(folder: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    files(&path, found);
                } else {
                    found.push(path);
                }
            }
        }
        let crate_folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let (mut found, mut shaders, mut wrong) = (Vec::new(), 0, Vec::new());
        files(&crate_folder.join("src"), &mut found);
        for entry in std::fs::read_dir(crate_folder.join("../../godot")).unwrap() {
            found.push(entry.unwrap().path());
        }
        for path in found {
            let kind = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if !["rs", "gdshader", "gdshaderinc"].contains(&kind) {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            // A Rust file's shaders: its constant strings
            let codes: Vec<&str> = if kind == "rs" {
                text.split("&str = \"").skip(1).filter_map(|rest| rest.split("\";\n").next()).collect()
            } else {
                vec![&text]
            };
            for line in codes.iter().flat_map(|code| code.lines()) {
                let code = line.split("//").next().unwrap();
                for word in code.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-')) {
                    let word = word.trim_start_matches('-');
                    let small = word.parse::<f64>().is_ok_and(|x| x != 0.0 && x.abs() < 5e-15);
                    if small && word.len() < 12 {
                        wrong.push(format!("{}: {}", path.display(), line.trim()));
                    }
                }
            }
            shaders += codes.iter().filter(|code| code.contains("void fragment()") || kind != "rs").count();
        }
        assert!(shaders > 30, "only {shaders} shaders found");
        assert!(wrong.is_empty(), "constants Godot makes 0:\n{}", wrong.join("\n"));
    }
}
