# The Earth

Google's Photorealistic 3D Tiles, flown on the Mac, in the Quest 3 and in Blender. What's left for the Earth is in
[TODO.md](../TODO.md).

## Shape

- `crates/earth` (see [modules.md](modules.md)); `crates/earth/tests/stream.rs` streams a synthetic tileset.
- The Blender add-on streams, selects and measures with the same crate, through the binding (`EarthTiles`,
  `EarthGround`: `crates/python/src/py_earth.rs`). Its Earth is a sphere map, so the tiles are moved onto a
  sphere as they load (`geo::Globe::Sphere`: the same latitude, longitude and height), and each of its viewports
  is a view with its own selection, the ground measured in the drone's. Its `tiles3d.py` draws them.
- The Godot node `ErEarth` (`crates/godot/src/earth.rs`), with `godot/air.gdshaderinc` and `earth_sky.gdshader`;
  `main.gd` picks it for `*.earth.json` maps.
- The tileset runs on the frame's thread (selection well under 1 ms); the loader's threads only fetch and
  decode. In Godot, true ECEF meters in f64, no warp. The altitude readout is the nearest ground.
  `ErEarth.look_from(lat, lon, height, heading, pitch)` places the drone.
- The panel's View > Earth: tile error, motion, valley, floor, base. The headset uses 2.5 times the tile error
  (`HEADSET_ERROR`); in the Quest at most 24 workers and 400 MB.

## Making the map

From the add-on's repo: `Blender -b ~/blender_tests/sphere/earth/google_earth.blend --python tools/export_earth.py --
<this repo>/godot/maps google_earth`. `godot/maps` is git-ignored: maps are exported locally and go into the next APK.

## The API key

Never in the repo. The game reads the environment's `GOOGLE_MAPS_API_KEY`, else
`~/.config/eternal_return/google_maps_key`, else (in the headset) `user://google_maps_key`. The headset's copy:
`adb shell "run-as org.eternaltide.flight sh -c 'cat > files/google_maps_key'" < ~/.config/eternal_return/google_maps_key`.
`tools/quest_earth.sh <out> <s>` installs, pushes the key and runs `tests/xr_earth.gd` (orbit, Matterhorn, Zermatt
and Tokyo holds; `--dive=<s>`) in one command.

## Google's facts

- Tiles come without Draco compression (uint8 or uint16 indices, 256x256 baseline JPEG), so nothing else is read.
  Another tileset's Draco, PNG, WebP or KTX2 tiles aren't shown, and the view's attribution line says so
  (`Tileset::trouble()`).
- A city tile is about 0.9 MB as RGBA with mipmaps (Tokyo at 400 m: 224 tiles, about 520 MB).
- The quota is 12,000 tile requests a minute (200 a second).
- Every Earth load (Back to Start, cycling maps, each test run) starts a new billed Google session (a "root
  request"): count them, and prefer the free tests.

## Free tests (no network, no billing)

- `--tiles=synthetic` (`tests/earth_synthetic.gd`, windowed: ground at 2000 m; the panel's tile error changes the
  tile count; a full-throttle dive held at 1.1 times the clip reach).
- `--tiles=synthetic-globe`: the Earth's sky against the globe in the headset (`tools/regress.sh <out> quest
  xr_sky`).
- `tests/xr_air.gd`: the air against the eyes while the drone grows.
- The Earth's "blue orb" was reported three times because each fix was checked by a test that didn't see what the
  pilot saw: test the pilot's own moment, in both eyes.
