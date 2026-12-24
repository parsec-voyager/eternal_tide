//! The part of its pixels a headset's view is drawn in. Its system has it drawn smaller as the GPU's load goes up, from the
//! top left corner (docs/quest.md, "Dynamic resolution"): the Quest 3's 88% of them each way at most, 50% at least. Godot
//! (4.7) doesn't tell scripts which part, but hands an extension what it last told OpenXR of the view, the part in it.

use godot::classes::OpenXrApiExtension;
use godot::prelude::*;
use std::ffi::c_void;

/// OpenXR's own structures (the OpenXR specification 1.1, openxr.h), as far as the part is in them
#[repr(C)]
struct Projection {
    kind: i32,
    next: *const c_void,
    flags: u64,
    space: u64,
    view_count: u32,
    views: *const ProjectionView,
}

#[repr(C)]
struct ProjectionView {
    kind: i32,
    next: *const c_void,
    pose: [f32; 7],
    fov: [f32; 4],
    swapchain: u64,
    offset: [i32; 2],
    extent: [i32; 2],
    layer: u32,
}

/// XR_TYPE_COMPOSITION_LAYER_PROJECTION and XR_TYPE_COMPOSITION_LAYER_PROJECTION_VIEW
const PROJECTION: i32 = 35;
const PROJECTION_VIEW: i32 = 48;

/// The part of an eye's pixels, across and down, the last frame of the headset's view was drawn in (1: all of them, or
/// nothing's been drawn yet). From the thread that draws, the main one here (project.godot asks for no other).
pub(crate) fn drawn_part(pixels: Vector2) -> [f64; 2] {
    let layer = OpenXrApiExtension::new_gd().get_projection_layer() as *const Projection;
    // SAFETY: Godot's own structures, alive as long as OpenXR is (a headset's is, or its view isn't asked for), written
    // and read on this thread; their views are null till a frame's been handed over
    let extent = unsafe {
        let Some(layer) = layer.as_ref().filter(|layer| layer.kind == PROJECTION && layer.view_count > 0) else {
            return [1.0; 2];
        };
        let Some(view) = layer.views.as_ref().filter(|view| view.kind == PROJECTION_VIEW) else {
            return [1.0; 2];
        };
        view.extent
    };
    [(extent[0], pixels.x), (extent[1], pixels.y)].map(|(drawn, all)| {
        let part = drawn as f64 / all as f64;
        if part > 0.0 && part < 1.0 { part } else { 1.0 }
    })
}
