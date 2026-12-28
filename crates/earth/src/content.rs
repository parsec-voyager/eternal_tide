//! A tile's content decoded: a binary glTF (glb, or 3D Tiles 1.0's b3dm around one) as its center (on the host's Globe,
//! float64 meters) and, per part (a glTF primitive), its vertices in float32 meters from the center, texture
//! coordinates, triangles and texture's pixels, with their smaller copies (mipmaps) if the host takes them, ready for
//! its GPU. Made on the loader's threads.
//!
//! Google's tiles (seen 2026-12): one mesh of one primitive, POSITION float32 and TEXCOORD_0 float32, indices uint8
//! or uint16, a 256 x 256 baseline JPEG, KHR_materials_unlit, the node's matrix the y-up turn and the tile's ECEF
//! place, asset.copyright the data's providers. Draco-compressed primitives (KHR_draco_mesh_compression) and textures
//! that aren't JPEGs aren't read: Google serves neither, and another tileset's say so (Trouble::Format).

use crate::geo::{
    Globe, IDENTITY, M4, V3, add, geodetic, heights, length, matrix_from_columns, multiply, outward, sub, times,
    transform_point, unit,
};
use crate::made_up::Planet;
use crate::shape::Shape;
use serde_json::Value;
use std::collections::HashMap;

/// glTF is y-up, 3D Tiles z-up: a glTF's (x, y, z) is the tile's (x, -z, y) (3D Tiles' "glTF transforms")
const Y_UP: M4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 0.0, -1.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// How a host takes its tiles: the Earth they're put on, and whether their textures come with their smaller copies
#[derive(Debug, Clone, Copy)]
pub struct Form {
    pub globe: Globe,
    pub mipmaps: bool,
    /// The planet the tiles are made up from here (a source that starts with [`crate::made_up::SOURCE`]), not loaded
    pub made_up: Option<&'static Planet>,
}

impl Default for Form {
    fn default() -> Self {
        Form { globe: Globe::Ellipsoid, mipmaps: true, made_up: None }
    }
}

/// A texture: RGBA8, rows top down, its width and height, then each smaller copy after it, if made (halved down to
/// 1 x 1)
#[derive(Debug, Clone)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Part {
    pub positions: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub triangles: Vec<[u32; 3]>,
    pub pixels: Option<Pixels>,
    /// On a shape ([`crate::shape`]), each vertex's ground for the air over it: the way up, its height over sea level on
    /// the Earth (meters), and the ground's scale. Empty anywhere else.
    pub ground: Vec<[f32; 5]>,
}

#[derive(Debug, Clone)]
pub struct Content {
    pub center: V3,
    pub radius: f64,
    pub parts: Vec<Part>,
    pub copyright: String,
}

impl Content {
    /// Bytes of it kept: the vertices and triangles (here and on the GPU) and the textures
    pub fn bytes(&self) -> usize {
        self.parts
            .iter()
            .map(|p| {
                2 * (p.positions.len() * 12 + p.triangles.len() * 12)
                    + p.uv.len() * 8
                    + p.ground.len() * 20
                    + p.pixels.as_ref().map_or(0, |x| x.rgba.len())
            })
            .sum()
    }
}

/// Why a tile's content can't be decoded
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// It's cut short, or not what it says
    Broken(String),
    /// It's whole, in a format that isn't read (which), as its whole tileset probably is: asking again won't help
    Format(String),
}

impl<T: Into<String>> From<T> for Trouble {
    fn from(message: T) -> Self {
        Trouble::Broken(message.into())
    }
}

/// The most a whole tile may have: points, texture coordinates and triangles' corners in all (Google's have some ten
/// thousand), and pixels in all its pictures (one of 8192 x 8192; Google's have a few hundred on a side). A few hundred
/// bytes can claim any number of either, and memory there isn't ends the game: no Rust code gets to catch that
const MOST_ELEMENTS: usize = 1 << 23;
const MOST_PIXELS: usize = 1 << 26;

/// What a tile may still have of them, taken from as it's read
struct Left {
    elements: usize,
    pixels: usize,
}

const WHOLE: Left = Left { elements: MOST_ELEMENTS, pixels: MOST_PIXELS };

fn u32_at(data: &[u8], at: usize) -> Result<u32, String> {
    data.get(at..at + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or_else(|| "a glTF cut short".to_string())
}

/// A binary glTF's JSON and binary chunk; b3dm unwrapped first, with its RTC_CENTER
fn read_glb(data: &[u8]) -> Result<(Value, &[u8], Option<V3>), String> {
    let mut view = data;
    let mut rtc = None;
    if view.get(..4) == Some(b"b3dm") {
        let length = u32_at(view, 8)? as usize;
        let (ft_json, ft_bin, bt_json, bt_bin) = (
            u32_at(view, 12)? as usize,
            u32_at(view, 16)? as usize,
            u32_at(view, 20)? as usize,
            u32_at(view, 24)? as usize,
        );
        if ft_json > 0 {
            let table: Value = serde_json::from_slice(view.get(28..28 + ft_json).ok_or("a b3dm cut short")?)
                .map_err(|e| format!("a b3dm's feature table: {e}"))?;
            rtc = table
                .get("RTC_CENTER")
                .and_then(|c| Some([c.get(0)?.as_f64()?, c.get(1)?.as_f64()?, c.get(2)?.as_f64()?]));
        }
        view = view.get(28 + ft_json + ft_bin + bt_json + bt_bin..length.min(view.len())).ok_or("a b3dm cut short")?;
    }
    if view.get(..4) != Some(b"glTF") || u32_at(view, 4)? != 2 {
        return Err("not a glTF 2 binary".into());
    }
    let length = (u32_at(view, 8)? as usize).min(view.len());
    let (mut offset, mut gltf, mut binary): (usize, Option<Value>, &[u8]) = (12, None, &[]);
    while offset + 8 <= length {
        let (chunk_length, chunk_type) = (u32_at(view, offset)? as usize, u32_at(view, offset + 4)?);
        let chunk = view.get(offset + 8..offset + 8 + chunk_length).ok_or("a glTF chunk cut short")?;
        match chunk_type {
            0x4E4F534A => gltf = Some(serde_json::from_slice(chunk).map_err(|e| format!("a glTF's JSON: {e}"))?),
            0x004E4942 => binary = chunk,
            _ => {}
        }
        offset += 8 + chunk_length;
    }
    let gltf = gltf.ok_or("a glTF without JSON")?;
    if rtc.is_none() {
        rtc = gltf
            .pointer("/extensions/CESIUM_RTC/center")
            .and_then(|c| Some([c.get(0)?.as_f64()?, c.get(1)?.as_f64()?, c.get(2)?.as_f64()?]));
    }
    Ok((gltf, binary, rtc))
}

fn uint(value: &Value, name: &str) -> Option<usize> {
    value.get(name).and_then(|v| v.as_u64()).map(|v| v as usize)
}

/// An accessor's values as f64s, `width` to an element (normalized integers as floats). wide: what its width has to be
fn accessor(gltf: &Value, binary: &[u8], index: usize, wide: usize, left: &mut Left) -> Result<Vec<f64>, String> {
    let a = gltf.pointer(&format!("/accessors/{index}")).ok_or("a missing accessor")?;
    let width = match a.get("type").and_then(|t| t.as_str()) {
        Some("SCALAR") => 1,
        Some("VEC2") => 2,
        Some("VEC3") => 3,
        Some("VEC4") => 4,
        Some("MAT4") => 16,
        _ => return Err("an accessor of an unknown type".into()),
    };
    if width != wide {
        return Err(format!("{width} numbers to an element, not {wide}"));
    }
    let component = uint(a, "componentType").ok_or("an accessor without a component type")?;
    let size = match component {
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        5125 | 5126 => 4,
        _ => return Err("an accessor of an unknown component type".into()),
    };
    let count = uint(a, "count").ok_or("an accessor without a count")?;
    // (a count no tile has: a broken file's mustn't be allocated for, nor wrap the sums below)
    left.elements = left.elements.checked_sub(count).ok_or("more points and triangles than any tile has")?;
    // (all zeros then, which points aren't: a file of a few hundred bytes would have millions)
    let Some(view) = uint(a, "bufferView") else {
        return if width == 3 { Err("points that aren't in the file".into()) } else { Ok(vec![0.0; count * width]) };
    };
    let view = gltf.pointer(&format!("/bufferViews/{view}")).ok_or("a missing buffer view")?;
    if uint(view, "buffer").unwrap_or(0) != 0 {
        return Err("a glTF with external buffers".into());
    }
    let start = uint(view, "byteOffset").unwrap_or(0) + uint(a, "byteOffset").unwrap_or(0);
    let stride = uint(view, "byteStride").filter(|s| *s > 0).unwrap_or(size * width);
    let normalized = a.get("normalized").and_then(|n| n.as_bool()).unwrap_or(false);
    let last = stride
        .checked_mul(count.saturating_sub(1))
        .and_then(|x| x.checked_add(start))
        .and_then(|x| x.checked_add(size * width))
        .ok_or("an accessor whose place overflows")?;
    if count > 0 && last > binary.len() {
        return Err("an accessor past its buffer's end".into());
    }
    let mut out = Vec::with_capacity(count * width);
    for i in 0..count {
        for k in 0..width {
            let at = start + i * stride + k * size;
            let b = &binary[at..at + size];
            let x = match component {
                5120 => (b[0] as i8) as f64,
                5121 => b[0] as f64,
                5122 => i16::from_le_bytes([b[0], b[1]]) as f64,
                5123 => u16::from_le_bytes([b[0], b[1]]) as f64,
                5125 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
                _ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
            };
            out.push(if normalized {
                match component {
                    5120 => (x / 127.0).max(-1.0),
                    5121 => x / 255.0,
                    5122 => (x / 32767.0).max(-1.0),
                    5123 => x / 65535.0,
                    _ => x,
                }
            } else {
                x
            });
        }
    }
    Ok(out)
}

/// A glTF node's local matrix (its matrix, or translation, rotation and scale)
fn node_matrix(node: &Value) -> M4 {
    let list = |name: &str| -> Vec<f64> {
        node.get(name)
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_f64()).collect())
            .unwrap_or_default()
    };
    if let Some(m) = matrix_from_columns(&list("matrix")) {
        return m;
    }
    let mut m = IDENTITY;
    let r = list("rotation");
    let (x, y, z, w) = if r.len() == 4 { (r[0], r[1], r[2], r[3]) } else { (0.0, 0.0, 0.0, 1.0) };
    let rotation = [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
        [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
        [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
    ];
    let s = list("scale");
    let scale = if s.len() == 3 { [s[0], s[1], s[2]] } else { [1.0; 3] };
    let t = list("translation");
    for i in 0..3 {
        for j in 0..3 {
            m[i][j] = rotation[i][j] * scale[j];
        }
        m[i][3] = t.get(i).copied().unwrap_or(0.0);
    }
    m
}

/// Each mesh the glTF's scene draws, with its node's matrix (glTF coordinates)
fn mesh_instances(gltf: &Value) -> Vec<(M4, &Value)> {
    static EMPTY: Vec<Value> = Vec::new();
    let nodes = gltf.get("nodes").and_then(|n| n.as_array()).unwrap_or(&EMPTY);
    let meshes = gltf.get("meshes").and_then(|n| n.as_array()).unwrap_or(&EMPTY);
    if nodes.is_empty() {
        return meshes.iter().map(|m| (IDENTITY, m)).collect();
    }
    let children = |n: &Value| -> Vec<usize> {
        n.get("children")
            .and_then(|c| c.as_array())
            .map(|c| c.iter().filter_map(|x| x.as_u64().map(|x| x as usize)).collect())
            .unwrap_or_default()
    };
    let scene = uint(gltf, "scene").unwrap_or(0);
    let roots: Vec<usize> = match gltf.pointer(&format!("/scenes/{scene}/nodes")).and_then(|n| n.as_array()) {
        Some(list) => list.iter().filter_map(|x| x.as_u64().map(|x| x as usize)).collect(),
        None => {
            let under: Vec<usize> = nodes.iter().flat_map(children).collect();
            (0..nodes.len()).filter(|i| !under.contains(i)).collect()
        }
    };
    let mut out = Vec::new();
    let mut stack: Vec<(usize, M4)> = roots.into_iter().map(|i| (i, IDENTITY)).collect();
    // (a node met more often than there are nodes is a loop: a broken file)
    let mut met = 0;
    while let Some((i, parent)) = stack.pop() {
        met += 1;
        let Some(node) = nodes.get(i).filter(|_| met <= 4 * nodes.len() + 16) else { continue };
        let matrix = multiply(&parent, &node_matrix(node));
        if let Some(mesh) = uint(node, "mesh").and_then(|m| meshes.get(m)) {
            out.push((matrix, mesh));
        }
        stack.extend(children(node).into_iter().map(|c| (c, matrix)));
    }
    out
}

/// The format of an image that isn't read, by its first bytes
fn unread_image(data: &[u8]) -> Option<&'static str> {
    match data {
        [0x89, b'P', b'N', b'G', ..] => Some("PNG photos"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("WebP photos"),
        [0xAB, b'K', b'T', b'X', ..] => Some("KTX2 photos"),
        _ => None,
    }
}

/// A primitive's base color texture: (its image's bytes, its texture coordinate set, KHR_texture_transform)
fn base_color_image<'a>(
    gltf: &'a Value,
    binary: &'a [u8],
    primitive: &Value,
) -> Option<(&'a [u8], usize, Option<&'a Value>)> {
    let material = gltf.pointer(&format!("/materials/{}", uint(primitive, "material")?))?;
    let info = material.pointer("/pbrMetallicRoughness/baseColorTexture")?;
    let texture = gltf.pointer(&format!("/textures/{}", uint(info, "index")?))?;
    // (an extension's image, WebP or KTX2, isn't read, but decode_content() says so)
    let source = uint(texture, "source").or_else(|| {
        let mut extensions = texture.get("extensions")?.as_object()?.values();
        extensions.find_map(|e| uint(e, "source"))
    });
    let image = gltf.pointer(&format!("/images/{}", source?))?;
    let view = gltf.pointer(&format!("/bufferViews/{}", uint(image, "bufferView")?))?;
    let start = uint(view, "byteOffset").unwrap_or(0);
    let data = binary.get(start..start.checked_add(uint(view, "byteLength")?)?)?;
    Some((data, uint(info, "texCoord").unwrap_or(0), info.pointer("/extensions/KHR_texture_transform")))
}

/// An image's smaller copies after it: each half the last one's size (at least 1), each pixel its 2 x 2's average
fn with_mipmaps(mut rgba: Vec<u8>, width: u32, height: u32) -> Vec<u8> {
    let (mut w, mut h, mut start) = (width as usize, height as usize, 0usize);
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = Vec::with_capacity(nw * nh * 4);
        for y in 0..nh {
            let (y0, y1) = ((2 * y).min(h - 1), (2 * y + 1).min(h - 1));
            for x in 0..nw {
                let (x0, x1) = ((2 * x).min(w - 1), (2 * x + 1).min(w - 1));
                for c in 0..4 {
                    let at = |xx: usize, yy: usize| rgba[start + (yy * w + xx) * 4 + c] as u32;
                    next.push(((at(x0, y0) + at(x1, y0) + at(x0, y1) + at(x1, y1) + 2) / 4) as u8);
                }
            }
        }
        start = rgba.len();
        rgba.extend_from_slice(&next);
        (w, h) = (nw, nh);
    }
    rgba
}

/// A JPEG's pixels alone (RGBA8, rows top down): a tile's texture, and a tile of a sphere map's planet (the Godot host's
/// planet.rs)
pub fn decode_jpeg(data: &[u8]) -> Result<Pixels, String> {
    jpeg(data, &mut { WHOLE })
}

/// decode_jpeg(), its pixels taken from what a tile may still have before there's any memory for them
fn jpeg(data: &[u8], left: &mut Left) -> Result<Pixels, String> {
    use zune_jpeg::zune_core::bytestream::ZCursor;
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(data), options);
    decoder.decode_headers().map_err(|e| format!("a tile's texture: {e}"))?;
    let (across, down) = decoder.dimensions().ok_or("a tile's texture without a size")?;
    left.pixels = left.pixels.checked_sub(across * down).ok_or("a texture bigger than any tile's")?;
    let rgba = decoder.decode().map_err(|e| format!("a tile's texture: {e}"))?;
    let info = decoder.info().ok_or("a tile's texture without a size")?;
    let (width, height) = (info.width as u32, info.height as u32);
    if rgba.len() != (width * height * 4) as usize {
        return Err("a tile's texture of another size than it says".into());
    }
    Ok(Pixels { width, height, rgba })
}

/// A tile's glTF (glb or b3dm) as Content; transform: its node's in the tileset, if it has one
pub fn decode_content(data: &[u8], transform: Option<&M4>, form: Form) -> Result<Content, Trouble> {
    let (gltf, binary, rtc) = read_glb(data)?;
    let mut outer = transform.copied().unwrap_or(IDENTITY);
    if let Some(rtc) = rtc {
        let mut moved = IDENTITY;
        for k in 0..3 {
            moved[k][3] = rtc[k];
        }
        outer = multiply(&outer, &moved);
    }
    let outer = multiply(&outer, &Y_UP);
    let copyright = gltf.pointer("/asset/copyright").and_then(|c| c.as_str()).unwrap_or("").to_string();
    let mut pieces: Vec<Piece> = Vec::new();
    let mut left = WHOLE;
    for (matrix, mesh) in mesh_instances(&gltf) {
        let m = multiply(&outer, &matrix);
        for primitive in mesh.get("primitives").and_then(|p| p.as_array()).into_iter().flatten() {
            let Some(position) = primitive.pointer("/attributes/POSITION").and_then(|p| p.as_u64()) else { continue };
            if uint(primitive, "mode").unwrap_or(4) != 4 {
                continue;
            }
            if primitive.pointer("/extensions/KHR_draco_mesh_compression").is_some() {
                return Err(Trouble::Format("Draco-compressed shapes".into()));
            }
            let image = base_color_image(&gltf, binary, primitive);
            if let Some(format) = image.and_then(|i| unread_image(i.0)) {
                return Err(Trouble::Format(format.into()));
            }
            let values = accessor(&gltf, binary, position as usize, 3, &mut left)?;
            let points: Vec<V3> = values.as_chunks::<3>().0.iter().map(|p| transform_point(&m, *p)).collect();
            let uv_name = format!("/attributes/TEXCOORD_{}", image.map_or(0, |i| i.1));
            let mut uv: Vec<[f32; 2]> = match primitive.pointer(&uv_name).and_then(|u| u.as_u64()) {
                Some(index) => {
                    let values = accessor(&gltf, binary, index as usize, 2, &mut left)?;
                    values.as_chunks::<2>().0.iter().map(|t| [t[0] as f32, t[1] as f32]).collect()
                }
                None => vec![[0.0, 0.0]; points.len()],
            };
            if uv.len() != points.len() {
                return Err("as many texture coordinates as points, it should be".into());
            }
            if let Some(t) = image.and_then(|i| i.2) {
                let pair = |name: &str, d: [f64; 2]| -> [f64; 2] {
                    t.get(name).and_then(|v| Some([v.get(0)?.as_f64()?, v.get(1)?.as_f64()?])).unwrap_or(d)
                };
                let (scale, offset) = (pair("scale", [1.0, 1.0]), pair("offset", [0.0, 0.0]));
                let (s, c) = t.get("rotation").and_then(|r| r.as_f64()).unwrap_or(0.0).sin_cos();
                for q in uv.iter_mut() {
                    let (u, v) = (q[0] as f64 * scale[0], q[1] as f64 * scale[1]);
                    *q = [(c * u + s * v + offset[0]) as f32, (-s * u + c * v + offset[1]) as f32];
                }
            }
            let indices: Vec<u32> = match uint(primitive, "indices") {
                Some(index) => accessor(&gltf, binary, index, 1, &mut left)?.into_iter().map(|x| x as u32).collect(),
                None => (0..points.len() as u32).collect(),
            };
            if indices.iter().any(|i| *i as usize >= points.len()) {
                return Err("a triangle's corner past the points".into());
            }
            let triangles = indices.as_chunks::<3>().0.iter().map(|t| [t[0], t[1], t[2]]).collect();
            pieces.push(Piece::on(form.globe, &points, uv, triangles, image.map(|i| Picture::Jpeg(i.0))));
        }
    }
    finished(pieces, copyright, form)
}

/// A tile's piece's picture: a JPEG as it came, or pixels already
pub(crate) enum Picture<'a> {
    Jpeg(&'a [u8]),
    Pixels(Pixels),
}

/// A piece of a tile on its globe: its points, texture coordinates, triangles, picture, and on a shape its points' ground
/// (Part's)
pub(crate) struct Piece<'a> {
    points: Vec<V3>,
    uv: Vec<[f32; 2]>,
    triangles: Vec<[u32; 3]>,
    picture: Option<Picture<'a>>,
    ground: Vec<[f32; 5]>,
}

/// A tile's edge on a shape is cut in two where the shape bends away from its middle by more than this share of the
/// tile's size (a third of a pixel, at the size its texture is made to be seen at), at most BEND_ROUNDS times over and no
/// further once it has BEND_POINTS points
pub(crate) const BEND_SHARE: f64 = 0.0012;
const BEND_ROUNDS: usize = 6;
const BEND_POINTS: usize = 30_000;
/// An edge within one of the shape's flat triangles, and shorter than this on the Earth (radians: a kilometer), bends
/// nowhere near that much
const BEND_SHORT: f64 = 1.5e-4;

impl<'a> Piece<'a> {
    /// A piece put on the globe, its points ECEF meters
    fn on(
        globe: Globe,
        points: &[V3],
        uv: Vec<[f32; 2]>,
        triangles: Vec<[u32; 3]>,
        picture: Option<Picture<'a>>,
    ) -> Piece<'a> {
        if let Globe::Shape(shape) = globe {
            let middle = times(points.iter().fold([0.0; 3], |a, p| add(a, *p)), 1.0 / points.len().max(1) as f64);
            let radius = points.iter().map(|p| length(sub(*p, middle))).fold(0.0, f64::max);
            let [least, most] = heights(radius);
            let places = points
                .iter()
                .map(|p| {
                    let (lat, lon, h) = geodetic(*p);
                    (outward(lat, lon), h.clamp(least, most))
                })
                .collect();
            return Piece::bent(shape, places, uv, triangles, picture);
        }
        Piece { points: points.iter().map(|p| globe.place(*p)).collect(), uv, triangles, picture, ground: Vec::new() }
    }

    /// A piece put on the globe, its points as the ways there from the Earth's center and their heights (meters)
    pub(crate) fn of_ways(
        globe: Globe,
        places: Vec<(V3, f64)>,
        uv: Vec<[f32; 2]>,
        triangles: Vec<[u32; 3]>,
        picture: Option<Picture<'a>>,
    ) -> Piece<'a> {
        if let Globe::Shape(shape) = globe {
            return Piece::bent(shape, places, uv, triangles, picture);
        }
        let points = places.iter().map(|(w, h)| globe.at(w[2].clamp(-1.0, 1.0).asin(), w[1].atan2(w[0]), *h)).collect();
        Piece { points, uv, triangles, picture, ground: Vec::new() }
    }

    /// A piece put on a shape, its points as the ways there from the Earth's center and their heights (meters): its long
    /// triangles cut where the shape bends under them. An edge is cut by itself alone, the same for both its triangles
    /// (and for the next tile's, as good as): no cracks.
    fn bent(
        shape: &Shape,
        mut places: Vec<(V3, f64)>,
        mut uv: Vec<[f32; 2]>,
        mut triangles: Vec<[u32; 3]>,
        picture: Option<Picture<'a>>,
    ) -> Piece<'a> {
        let mut points = Vec::with_capacity(places.len());
        let mut ground = Vec::with_capacity(places.len());
        // The shape's triangle each point is in
        let mut cells: Vec<usize> = Vec::with_capacity(places.len());
        let mut put = |(way, h): (V3, f64), points: &mut Vec<V3>, cells: &mut Vec<usize>| {
            let (spot, cell) = shape.ground_near(way, cells.last().copied().unwrap_or(0));
            points.push(add(spot.place, times(spot.up, h * spot.scale)));
            cells.push(cell);
            let up = unit(spot.up);
            ground.push([up[0] as f32, up[1] as f32, up[2] as f32, h as f32, spot.scale as f32]);
        };
        for place in &places {
            put(*place, &mut points, &mut cells);
        }
        let middle = times(points.iter().fold([0.0; 3], |a, p| add(a, *p)), 1.0 / points.len().max(1) as f64);
        let slack = BEND_SHARE * points.iter().map(|p| length(sub(*p, middle))).fold(0.0, f64::max);
        // The edges looked at, and the point each is cut at
        let mut cuts: HashMap<(u32, u32), Option<u32>> = HashMap::new();
        for _ in 0..BEND_ROUNDS {
            let before = points.len();
            for t in &triangles {
                for k in 0..3 {
                    let (a, b) = (t[k].min(t[(k + 1) % 3]), t[k].max(t[(k + 1) % 3]));
                    let ((wa, ha), (wb, hb)) = (places[a as usize], places[b as usize]);
                    if cells[a as usize] == cells[b as usize] && length(sub(wa, wb)) < BEND_SHORT {
                        continue;
                    }
                    cuts.entry((a, b)).or_insert_with(|| {
                        let place = (unit(add(wa, wb)), 0.5 * (ha + hb));
                        let straight = times(add(points[a as usize], points[b as usize]), 0.5);
                        let bent = shape.ground_near(place.0, cells[a as usize]).0;
                        let bent = add(bent.place, times(bent.up, place.1 * bent.scale));
                        if points.len() > BEND_POINTS || length(sub(bent, straight)) <= slack {
                            return None;
                        }
                        put(place, &mut points, &mut cells);
                        places.push(place);
                        let (p, q) = (uv[a as usize], uv[b as usize]);
                        uv.push([0.5 * (p[0] + q[0]), 0.5 * (p[1] + q[1])]);
                        Some(places.len() as u32 - 1)
                    });
                }
            }
            if points.len() == before {
                break;
            }
            let mut finer = Vec::with_capacity(triangles.len() * 2);
            for t in &triangles {
                let ends = |k: usize| (t[k].min(t[(k + 1) % 3]), t[k].max(t[(k + 1) % 3]));
                let cut = [0, 1, 2].map(|k| cuts.get(&ends(k)).copied().flatten());
                match cut {
                    [None, None, None] => finer.push(*t),
                    [Some(x), Some(y), Some(z)] => {
                        finer.extend([[t[0], x, z], [x, t[1], y], [z, y, t[2]], [x, y, z]]);
                    }
                    _ => {
                        // One or two edges cut: turned so that the first is cut and the one before it isn't
                        let r = (0..3).find(|k| cut[*k].is_some() && cut[(*k + 2) % 3].is_none()).unwrap_or(0);
                        let (a, b, c) = (t[r], t[(r + 1) % 3], t[(r + 2) % 3]);
                        let Some(x) = cut[r] else { continue };
                        match cut[(r + 1) % 3] {
                            None => finer.extend([[a, x, c], [x, b, c]]),
                            Some(y) => finer.extend([[a, x, c], [x, y, c], [x, b, y]]),
                        }
                    }
                }
            }
            triangles = finer;
        }
        Piece { points, uv, triangles, picture, ground }
    }
}

/// A tile's pieces as its Content, about the middle of them all
pub(crate) fn finished(pieces: Vec<Piece>, copyright: String, form: Form) -> Result<Content, Trouble> {
    let (mut least, mut most) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in pieces.iter().flat_map(|piece| piece.points.iter()) {
        for k in 0..3 {
            least[k] = least[k].min(p[k]);
            most[k] = most[k].max(p[k]);
        }
    }
    if !least[0].is_finite() {
        return Ok(Content { center: [0.0; 3], radius: 0.0, parts: Vec::new(), copyright });
    }
    let center = [0.5 * (least[0] + most[0]), 0.5 * (least[1] + most[1]), 0.5 * (least[2] + most[2])];
    let radius =
        pieces.iter().flat_map(|piece| piece.points.iter()).map(|p| length(sub(*p, center))).fold(0.0, f64::max);
    let mut parts = Vec::with_capacity(pieces.len());
    let mut left = WHOLE;
    for Piece { points, uv, triangles, picture, ground } in pieces {
        if triangles.is_empty() {
            continue;
        }
        let positions = points
            .iter()
            .map(|p| [(p[0] - center[0]) as f32, (p[1] - center[1]) as f32, (p[2] - center[2]) as f32])
            .collect();
        let mut pixels = match picture {
            Some(Picture::Jpeg(data)) => Some(jpeg(data, &mut left)?),
            Some(Picture::Pixels(pixels)) => Some(pixels),
            None => None,
        };
        if let Some(p) = pixels.as_mut().filter(|_| form.mipmaps) {
            p.rgba = with_mipmaps(std::mem::take(&mut p.rgba), p.width, p.height);
        }
        parts.push(Part { positions, uv, triangles, pixels, ground });
    }
    Ok(Content { center, radius, parts, copyright })
}

/// A binary glTF of one textureless mesh (for tests and synthetic tilesets): its points about `center` (ECEF, the
/// node's matrix carrying the y-up turn and the center as Google's does), its triangles
pub fn encode_glb(center: V3, points: &[V3], triangles: &[[u32; 3]], copyright: &str) -> Vec<u8> {
    let mut binary: Vec<u8> = Vec::new();
    for t in triangles {
        for i in t {
            binary.extend_from_slice(&(*i as u16).to_le_bytes());
        }
    }
    while !binary.len().is_multiple_of(4) {
        binary.push(0);
    }
    let positions_at = binary.len();
    for p in points {
        // As Google's: the points in the tile's own axes, which the node's matrix turns y-up (and the 3D Tiles' own
        // turn back) and moves to the center
        let d = sub(*p, center);
        for x in d {
            binary.extend_from_slice(&(x as f32).to_le_bytes());
        }
    }
    let uv_at = binary.len();
    for k in 0..points.len() {
        for x in [(k % 2) as f32, ((k / 2) % 2) as f32] {
            binary.extend_from_slice(&x.to_le_bytes());
        }
    }
    let gltf = serde_json::json!({
        "asset": {"version": "2.0", "copyright": copyright},
        "accessors": [
            {"bufferView": 0, "componentType": 5123, "count": triangles.len() * 3, "type": "SCALAR"},
            {"bufferView": 1, "componentType": 5126, "count": points.len(), "type": "VEC3"},
            {"bufferView": 2, "componentType": 5126, "count": points.len(), "type": "VEC2"}],
        "bufferViews": [
            {"buffer": 0, "byteLength": triangles.len() * 6},
            {"buffer": 0, "byteOffset": positions_at, "byteLength": points.len() * 12},
            {"buffer": 0, "byteOffset": uv_at, "byteLength": points.len() * 8}],
        "buffers": [{"byteLength": binary.len()}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 1, "TEXCOORD_0": 2}, "indices": 0, "mode": 4}]}],
        "nodes": [{"matrix": [1, 0, 0, 0, 0, 0, -1, 0, 0, 1, 0, 0, center[0], center[2], -center[1], 1], "mesh": 0}],
        "scene": 0,
        "scenes": [{"nodes": [0]}],
    });
    glb(&gltf, &binary)
}

/// A glTF's JSON and buffer as one binary glTF
fn glb(gltf: &Value, binary: &[u8]) -> Vec<u8> {
    let mut json = serde_json::to_vec(gltf).unwrap_or_default();
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let mut out = Vec::with_capacity(28 + json.len() + binary.len());
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&((28 + json.len() + binary.len()) as u32).to_le_bytes());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x4E4F534Au32.to_le_bytes());
    out.extend_from_slice(&json);
    out.extend_from_slice(&(binary.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x004E4942u32.to_le_bytes());
    out.extend_from_slice(binary);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A JPEG whose color changes by its right edge, its chroma at half size, decoded as libjpeg does (Blender's
    /// images, and the add-on's Earth before this crate): till 22 December 2026 every such texture's last column but
    /// one had wrong colors (zune-jpeg 0.4's)
    #[test]
    fn colors_at_the_edge() {
        let p = decode_jpeg(include_bytes!("../tests/chroma.jpg")).unwrap();
        assert_eq!((p.width, p.height), (16, 16));
        let wanted: [[u8; 3]; 6] =
            [[23, 60, 192], [57, 60, 157], [132, 65, 96], [179, 60, 56], [201, 46, 42], [217, 44, 38]];
        for (got, wanted) in p.rgba.as_chunks::<4>().0[5 * 16 + 10..6 * 16].iter().zip(wanted) {
            assert!((0..3).all(|k| got[k].abs_diff(wanted[k]) <= 2), "{got:?} where libjpeg has {wanted:?}");
        }
    }

    #[test]
    fn glb_round_trip() {
        let center = [4.0e6, 3.0e6, 4.0e6];
        let points = [[4.0e6, 3.0e6, 4.0e6 + 10.0], [4.0e6 + 100.0, 3.0e6, 4.0e6], [4.0e6, 3.0e6 + 50.0, 4.0e6 - 10.0]];
        let content =
            decode_content(&encode_glb(center, &points, &[[0, 1, 2]], "Test; Someone"), None, Form::default()).unwrap();
        assert_eq!(content.copyright, "Test; Someone");
        assert_eq!(content.parts.len(), 1);
        let part = &content.parts[0];
        assert_eq!(part.triangles, vec![[0, 1, 2]]);
        for (p, q) in points.iter().zip(&part.positions) {
            for k in 0..3 {
                assert!((content.center[k] + q[k] as f64 - p[k]).abs() < 1e-3);
            }
        }
        assert!(part.pixels.is_none());
    }

    /// A tile of a few hundred bytes that claims millions of points, corners or pixels is refused before there's memory
    /// for them, each by itself or all together: asking for more than there is ends the game
    #[test]
    fn a_tile_that_claims_too_much() {
        let whole = |count: usize, corners: usize, primitives: usize, view: bool, image: &[u8]| {
            let mut binary = vec![0u8; 36];
            binary.extend_from_slice(image);
            let position = if view {
                serde_json::json!({"bufferView": 0, "componentType": 5126, "count": count, "type": "VEC3"})
            } else {
                serde_json::json!({"componentType": 5126, "count": count, "type": "VEC3"})
            };
            let primitive = serde_json::json!({"attributes": {"POSITION": 0}, "indices": 1, "material": 0});
            let gltf = serde_json::json!({
                "asset": {"version": "2.0"},
                "accessors": [position, {"componentType": 5125, "count": corners, "type": "SCALAR"}],
                "bufferViews": [{"buffer": 0, "byteLength": 36},
                    {"buffer": 0, "byteOffset": 36, "byteLength": image.len()}],
                "images": [{"bufferView": 1}],
                "textures": [{"source": 0}],
                "materials": [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}}],
                "meshes": [{"primitives": vec![primitive; primitives]}],
            });
            decode_content(&glb(&gltf, &binary), None, Form::default())
        };
        let broken = |what: &str| Err(Trouble::Broken(what.into()));
        let picture = include_bytes!("../tests/chroma.jpg");
        assert_eq!(whole(3, 3, 4, true, picture).map(|content| content.parts.len()), Ok(4));
        let many = "more points and triangles than any tile has";
        assert_eq!(whole(1 << 24, 3, 1, false, picture).map(|_| ()), broken(many));
        assert_eq!(whole(3, 1 << 24, 1, true, picture).map(|_| ()), broken(many));
        assert_eq!(whole(3, 3 << 20, 3, true, picture).map(|_| ()), broken(many));
        assert_eq!(whole(1 << 22, 3, 1, false, picture).map(|_| ()), broken("points that aren't in the file"));
        // The picture says it's 16384 x 16384 (its frame header's height and width)
        let sized = |height: u16, width: u16| {
            let mut picture = picture.to_vec();
            let frame = picture.windows(2).position(|m| m == [0xFF, 0xC0] || m == [0xFF, 0xC2]).unwrap();
            picture[frame + 5..frame + 7].copy_from_slice(&height.to_be_bytes());
            picture[frame + 7..frame + 9].copy_from_slice(&width.to_be_bytes());
            picture
        };
        assert_eq!(whole(3, 3, 1, true, &sized(16384, 16384)).map(|_| ()), broken("a texture bigger than any tile's"));
        assert_eq!(decode_jpeg(&sized(16384, 8192)).map(|_| ()), Err("a texture bigger than any tile's".into()));
        let mut left = Left { pixels: 1000, ..WHOLE };
        let each: Vec<bool> = (0..5).map(|_| jpeg(picture, &mut left).is_ok()).collect();
        assert_eq!(each, [true, true, true, false, false]);
    }

    /// A coarse tile as rough as Google's, its corners far under the sea and over the highest mountain, has its ground
    /// where the shape's can be, cut to follow it, and its fine edges as they are
    #[test]
    fn a_rough_tile_on_a_shape() {
        let shape: &'static Shape = Box::leak(Box::new(crate::shape::tests::sphere(60, 1.0)));
        let globe = Globe::Shape(shape);
        let corner = |lat: f64, lon: f64, h: f64| crate::geo::ecef(lat.to_radians(), lon.to_radians(), h);
        let points = [
            corner(10.0, 20.0, -200_000.0),
            corner(10.0, 30.0, 40_000.0),
            corner(20.0, 30.0, 0.0),
            corner(20.0, 20.0, 1000.0),
        ];
        let glb = encode_glb(points[0], &points, &[[0, 1, 2], [0, 2, 3]], "");
        let form = Form { globe, ..Form::default() };
        let content = decode_content(&glb, None, form).unwrap();
        let part = &content.parts[0];
        assert!(part.triangles.len() > 60, "{} triangles", part.triangles.len());
        let [least, most] = heights(content.radius);
        for (p, g) in part.positions.iter().zip(&part.ground) {
            let h = length(add(content.center, p.map(f64::from))) - crate::geo::RADIUS;
            // (the shape's flat triangles are a kilometer under the sphere they're of)
            assert!(h > least - 2000.0 && h < most + 1.0 && (h - g[3] as f64).abs() < 2000.0, "{h} m, {}", g[3]);
        }
        // A tile of a street: nothing of it bends, and nothing's cut
        let place = |i: usize, j: usize| corner(15.0 + 1e-5 * i as f64, 25.0 + 1e-5 * j as f64, ((i * j) % 7) as f64);
        let points: Vec<V3> = (0..900).map(|k| place(k % 30, k / 30)).collect();
        let square = |k: u32| [[k, k + 1, k + 31], [k, k + 31, k + 30]];
        let triangles: Vec<[u32; 3]> = (0..870).filter(|k| k % 30 < 29).flat_map(square).collect();
        let content = decode_content(&encode_glb(points[0], &points, &triangles, ""), None, form).unwrap();
        assert_eq!((content.parts[0].positions.len(), content.parts[0].triangles.len()), (900, triangles.len()));
    }

    /// A tile in a format that isn't read says which, its image an extension's or its own
    #[test]
    fn unread_formats() {
        let tile = |extensions: Value, texture: Value, image: &[u8]| {
            let gltf = serde_json::json!({
                "asset": {"version": "2.0"},
                "accessors": [{"bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3"}],
                "bufferViews": [{"buffer": 0, "byteOffset": 36, "byteLength": image.len()},
                    {"buffer": 0, "byteLength": 36}],
                "images": [{"bufferView": 0}],
                "textures": [texture],
                "materials": [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}}],
                "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "material": 0, "extensions": extensions}]}],
            });
            decode_content(&glb(&gltf, &[&[0; 36], image].concat()), None, Form::default()).map(|_| ())
        };
        let (none, plain) = (serde_json::json!({}), serde_json::json!({"source": 0}));
        let of = |what: &str| Err(Trouble::Format(what.into()));
        let draco = serde_json::json!({"KHR_draco_mesh_compression": {"bufferView": 0}});
        assert_eq!(tile(draco, plain.clone(), b""), of("Draco-compressed shapes"));
        assert_eq!(tile(none.clone(), plain.clone(), b"\x89PNG\r\n\x1a\n"), of("PNG photos"));
        let webp = serde_json::json!({"extensions": {"EXT_texture_webp": {"source": 0}}});
        assert_eq!(tile(none.clone(), webp, b"RIFF\0\0\0\0WEBPVP8 "), of("WebP photos"));
        let ktx = serde_json::json!({"extensions": {"KHR_texture_basisu": {"source": 0}}});
        assert_eq!(tile(none.clone(), ktx, b"\xabKTX 20\xbb\r\n\x1a\n"), of("KTX2 photos"));
        // (a JPEG cut short is a broken tile, not a format)
        assert!(matches!(tile(none, plain, b"\xff\xd8\xff"), Err(Trouble::Broken(_))));
    }

    #[test]
    fn mipmaps() {
        let rgba = with_mipmaps(vec![100; 4 * 4 * 2], 4, 2);
        // 4 x 2, 2 x 1, 1 x 1
        assert_eq!(rgba.len(), 4 * (8 + 2 + 1));
        assert!(rgba.iter().all(|x| *x == 100));
    }
}
