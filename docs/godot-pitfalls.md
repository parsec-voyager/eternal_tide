# Godot pitfalls

Traps of Godot 4.7.2 found the hard way, and how to tell them apart. For an unexplained long time inside a Godot
call, read Godot's own source for the installed version rather than guessing:
`https://raw.githubusercontent.com/godotengine/godot/4.7.2-stable/<path>` (e.g.
`servers/rendering/rendering_device.cpp`, `drivers/vulkan/rendering_device_driver_vulkan.cpp`), or `gh api -H
"Accept: application/vnd.github.raw" repos/godotengine/godot/contents/<path>?ref=4.7.2-stable`.

## The renderer stalling the frame's thread

Found from headset flight logs in December 2026. The code's comments carry the detail (`mesh_data.rs`'s STAGING and
`frame_end()`, `meshes.rs`, `frames/layout.rs`'s `remesh()`).

- **Uploads waiting on the GPU.** A new buffer goes through an upload worker's staging buffer, as big as the largest
  single buffer that worker has seen (a power of two). Outgrown within what's pending, the renderer submits and waits
  (about a frame: 8 to 10 ms on the Mac, 17 in the headset). Uploads not drawn yet stay pending across frames. Mended
  by growing the staging at the start and sending each frame's uploads with the frame.
- **GPU memory growing a block.** Vulkan's allocator (VMA, Godot's defaults) takes blocks of 32, 64, 128, then 256
  MB; a new block is a stall of the same length at the same point of a flight (17 ms in the headset at the third).
  It came from a mesh cache with no bound: any cache of GPU meshes needs one.
- **`MultiMesh.set_mesh` with instances set** reads the instances back from the GPU. Empty the multimesh first
  (instance count 0), set the mesh, then write the instances again.
- **The Mac's memory compressor.** The 8 GB MacBook Air runs with about 60 MB free and 2 to 3 GB in its compressor;
  a swing of about 1 GB in a second (the engine's builds' working memory at a dive's bottom) made it compress 120 to
  170 thousand pages a second, and the renderer's turn took 40 to 95 ms. The Mac's GPU time reads 0, so the log
  can't say "GPU". Seen in `vm_stat` (compressions and decompressions every 0.5 s beside a replay), not in Godot's
  counters. Halving the swing (the bars placed in batches) halved the compressor's work and the long turns. The
  headset's kernel counters (`/proc/vmstat`: kswapd, allocstall, pswpout) did not line up with its own long turns:
  don't carry this to the headset without its counters.

**Telling them apart:** a wait on the GPU varies from run to run and with load; an allocation is the same length at
the same moment every run. Time the call itself (the copy against the renderer taking it) before theorizing.
Finish diagnosing before starting an hour-long test set: each finding tends to need a rebuild.

**Profiling the Mac's Godot:** `sample <pid> 10 -file out`, the pid from `pgrep -f Godot.app/Contents/MacOS/Godot`
12 s after `tools/godot_test.sh` starts in the background; sum the rows ending `ErSurfaceMap4tick` at the shallowest
depth, then their children by name, for the map tick's callees. The headset's profiling is in [quest.md](quest.md).

## Shaders

- A shader without explicit render modes doesn't shade like a `StandardMaterial3D` with the same albedo, metallic,
  roughness and emission: up to 14 levels off on some faces. Write `StandardMaterial3D`'s modes out: `blend_mix,
  depth_draw_opaque, cull_disabled, diffuse_burley, specular_schlick_ggx` (then within 4 levels).
- A local variable named like one of the shader's uniforms (a local `color` in an include, a uniform `color` in the
  shader) compiles in Godot's shading language, but the generated GLSL assigns to the uniform: "l-value required ...
  can't modify a uniform". Prefix every name in a shared `.gdshaderinc` (`er_*`).
- An include from a shader made at run time (`Shader.set_code`) works: `#include "res://fog.gdshaderinc"`, and it's
  exported into the APK.
- A `Color` set on a `vec4` uniform (`set_shader_parameter`) is taken as sRGB and made linear, with or without
  `source_color` (Color(0.5, 0.25, 0.05) drawn as 0.5, where the same as a vertex color or a `Vector4` is drawn as
  0.74, linear 0.5). The maps' colors are linear, so pass a map color to a `vec4` uniform as a `Vector4`
  (`util.rs`'s `linear_uniform()`).
- Godot's Environment fog with aerial perspective on the Mobile renderer reads the radiance at about half its light
  (no IBL normalization in `fog_process`) and blurs it by distance over z_far. The maps' fog is our own
  (`fog.gdshaderinc`), the same formula in every material.
- Godot's generated `StandardMaterial3D` code isn't reachable from a script (no `get_shader_rid`): read
  `scene/resources/material.cpp` for the version.
- In the headset, the vendors plugin's dynamic resolution draws each eye into a part of its picture (a render
  region: 88% each way at light load, smaller under load), while `SCREEN_UV`, `VIEWPORT_SIZE` and `FRAGCOORD` still
  count across the whole picture. Never place anything by `SCREEN_UV` in a headset shader: take rays from the quad's
  corners in `vertex()` (a varying). The test: `tools/regress.sh <out> quest xr_sky`.
- Any shader change is measured in the headset before it's called done (one once cost 2.3 ms of GPU unnoticed).
