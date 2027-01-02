# The Quest 3

How the headset's daily build is made, installed, tested and measured (the build for Meta's store:
[quest-store.md](quest-store.md)). The rules for using the headset (the hold, handing it back, cooling) are in
[AGENTS.md](../AGENTS.md); its battery is in [testing.md](testing.md).

## Building and installing

From the repo's root:

1. The extension for Android: `ANDROID_NDK_HOME=~/Library/Android/sdk/ndk/28.1.13356709 cargo ndk -t arm64-v8a -P 29
   build --release -p eternal_tide_godot`, then copy
   `target/aarch64-linux-android/release/libeternal_tide_godot.so` to `godot/bin/android/arm64/`. Always before
   an export: the export packs whatever `.so` is there, so a GDScript-only export after Rust changes installs the old
   Rust (a "clean" headset test once ran the old core this way). Check the `.so`'s date against the last Rust change.
2. `tools/fetch_godot_addons.sh`, once: the OpenXR Vendors plugin into `godot/addons/` (git-ignored). Without it the
   Quest runs the app as a flat window.
3. Parse-check the scripts on the desktop first (a `--test` script that `load()`s each `.gd` and checks
   `can_instantiate()`): Godot's export doesn't fail on GDScript parse errors, it ships them.
4. `cp THIRD_PARTY.txt godot/` (the licenses, for the menu's Credits), then `Godot --headless --path godot --export-debug "Quest" build/eternal_tide_quest.apk`. The path is relative to
   `--path`, so the APK lands in `godot/build/`. The first time, add `--install-android-build-template`.
   With maps of hundreds of MB in `godot/maps/`, put `GRADLE_OPTS=-Dorg.gradle.workers.max=1` before it: packing several
   of them at once, Gradle ran out of memory ("Java heap space", 2 January 2027).
5. `~/Library/Android/sdk/platform-tools/adb install -r godot/build/eternal_tide_quest.apk`; launch with `adb shell
   am start -n org.eternaltide.flight/com.godot.game.GodotAppLauncher`.

- **Before an app with new maps, or with other code than the last:** what its maps draw, counted on a Linux machine or in
  a cloud session, with no headset: `tools/draw_limits.py --maps=<the folder with their files> --list=<a list of
  theirs>`. The list is kept off GitHub, as the maps are; one that isn't in it yet is added. A map that fails draws a
  tenth more than in the last app: find the change before it's installed. "HEAVY" beside a new one says it draws so
  much that it may not hold 72 frames a second there: time it ([testing.md](testing.md), "What the maps draw").
- Raw files Godot would import (`.glb`) need a `<file>.import` with `importer="keep"`, or the APK carries only
  Godot's converted scene (the add-on's `export_scene.py` writes it).
- The Mac's own build of the extension goes in by copy to `.new` and `mv` ([testing.md](testing.md)).

**The Mac's setup** (done once): Homebrew's `openjdk@17`; the Android SDK in `~/Library/Android/sdk` (platform-tools,
build-tools 35.0.1, android-35, NDK 28.1.13356709); `cargo-ndk`; Godot 4.7.2's Android export templates; a debug
keystore.

**adb:** only the SDK's adb (Homebrew's and the SDK's restart each other's server). Godot's editor setting
`export/android/shutdown_adb_on_exit = false`. The headset has "Always allow from this computer" ticked. A bigger
log buffer: `adb logcat -G 16M`.

## Testing in the headset

- `tools/quest_test.sh <out> <timeout s> --test=res://tests/xr_<name>.gd [--map=...]` writes the launch arguments
  over `adb shell run-as` (Android strips an intent's extras), restarts the app, follows logcat and takes a capture
  at every `XR SHOT <name>` line (within a second or so: print it once what's to be seen has been up a while, and wait
  after it). The left controller's X prints `XR SHOT markN`: the wearer marking a moment.
- Run a headset test on the desktop first.
- With no headset at hand (a cloud session too): `tools/stand_in_headset.sh` runs the game in a made-up one on a Linux
  machine (Monado, OpenXR's open runtime; its head sways): two eyes in one picture and OpenXR's own calls, so what
  breaks for being drawn twice, by the head's place or in a part of the picture (`xr_march.gd`'s `--region=`) breaks
  there. `tests/eye_pictures.gd` reads back what each eye is drawn. No frame rates, no foveation (`--bend=0.67` has the
  solid fractals' own as at the panel's medium), and nothing of the vendors plugin's. With `--vr` it plays a PC's
  headset instead ([pc-vr.md](pc-vr.md)).
- Captures: `adb exec-out screencap` is 4128x2208, both eyes side by side, each eye rotated (the displays are
  canted: measure by corners and diagonals). `.eye.png`/`.png` are the middle crop, `.full.png` the whole. A capture
  is black while the headset is off a face, and for some 6 seconds from an app's first frame: the headset's own shell
  shows something then that it lets nobody record, and the whole recording is blanked while it's up (the log's
  "hasInhibitedLayer = 1" and "setSecure ... secure=1", till "secure=0"; 24 December 2026, the headset on a table with
  its controllers asleep). For anything placed by where the eye is (sky shaders, things at infinity, composition
  layers), look at both eyes in `.full.png`.
- `xr_loops.gd` without `--light` costs about 40 fps: its fps means nothing then.
- The RadioMaster Pocket works on the Quest by USB-C (as "EdgeTX Radiomaster Pocket Joystick", the same mapping as
  the Mac). To test it while the Mac reaches the headset: with the Mac's cable in, `adb tcpip 5555` and `adb connect`,
  then swap the cable for the radio's. Tell the user plainly which cable goes where, one step at a time.
- The layout flown with the Quest controllers (all but the pointed throttle rebindable in the panel's Quest bindings):
  the hand whose grip is squeezed points the throttle and the triggers add to it (Trigger Boost; Quest Throttle on
  Forward and back: the right grip forward, the left back); left stick scale and roll; right stick pitch (pulled back =
  nose up) and yaw, its click orbits; A clicks, B the next map.

## Before a release

What only the headset can say, some 25 minutes, nobody wearing it. Everything else of the headset's is flown in the
made-up one by GitHub, and isn't flown again here.

1. On its charger, from cold (40 °C or less), the release's own app installed, unlocked and held (`tools/quest_hold.sh
   on`).
2. `tools/regress.sh <out> quest xr_worlds`, 5 minutes: each world of the start menu opens, and is dived at with 65
   frames a second or more and no frame over 60 ms (the Earth on made-up ground: Google isn't asked).
3. `tools/soak.sh <out>/soak darb_torus_smooth_frames 15 quest`, 18 minutes: heat, memory, and long frames that come late.

For the game's download, one thing more, by its owner with their radio, 3 minutes: the download's own app opened (it's a
release build, which the daily one isn't: [pitfalls.md](pitfalls.md), "A Java object's methods"), a world flown, Lens
Clip turned both ways.

A change that only the headset can judge (what it costs the graphics chip, how it looks worn) is flown with it, by a
short round of its own, not saved up for here.

## Facts

- The headset's clip start is 1 m. Its depth buffer is coarse: at a near of 0.5 it tells apart 0.1% at 1 km and 1%
  at 10 to 45 km.
- Godot clamps `XRServer.world_scale` to 0.01 to 1000, so the map node is scaled by 1/drone about the camera instead.
- Fog in the headset is the screen's exact formula in every material (`fog.gdshaderinc`), not Godot's Environment
  fog (which reads the light at about half on the Mobile renderer).
- Godot 4.7's separate render thread doesn't run on the Quest ("Rendering thread not supported by this display
  server"): rendering falls back to the main thread.
- The Quest's display can switch from 72 to 90 Hz by itself (stretches of 15 s or more), the app then at exactly 45
  fps; `xr.gd` asks for 72 as the session begins, the view still black (`ask_refresh`: a frame seems to
  be late right after it's first asked for). Check the refresh rate before reading fps.
- Dynamic resolution (the vendors plugin's default, `xr/openxr/extensions/meta/dynamic_resolution`) is on, and every
  headset frame rate rides on it: off, the fast dives fell from 50.1 to 33.0 fps (plane_penrose_frames) and 61.1 to
  42.9 (monkey_triangles_smooth). The system picks the drawn size by GPU load: 88% each way at light load, 50% at the
  least (VrApi's `SF=`), so a view too heavy at "full resolution" has a quarter of its pixels. Godot doesn't tell
  scripts the size: `xr_region.rs` reads it. It follows the load a second or two late: a heavy view right after a
  light one is drawn at the light one's size at first, three times the pixels. A new map comes after black, the lightest
  there is, so it's drawn unseen, in black, till its frames come in time (main.gd's `draw_unseen()`; `--seen-at-once`:
  not). A solid fractal is felt meanwhile for how many pixels fit, by the GPU's time at ever more of them
  (`march_share.rs`): the system tells only a second or two later, and may have half of the view drawn for as long
  after a heavy map, which the picture's share makes up for. A GPU saving may show as a sharper picture before it
  shows as fps. Shaders: see [pitfalls.md](pitfalls.md) (never place anything by `SCREEN_UV` in the headset).
- A viewport drawn with `UPDATE_ONCE` into an OpenXR composition layer gets a new static swapchain each draw: use
  `draw_now()` (`UPDATE_ALWAYS` one frame, then `DISABLED`) for anything redrawn often.
- Never hide or free an OpenXR composition layer by its `visible` or `queue_free()`: use `xr.gd`'s `hide_layer()`,
  `show_layer()` and `drop_layer()`. Godot 4.7 destroys a hidden layer's images as the next frame starts, while the GPU
  may still be drawing the last one into them, which OpenXR forbids (xrDestroySwapchain). No harm of it is known: a
  headset came through 300 shuttings hidden at once. `tests/xr_shut.gd` shuts the panel 300 times.

- The headset's own menu open over the flight, or the headset off: OpenXR's session loses its focus
  (`session_visible` after `session_focussed`; taken off, `session_synchronized` and `session_stopping` too). `xr.gd`
  pauses there and puts the panel, the start menu and `gamepad.gd` to sleep till the focus is back
  (`controls_gone()`, `controls_back()`), as Meta's store asks (its rules VRC.Quest.Functional.2 and
  VRC.Quest.Input.4). A test's run only says so in its log ("xr: the headset's own menu took the controls"): its
  numbers from there on aren't a flight's in front.

## Measuring the frame rate

- **Performance levels:** the app asks for OpenXR's SUSTAINED_HIGH for the CPU and GPU (`xr.gd perform()`; levels 4
  to 5, 545 to 640 MHz). Before it did, the GPU flew at 456 MHz. VrApi's logcat line gives the clocks each second
  (`CPU4/GPU=a/b,x/yMHz`) and the app's GPU time (`App=..ms`): `adb logcat -d | grep "<pid> .*VrApi"`, by the app's
  own pid. Pin the GPU level before comparing GPU percentages.
- **Lighting:** Godot's lit materials were half the GPU's frame (23.9 ms against 12.1 ms for the unlit look,
  `look.gdshaderinc`). The look is the frames' and floors' default; `--lit` runs the old lighting.
- **A held moment of a flight on the GPU:** push the flight to `files/tests/replay.jsonl` (as `tools/flights.sh
  replay` does), then `tools/quest_test.sh <out> 240 --map=... --spectator --no-link
  --replay-state=user://tests/replay.jsonl --replay-from=<s> --replay-hold=<s> --test=res://tests/xr_gpu.gd` and
  `python3 tools/gpu_segments.py <out>`. Find the heavy seconds in the flight log (`worst.gpu_ms`).
- **The GPU by render stage** (the tool to use): `adb shell ovrgpuprofiler -e org.eternaltide.flight` (detailed mode,
  before the app starts; `-d` after, `-i` to check), then mid-flight `adb shell "ovrgpuprofiler -t 0.3 -v"`. Per
  surface (an eye pass is 1680x1760 MSAA 4x, 66 bins, 13 rendered with foveation): Binning (vertex and triangle
  cost), Render (pixels and per-bin vertex work), Preempt (the compositor's turns, 2 to 3 ms in a long frame,
  counted in Godot's GPU time), StoreDepthStencil. The realtime counters (`ovrgpuprofiler -r=<ids>`) are GPU-wide,
  the compositor's work included: useless for the app's share. Split by part with `tests/xr_loops.gd --light
  --only=floor|frames|nothing`.
- **A shader's steps without a headset:** Mesa's driver for the Quest's GPU (an Adreno 740) compiles the game's own
  shaders on a Linux machine that has none, its kernel side made up (`-Dvulkan-drivers=freedreno -Dtools=drm-shim`,
  `libfreedreno_noop_drm_shim.so` preloaded): nothing's drawn, but each shader's steps, registers and stalls are told.
  It isn't Qualcomm's compiler, so compare one version with another by it, and time what matters in the headset: the
  trees' corners took 1,750 steps each, and with 200 to 400 in their place a million triangles of twigs cost the same 4
  to 6 ms a frame, in the view or not (25 December 2026). How many there are is what counts. Godot keeps compiled
  shaders in its user folder: empty it first, or a second run tells of none.
- **The CPU:** `simpleperf record --app org.eternaltide.flight -e cpu-cycles:u --call-graph fp` (SELinux denies
  kernel counting; cpu-clock is unsupported); report on the device (`--tids <Godot's thread> --children --sort
  symbol`); the APK's `.so` has symbols. `tests/xr_loops.gd --probe` splits the main thread's frame by groups of
  `_process` callbacks; `--hud-off` and `--only=nothing` isolate the HUD (1 to 1.5 ms) and drawing the map.
- **The Engine Stats are in every test's figures:** a test's fresh profile shows them, as a new player's does, where the
  user's own may not. Till 25 December 2026 they took some 6 ms of the headset's frame ten times a second, and in every
  frame a stick moved. Before a dive's missed frames are laid to the map, fly one with `--hud-off`, and look at the
  flight log's `between_ms`. A frame's work that needn't all be done at once is spread (`xr_screen.gd`'s `lay()`).
- In the flight logs, "the app's work" (TIME_PROCESS) includes the wait for the compositor's next frame (40 to 55 ms
  there means GPU-throttled, not CPU), and Godot's TIME_PROCESS monitor is the last second's maximum, not a frame's.
  The logs have per-second means (`gpu_ms`, `render_ms`, `tick_ms`).
- A replay's fps in the headset is lower than the pilot's (following costs): take fps from the pilot's own log.
- **Never `scaling_3d_scale` on the XR viewport:** nothing is drawn. The system's dynamic resolution has the view drawn
  in a part of its picture, and Godot 4.7.2 holds that part against the scaled picture, which it doesn't fit in ("When
  supplying a custom region, it must be contained within the framebuffer rectangle", then "!draw_list.active"); the GPU
  time of such a run is an empty frame's (22 December 2026: the solid fractals at 0.7 and 0.5). Once the system has made
  the part small enough, a heavy view is drawn again, at the part's own size. To draw a thing in fewer pixels: a pass
  into a picture of its own, laid over the view by each pixel's own ray (`march_low.rs`, `march_picture.gdshader`).
- **A picture of its own gets nothing of what the system does for the view:** neither its smaller size under load nor its
  foveation (the edges coarser). At half of the view's full size, all as fine, the solid fractals took 1.4 to 1.5 times
  the time of the view at "full resolution", which was itself at half size by then (22 December 2026). So size it by the
  part the view is drawn in, and make its edges coarser yourself (`march_low.rs`, `bent()`): then 88 ms fell to 18.6.
- **What the system does with the view's size, second by second** (`SF=` and `GPU%=` in the VrApi lines of a
  `march_time.gd` run, 24 December 2026): it keeps the GPU 92 to 96% busy, Godot's GPU time at 12.7 to 12.9 ms of 13.9,
  and is there one or two seconds after a change (in a flight's first eight seconds it did nothing, at 27 fps); 1.00 with the GPU under some 90%, 0.50 at the least. So with a picture
  that's a share of the view's size, the two multiplied come out alike whatever the share: 0.64 of the view at a share
  of 0.7 and 0.88 at 0.5, the same scene. A share smaller than needed gives the rest of the view its pixels back and
  costs the picture none. `march_share.rs` goes by that: it holds the system's part over 0.8.
- **A shader's uniforms over some 7 KB are slow.** Its GPU keeps 8 KB of them where it reads them at once, and Qualcomm's
  best practices ask for 90% of that at most, all of a shader's blocks together. An array looked up by a number worked
  out in the shader counts whole or not at all: over that size it's read from the memory the GPU shares with the rest,
  and waited for, at each look. The Mandelbox's orbit had been (13 KB; 25 December 2026, by the compiler below; not timed
  by itself).
- **Its GPU's compiler without a headset:** Mesa's Turnip compiles for the Quest 3's Adreno 740 on any Linux machine
  (`-Dvulkan-drivers=freedreno -Dfreedreno-kmds=msm -Dtools=drm-shim`, run with its `libfreedreno_noop_drm_shim.so`
  preloaded and `FD_GPU_ID=740`): a small program that makes a pipeline of the shader's SPIR-V reads its machine code by
  `VK_KHR_pipeline_executable_properties`: the cycles of a loop's round, its loads from memory, its registers. It isn't
  Qualcomm's own compiler, so it says which of two is the cheaper and why, not what a frame takes: the Mandelbox close up
  came to under half the cycles by it, and to 0.7 of the time in the headset. Next time it was right where software
  drawing wasn't: the Mandelbox deep down 15% dearer by it and a quarter cheaper in software, 10% dearer in the headset.
- **The Mac's GPU's compiler, likewise** (1 January 2027): Mesa's Honeykrisp compiles for the M1 on a Linux machine
  (`-Dvulkan-drivers=asahi -Dtools=drm-shim`, run with its `libasahi_noop_drm_shim.so` preloaded,
  `HK_I_WANT_A_BROKEN_VULKAN_DRIVER=1` and `AGX_MESA_DEBUG=shaders,shaderdb`), the whole game on it, and prints each
  shader's machine code: a loop's instructions, its registers, how many threads they leave room for. Its stand-in for
  the kernel's driver (`asahi_noop.c`) wants a range of addresses, the counts of cores and two more calls answered
  first. With the rounds each ray takes, those of 8 by 4 pixels waiting for each other, it gave the Mandelbox's dive
  2.1 to 2.4 times the work it had been before its long steps, and the Mac had measured half the frame rate. Apple's
  own compiler is another, so it's for comparing two shaders.
- The headset's settings change its frame rates (antialiasing above all): compare fps only between runs with the
  same settings ([testing.md](testing.md)).
