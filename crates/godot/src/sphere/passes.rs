//! A sphere map's passes: the headset's and the window's sizes, the tile pass's views and rows, the planet's tiles, and
//! the viewports each pass draws in. Out of sphere.rs (the code review's split of 16 December 2026), moved as it was.

use super::*;

/// The headset, while the view is a headset's
pub(crate) fn headset() -> Option<Gd<XrInterface>> {
    XrServer::singleton().find_interface("OpenXR").filter(|xr| xr.is_initialized())
}

/// How many times a second the headset's display refreshes (72 where it doesn't say)
pub(crate) fn headset_refresh() -> f64 {
    let rate = XrServer::singleton()
        .find_interface("OpenXR")
        .and_then(|xr| xr.try_cast::<godot::classes::OpenXrInterface>().ok())
        .map_or(0.0, |openxr| openxr.get_display_refresh_rate() as f64);
    if rate > 1.0 { rate } else { 72.0 }
}

/// The headset's render target's size (an eye's pixels), while the view is a headset's
pub(super) fn headset_size() -> Option<Vector2> {
    headset().map(|xr| xr.get_render_target_size())
}

/// The main pass's size in pixels (its VIEWPORT_SIZE, which the tile pass's tiles divide): a headset's eye's, else the
/// view's, at the viewport's 3D scale as Godot sizes its 3D buffers (the main pass walks every level if it's another)
pub(super) fn main_size(viewport: &Gd<Viewport>) -> Vector2 {
    let size = headset_size().unwrap_or_else(|| viewport.get_visible_rect().size);
    let scale = viewport.get_scaling_3d_scale();
    if scale == 1.0 { size } else { Vector2::new((size.x * scale).floor().max(1.0), (size.y * scale).floor().max(1.0)) }
}

/// A view the tile pass works its tiles out in, one of the main pass's eyes as it stands right before the frame is
/// drawn: its rays in map coordinates by columns (a pixel at the view's clip coordinates (x, y), y up, looks along them
/// times (x, y, 1)) and its eye's place from the camera's (map units)
pub(super) struct TileView {
    pub(super) rays: [[f64; 3]; 3],
    pub(super) eye: V3,
}

/// The rows of a Basis, in float64
pub(super) fn basis_rows(b: &Basis) -> [[f64; 3]; 3] {
    b.rows.map(|r| [r.x as f64, r.y as f64, r.z as f64])
}

pub(super) fn times(m: &[[f64; 3]; 3], v: V3) -> V3 {
    m.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2])
}

/// A 3 x 3 matrix's inverse, both by columns (or both by rows), or None if it has none
pub(super) fn inverse3(m: &[[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let cross = |a: V3, b: V3| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let [a, b, c] = *m;
    let (bc, ca, ab) = (cross(b, c), cross(c, a), cross(a, b));
    let det = a[0] * bc[0] + a[1] * bc[1] + a[2] * bc[2];
    if !(det.abs() > 0.0 && det.is_finite()) {
        return None;
    }
    // (the rows of the inverse of the matrix whose rows are a, b, c are bc, ca and ab over det, by columns)
    let inv = [0, 1, 2].map(|i| [bc[i] / det, ca[i] / det, ab[i] / det]);
    inv.iter().flatten().all(|x| x.is_finite()).then_some(inv)
}

/// A perspective projection's rays in its view's space by columns: a pixel at clip coordinates (x, y) looks along them
/// times (x, y, 1). Only its x and y rows' scales and offsets say where a pixel looks (its depth's rows don't), as
/// Projection's set_perspective() and set_frustum() make them: x_clip = sx x + ox z, y_clip = sy y + oy z, w = -z.
pub(crate) fn projection_rays(p: &Projection) -> Option<[[f64; 3]; 3]> {
    let (sx, sy, ox, oy) = (p.cols[0].x as f64, p.cols[1].y as f64, p.cols[2].x as f64, p.cols[2].y as f64);
    let rays = [[1.0 / sx, 0.0, 0.0], [0.0, 1.0 / sy, 0.0], [ox / sx, oy / sy, -1.0]];
    rays.iter().flatten().all(|x| x.is_finite()).then_some(rays)
}

/// The views the tile pass works its tiles out in, one for each of the main pass's (VIEW_INDEX): a headset's eyes (the
/// headset's own transforms and projections for them, as Godot draws them with), else the screen's camera; map_from
/// takes world directions to map directions (by rows), the eyes' places measured from the camera's, which is
/// uCamera's. The headset's are as its head was last tracked: if it's tracked again before the frame is drawn, the
/// main pass finds each pixel's tile by its point all the same (tileOf()).
pub(super) fn tile_views(camera: &Gd<Camera3D>, map_from: &[[f64; 3]; 3], size: Vector2) -> Option<Vec<TileView>> {
    let place = camera.get_global_position();
    let view = |transform: Transform3D, projection: Projection| -> Option<TileView> {
        let local = projection_rays(&projection)?;
        let to_world = basis_rows(&transform.basis);
        let rays = local.map(|column| times(map_from, times(&to_world, column)));
        let from = transform.origin - place;
        let eye = times(map_from, [from.x as f64, from.y as f64, from.z as f64]);
        rays.iter().flatten().chain(&eye).all(|x| x.is_finite()).then_some(TileView { rays, eye })
    };
    let Some(xr) = headset() else {
        return Some(vec![view(camera.get_global_transform(), camera.get_camera_projection())?]);
    };
    let count = xr.get_view_count() as usize;
    if count == 0 || count > TILE_VIEWS || !(size.x >= 1.0 && size.y >= 1.0) {
        return None;
    }
    let origin = XrServer::singleton().get_world_origin();
    let (aspect, near, far) = ((size.x / size.y) as f64, camera.get_near() as f64, camera.get_far() as f64);
    (0..count as u32)
        .map(|e| view(xr.get_transform_for_view(e, origin), xr.get_projection_for_view(e, aspect, near, far)))
        .collect()
}

/// The tile views' rows (er_tile_rows: sphere_head.gdshaderinc), TILE_ROWS a view, zero-padded to TILE_VIEWS views
pub(super) fn tile_rows(views: &[TileView]) -> Option<PackedVector4Array> {
    let mut rows = vec![Vector4::ZERO; TILE_ROWS * TILE_VIEWS];
    for (view, rows) in views.iter().zip(rows.chunks_mut(TILE_ROWS)) {
        let back = inverse3(&view.rays)?;
        for j in 0..3 {
            let (c, b) = (view.rays[j], back[j]);
            rows[j] = Vector4::new(c[0] as f32, c[1] as f32, c[2] as f32, view.eye[j] as f32);
            rows[3 + j] = Vector4::new(b[0] as f32, b[1] as f32, b[2] as f32, 0.0);
        }
    }
    Some(PackedVector4Array::from(rows.as_slice()))
}

/// The planet's tiles the view needs (the add-on's Floor.planet_tiles()): the engine's view_tiles() for each of the
/// view's eyes (the tile pass's views: the screen's camera, a headset's eyes), coarse levels first, each tile once, no
/// more than the atlas can hold (fitting()).
/// Kept while the world, the pixel's size and the bias are the same, the camera within VIEW_MOVE of its height h of
/// where they were found and each eye's rays within VIEW_TURN of theirs (about that many radians).
#[allow(clippy::too_many_arguments)]
pub(super) fn planet_tiles(
    planet: &mut Planet,
    world: &Globe,
    text: &Arc<str>,
    eyes: &[TileView],
    camera: V3,
    h: f64,
    pixel_size: [f64; 2],
    bias: f64,
) -> Arc<[Key]> {
    let rays: Vec<[[f64; 3]; 3]> = eyes.iter().map(|eye| eye.rays).collect();
    if let Some(view) = planet.view.as_ref() {
        let largest = rays.iter().flatten().flatten().fold(0.0f64, |m, x| m.max(x.abs()));
        let turned = view.rays.len() == rays.len()
            && view.rays.iter().zip(&rays).all(|(a, b)| {
                a.iter().flatten().zip(b.iter().flatten()).all(|(x, y)| (x - y).abs() < planet::VIEW_TURN * largest)
            });
        let moved = (0..3).all(|i| (view.camera[i] - camera[i]).abs() < planet::VIEW_MOVE * h.max(1e-300));
        if view.text == *text && view.pixel_size == pixel_size && view.bias == bias && turned && moved {
            return view.tiles.clone();
        }
    }
    let grid = planet.pyramid.grid;
    let (normal, kappa, rho, n) = (world.normal(), world.kappa(), world.rho(), world.n());
    let mut tiles: Vec<Key> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for eye in eyes {
        let from = [0, 1, 2].map(|i| camera[i] + eye.eye[i]);
        for key in view_tiles(&grid, from, normal, kappa, rho, n, &eye.rays, pixel_size, bias, GRID) {
            if seen.insert(key) {
                tiles.push(key);
            }
        }
    }
    // (every eye's coarse levels first: the sort keeps each level's order)
    tiles.sort_by_key(|key| key.0);
    let tiles: Arc<[Key]> = fitting(&grid, tiles, planet::SLOTS).into();
    planet.view = Some(planet::View { text: text.clone(), camera, rays, pixel_size, bias, tiles: tiles.clone() });
    tiles
}

/// A planet's folder as a map names it ("planet"): "~/" the home folder's, res:// and user:// the project's and the
/// user's data, an absolute path as it is, anything else from the map file's folder. Where that isn't there (a headset
/// has no home folder to share with the map's maker), the folder of its name among the user's data's planets
/// (user://planets/<name>: tools/quest_planet.sh puts a pyramid there), so one map file flies on both.
pub(super) fn planet_folder(named: &str, map_path: &str) -> std::path::PathBuf {
    use godot::classes::ProjectSettings;
    let globalize = |path: &str| ProjectSettings::singleton().globalize_path(path).to_string();
    let path = std::path::PathBuf::from(named);
    let folder = if let Some(rest) = named.strip_prefix("~/") {
        std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(rest)
    } else if named.starts_with("res://") || named.starts_with("user://") {
        std::path::PathBuf::from(globalize(named))
    } else if path.is_absolute() {
        path.clone()
    } else {
        let map = std::path::PathBuf::from(globalize(map_path));
        map.parent().map_or(path.clone(), |folder| folder.join(&path))
    };
    if !folder.is_dir()
        && let Some(name) = path.file_name().and_then(|name| name.to_str())
    {
        let kept = std::path::PathBuf::from(globalize(&format!("user://planets/{name}")));
        if kept.is_dir() {
            return kept;
        }
    }
    folder
}

/// A pass drawn before the view into a SubViewport of its own, whose picture the main pass reads, and the material it's
/// drawn with (its uniforms): the tile pass (sphere_tile_pass.gdshaderinc: 2D only, its picture half floats (HDR 2D), a canvas item
/// over all of it with the layout's tile shader; the main pass's tileMask) and the lower resolution pass (its own
/// world, the floor's shader on a quad of its own; the main pass's er_low)
pub(super) struct PassViewport {
    pub(super) viewport: Gd<SubViewport>,
    pub(super) material: Uniforms,
    /// The picture's size when the last frame was drawn with the pass on (None: off then). The main pass reads the
    /// tile pass's picture only when it's the same size this frame: a picture just made or resized is drawn this frame,
    /// but where Godot defers that, the main pass would read last frame's, or none.
    pub(super) drawn: Option<Vector2i>,
}

impl PassViewport {
    /// The pass drawn this frame at size: whether the main pass can read its picture (drawn last frame too, and at that
    /// size unless resized says any size does)
    pub(super) fn run(&mut self, size: Vector2i, resized: bool) -> bool {
        let ready = self.drawn == Some(size) || resized && self.drawn.is_some();
        if self.drawn != Some(size) {
            if self.viewport.get_size() != size {
                self.viewport.set_size(size);
            }
            self.viewport.set_update_mode(UpdateMode::ALWAYS);
        }
        self.drawn = Some(size);
        ready
    }

    /// The pass not drawn this frame
    pub(super) fn stop(&mut self) {
        if self.drawn.take().is_some() {
            self.viewport.set_update_mode(UpdateMode::DISABLED);
        }
    }
}

/// The lower resolution pass's picture for a frame: its pixels, and the tangent of the half angle it spans upward
/// (its shape gives the one across)
pub(super) struct LowView {
    pub(super) size: Vector2i,
    pub(super) up: f64,
}
