//! A solid fractal drawn in fewer pixels than the view's (on a screen in as many, too, for the coarser pass's sake):
//! a pass before the view's, into a picture of its own (march_low.gdshaderinc: a canvas item, no 3D of Godot's), which
//! the view then lays over itself by each pixel's own ray (march_picture.gdshader). On a headset both eyes are in the one
//! picture, side by side.
//!
//! Not by the view's own scaling_3d_scale: a headset's system has the view drawn in a part of its picture, smaller as
//! the GPU's load goes up (docs/quest.md, "Dynamic resolution"), and Godot (4.7) holds that part against the scaled
//! picture, which it doesn't fit in: "When supplying a custom region, it must be contained within the framebuffer
//! rectangle", and nothing at all is drawn.
//!
//! A headset is asked where its eyes are once more as Godot begins to draw, after this pass was aimed: the head may have
//! turned a hair since. So the pass goes by where the camera is now, and the view looks its pixels up by where they look.
//!
//! A coarser pass still goes before that one: a ray for each block of pixels (march_first.gdshaderinc), from whose end theirs
//! start. Its viewport is the picture's child, as Godot draws a viewport's children before it. And one comes after it, for
//! the sponge and the bulb: a ray more where the picture has an edge, which smooths it (march_corners.gdshaderinc). Those
//! start where the picture's own ended, which is kept in a picture too, drawn before the light (march_far.gdshaderinc).
//!
//! What it saves is held against what a headset itself does for a view that's too heavy: it has half the pixels drawn each
//! way, and the edges coarser still. So the share is one of the pixels the view is drawn in at the time (xr_region.rs),
//! and the picture's edges are coarser too (bent()), as far as the panel's Foveation says. At a share of the view's full
//! size, all of it as fine, half the pixels each way took a headset longer than all of them did (22 December 2026).

use crate::drone::map_axes;
use crate::sphere::passes::{headset, projection_rays};
use crate::xr_region::drawn_part;
use eternal_tide_engine::chart::V3;
use godot::classes::sub_viewport::UpdateMode;
use godot::classes::{
    Camera3D, ColorRect, OpenXrInterface, ResourceLoader, Shader, ShaderMaterial, SubViewport, Viewport, XrCamera3D,
    XrServer,
};
use godot::prelude::*;

/// A headset's (march_eyes.gdshaderinc's and march_low.gdshaderinc's arrays)
const MOST_EYES: usize = 2;

/// How much coarser than its middle a picture gets towards its edges: a tangent t of the way a pixel looks is told as
/// t / sqrt(1 + bend t^2). At 0 the picture is flat, as a screen's view is, whose pixels take in less and less of what's
/// around the further out they are (half as much 45 degrees off). At 2/3 they all take in about as much (it's the arc
/// tangent, to its third order): as fine all over as the flat picture is in its middle, in about half its pixels. Above
/// that the edges are coarser than the middle.
fn bent(tangent: f64, bend: f64) -> f64 {
    tangent / (1.0 + bend * tangent * tangent).sqrt()
}

/// How far a headset's picture is bent: its foveation's level (0 off, 1 low, 2 medium, 3 high) over this
const LEVELS: i32 = 3;

/// One of the view's eyes: its right, its up and the way it faces, in the map's axes, a unit long each; where it is, told
/// from the drone's camera (drawn units); and the middle and the half of what it sees across and up, as tangents
struct Eye {
    axes: [V3; 3],
    from: V3,
    middle: [f64; 2],
    half: [f64; 2],
}

/// An eye's picture: the middle and the half of it across and up, bent
struct Window {
    middle: [f64; 2],
    half: [f64; 2],
}

impl Eye {
    fn new(place: Transform3D, projection: &Projection, about: Vector3) -> Option<Eye> {
        let [across, up, middle] = projection_rays(projection)?;
        let basis = place.basis.orthonormalized();
        let axes = [basis.col_a(), basis.col_b(), -basis.col_c()].map(map_axes);
        let from = map_axes(place.origin - about);
        let eye = Eye { axes, from, middle: [middle[0], middle[1]], half: [across[0], up[1]] };
        axes.iter().flatten().chain(&from).all(|x| x.is_finite()).then_some(eye)
    }

    fn window(&self, bend: f64) -> Window {
        let ends = [0, 1].map(|k| [-1.0, 1.0].map(|side| bent(self.middle[k] + side * self.half[k], bend)));
        Window { middle: ends.map(|[low, high]| 0.5 * (low + high)), half: ends.map(|[low, high]| 0.5 * (high - low)) }
    }
}

/// The view as it is now: its eyes (the screen's camera, or a headset's two), the pixels of each, the part of them it's
/// drawn in, and how far its picture is to be bent
struct Seen {
    eyes: Vec<Eye>,
    pixels: Vector2,
    part: [f64; 2],
    bend: f64,
}

/// (about: the drawn world's point the eyes are told from)
fn seen(viewport: &Gd<Viewport>, about: Vector3) -> Option<Seen> {
    let camera = viewport.get_camera_3d()?;
    let Some(xr) = headset() else {
        let only = Eye::new(camera.get_camera_transform(), &camera.get_camera_projection(), about)?;
        let pixels = viewport.get_visible_rect().size * viewport.get_scaling_3d_scale();
        return Some(Seen { eyes: vec![only], pixels, part: [1.0; 2], bend: 0.0 });
    };
    let (pixels, count) = (xr.get_render_target_size(), xr.get_view_count());
    if count == 0 || count as usize > MOST_EYES || !(pixels.x >= 1.0 && pixels.y >= 1.0) {
        return None;
    }
    let origin = XrServer::singleton().get_world_origin();
    let places: Vec<Transform3D> = (0..count).map(|e| xr.get_transform_for_view(e, origin)).collect();
    let moved = moved_since(&places, &camera);
    let (aspect, near, far) = ((pixels.x / pixels.y) as f64, camera.get_near() as f64, camera.get_far() as f64);
    let eyes = (0..count)
        .zip(places)
        .map(|(e, place)| Eye::new(moved * place, &xr.get_projection_for_view(e, aspect, near, far), about))
        .collect::<Option<_>>()?;
    let level = xr.try_cast::<OpenXrInterface>().map_or(0, |xr| xr.get_foveation_level());
    let bend = level.clamp(0, LEVELS) as f64 / LEVELS as f64;
    Some(Seen { eyes, pixels, part: drawn_part(pixels), bend })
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

/// The pixels across and down that share a ray of the first pass (march_blocks.gdshaderinc's)
const BLOCK: i32 = 4;

/// The materials a fractal is drawn into its picture with, its first pass into that one's, and, if its edges are smoothed,
/// how far its rays go and the corners between the picture's pixels into theirs (the fractal's own uniforms are march.rs's
/// to set)
pub(crate) struct Drawing {
    pub(crate) picture: Gd<ShaderMaterial>,
    first: Gd<ShaderMaterial>,
    smooth: Option<Smooth<Gd<ShaderMaterial>>>,
}

impl Drawing {
    pub(crate) fn all(&mut self) -> impl Iterator<Item = &mut Gd<ShaderMaterial>> {
        let smooth = self.smooth.as_mut().map(|smooth| [&mut smooth.far, &mut smooth.corners]);
        [&mut self.picture, &mut self.first].into_iter().chain(smooth.into_iter().flatten())
    }

    /// Those that color: the picture's, and the corners'
    pub(crate) fn colored(&mut self) -> impl Iterator<Item = &mut Gd<ShaderMaterial>> {
        [&mut self.picture].into_iter().chain(self.smooth.as_mut().map(|smooth| &mut smooth.corners))
    }
}

/// What a fractal whose edges are smoothed has more: of the pass that finds how far its picture's rays go
/// (march_far.gdshaderinc), and of the corners' (march_corners.gdshaderinc)
pub(crate) struct Smooth<T> {
    pub(crate) far: T,
    pub(crate) corners: T,
}

/// The shaders of a drawing (march_bulb_low.gdshader's kind, march_bulb_first.gdshader's, and march_bulb_far.gdshader's and
/// march_bulb_corners.gdshader's)
pub(crate) struct Shaders {
    pub(crate) picture: Gd<Shader>,
    pub(crate) first: Gd<Shader>,
    pub(crate) smooth: Option<Smooth<Gd<Shader>>>,
}

/// The pass: its viewport, a child of the map's node, and the first pass's; and the drawings there are to choose from,
/// each frame by one of them. The others are there with it on no pixel at all: a shader is compiled for the GPU as it's
/// first drawn, which would be a long frame in the middle of a flight.
pub(crate) struct Low {
    viewport: Gd<SubViewport>,
    first: Gd<SubViewport>,
    /// For a fractal whose edges are smoothed: how far its rays go, drawn between the first pass and the picture, and the
    /// corners, drawn last (each the parent of what's drawn before it)
    smooth: Option<Smooth<Gd<SubViewport>>>,
    pub(crate) drawings: Vec<Drawing>,
    /// The picture's size when the last frame was drawn with the pass on (None: off then). It's shown once it has been
    /// drawn at the size it is.
    drawn: Option<Vector2i>,
    /// Not shown yet, of a view that opens: a headset's is drawn unseen till it can be (main.gd's draw_unseen())
    opens: bool,
    /// The eyes last aimed at and their pictures, how far those are bent, and the pixels each is drawn in
    eyes: Vec<(Eye, Window)>,
    bend: f64,
    each: Vector2i,
    /// A test's --bend=<0 to 1>: how far they're to be bent, whatever they're drawn for
    held: Option<f64>,
}

/// A viewport not yet drawn, to be filled by shaders
fn empty(name: &str) -> Gd<SubViewport> {
    let mut viewport = SubViewport::new_alloc();
    viewport.set_name(name);
    viewport.set_disable_3d(true);
    viewport.set_use_hdr_2d(true);
    viewport.set_size(Vector2i::new(2, 2));
    viewport.set_update_mode(UpdateMode::DISABLED);
    viewport
}

/// What a shader fills it with
fn filling(viewport: &mut Gd<SubViewport>, shader: &Gd<Shader>) -> Gd<ShaderMaterial> {
    let mut material = ShaderMaterial::new_gd();
    material.set_shader(shader);
    // (far bigger than its picture can be: the shader keeps it to the part that's drawn, from the very frame it changes)
    let mut cover = ColorRect::new_alloc();
    cover.set_material(&material);
    cover.set_size(Vector2::splat(65536.0));
    viewport.add_child(&cover);
    material
}

impl Low {
    /// The passes drawn with the shaders of each drawing; not yet on
    pub(crate) fn new(shaders: &[Shaders]) -> Low {
        let (mut viewport, mut first) = (empty("low"), empty("first"));
        let smoothed = shaders.iter().any(|shaders| shaders.smooth.is_some());
        let mut smooth = smoothed.then(|| Smooth { far: empty("far"), corners: empty("corners") });
        let drawn = |viewport: &Gd<SubViewport>| viewport.get_texture().to_variant();
        let drawings = shaders.iter().map(|shaders| {
            let mut picture = filling(&mut viewport, &shaders.picture);
            picture.set_shader_parameter("first", &drawn(&first));
            let smooth = smooth.as_mut().zip(shaders.smooth.as_ref()).map(|(smooth, shaders)| {
                let mut far = filling(&mut smooth.far, &shaders.far);
                far.set_shader_parameter("first", &drawn(&first));
                let mut corners = filling(&mut smooth.corners, &shaders.corners);
                corners.set_shader_parameter("picture", &drawn(&viewport));
                for material in [&mut picture, &mut corners] {
                    material.set_shader_parameter("went", &drawn(&smooth.far));
                }
                Smooth { far, corners }
            });
            Drawing { picture, first: filling(&mut first, &shaders.first), smooth }
        });
        let drawings = drawings.collect();
        if let Some(Smooth { far, corners }) = smooth.as_mut() {
            far.add_child(&first);
            viewport.add_child(&*far);
            corners.add_child(&viewport);
        } else {
            viewport.add_child(&first);
        }
        let held = crate::user_args().iter().find_map(|x| x.strip_prefix("--bend=")?.parse::<f64>().ok());
        let (eyes, each) = (Vec::new(), Vector2i::ZERO);
        Low { viewport, first, smooth, drawings, drawn: None, opens: true, eyes, bend: 0.0, each, held }
    }

    /// Whether the picture's fourth number is kept as the shader wrote it (Godot reads a picture's that isn't see-through
    /// as 1)
    pub(crate) fn hold_alpha(&mut self, on: bool) {
        for viewport in [&mut self.viewport].into_iter().chain(self.smooth.as_mut().map(|smooth| &mut smooth.corners)) {
            viewport.set_transparent_background(on);
        }
    }

    pub(crate) fn opens(&self) -> bool {
        self.opens
    }

    /// Whether the last frame was drawn with the pass on
    pub(crate) fn on(&self) -> bool {
        self.drawn.is_some()
    }

    /// The picture's
    pub(crate) fn viewport(&self) -> &Gd<SubViewport> {
        &self.viewport
    }

    /// The corners'
    pub(crate) fn corners(&self) -> Option<&Gd<SubViewport>> {
        self.smooth.as_ref().map(|smooth| &smooth.corners)
    }

    /// The one the others are in
    pub(crate) fn root(&self) -> &Gd<SubViewport> {
        self.corners().unwrap_or(&self.viewport)
    }

    /// All the passes'
    pub(crate) fn viewports(&self) -> impl Iterator<Item = Rid> {
        let smooth = self.smooth.as_ref().map(|smooth| [&smooth.far, &smooth.corners]);
        let all = [&self.viewport, &self.first].into_iter().chain(smooth.into_iter().flatten());
        all.map(|viewport| viewport.get_viewport_rid())
    }

    /// The frame about to be drawn: the pass aimed where the view's eyes look, at a share of the pixels it's drawn in,
    /// across and down (most: the most that share can come to; view: what the map's node is drawn in; about: where the
    /// drone's camera is drawn), by one of the drawings, and the materials that show the picture (laid) or march in its
    /// stead (march_eyes.gdshaderinc) told where it is.
    ///
    /// Till it's been drawn at its size, for a frame, the view is marched in its stead, every pixel of it. But not as it
    /// opens in a headset: with two eyes, all of each and no first pass, that one frame took it 80 to 315 ms (the
    /// Mandelbox, 1 January 2027), and nobody sees that nothing of the fractal is in it.
    pub(crate) fn aim(
        &mut self,
        view: &Gd<Viewport>,
        about: Vector3,
        [share, most]: [f64; 2],
        by: usize,
        marched: &mut Gd<ShaderMaterial>,
        laid: &mut Gd<ShaderMaterial>,
    ) {
        let Some(Seen { eyes, pixels, part, bend }) = seen(view, about) else {
            return self.stop(&mut [marched, laid]);
        };
        let bend = self.held.unwrap_or(bend);
        let mut eyes: Vec<(Eye, Window)> = eyes
            .into_iter()
            .map(|eye| {
                let window = eye.window(bend);
                (eye, window)
            })
            .collect();
        // As fine in the middle, bent or flat: bent, there's less of it, so it takes fewer pixels. Its size is the most
        // it can come to; how much of that is drawn follows the share and the headset's part of its view, and nothing is
        // made anew.
        let of = |k: usize, share: f64| {
            let less = eyes.iter().map(|(eye, window)| window.half[k] / eye.half[k]).fold(0.0, f64::max);
            (([pixels.x, pixels.y][k] as f64 * share * less).round() as i32).max(2)
        };
        // (an even number across, so that no pixel is measured by one of the next eye's)
        let sized = |share: [f64; 2]| Vector2i::new((of(0, share[0]) + 1) / 2 * 2, of(1, share[1]));
        let (most, each) = (sized([most; 2]), sized(part.map(|part| share * part)));
        let count = eyes.len() as i32;
        let size = Vector2i::new(count * most.x, most.y);
        let ready = self.drawn == Some(size);
        if !ready {
            let blocks = |pixels: i32| (pixels + BLOCK - 1) / BLOCK;
            self.first.set_size(Vector2i::new(count * blocks(most.x), blocks(most.y)));
            self.viewport.set_size(size);
            for viewport in self.smooth.iter_mut().flat_map(|smooth| [&mut smooth.far, &mut smooth.corners]) {
                viewport.set_size(size);
                viewport.set_update_mode(UpdateMode::ALWAYS);
            }
            for viewport in [&mut self.first, &mut self.viewport] {
                viewport.set_update_mode(UpdateMode::ALWAYS);
            }
        }
        self.drawn = Some(size);
        // (bent, its last pixels are big ones: the view's edge falls on the middle of them, not half of one further out,
        // past which there's nothing to run into. Flat, it's scaled up as any view is.)
        for (_, window) in eyes.iter_mut().filter(|_| bend > 0.0) {
            for (half, pixels) in window.half.iter_mut().zip([each.x, each.y]) {
                *half *= pixels as f64 / (pixels - 1) as f64;
            }
        }
        let mut rows = [Vector4::ZERO; 4 * MOST_EYES];
        for (e, (eye, window)) in eyes.iter().enumerate() {
            let [right, up, facing] = eye.axes;
            let ([across, high], [middle, level]) = (window.half, window.middle);
            for (k, (v, w)) in [(right, across), (up, high), (facing, middle), (eye.from, level)].iter().enumerate() {
                rows[4 * e + k] = Vector4::new(v[0] as f32, v[1] as f32, v[2] as f32, *w as f32);
            }
        }
        let rows = PackedVector4Array::from(rows.as_slice()).to_variant();
        let used = Vector2::new((count * each.x) as f32, each.y as f32);
        let tell = |material: &mut Gd<ShaderMaterial>, count: i32, used: Vector2| {
            material.set_shader_parameter("eyes", &rows);
            material.set_shader_parameter("bend", &bend.to_variant());
            material.set_shader_parameter("picture_used", &used.to_variant());
            material.set_shader_parameter("picture_eyes", &count.to_variant());
        };
        for (k, drawing) in self.drawings.iter_mut().enumerate() {
            for material in drawing.all() {
                tell(material, count, if k == by { used } else { Vector2::ZERO });
            }
        }
        let bare = self.opens && headset().is_some();
        tell(marched, if ready || bare { count } else { 0 }, used);
        tell(laid, if ready { count } else { 0 }, used);
        self.opens &= !ready;
        (self.eyes, self.bend, self.each) = (eyes, bend, each);
    }

    /// The pass not drawn this frame, and nothing shown of it
    pub(crate) fn stop(&mut self, shown_by: &mut [&mut Gd<ShaderMaterial>]) {
        if self.drawn.take().is_some() {
            let smooth = self.smooth.as_mut().map(|smooth| [&mut smooth.far, &mut smooth.corners]);
            for viewport in [&mut self.first, &mut self.viewport].into_iter().chain(smooth.into_iter().flatten()) {
                viewport.set_update_mode(UpdateMode::DISABLED);
            }
            for material in shown_by {
                material.set_shader_parameter("picture_eyes", &0.to_variant());
            }
        }
    }

    /// A test's: the pixels each eye's picture was last drawn in
    pub(crate) fn each(&self) -> Vector2i {
        self.each
    }

    /// A test's: the ways that places in an eye's picture (-1 to 1 across and up) look, Godot's axes, and last the eye's
    /// own place from the drone's camera's; none of an eye there isn't
    pub(crate) fn ways(&self, eye: usize, at: &[Vector2]) -> PackedVector3Array {
        let Some((eye, Window { middle, half })) = self.eyes.get(eye) else { return PackedVector3Array::new() };
        let straight = |k: usize, at: f32| {
            let bent = middle[k] + half[k] * at as f64;
            bent / (1.0 - self.bend * bent * bent).sqrt()
        };
        let [right, up, facing] = eye.axes;
        let ways = at.iter().map(|at| {
            let (x, y) = (straight(0, at.x), straight(1, at.y));
            let way = [0, 1, 2].map(|k| right[k] * x + up[k] * y + facing[k]);
            crate::drone::godot_axes(way).normalized()
        });
        ways.chain([crate::drone::godot_axes(eye.from)]).collect()
    }
}
