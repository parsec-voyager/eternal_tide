# Pitfalls

Traps found the hard way: Godot 4.7.2's, Rust's and the Python binding's, CI's, the shell's. For Blender's, see
[blender/docs/testing.md](../blender/docs/testing.md).

For an unexplained long time inside a Godot call, read Godot's own source for the installed version rather than
guessing: `https://raw.githubusercontent.com/godotengine/godot/4.7.2-stable/<path>` (e.g.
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
- **A shader's first draw.** A material made with a shader compiles it, but its pipeline comes at its first draw, and
  the frame waits: 0.1 to 0.35 s in the headset the first times after an install, 2 to 20 ms once the system has kept
  it (so a second run on the same build shows nothing). In the headset the renderer makes four ahead as a surface is
  added and still another at the draw, so only drawing it helps: `first_draws.rs`. The flight log's `pipelines` count
  them; `tests/late_pipelines.gd` fails on one after a surface map's first picture, `tests/scene_seen.gd` after a scene
  map's.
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
- A mesh's vertex colors are bytes, cut (not rounded) to a 255th, in linear light: a dark color loses a channel whole
  (0.0037 is 0), and the same color passed as a uniform doesn't. Dark colors go in a table the shader looks up, by a
  code at the corners (`patches.rs`'s `coded()`), or a surface changes shade where one meets the other (the smooth Darb
  torus's ground, 22 December 2026).
- Godot's Environment fog with aerial perspective on the Mobile renderer reads the radiance at about half its light
  (no IBL normalization in `fog_process`) and blurs it by distance over z_far. The maps' fog is our own
  (`fog.gdshaderinc`), the same formula in every material.
- An unshaded material's `ROUGHNESS` says which piece a pixel is of (`util.rs`'s `numbered()`), for the panel's Cavity
  and Outlines (`lines.gd`), read back from Godot's picture of the normals: never write it for anything else. A
  new solid material goes through `numbered()`, or its pieces have no outlines between them.
- In the headset the lines are drawn by the materials themselves (`edges.rs`): a new solid mesh needs its corners' sides
  (`edges::sides()`, `put()`) and its shader `edges::edged()`, both or neither, by `edges::own()` as its map is made. A
  shader with the lines on a mesh without the sides draws all of it as one line.
- A compositor effect's `get_cam_projection()` (Godot 4.7) is the lens as the card has it, not as `Projection`'s docs
  and `Camera3D` do: y down the picture, the depth 1 at the clip start and 0 at its end.
- `FRONT_FACING` and a material drawn from both sides: Godot has already turned a back face's `NORMAL` toward the
  camera by the time `fragment()` runs. Blender's Solid view lights a back face by the mesh's own normal, away from it.
- Godot's generated `StandardMaterial3D` code isn't reachable from a script (no `get_shader_rid`): read
  `scene/resources/material.cpp` for the version.
- In the headset, the vendors plugin's dynamic resolution draws each eye into a part of its picture (a render
  region: 88% each way at light load, smaller under load), while `SCREEN_UV`, `VIEWPORT_SIZE` and `FRAGCOORD` still
  count across the whole picture. Never place anything by `SCREEN_UV` in a headset shader: take rays from the quad's
  corners in `vertex()` (a varying). The test: `tools/regress.sh <out> quest xr_sky`.
- A constant under `5e-15` in a Godot shader (`1.0e-30`) is 0 on the GPU: Godot writes a shader's constants out with
  14 decimals (`f2sp0()` in its `shader_compiler.cpp`; read back bit by bit, 4.7.1 and 4.7.2, 22 December 2026).
  `max(x, 1.0e-30)` guards nothing: `max(x, TINY)` does (`godot/tiny.gdshaderinc`: 1e-30 by its bits; a `const` made of
  bits doesn't compile), or a test of x, `x > 0.0 ? a / x : b`. A Rust test in `util.rs` fails on a new one.
- Powers of a guard fall below float32 too: a place of 1e-30 cubed is 0, whatever Godot does.
- Any shader change is measured in the headset before it's called done (one once cost 2.3 ms of GPU unnoticed).

## Godot scripting

- Godot strips `--write-movie` from `OS.get_cmdline_args()`.
- A big glTF load lets frames run before `main._ready` ends: guard `_process`.
- A Control made in code needs `set_anchors_and_offsets_preset(PRESET_FULL_RECT)` (`set_anchors_preset` alone
  leaves it 0 by 0).
- Unindexed MultiMesh meshes cost twice the vertices.
- A `--test`'s runtime errors land in `<out>/errors.txt`, not `log.txt`.
  `RenderingServer.global_shader_parameter_get` errors at run time (it's the editor's only).
- GDScript has no `%e` or `%g` format: `String.num_scientific()`.
- **A checkout Godot opened before 1 January 2027 doesn't start the game** ("GDExtension dynamic library not found:
  'res://eternal_return.gdextension'"): the extension's file is `eternal_tide.gdextension` since, and Godot keeps a list
  of them in `.godot/`. `godot --headless --path godot --import` once, or the project opened in the editor, renews it.
  A Google key of your own in `~/.config/eternal_return/` goes to `~/.config/eternal_tide/`: it's looked for there alone.
- **A looped sound clicks each time round.** The mixer reads a frame or two past where it is to go between samples, and
  past the last one of an `AudioStreamWAV` it finds zeros, not the loop's start (measured: a constant looped comes out
  with a dip to nothing at each seam). Put the first few frames again after the last, `loop_end` where they begin
  (`sound.gd`'s `loop()`).
- **`AudioStreamWAV.data` is a copy of it all, every time it's asked for**: asked in a loop over its samples, a test
  never finished. Ask once.
- **A lambda connected to OpenXR's `instance_exiting` or `session_loss_pending` crashes every quit** ("double free or
  corruption"): Godot 4.7.2 sends them again as it shuts down, the scripts already gone. Connect a method, or a
  `bind()` of a built-in one (`xr.gd`'s `start_on_pc()`).
- **A release build says nothing of a wrong call, and goes on**: a method called on null gives null, and one of Godot's
  own takes whatever it's handed (`Object.get(0)` answers null), where a debug build stops the function with an error.
  The daily app in the headset is a debug build, the download isn't.
- **A Java object's methods named like Godot's own** (`get`, `set`, `call`, `connect`): Godot asks its own first, and
  goes on to Java's only if that one fails, so a Java list's `get(k)` works in a debug build and is always null in a
  release one. Ask Java by a name Godot hasn't (`pads.gd`'s `android_ranges()`).
- **Android announces every controller again when one of the headset's own apps changes**, every quarter of an hour in the
  middle of a flight (in its log: `InputReader: Reconfiguring input devices, changes=KEYBOARD_LAYOUTS`, then
  `GodotInputHandler: === New Input Device`). Godot takes it as gone and back at once: its axes are at 0 till its next
  event, and none comes while the sticks are still, for seconds. Read a joypad by `pads.gd`'s `axis()`, which has them as
  they were till then, never by `Input.get_joy_axis()`. A button held through it reads as let go, and nothing tells of it
  once it is.
- **An equirect layer where the headset's program can't draw one** is a sphere Godot stands in the world, and the map's
  levels, drawn in the order of their materials' ranks, went over parts of it: `xr.gd`'s `stand()` puts it last. Monado
  21 says it draws them, and does it wrong for any but a whole sphere (its `equirect2.frag` leaves out the layer's
  angles): the HUD's place in it says nothing.

## Rust, the binding and CI

- libm differs across platforms by an ulp (`expm1`, `exp`, `ln`, `pow`): vector tests on such numbers need a
  tolerance of a few ulps. Python's `x ** 2` is libm's `pow`, which on macOS differs from `x * x` in about 1 case in
  750. Float differences the Mac's libm hides once ran CI and the Quest out of memory (a runaway split): the
  engine's tests also run on the Quest ([testing.md](testing.md)).
- `cargo build --release` at the root doesn't build the Python crate: after binding changes, build it with maturin.
  A pyclass read inside `py.detach` must be `frozen` and read with `.get()`. Never `py.detach` a main-thread call
  under about 1 ms.
- Run `python/tests/test_engine.py` under Blender's Python 3.13 too, not only the venv's (an empty `array.array('q')`
  passed locally and failed on CI).
- Gate a commit on `if cargo test ...; then git commit ...` (`cargo test | grep` takes grep's status). `cargo test
  <filter>` filters test names: use `--test <file>` for a file.
- `cargo fmt --all` reformats the whole repo: format only the files changed (`rustfmt --edition 2024 <files>`), and
  revert files rustfmt touched only through `mod`.
- Renormalize composed quaternions every step (an orbit's compounded norm error overflowed to NaN in about 37
  steps).
- A `Mutex` let go and taken straight back is hardly ever handed over: the thread waiting is asleep, and the one that
  had it is back first (a builder's 135 short turns held a second thread up as long as one long one, 41 ms). Where the
  frame waits for a builder's lock, `turns.rs`. A test of it lets the waiting thread fall asleep first, or passes
  regardless.
- Freeing is work: a few hundred big whole numbers' meshes, a map or a chart let go under a lock or on the frame's
  thread took 34 to 160 ms. A thread of its own frees them (`threads.rs`'s `let_go()`).
- Any literal exact point needs a denominator, never 0.
- When porting a feature, read the add-on's callers too, not only the method.
- The native module can't be reloaded in Blender: a core change needs a build, an install and a Blender restart, and
  a Rust panic crashes Blender, so test outside Blender first.
- Watch CI to the end after pushing engine tests (one failed for two days unseen); `gh run view --log-failed` is
  empty until the whole run completes.

## The shell

- The Mac's shell is zsh: an unquoted `$var` is never split into words, so spell out multi-word build flags.
- zsh refuses float tests like `(( $(...) < 1.5 ))`: use `awk '{exit !($2 < 1.5)}'`.
