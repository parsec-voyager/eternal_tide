//! What a copies map's kinds that are nothing but smaller copies of themselves are drawn with (the engine's
//! copies/cells.rs: the Cantor cubes, the Sierpinski tetrahedron): a kind's pieces an instance each of its whole shape,
//! by a shader of its own that follows each pixel's ray on inside (copies_cells.gdshaderinc).

use super::batch::{FLOATS, axes};
use super::mesh::{Level, made};
use crate::march_low::shader;
use eternal_return_engine::copies::Rules;
use eternal_return_engine::copies::cells::{CORNERS, Cell, Shape, Whole};
use godot::classes::{Shader, ShaderMaterial};
use godot::prelude::*;

/// A piece's walls' digits are 5 bits each; so many faces' are in a float of its custom data
const FACES_A_FLOAT: usize = 3;
/// The shades a shader has room for: a digit each, and the last none's
const SHADES: usize = 32;

/// The kinds of the map that have a whole shape
pub(super) fn whole_kinds(rules: &Rules) -> Vec<usize> {
    (0..rules.kinds.len()).filter(|&kind| rules.kinds[kind].whole.is_some()).collect()
}

/// A cell as its shader takes it, in units of so many map units
pub(super) fn instance(cell: &Cell, size: f64) -> [f32; FLOATS] {
    let mut floats = [0.0; FLOATS];
    let long = cell.size / size;
    let columns = [0, 1, 2].map(|k| axes([0, 1, 2].map(|row| cell.turn[row][k] * long)));
    let middle = axes(cell.center.map(|x| x / size));
    for row in 0..3 {
        floats[4 * row..4 * row + 4].copy_from_slice(&[columns[0][row], columns[1][row], columns[2][row], middle[row]]);
    }
    let bits = 5 * FACES_A_FLOAT;
    (floats[12], floats[13]) = ((cell.walls & ((1 << bits) - 1)) as f32, (cell.walls >> bits) as f32);
    floats
}

/// How many triangles a cell's drawn with
pub(super) fn triangles(shape: Shape) -> usize {
    match shape {
        Shape::Cube => 6,
        Shape::Tetra => 4,
    }
}

/// A kind's pieces: their node with its mesh, and its material. alone: nothing else of the map is solid
pub(super) fn level(kind: usize, whole: &Whole, alone: bool) -> Result<(Level, Gd<ShaderMaterial>), String> {
    let mut material = ShaderMaterial::new_gd();
    material.set_shader(&own_shader(whole, alone)?);
    // (on a screen it's among what may be seen through, DRAWN_ONCE: the first of it, for it writes its depth)
    material.set_render_priority(-128);
    let mut set = |name: &str, value: Variant| material.set_shader_parameter(name, &value);
    let colors = whole.colors.iter().map(|&color| linear(color));
    let shades = (0..SHADES).map(|digit| whole.shades.get(digit).copied().flatten().map_or(Vector3::ONE, linear));
    let kept = whole.shades.iter().flatten().map(|&shade| linear(shade)).collect::<Vec<Vector3>>();
    let mean = kept.iter().fold(Vector3::ZERO, |sum, shade| sum + *shade) / kept.len() as f32;
    set("face_colors", colors.collect::<PackedVector3Array>().to_variant());
    set("shades", shades.collect::<PackedVector3Array>().to_variant());
    set("mean_shade", mean.to_variant());
    set("whole_pixels", (whole.pixels as f32).to_variant());
    Ok((Level::made(&format!("cells{kind}"), &mesh(whole.shape), &material), material))
}

/// The shape's shader with the kind's own lattice in it: a constant there costs a GPU far less than a number it's told
fn own_shader(whole: &Whole, alone: bool) -> Result<Gd<Shader>, String> {
    let bits = |there: &dyn Fn(usize) -> bool, many: usize| {
        (0..many).filter(|&bit| there(bit)).fold(0u32, |all, bit| all | 1 << bit)
    };
    let factor = whole.factor;
    let kept = bits(&|digit| whole.shades[digit].is_some(), whole.shades.len());
    let mut defines = format!("#define KEPT {kept:#x}\n");
    if alone {
        defines += "#define ALONE\n";
    }
    let name = match whole.shape {
        Shape::Tetra => "copies_tetra",
        Shape::Cube => {
            let along = |digit: usize, axis: usize| digit / factor.pow(2 - axis as u32) % factor;
            let levels = whole.levels();
            let cells = factor.pow(levels as u32);
            // (some slab at a place along an axis that has a copy in it)
            let slab = |axis: usize, place: usize| {
                (0..whole.shades.len()).any(|digit| whole.shades[digit].is_some() && along(digit, axis) == place)
            };
            let there = |up: bool| {
                let axes = |level: usize| {
                    [0, 1, 2].map(|axis| {
                        let seen = |cell: usize| {
                            let cell = if up { cell } else { cells - 1 - cell };
                            (0..level).all(|k| slab(axis, cell / factor.pow((levels - 1 - k) as u32) % factor))
                        };
                        format!("{:#x}u", bits(&seen, cells) | 1 << cells)
                    })
                };
                let each = (0..=levels).map(|level| format!("uvec3({})", axes(level).join(", ")));
                each.collect::<Vec<String>>().join(", ")
            };
            defines += &format!("#define FACTOR {factor}\n#define LEVELS {levels}\n#define CELLS {cells}\n");
            defines += &format!("#define UP {{ {} }}\n#define DOWN {{ {} }}\n", there(true), there(false));
            let hole =
                |digit: usize| whole.shades[digit].is_none() && (0..3).all(|axis| slab(axis, along(digit, axis)));
            if (0..whole.shades.len()).any(hole) {
                defines += "#define HOLES\n";
            }
            "copies_cube"
        }
    };
    let code = shader(&format!("res://{name}.gdshader"))?.get_code().to_string();
    Ok(crate::kept_shader(&code.replace("//DEFINES\n", &defines)))
}

/// 0xRRGGBB, sRGB, as a shader's linear color
fn linear(color: u32) -> Vector3 {
    let part = |shift: u32| {
        let x = (color >> shift & 255) as f64 / 255.0;
        (if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }) as f32
    };
    Vector3::new(part(16), part(8), part(0))
}

/// A shape's faces, each with corners of its own: of a cube those at the high ends, which the shader turns to the eye
fn mesh(shape: Shape) -> Gd<godot::classes::ArrayMesh> {
    let corner = |c: [f64; 3]| Vector3::new(c[0] as f32, c[1] as f32, c[2] as f32);
    let (mut corners, mut indices) = (Vec::new(), Vec::new());
    match shape {
        Shape::Cube => {
            for face in 0..3 {
                let first = corners.len() as i32;
                corners.extend([[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]].map(|[a, b]| {
                    let mut at = [0.5; 3];
                    (at[(face + 1) % 3], at[(face + 2) % 3]) = (a, b);
                    corner(at)
                }));
                indices.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
            }
        }
        Shape::Tetra => {
            for face in 0..4 {
                corners.extend((0..4).filter(|&k| k != face).map(|k| corner(CORNERS[k])));
            }
            indices.extend(0..corners.len() as i32);
        }
    }
    made(corners, indices)
}
