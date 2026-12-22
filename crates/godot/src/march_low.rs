//! A solid fractal drawn in fewer pixels than the view's: a pass before the view's, into a picture of its own
//! (march_low.gdshaderinc: a canvas item, no 3D of Godot's), which the view then lays over itself by each pixel's own
//! ray (march_picture.gdshader). On a headset both eyes are in the one picture, side by side.
//!
//! Not by the view's own scaling_3d_scale: a headset's system has the view drawn in a part of its picture, smaller as
//! the GPU's load goes up (docs/quest.md, "Dynamic resolution"), and Godot (4.7) holds that part against the scaled
//! picture, which it doesn't fit in: "When supplying a custom region, it must be contained within the framebuffer
//! rectangle", and nothing at all is drawn.
//!
//! A headset is asked where its eyes are once more as Godot begins to draw, after this pass was aimed: the head may have
//! turned a hair since. So the pass goes by where the camera is now, and the view looks its pixels up by where they look.

use crate::drone::map_axes;
use crate::sphere::passes::{headset, inverse3, projection_rays};
use eternal_return_engine::chart::V3;
use godot::classes::sub_viewport::UpdateMode;
use godot::classes::{
    Camera3D, ColorRect, ResourceLoader, Shader, ShaderMaterial, SubViewport, Viewport, XrCamera3D, XrServer,
};
use godot::prelude::*;

/// A headset's (march_eyes.gdshaderinc's and march_low.gdshaderinc's arrays)
const MOST_EYES: usize = 2;

/// One of the view's eyes: a pixel at (x, y) of its view, each -1 to 1 and y up, looks along the rays times (x, y, 1)
/// (the map's axes, by columns), from a place told from the drone's camera's (drawn units)
struct Eye {
    rays: [V3; 3],
    from: V3,
}

/// The view's eyes as they are now (the screen's camera, or a headset's two), told from the drawn world's point about,
/// and the pixels of each
fn eyes(viewport: &Gd<Viewport>, about: Vector3) -> Option<(Vec<Eye>, Vector2)> {
    let camera = viewport.get_camera_3d()?;
    let eye = |place: Transform3D, projection: Projection| -> Option<Eye> {
        let rays = projection_rays(&projection)?
            .map(|ray| map_axes(place.basis * Vector3::new(ray[0] as f32, ray[1] as f32, ray[2] as f32)));
        let from = map_axes(place.origin - about);
        rays.iter().flatten().chain(&from).all(|x| x.is_finite()).then_some(Eye { rays, from })
    };
    let Some(xr) = headset() else {
        let only = eye(camera.get_camera_transform(), camera.get_camera_projection())?;
        return Some((vec![only], viewport.get_visible_rect().size));
    };
    let (size, count) = (xr.get_render_target_size(), xr.get_view_count());
    if count == 0 || count as usize > MOST_EYES || !(size.x >= 1.0 && size.y >= 1.0) {
        return None;
    }
    let origin = XrServer::singleton().get_world_origin();
    let places: Vec<Transform3D> = (0..count).map(|e| xr.get_transform_for_view(e, origin)).collect();
    let moved = moved_since(&places, &camera);
    let (aspect, near, far) = ((size.x / size.y) as f64, camera.get_near() as f64, camera.get_far() as f64);
    let eyes =
        (0..count).zip(places).map(|(e, place)| eye(moved * place, xr.get_projection_for_view(e, aspect, near, far)));
    Some((eyes.collect::<Option<_>>()?, size))
}

/// How the head has moved since the headset told its eyes' places, which it last did as the last frame was drawn: from
/// the middle of them, where the head was then, to the camera, which this frame has already moved with it
fn moved_since(eyes: &[Transform3D], camera: &Gd<Camera3D>) -> Transform3D {
    let Ok(head) = camera.clone().try_cast::<XrCamera3D>() else { return Transform3D::IDENTITY };
    let (Some(first), Some(last)) = (eyes.first(), eyes.last()) else { return Transform3D::IDENTITY };
    let turned = first.basis.get_quaternion().slerp(last.basis.get_quaternion(), 0.5);
    let middle = Transform3D::new(Basis::from_quaternion(turned), 0.5 * (first.origin + last.origin));
    head.get_global_transform().orthonormalized() * middle.affine_inverse()
}

/// The shader at a path of the project
pub(crate) fn shader(path: &str) -> Result<Gd<Shader>, String> {
    let shader = ResourceLoader::singleton().load(path).and_then(|s| s.try_cast::<Shader>().ok());
    shader.ok_or(format!("no shader at {path}"))
}

/// The pass: its viewport, a child of the map's node, and the material the fractal is drawn into it with (the fractal's
/// own uniforms are march.rs's to set)
pub(crate) struct Low {
    viewport: Gd<SubViewport>,
    pub(crate) material: Gd<ShaderMaterial>,
    /// The picture's size when the last frame was drawn with the pass on (None: off then). It's shown once it has been
    /// drawn at the size it is.
    drawn: Option<Vector2i>,
    /// The eyes last aimed at
    eyes: Vec<Eye>,
}

impl Low {
    /// The pass drawn with a shader (march_bulb_low.gdshader's kind), not yet on
    pub(crate) fn new(shader: &Gd<Shader>) -> Low {
        let mut material = ShaderMaterial::new_gd();
        material.set_shader(shader);
        let mut viewport = SubViewport::new_alloc();
        viewport.set_name("low");
        viewport.set_disable_3d(true);
        viewport.set_use_hdr_2d(true);
        viewport.set_size(Vector2i::new(2, 2));
        viewport.set_update_mode(UpdateMode::DISABLED);
        // (far bigger than its picture can be: it covers all of it at any size from the frame it's resized on)
        let mut cover = ColorRect::new_alloc();
        cover.set_material(&material);
        cover.set_size(Vector2::splat(65536.0));
        viewport.add_child(&cover);
        Low { viewport, material, drawn: None, eyes: Vec::new() }
    }

    pub(crate) fn viewport(&self) -> &Gd<SubViewport> {
        &self.viewport
    }

    /// The frame about to be drawn: the pass aimed where the view's eyes look, at a share of its pixels across and down
    /// (view: what the map's node is drawn in; about: where the drone's camera is drawn), and the materials that show
    /// the picture or march in its stead (march_eyes.gdshaderinc) told where it is. Whether it's shown.
    pub(crate) fn aim(
        &mut self,
        view: &Gd<Viewport>,
        about: Vector3,
        share: f64,
        shown_by: &mut [&mut Gd<ShaderMaterial>],
    ) -> bool {
        let Some((eyes, pixels)) = eyes(view, about) else {
            self.stop(shown_by);
            return false;
        };
        // (an even number across, so that no pixel is measured by one of the next eye's)
        let part = |x: f32| ((x as f64 * share).round() as i32).max(2);
        let size = Vector2i::new((part(pixels.x) + 1) / 2 * 2 * eyes.len() as i32, part(pixels.y));
        let ready = self.drawn == Some(size);
        if !ready {
            self.viewport.set_size(size);
            self.viewport.set_update_mode(UpdateMode::ALWAYS);
        }
        self.drawn = Some(size);
        let row = |v: V3, w: f64| Vector4::new(v[0] as f32, v[1] as f32, v[2] as f32, w as f32);
        let mut aimed = [Vector4::ZERO; 4 * MOST_EYES];
        let mut back = [Vector4::ZERO; 3 * MOST_EYES];
        for (e, eye) in eyes.iter().enumerate() {
            let Some(inverse) = inverse3(&eye.rays) else {
                self.stop(shown_by);
                return false;
            };
            for k in 0..3 {
                aimed[4 * e + k] = row(eye.rays[k], 0.0);
                back[3 * e + k] = row([inverse[0][k], inverse[1][k], inverse[2][k]], 0.0);
            }
            aimed[4 * e + 3] = row(eye.from, 0.0);
        }
        self.material.set_shader_parameter("eyes", &PackedVector4Array::from(aimed.as_slice()).to_variant());
        self.material.set_shader_parameter("eye_count", &(eyes.len() as i32).to_variant());
        for material in shown_by {
            material.set_shader_parameter("to_picture", &PackedVector4Array::from(back.as_slice()).to_variant());
            let count = if ready { eyes.len() as i32 } else { 0 };
            material.set_shader_parameter("picture_eyes", &count.to_variant());
        }
        self.eyes = eyes;
        ready
    }

    /// The pass not drawn this frame, and nothing shown of it
    pub(crate) fn stop(&mut self, shown_by: &mut [&mut Gd<ShaderMaterial>]) {
        if self.drawn.take().is_some() {
            self.viewport.set_update_mode(UpdateMode::DISABLED);
            for material in shown_by {
                material.set_shader_parameter("picture_eyes", &0.to_variant());
            }
        }
    }

    /// A test's: the eyes last aimed at, four an eye (Godot's axes): what a pixel's x and y (-1 to 1, y up) are times of
    /// the way it looks, what's added to it, and the eye's place from the drone's camera's
    pub(crate) fn aimed(&self) -> PackedVector3Array {
        let rows = self.eyes.iter().flat_map(|eye| [eye.rays[0], eye.rays[1], eye.rays[2], eye.from]);
        rows.map(crate::drone::godot_axes).collect()
    }
}
