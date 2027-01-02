extends Node3D
## The prototype's scene: the map (ErSurfaceMap: the Rust engine's floor, ErScene: a Blender scene of objects, or
## ErEarth: the Earth's 3D tiles, a map named *.earth.json, ErMandelbrot: a Mandelbrot floor, *.mandelbrot.json, ErSphere:
## a sphere map, *.sphere.json, ErMarch: a solid fractal drawn by marching rays, *.march.json, ErRooms: endless mirrored
## rooms, *.rooms.json, or ErCopies: a map made of copies of itself, *.copies.json, or *.fractal.json, an older file of
## the Sierpinski tetrahedron or the Cantor cubes), a
## camera flown about it (fly.gd), a sun, the scene's sky (sky.gdshader: its fog color, the sun's disc and glow) and
## fog (fog.gdshaderinc: Blender's Rendered fog, each material's own), a readout (the map, the controller and its axes as Godot reads them, and
## the floor's stats), and the drone's HUD (hud.gd: the add-on's ring, gimbals, horizon, velocity marker and readouts,
## the frame rate first). F1 shows or hides the text at the top left (the panel's Engine Stats; the HUD's readouts are its
## Readouts), remembered from run to run. The maps are those the add-on's
## tools/export_map.py wrote into maps/, and the scenes its tools/export_scene.py did (.scene.json); N: the next one;
## --map=<path> starts with another. --record-state=<file> writes down the flight as drawn, a state a frame, for a
## spectator to follow (fly.gd's --spectator, --replay-state=<file>).

const Args := preload("res://args.gd")
const Lines := preload("res://lines.gd")
const Pads := preload("res://pads.gd")
const Helm := preload("res://helm.gd")
const Menu := preload("res://menu.gd")
const Lesson := preload("res://lesson.gd")
const EarthKey := preload("res://earth_key.gd")
const Notice := preload("res://notice.gd")
const Resolution := preload("res://resolution.gd")

@export var map_path := "res://maps/torus_strapwork.json"
var map
var camera: Camera3D
var environment: Environment
const SKY := Color(0.55, 0.62, 0.72)
var readout: Label
## The drone's HUD (hud.gd): its ring, gimbals, horizon, velocity marker and readouts
var hud: Control
## Whether the text is shown (F1), and where that's remembered
var text_shown := true
## The settings panel (ui.gd): the map's settings and Godot's own, saved for you
var ui: CanvasLayer
## Whether the map has a fog to draw (the panel's Fog setting shows or hides it)
var map_fog := false
var maps: Array[String] = []
## How many maps have been loaded (a map again from its start counts): each a new flight
var loads := 0
## How long the map has been flown, and how long before a map with no picture in the panel's Maps gets one of its view
## (near its start, its levels built)
var since_load := 0.0
## Whether this load's picture has had its turn (taken, or not needed)
var pictured := false
const THUMBNAIL_AFTER := 2.0
## The longest a picture waits for the map's builds (s): flown on, a map always has some under way
const THUMBNAIL_MOST := 4.0
const LAST_AFTER := 5.0
## The headset's thumbnails' size (drawn offscreen: xr.gd's picture())
const THUMBNAIL_SIZE := Vector2i(640, 360)
## Whether a map's picture is being drawn, and whether one is being drawn, read or kept (take_thumbnail())
var taking := false
var keeping := false
## A test's --frames-whole: the frames' pieces outside the view drawn too (frames_look())
var frames_whole := false
## A test's other cameras that draw this world too (tests/xr_loops.gd's): what they see is drawn as well (frames_look())
var frames_also: Array[Camera3D] = []
## A test's (tests/frames_view.gd --eyes=): the frames given two eyes this far apart (the camera's near distances) with
## lenses off their middles, as a headset gives them, in place of the camera's one. The picture is still the camera's.
var frames_pair := 0.0
## The headset (xr.gd), when OpenXR started (the Quest, or a PC's)
var xr: Node
## The open map's file watched, and the map loaded again in place when it changes (reload.gd)
var reload: Node
## A new map held till its first picture is whole (a map with first_surface_in(), the surface maps): hidden over black,
## not flown, while it's made ready off the frame (its loading(): a smooth map's chart, which stopped the app 2.5 s on
## the smooth Darb torus in the headset till 22 December 2026), then for LOAD_HOLD_MOST s at the most. A smooth map's own surface is half a second to a second a build at its
## start, and the sky showed where it would be till it came in (on the smooth Darb torus 53% of the picture changing in
## a frame, 20 December 2026); the user's call, 21 December: a short wait at load. The panel and the headset's own
## things are drawn all the while, and the frames go on (a headset's view follows the head over the black).
const LOAD_HOLD_MOST := 3.0
## How long the map's been held since it was ready (s), -1 when it isn't held; the scene's environment and the black one in its place then
var load_hold := -1.0
var world_environment: WorldEnvironment
var hold_environment: Environment
## In the headset the map held is then drawn unseen, all of it black (draw_unseen()), till STEADY_FRAMES frames running
## have come in time, none longer than STEADY_LATE ms (a quarter over the 13.9 of the 72 a second it asks for), or for
## STEADY_MOST s at the most. A map's first pictures don't come in time there: everything's drawn for the first time,
## the view is at its full size till the headset's system has seen how heavy it is (docs/quest.md, Dynamic resolution),
## and an app just started has the system's own work beside it. In every flight's log kept till 26 December 2026 the
## first second had 3 to 66 frames for 72, a map quick to load in plain view: 25 long ones in a dive begun at once over
## the smooth Penrose monkey, 2 to 5 in the next two.
const STEADY_FRAMES := 12
const STEADY_LATE := 17.4
const STEADY_MOST := 1.0
## How long the map held has been drawn unseen (s), -1 when it isn't; how many of its frames running came in time
var unseen := -1.0
var steady := 0
## A test's: drawn unseen without a headset too. (And a test's --seen-at-once: not in one either)
var unseen_always := false
## The flight's sound (sound.gd), while any of it is on (hear()): none till the pilot turns some on
var sound: Node
## A gamepad's flight by the panel's Gamepad bindings, and what flies (gamepad.gd)
var gamepad: Node
## Who has the controls (helm.gd)
var helm: RefCounted
## The Easy controls, and whether they're what flies (easy.gd)
var easy: Node
## The view's resolution on a screen, lowered while the graphics card can't keep up (resolution.gd): none in the headset
var resolution: Node
## The start menu, which pauses the flight too (menu.gd)
var menu: CanvasLayer
## The first lesson while it's flown (lesson.gd), else null
var lesson: CanvasLayer
## What keeps the game from flying, said over the view (notice.gd)
var notice: CanvasLayer
## The fog's distance times fog_scale (tests/fog_match.gd's: things deep in the fog from where the map starts)
var fog_scale := 1.0
## The map drawn this many times its size about the camera: 1 / the drone's scale, so a drone meter is a drawn unit,
## its clip planes and fog with it (scale_view()). In the headset that's the room's meter, and OpenXR's world scale
## stays 1 (xr.gd's place()); on the screen it keeps the camera's numbers a float32's: drawn in world units, a drone
## grown past 10^18 had clip planes whose squares overflowed (Godot's "Plane cannot be normalized", then "Vector3
## cannot be normalized" and its light culler's create_frustum_points, a frame each: the user's log of a spectator
## following a flight grown that large, 7 December 2026)
var render_scale := 1.0
## The most of the 3D frames' pieces drawn at once, thousands (the frames' ceiling: no longer a setting, A1 step 4):
## the headset's what Most Pieces 24 at Detail 70% gave, the screen's some twice what it drew with none
const PIECES_MOST_HEADSET := 11.8
const PIECES_MOST_SCREEN := 40.0
## The same with View Reach on, what's built ahead of the drone counted too (thousands): the headset's to be told by it
## (TODO.md), with twice the reach or so on most maps and, in the cloud, the triangles in the view of 11.8 without it
## before the beams were cheaper; the screen's twice what it draws without
const PIECES_AHEAD_HEADSET := 30.0
const PIECES_AHEAD_SCREEN := 80.0
## The furthest a level of the frames is built in the headset, its cells (14 x Detail 70%: the reach it had before Piece
## Size; its builds over twice as long further out, the smooth Darb torus's frames 7.5 s behind in a fast dive)
const REACH_MOST_HEADSET := 9.8
## The fog's distance as last set for the frame (drawn units: scale_view())
var fog_drawn := 0.0
## The Earth's sky's material (its stars' size follows the view's pixels), and the line Google's terms require of a map
## of its tiles (ErEarth.attribution()), at the bottom left
var sky_material: ShaderMaterial
## The last sky drawn as Godot's own (sky.gdshader), as its map gave it (show_map())
var sky_shown := {}
## The Earth's sky's quad (earth_sky.gdshader), while an Earth map is flown
var earth_sky: MeshInstance3D
var sky_pixel_angle := 0.0
## Blender's cavity and outlines over the picture (show_lines()), none while both are off
var lines: Lines
## The fog's global uniforms as they were last set (set_fog()), for the lines' shader, which isn't one of Godot's own
var fog_set := {}
## ... and as the map has them: the same, but while it's drawn unseen, all in BLACK_FOG (draw_unseen())
var fog_own := {}
const BLACK_FOG := {"er_fog_in_materials": true, "er_fog_distance": 1.0e-6, "er_fog_color": Vector3.ZERO,
	"er_fog_extinction": Vector3.ONE, "er_fog_airlight": Vector3.ONE, "er_glow_strength": Vector3.ZERO,
	"er_sun_brightness": 0.0}
var attribution: Label
## Google's logo beside it on a map of its tiles, as its rules for them have it (developers.google.com's Map Tiles API
## Policies): the file as Google gives it out, outlined for a view of any color, 18 of a screen's points high (and 2 of the
## outline above and under), with 10 free beside it; the Earth's key (earth_key.gd); the map flown before this one
const GOOGLE_LOGO := "res://menu/google_maps_logo.svg"
const LOGO_HIGH := 22.0
var google_mark: TextureRect
var earth_key: Node
var map_before := ""
## A pilot's --record-state=<file>: each frame's flight state as drawn (the map's flight_state(), after the frame's
## flight and the map's tick), a line {"t":<seconds flown>,"state":<the state>} (fly.gd's --replay-state plays them
## back); when it was last flushed
var record: FileAccess
## The link to those watching, or to the pilot watched (link.gd): a pilot's --send-state (to the spectators that
## announce themselves on the network, and down the headset's cable) or --send-state=<host> (to that machine too);
## a --spectator's, taking the pilot's states in (not a --replay-state's: its states are the file's)
var link: Node
## The pilot's map that isn't among this machine's: said once, not each frame
var map_missing := ""
## The spectator view while this run follows a pilot (spectator.gd), and the view a pilot asks its spectators for
## (bindings.gd's Spectators' View button steps it)
var spectating: Node
var pilot_view := 0
## A --test run (its window hidden: the spectator view leaves it so)
var testing := false
var recorded := 0.0
var record_flushed := 0.0
## The flight log: every flight flown (not a test's, nor a spectator's) written to user://flights/<when>_<map>.jsonl,
## the last FLIGHTS_KEPT of them kept (flights_room at most), so what the user sees in a flight can be looked at
## afterwards and flown again (tools/flights.sh pulls a headset's and reports each second; fly.gd's --replay-state
## follows one). A test's --flight-log writes one too. Lines: {"h":...} once (the map, the app's settings as flown, the device);
## {"t":<s>,"state":<the map's flight_state()>} every FLIGHT_STATE s, as --record-state's (the replay reads these);
## {"o":<s>,"own":<own_line(): the view, the head's turn>} beside each; {"k":<s>,"with":<what the panel's Fly With
## says>,"sticks":[<ms since k>,<right x>,<right y>,<left y>,<left x>, ...]} with them, where a controller with sticks
## flies: its two sticks at each frame since the last such line (log_sticks()); and every second
## {"s":<s>,"wall":<unix time>,"fps":<frames drawn that second>,"worst_ms":<its longest frame>,"worst":<where that
## frame's time went: log_flight()>,"most":<the second's longest of each of a frame's stretches>,"pipelines":<those the
## renderer has compiled>,"stats":<the map's stats()>}. Until 10 December 2026 nothing of a flight was kept: the
## user's reports of a frame rate or of frames not keeping up on one map had nothing to be held against, and the
## tests' own dives flew clean.
const FLIGHTS_KEPT := 100
const FLIGHT_STATE := 0.1
## The sticks' least time apart (s): every frame's at 60 to 90 a second, so a gimbal drawn from the log moves as the
## pilot's did (at the states' nine a second a flick of the stick falls between two)
const FLIGHT_STICKS := 0.01
## A log this big (bytes: about an hour of most maps, whose states are a kilobyte or two) has its states and sticks half
## as often from there on, at twice that a quarter as often, and so on: one left running for a day stays a few times
## that. (It grew by up to 55 MB an hour for as long as the game ran.) A test's smaller
var flight_full := 1 << 26
## A map whose states grow as it's flown logs only what's new of one (ErRooms.logged_state()), but one of so many whole,
## which the ones after it are read back by
const FLIGHT_WHOLE := 100
## Where the flights are kept (a test's own: its flights would let go of the pilot's)
var flights := "user://flights"
## The most the flights take, the one being flown among them (bytes: 100 of five minutes are half of it). A test's smaller
var flights_room := 1_000_000_000
## The flights from before the one being flown, the oldest first ([file, bytes]), and the bytes of them all
var flights_before := []
var flights_size := 0
var flight_log: FileAccess
var flight_flown := 0.0
var flight_state_at := -1.0
var flight_states := 0
## The sticks not written yet (log_sticks()): when the first of them was (s), five numbers for each (the ms since then,
## the sticks in thousandths), what they flew by and when the last was taken
var flight_sticks := PackedInt32Array()
var flight_sticks_from := 0.0
var flight_sticks_with := ""
var flight_sticks_at := -1.0
var flight_second := 0.0
var flight_frames := 0
var flight_worst := 0.0
var flight_header := ""
var flight_worst_cost := {}
var flight_wanted := false
var flight_prims := 0
var flight_draws := 0
## The second's frames' costs summed (ms): the renderer's CPU, the GPU and the map's tick, their means logged, where the
## worst frame alone couldn't say what a second's frames spent (the Penrose plane's dive in the headset, 16 December
## 2026: the GPU 20 ms a frame on average at 4x). (Not Godot's process time: its monitor is the last second's longest.)
## In the headset the GPU's includes the compositor's turns in the middle of a long frame, 2 to 3 ms of it.
var flight_sums := [0.0, 0.0, 0.0]
## The second's longest of each of a frame's stretches (ms: its scripts, the time to its drawing, the renderer's turn
## and the wait after, frame_begin()'s), whichever frames they were: the longest frame's own parts say nothing of a
## second whose frames were each a little long somewhere else.
var flight_most := [0.0, 0.0, 0.0, 0.0]
## A frame's GPU time reaches the log frames after the frame: the renderer reads a frame's timestamps back once the GPU
## is done with it, and viewport_get_measured_render_time_gpu() gives the last read. So the second's longest frame
## keeps the readings of the GPU_LATE frames after it too (its "gpu_next"), its own among them; the reading taken at
## the frame itself is an earlier frame's. Till 20 December 2026 the log had only that one: a renderer's turn of 58 ms
## beside "the GPU 8.8" (the headset's soak of c575d49, 576.8 s) could have been a GPU frame read a frame later.
const GPU_LATE := 5
## Those still taking theirs: [the readings so far, how many more] for each longest frame of the last GPU_LATE frames
var gpu_late := []
## The second just ended, its line held till its longest frame's late readings are in (at most GPU_LATE frames)
var flight_held := {}
## A frame's scripts timed, for the flight's log: a node first in each frame's processing and one last (FrameMark, by
## their process_priority), the time between them every script's and the map's own work in that frame (ms), and the
## map's tick's cost, taken at the end of a frame whose scripts were long (SCRIPTS_LONG ms). A long frame is seen a
## frame later, by its delta: what the log said of it till 18 December 2026 was Godot's process time, which is the last
## second's longest and has the renderer's work and the headset's wait for its frame in it, and the tick of the frame
## after (the Darb sphere's yoyo in the headset: a frame of 70 ms, "the app's work 17 ms, the map's tick 1.8").
const SCRIPTS_LONG := 20.0
var frame_began := 0
var frame_scripts := 0.0
var frame_tick := {}
## The rest of a frame on this thread, for the same log (the headset's dive and climb of 18 December 2026: frames of 42
## to 57 ms with 1.5 to 3.4 ms of scripts and 2 to 9 ms of the GPU's, and nothing to say whose the rest was). A frame
## here runs from its scripts' start to the next frame's (frame_took, ms): its scripts, then
##   frame_between  from their end to the drawing's start: Godot's deferred calls, the canvases drawn again (the
##                  headset's HUD text was 6 to 9 ms of it, till xr_screen.gd), the nodes freed;
##   frame_draw     the renderer's whole turn (RenderingServer's frame_pre_draw to frame_post_draw: the headset's frame
##                  begun, the scene's update, the viewports drawn, the frame handed to the GPU and to the headset);
##   frame_wait     from the drawing done to the next frame's scripts: Godot's loop round again, the headset's wait
##                  for its next frame (xrWaitFrame, where the headset paces the app), a physics step;
##   frame_paced    of that wait, what came before the physics step, where there was one (there is after a long
##                  frame; NAN without): the loop round and the headset's wait alone.
## All told at the next frame's start, for the frame before (frame_begin()), from the stamps below (usec).
## (Godot's own delta runs from before one frame's wait for the headset to before the next's, so a long wait is in the
## delta of the frame after the one it follows: the log's longest frame is by this count where the frame was drawn.)
var frame_ended := 0
var frame_drawing := 0
var frame_drawn := 0
var frame_stepped := 0
var frame_took := 0.0
var frame_between := 0.0
var frame_draw := 0.0
var frame_wait := 0.0
var frame_paced := NAN


class FrameMark extends Node:
	var work: Callable

	func _process(_delta: float) -> void:
		work.call()


## The start of a frame's scripts (the first FrameMark's work): the frame before's whole time and its stretches
func frame_begin() -> void:
	var now := Time.get_ticks_usec()
	# (a frame not drawn, a window that can't be: nothing told of it)
	frame_took = (now - frame_began) / 1000.0 if frame_drawn > frame_began else 0.0
	frame_between = (frame_drawing - frame_ended) / 1000.0
	frame_draw = (frame_drawn - frame_drawing) / 1000.0
	frame_wait = (now - frame_drawn) / 1000.0
	frame_paced = (frame_stepped - frame_drawn) / 1000.0 if frame_stepped > frame_drawn else NAN
	frame_began = now


## The first physics step since the last frame drawn: where the wait for the headset's frame ended (frame_paced)
func _physics_process(_delta: float) -> void:
	if frame_stepped <= frame_drawn:
		frame_stepped = Time.get_ticks_usec()


## The map's frames told where the picture is drawn from, last in the frame's processing (after the flight, the map's
## tick and the headset's placing of its origin): the pieces outside the view aren't sent to be drawn (the map's
## frames_look(): frames/view.rs). Both eyes' in the headset. No eyes while another camera draws the same world (the
## headset's thumbnail), or with a test's --frames-whole: everything is drawn, as it was before 22 December 2026. But a
## Blender scene takes that camera's as one more: all of a big one put back to be drawn in one frame, and left out again
## in the next ones, would be megabytes each time.
## In a pause too (_ready()): the head still turns.
func frames_look() -> void:
	if map == null or not map.has_method("frames_look"):
		return
	var eyes: Array[Transform3D] = []
	var lenses: Array[Projection] = []
	var slack := 0.0
	if not frames_whole and not (taking and xr != null and not map.is_class("ErScene")):
		if xr != null:
			slack = xr.eyes(eyes, lenses)
		else:
			var eye := get_viewport().get_camera_3d()
			if eye != null and frames_pair > 0.0:
				# (a headset's lenses: wider outward than inward, and down than up)
				for side in [-1.0, 1.0]:
					var inward: float = eye.near * tan(deg_to_rad(40.0))
					var outward: float = eye.near * tan(deg_to_rad(54.0))
					eyes.append(eye.global_transform * Transform3D(Basis.IDENTITY, Vector3(0.5 * side * frames_pair * eye.near, 0.0, 0.0)))
					lenses.append(Projection.create_frustum(-outward if side < 0.0 else -inward, inward if side < 0.0 else outward, -eye.near * tan(deg_to_rad(53.0)), eye.near * tan(deg_to_rad(44.0)), eye.near, eye.far))
			elif eye != null:
				eyes.append(eye.global_transform)
				lenses.append(eye.get_camera_projection())
		# (none given by the headset, whose eyes weren't where its head is: everything is drawn, theirs too)
		if not eyes.is_empty():
			for eye in frames_also:
				eyes.append(eye.global_transform)
				lenses.append(eye.get_camera_projection())
	map.frames_look(eyes, lenses, slack)


## The end of a frame's scripts (the last FrameMark's work)
func frame_end() -> void:
	frame_ended = Time.get_ticks_usec()
	frame_scripts = (frame_ended - frame_began) / 1000.0
	frame_tick = map.tick_cost() if frame_scripts > SCRIPTS_LONG and map != null and map.has_method("tick_cost") else {}


func _ready() -> void:
	# After the camera's flight and the map's tick, every frame (_process)
	process_priority = 10
	frames_whole = "--frames-whole" in Args.user()
	for mark in [[-2000, frame_begin], [1999, frames_look], [2000, frame_end]]:
		var node := FrameMark.new()
		node.process_priority = mark[0]
		node.work = mark[1]
		# (the head turns on through a pause: with the view told only while flying, the frames were missing where it
		# turned to, 23 December 2026)
		if mark[1] == frames_look:
			node.process_mode = Node.PROCESS_MODE_ALWAYS
		add_child(node)
	RenderingServer.frame_pre_draw.connect(func() -> void: frame_drawing = Time.get_ticks_usec())
	RenderingServer.frame_post_draw.connect(func() -> void: frame_drawn = Time.get_ticks_usec())
	# Maximized, filling the screen as Blender does; a recording (--write-movie: the "movie" feature) keeps its size, as
	# does a test flight given --window (the frame rate at a size of its own)
	if not OS.has_feature("movie") and not Args.user().has("--window"):
		DisplayServer.window_set_mode(DisplayServer.WINDOW_MODE_MAXIMIZED)
	for argument in Args.user():
		if argument.begins_with("--map="):
			map_path = argument.trim_prefix("--map=")
		elif argument.begins_with("--record-state="):
			record = FileAccess.open(argument.trim_prefix("--record-state="), FileAccess.WRITE)
			if record == null:
				push_error("--record-state: %s unwritable (%s)" % [argument, FileAccess.get_open_error()])
		# A test's window is kept out of the way: Godot comes to the front as it starts, over whatever is being typed
		# in, so a test hides the application (ErWindow: the extension hides it at its start too; here again, after
		# Godot has finished coming forward). macOS doesn't draw a hidden window, and Godot then draws nothing and
		# sleeps between frames: told of an output besides the window, it draws every frame all the same
		if argument.begins_with("--test="):
			testing = true
		if argument.begins_with("--test=") and not Args.user().has("--show"):
			DisplayServer.register_additional_output(self)
			# The test's window watched: brought forward or resized by whoever is at the Mac (the user looks in on test
			# flights, and maximizes them). Its frame rate is then that window's, not the test's: "WATCHED" in the log,
			# which tools/mac_battery.sh marks its line by. Not in a run's first seconds, while the window settles and
			# is hidden.
			var watched := func(what: String) -> void:
				if Time.get_ticks_msec() > 4000:
					print("WATCHED: the window %s (%d x %d)" % [what, get_window().size.x, get_window().size.y])
			get_window().focus_entered.connect(watched.bind("was brought forward"))
			get_window().size_changed.connect(watched.bind("was resized"))
			OS.low_processor_usage_mode_sleep_usec = 1
			if ClassDB.class_exists("ErWindow"):
				for wait in [0.0, 0.3, 1.0, 2.0]:
					get_tree().create_timer(wait).timeout.connect(func() -> void: ClassDB.class_call_static("ErWindow", "hide_app"))
	environment = Environment.new()
	environment.background_mode = Environment.BG_COLOR
	environment.background_color = SKY
	environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	environment.ambient_light_color = Color(0.5, 0.5, 0.55)
	var held := Held.new()
	held.process_mode = Node.PROCESS_MODE_ALWAYS
	held.process_priority = process_priority
	add_child(held)
	world_environment = WorldEnvironment.new()
	world_environment.environment = environment
	add_child(world_environment)
	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-55.0, 35.0, 0.0)
	add_child(sun)
	for file in DirAccess.get_files_at("res://maps"):
		if file.ends_with(".json"):
			maps.append("res://maps/" + file)
	# (a build with only some of the maps, tools/desktop_build.sh's, may not have the one flown first: the first its menu
	# shows then. A map asked for by name isn't changed for another)
	if not map_path in maps and not maps.is_empty() and not Array(Args.user()).any(func(a): return a.begins_with("--map=")):
		map_path = Menu.first_world(maps)
	print(Menu.version())
	earth_key = EarthKey.new()
	earth_key.start(self)
	add_child(earth_key)
	for device in Pads.connected():
		print("controller %d: %s" % [device, Pads.name_of(device)])
	helm = Helm.new(self)
	camera = Camera3D.new()
	camera.set_script(load("res://fly.gd"))
	add_child(camera)
	camera.make_current()
	ui = CanvasLayer.new()
	ui.set_script(load("res://ui.gd"))
	ui.map_paths = maps
	ui.earth_key = earth_key
	ui.helm = helm
	add_child(ui)
	earth_key.hold_starts()
	ui.app_changed.connect(app_changed)
	ui.map_chosen.connect(choose_map.bind("settings"))
	ui.thumbnail_wanted.connect(take_thumbnail)
	ui.quit_wanted.connect(func() -> void: get_tree().quit())
	ui.shut_wanted.connect(func() -> void:
		if ui.is_open:
			toggle_panel())
	# (after the camera and the panel, before any map: its frame comes between the drone's flight and the map's tick)
	reload = Node.new()
	reload.set_script(load("res://reload.gd"))
	reload.main = self
	add_child(reload)
	# The app opened with nothing asked of it: over the world flown last
	var opens: bool = Menu.at_start()
	var last: String = ui.profile["app"].get("last_map", "")
	if not Array(Args.user()).any(func(a: String) -> bool: return a.begins_with("--map=")):
		if opens and maps.has(last):
			map_path = last
		# (never one of Google's, which counts as a start of the player's: they're flown when they're picked)
		if earth_key.of_google(map_path):
			map_path = earth_key.next_map(map_path)
	load_map(map_path)
	var layer := CanvasLayer.new()
	readout = Label.new()
	readout.position = Vector2(12, 8)
	readout.add_theme_color_override("font_color", Color.WHITE)
	readout.add_theme_color_override("font_outline_color", Color.BLACK)
	readout.add_theme_constant_override("outline_size", 4)
	layer.add_child(readout)
	attribution = Label.new()
	attribution.add_theme_color_override("font_color", Color(1, 1, 1, 0.9))
	attribution.add_theme_color_override("font_outline_color", Color(0, 0, 0, 0.8))
	attribution.add_theme_constant_override("outline_size", 3)
	attribution.add_theme_font_size_override("font_size", 12)
	# Across the window's bottom, wrapped at its width (many providers, or the tiles' trouble, run past one line), the
	# lines growing up from the bottom edge and kept at it as they come and go
	attribution.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_WIDE)
	attribution.offset_left = 10.0
	attribution.offset_right = -10.0
	attribution.offset_bottom = -8.0
	attribution.offset_top = -8.0
	attribution.grow_vertical = Control.GROW_DIRECTION_BEGIN
	attribution.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	attribution.vertical_alignment = VERTICAL_ALIGNMENT_BOTTOM
	layer.add_child(attribution)
	google_mark = TextureRect.new()
	google_mark.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	google_mark.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT
	google_mark.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_LEFT)
	google_mark.visible = false
	google_mark.mouse_filter = Control.MOUSE_FILTER_IGNORE
	google_mark.accessibility_name = "Google Maps"
	layer.add_child(google_mark)
	hud = Control.new()
	hud.set_script(load("res://hud.gd"))
	hud.map = map
	hud.camera = camera
	layer.add_child(hud)
	add_child(layer)
	show_text(ui.app("text"))
	hud.show_fps = ui.app("fps")
	hud.readouts_shown = ui.app("readouts")
	for part in hud.horizon_parts:
		hud.horizon_parts[part] = ui.app("horizon_" + part)
	# The headset, if OpenXR started (project setting xr/openxr/enabled, on for Android: the Quest; a PC's by
	# start_over()'s words alone)
	var openxr := XRServer.find_interface("OpenXR")
	if openxr != null and openxr.is_initialized():
		xr = Node.new()
		xr.set_script(load("res://xr.gd"))
		add_child(xr)
		xr.start(self)
	else:
		resolution = Resolution.new()
		resolution.start(self)
		add_child(resolution)
	gamepad = Node.new()
	gamepad.set_script(load("res://gamepad.gd"))
	easy = Node.new()
	easy.set_script(load("res://easy.gd"))
	easy.start(self)
	add_child(gamepad)
	gamepad.start(self)
	add_child(easy)
	menu = Menu.new()
	(xr.panel_view if xr != null else self).add_child(menu)
	menu.start(self)
	notice = Notice.new()
	add_child(notice)
	notice.start(self)
	ui.menu_wanted.connect(menu_from_panel)
	if opens and not follows():
		menu.go_home()
	apply_link()
	hear()
	# A test flight's --text: the text shown this run, the choice left as it was
	if Args.user().has("--text"):
		show_text(true)
	# A test flight's --ui (and --ui-tab=<n or name>): the settings panel open from the start
	for argument in Args.user():
		if argument == "--ui":
			ui.set_open(true)
		elif argument.begins_with("--ui-tab="):
			var tab := argument.trim_prefix("--ui-tab=")
			for k in range(ui.tab_buttons.size()):
				if str(k) == tab or ui.tab_buttons[k].text == tab:
					ui.tab_buttons[k].button_pressed = true
		elif argument.begins_with("--test="):
			# --test=<script>: a test of the app (tests/*.gd), a node added here that drives it and quits
			# (one that doesn't load, a parse error, says so and ends the run: with a node of no script the app flew on
			# to the runner's time limit, 420 s for "NO VERDICT ()", 18 December 2026)
			# (a script with a parse error still loads, as one that can't be made: xr_turn.gd's first run, 19 December
			# 2026, flew on to its watchdog)
			var script: Script = load(argument.trim_prefix("--test="))
			if script == null or not script.can_instantiate():
				print("TEST FAIL: %s didn't load (a parse error? --check-only --script shows it)" % argument.trim_prefix("--test="))
				get_tree().quit(1)
				return
			var test := Node.new()
			test.set_script(script)
			add_child(test)
		elif argument.begins_with("--set="):
			# --set=<group>.<id>=<JSON>: a change made as the panel makes it (with --profile=<path>, saved there)
			var parts := argument.trim_prefix("--set=").split("=", true, 1)
			var key := parts[0].split(".")
			ui.change(key[0], key[1], JSON.parse_string(parts[1]))
			print("set %s: %s" % [parts[0], ui.message.text if ui.message.text != "" else "taken"])


## The top left's text shown or hidden (the panel's Engine Stats, F1: the map, the controller, the engine's numbers;
## the readouts at the bottom right are the panel's Readouts)
func show_text(shown: bool) -> void:
	# (with the readouts: the panel's Readouts off hides them all, the user's, 7 December 2026)
	text_shown = shown and bool(ui.app("readouts"))
	readout.visible = text_shown and not camera.plain


## One of Godot's own settings changed in the panel (or another map flown, for those kept by map: the HUD's)
func app_changed(id: String, value: Variant) -> void:
	# (the first map's, attached before the HUD is made: _ready() reads them once it is)
	if (hud == null and id in ["readouts", "fps", "horizon_line", "horizon_dots", "horizon_rings"]) or (readout == null and id == "text"):
		return
	match id:
		"text":
			show_text(value)
		"readouts":
			hud.readouts_shown = value
			if readout != null:
				show_text(ui.app("text"))
		"horizon_line", "horizon_dots", "horizon_rings":
			hud.horizon_parts[id.trim_prefix("horizon_")] = value
		"clip_start":
			if map != null and map.has_method("set_clip_start"):
				map.set_clip_start(float(value))
		"detail":
			if map != null and map.has_method("set_detail"):
				map.set_detail(float(value) / 100.0)
		"view_reach":
			if map != null and map.has_method("set_view_reach"):
				map.set_view_reach(bool(value))
		"piece_px":
			if map != null and map.has_method("set_piece_px"):
				map.set_piece_px(float(value))
		"far_arches":
			if map != null and map.has_method("set_far_arches"):
				map.set_far_arches(bool(value))
		"ease_dives":
			if map != null and map.has_method("set_ease_dives"):
				map.set_ease_dives(bool(value))
		"smooth_edges":
			if map != null and map.has_method("set_smooth_edges"):
				map.set_smooth_edges(str(value))
		"fps":
			hud.show_fps = value
		"fog":
			show_fog()
		"cavity", "cavity_ridge", "cavity_valley", "outlines":
			show_lines()
			if map != null:
				fit_lines(map)
				reload.again = own_lines(map_path) != map.get_meta("own_lines", 0)
		"send_state", "spectator", "spectator_view", "spectator_fps", "spectator_fullscreen", "spectator_screen":
			apply_link()
		"wind", "wind_volume", "drone_sound", "drone_volume":
			hear()
		"quest_foveation":
			if xr != null:
				xr.foveate()
		"quest_antialiasing":
			if xr != null:
				xr.antialias()


## The panel's Cavity and Outlines: Blender's Solid view's lines, put on the view's picture once everything in it is
## drawn (lines.gd). Both off, there's nothing on the view's compositor, and the renderer makes no picture of the normals.
## The headset's renderer has no such picture: there the materials draw them (own_lines()), told how strong here.
func show_lines() -> void:
	var cavity := lines_on("cavity", map)
	var outlines := lines_on("outlines", map)
	# (a pixel's reach: some 0.08 degrees across in the headset, about what a line has on the Mac's screen)
	RenderingServer.global_shader_parameter_set("er_edge_lines", Vector4(float(ui.app("cavity_ridge")) if cavity else 0.0,
		float(ui.app("cavity_valley")) if cavity else 0.0, 1.0 if outlines else 0.0, 1.0))
	if not picture_lines() or (not cavity and not outlines):
		# (another's is left alone: tests/eye_pictures.gd's)
		if lines != null:
			lines = null
			camera.compositor = null
		return
	if lines == null:
		lines = Lines.new()
		lines.fog = fog_set
		camera.compositor = Compositor.new()
		camera.compositor.compositor_effects = [lines]
	lines.ridge = float(ui.app("cavity_ridge")) if cavity else 0.0
	lines.valley = float(ui.app("cavity_valley")) if cavity else 0.0
	lines.outline = outlines
	# (as Blender's, whose lines are a point wide: two pixels on a Retina display)
	lines.reach = maxi(1, roundi(DisplayServer.screen_get_scale(get_window().current_screen)))


## A map's node told of the lines, where it has something of its own to do for them
func fit_lines(node: Node3D) -> void:
	# A scene map's own outlines (its objects' back faces drawn wider, black), which stand aside for Blender's, not for
	# those of its materials' (own_lines()): they've only an outline's inner half
	if node.has_method("set_own_outlines"):
		node.set_own_outlines(not (picture_lines() and lines_on("outlines", node)))
	# A solid fractal's pixels, which way they face and how far off they are (march_lined.gdshaderinc)
	if node.has_method("set_lined"):
		node.set_lined(picture_lines() and (lines_on("cavity", node) or lines_on("outlines", node)))


## Whether the lines can be drawn from the view's whole picture (lines.gd): by the screen's renderer, which has one of
## the normals and depths. (Headless Godot says it's that one too, with no device to draw on: lines_on().)
func picture_lines() -> bool:
	return xr == null and RenderingServer.get_current_rendering_method() == "forward_plus"


## Which of the lines the map at path is to be made with, drawn by its things' own materials (the engine's edges.rs): in
## the headset, whose renderer has no picture to draw them from, and where the map's kind has such materials. 0: none
## (its meshes and materials are then as if there were no lines, and cost nothing more), 1: the cavity, 2: the outlines
## too.
func own_lines(path: String) -> int:
	if RenderingServer.get_current_rendering_method() != "mobile" \
			or not kind_of(path) in ["ErSurfaceMap", "ErSphere", "ErRooms", "ErScene"]:
		return 0
	return 2 if lines_on("outlines", null) else 1 if lines_on("cavity", null) else 0


## Whether the panel's Cavity or Outlines is drawn over a map's node (the one flown, or a new one of its file made ready:
## reload.gd): not over the Earth, whose tiles have no edges to draw (the add-on's Earth has neither in Blender), nor on
## a map with nothing that takes a line (the Cantor cubes: ErCopies.has_lines()), where they'd cost a frame all the
## same: every pixel's normal and depth drawn first and then looked at
func lines_on(id: String, node: Node3D) -> bool:
	return RenderingServer.get_rendering_device() != null and bool(ui.app(id)) \
		and not map_path.ends_with(".earth.json") \
		and not (node != null and node.has_method("has_lines") and not node.has_lines())


## The flight's sound as the panel has it now (sound.gd): made if any of it is on (it goes by itself once it's all off).
## A test flies with the pilot's settings, hidden, and plays them nothing (its --sound: it does)
func hear() -> void:
	if sound != null:
		sound.choose()
		return
	if not (ui.app("wind") or ui.app("drone_sound") != "") or (testing and not "--sound" in Args.user()):
		return
	sound = Node.new()
	sound.set_script(load("res://sound.gd"))
	add_child(sound)
	sound.start(self)


## A new map held (hidden over black, not flown: LOAD_HOLD_MOST), or let go
func hold_load(on: bool) -> void:
	if hold_environment == null:
		hold_environment = Environment.new()
		hold_environment.background_mode = Environment.BG_COLOR
		hold_environment.background_color = Color.BLACK
	load_hold = 0.0 if on else -1.0
	draw_unseen(false)
	map.visible = not on
	if world_environment != null:
		world_environment.environment = hold_environment if on else environment


## A map picked by the player: flown, or one of Google's without their key: the page that asks for it, which goes back
## there after (earth_key.gd's)
func choose_map(path: String, back := "worlds") -> void:
	if earth_key.locked(path):
		earth_key.open(back, "", path)
	else:
		load_map(path)


## The held map drawn as it will be seen, but black, or as it is again: in a fog of no reach and no light (BLACK_FOG),
## which every material of a map's has all of itself in, and the lines (lines.gd), before a sky of no light. So each
## shader, piece and pixel of it costs what it will, seen the way it will be (held_frame()'s stand()).
func draw_unseen(on: bool) -> void:
	if on == (unseen >= 0.0):
		return
	unseen = 0.0 if on else -1.0
	steady = 0
	environment.background_energy_multiplier = 0.0 if on else 1.0
	for name in BLACK_FOG:
		set_fog(name, fog_own.get(name, BLACK_FOG[name]))
	if on:
		map.visible = true
		world_environment.environment = environment


## Whether a new map is drawn unseen first. (Not in a PC's headset, which has a graphics card, and no system that sizes
## its view; but a solid fractal's picture is sized there too)
func seen_late() -> bool:
	if unseen_always:
		return true
	# (asked of OpenXR: the app's first map is loaded before there's an xr)
	var openxr := XRServer.find_interface("OpenXR")
	if openxr == null or not openxr.is_initialized() or "--seen-at-once" in Args.user():
		return false
	return map.has_method("settling") or not (xr != null and xr.pc)


## A frame of the map drawn unseen, the frame before it so long (ms): whether it's to be seen now
func unseen_done(delta: float, took: float) -> bool:
	steady = steady + 1 if took <= STEADY_LATE else 0
	# (some frames, in which its shaders are made too: none of the time it may take to come in time)
	if map.has_method("settling") and map.settling() and load_hold < LOAD_HOLD_MOST:
		return false
	unseen += delta
	return steady >= STEADY_FRAMES or unseen >= STEADY_MOST


## The map at path flown from its start, in place of the one before
func load_map(path: String) -> void:
	# (a new flight: the controllers' switches off, bindings.gd and gamepad.gd)
	loads += 1
	reload.drop()
	# The same map again (the panel's Back to Start) on a node that can start over as it is (the Earth: a new node
	# loads every tile again; it stays in the run's session of Google's all the same, the earth crate's loader keeps
	# the root, so cycling maps back onto the Earth asks for no new one)
	if map != null and path == map_path and map.has_method("restart") and map.restart():
		pass
	else:
		if map != null:
			map.queue_free()
		if path != map_path:
			map_before = map_path
		map_path = path
		reload.stamp = reload.stamp_of(path)
		map = make_map(path)
		# (and one held before it let go, if this one isn't held: nor is one there's nothing of to wait for)
		var waited_for: bool = map.has_method("first_surface_in") or (map.has_method("settling") and seen_late())
		hold_load(waited_for and map.problem() == "")
	# (picked while the flight's paused, it's still made ready and drawn: it ticks through a pause till it's flown,
	# _process())
	map.process_mode = Node.PROCESS_MODE_ALWAYS
	camera.aimed = false
	camera.basis = Basis()
	since_load = 0.0
	pictured = false
	show_map()
	fit_map(map)
	# (over the view it's notice.gd that says so; the panel, where it may have been picked, covers that)
	if map.problem() != "":
		ui.message.text = "%s can't be opened: %s" % [path.get_file(), Notice.reason(map.problem(), path)]
	start_flight_log()


## The class of the map at path, by its file's name
func kind_of(path: String) -> String:
	return "ErScene" if path.ends_with(".scene.json") else "ErEarth" if path.ends_with(".earth.json") else "ErMandelbrot" if path.ends_with(".mandelbrot.json") else "ErSphere" if path.ends_with(".sphere.json") else "ErMarch" if path.ends_with(".march.json") else "ErRooms" if path.ends_with(".rooms.json") else "ErCopies" if path.ends_with(".copies.json") or path.ends_with(".fractal.json") else "ErSurfaceMap"


## The node of the map at path, its file read (beside: the map flown, where it's that one's file read again: reload.gd's)
func make_map(path: String, beside: Node3D = null) -> Node3D:
	# (a test's --frames-grid=<n>: the frames' chunks a side, set before the map makes its slots)
	for argument in Args.user():
		if argument.begins_with("--frames-grid="):
			ClassDB.class_call_static("ErSurfaceMap", "set_frames_grid", int(argument.trim_prefix("--frames-grid=")))
	var own := own_lines(path)
	ClassDB.class_call_static("ErSurfaceMap", "set_own_lines", own)
	var node: Node3D = ClassDB.instantiate(kind_of(path))
	node.set_meta("own_lines", own)
	node.map_path = path
	if beside != null and node.has_method("made_beside"):
		node.made_beside(beside)
	add_child(node)
	return node


## The scene as the map flown has it: its sky, its light and its fog, and the camera, the HUD, the link and the panel
## told of it (dressed: its settings are set already, reload.gd's)
func show_map(dressed := false) -> void:
	# The scene's sky as Blender's Solid mode draws it (sky.gdshader), else its background or a plain one
	var sky: Dictionary = map.sky() if map.has_method("sky") else {}
	if earth_sky != null:
		earth_sky.queue_free()
		earth_sky = null
	if sky.is_empty():
		# (the map before's sky let go: kept, each frame went on setting a material nothing draws)
		sky_material = null
		environment.background_mode = Environment.BG_COLOR
		environment.background_color = map.background() if map.has_method("background") else SKY
	else:
		var material := ShaderMaterial.new()
		# (the Earth's sky is its air's, up into space: earth_sky.gdshader, from the air's own uniforms)
		# (and round a shape the Earth's wrapped onto, the shape's: shape_sky.gdshader)
		material.shader = load("res://shape_sky.gdshader" if sky.has("shape") else "res://earth_sky.gdshader" if sky.has("earth") else "res://sky.gdshader")
		if sky.has("shape"):
			map.dress_sky(material)
		var color: Color = sky["color"]
		material.set_shader_parameter("fog_color", Vector3(color.r, color.g, color.b))
		if sky.has("sun_direction"):
			var sun: Color = sky["sun_color"]
			material.set_shader_parameter("sun_direction", sky["sun_direction"])
			material.set_shader_parameter("sun_color", Vector3(sun.r, sun.g, sun.b))
			for name in ["whole", "starts", "brightness", "glow_strength", "glow_width"]:
				material.set_shader_parameter(name, sky[name])
		if sky.has("earth"):
			# The Earth's sky on a quad over the whole view at the far plane (earth_sky.gdshader says why: each of a
			# headset's eyes its own), the air's uniforms as they are each frame; nothing of the Earth is lit by a sky
			sky_material = material
			sky_pixel_angle = 0.0
			material.set_shader_parameter("one_eye", 1.0 if "--sky-one-eye" in Args.user() else 0.0)
			material.set_shader_parameter("from_view", 1.0 if "--sky-from-view" in Args.user() else 0.0)
			material.set_shader_parameter("from_screen", 1.0 if "--sky-from-screen" in Args.user() else 0.0)
			earth_sky = MeshInstance3D.new()
			var quad := QuadMesh.new()
			quad.size = Vector2(2.0, 2.0)
			earth_sky.mesh = quad
			earth_sky.material_override = material
			# (never culled: its vertices are put on the view by the shader, wherever the node is, and on the Earth a
			# drone the size of a continent has its clip start tens of kilometers out)
			earth_sky.custom_aabb = AABB(Vector3.ONE * -1.0e15, Vector3.ONE * 2.0e15)
			earth_sky.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
			camera.add_child(earth_sky)
			environment.background_mode = Environment.BG_COLOR
			environment.background_color = Color.BLACK
		else:
			sky_material = null
			# (the same sky kept, as a map loaded again in place has it: Godot works a new one's light on the materials out
			# in one frame, several times a frame's own length)
			if sky != sky_shown:
				var whole_sky := Sky.new()
				whole_sky.sky_material = material
				environment.sky = whole_sky
				sky_shown = sky
			environment.background_mode = Environment.BG_SKY
	# The sun that lights the materials (look.gdshaderinc): the sky's, none on a map without one; how much, the scene's
	var lighting: Color = sky.get("sun_color", Color.WHITE)
	set_fog("er_sun_direction", sky.get("sun_direction", Vector3.ZERO))
	set_fog("er_sun_color", Vector3(lighting.r, lighting.g, lighting.b))
	RenderingServer.global_shader_parameter_set("er_sun_light", sky.get("sun_light", 0.5))
	map_fog = sky.has("fog_extinction")
	if map_fog:
		# The fog's global uniforms (fog.gdshaderinc's, which every material's fog reads), the sky's
		# sun in them too: the fog builds up to the sky's own light, its glow toward the sun
		var color: Color = sky["color"]
		var sun: Color = sky.get("sun_color", Color.WHITE)
		var globals := {
			"er_fog_color": Vector3(color.r, color.g, color.b), "er_fog_extinction": sky["fog_extinction"],
			"er_fog_airlight": sky["fog_airlight"], "er_sun_direction": sky.get("sun_direction", Vector3.ZERO),
			"er_sun_color": Vector3(sun.r, sun.g, sun.b), "er_sun_whole": sky.get("whole", 1.0),
			"er_sun_starts": sky.get("starts", 1.0), "er_sun_brightness": sky.get("brightness", 0.0),
			"er_glow_strength": sky.get("glow_strength", Vector3.ZERO), "er_glow_width": sky.get("glow_width", Vector3.ONE),
		}
		for name in globals:
			set_fog(name, globals[name])
	show_fog()
	show_lines()
	camera.map = map
	if link != null:
		link.loaded = map_path.get_file()
	if hud != null:
		hud.map = map
	ui.attach(map, ui.name_of(map_path), map_path, dressed)


## Godot's own settings on a map's node, as the panel has them
func fit_map(node: Node3D) -> void:
	fit_lines(node)
	# Godot's own clip start on every map (the panel's Clip Start, drone lengths), in place of the scene's
	if node.has_method("set_clip_start"):
		node.set_clip_start(float(ui.app("clip_start")))
	# And the panel's Detail: how much of a map's finest geometry is drawn
	if node.has_method("set_detail"):
		var detail := float(ui.app("detail"))
		# (a test's --detail=<percent> in place of the panel's)
		for argument in Args.user():
			if argument.begins_with("--detail="):
				detail = float(argument.trim_prefix("--detail="))
		node.set_detail(detail / 100.0)
	# And its View Reach: a surface map's frames built out ahead of the drone too (a test's --view-reach, or
	# --view-reach=off, the headset's own, in place of the panel's)
	if node.has_method("set_view_reach"):
		var args := Args.user()
		node.set_view_reach("--view-reach" in args or bool(ui.app("view_reach")) and "--view-reach=off" not in args)
	# And its frames' Piece Size: a piece drawn while it's that many pixels of a headset's eye or more, each level out
	# to where its pieces are that size (A1 step 4, one rule for every level: in place of Detail's share of the map's
	# reach, Whole Frame Levels and Most Pieces)
	if node.has_method("set_piece_px"):
		node.set_piece_px(float(ui.app("piece_px")))
	# And the most of their pieces drawn: the device's ceiling, no longer a setting (the headset's was Most Pieces 24 at
	# Detail 70%, some 11,800; the screen's none at 100%, some 17,000 to 25,000 drawn), a test's --pieces-most=<thousands>
	# in its place
	if node.has_method("set_pieces_most"):
		# (the panel's own word for the device: at the first map's load the headset's xr isn't made yet, and the headset
		# drew to the screen's ceiling, 32,700 pieces on the smooth knot, 16 December 2026)
		# (a PC's headset is drawn by the computer: the screen's)
		var standalone: bool = ui.headset and not ui.pc
		var most := PIECES_MOST_HEADSET if standalone else PIECES_MOST_SCREEN
		# (and in the headset each level no further out than Detail 70% built it: its builder can't keep up with more
		# on a smooth map yet)
		# (a test's --reach-most=<cells> in its place: the headset's frames flown on the Mac)
		var reach_most := REACH_MOST_HEADSET if standalone else 0.0
		# (and with View Reach on, a ceiling of its own for what's built ahead: a test's --pieces-ahead=<thousands>)
		var pieces_ahead := PIECES_AHEAD_HEADSET if standalone else PIECES_AHEAD_SCREEN
		for argument in Args.user():
			if argument.begins_with("--pieces-most="):
				most = float(argument.trim_prefix("--pieces-most="))
			elif argument.begins_with("--reach-most="):
				reach_most = float(argument.trim_prefix("--reach-most="))
			elif argument.begins_with("--pieces-ahead="):
				pieces_ahead = float(argument.trim_prefix("--pieces-ahead="))
		if node.has_method("set_frames_reach_most"):
			node.set_frames_reach_most(reach_most)
		node.set_pieces_most(most)
		if node.has_method("set_pieces_ahead"):
			node.set_pieces_ahead(pieces_ahead)
	# And their Plainer Far Frames (a test's --frames-lod=<pixels> in its place: the error a coarser solid may show)
	if node.has_method("set_far_arches"):
		node.set_far_arches(bool(ui.app("far_arches")))
	# And Ease Fast Dives (a test's --pace=<ms> in its place, ErSurfaceMap.set_ease_dives())
	if node.has_method("set_ease_dives"):
		node.set_ease_dives(bool(ui.app("ease_dives")))
	# And Smooth Edges: a solid fractal's
	if node.has_method("set_smooth_edges"):
		node.set_smooth_edges(str(ui.app("smooth_edges")))
	if node.has_method("set_frames_lod"):
		for argument in Args.user():
			if argument.begins_with("--frames-lod="):
				node.set_frames_lod(float(argument.trim_prefix("--frames-lod=")))
	# And their faces turned away from the eye drawn too (a test's --frames-both: a before and after in one build)
	if node.has_method("set_frames_both") and "--frames-both" in Args.user():
		node.set_frames_both(true)


## A new flight's log (see flight_log) made ready: the file itself is made when the pilot first touches a control
## (begin_flight_log()), so an app left idle (a test's plain restart of it, the headset on a table) logs no flight and
## pushes none out. (Not when the drone first moves: auto scale sizes it at once on its own.) Each flight's own first
## touch: a map only looked at logs none either. (Once a control had been touched every map shown after it had a log, and
## stepping through as many as are kept with N let go of all the pilot's flights.)
func start_flight_log() -> void:
	# (the last flight's held second written as it is, its late readings or not)
	write_held(true)
	write_sticks()
	gpu_late = []
	flight_log = null
	if camera != null:
		camera.untouched()
	flight_wanted = Args.user().has("--flight-log") or (not testing and spectating == null and camera != null and not camera.spectator)
	flight_wanted = flight_wanted and map != null and map.has_method("flight_state")
	flight_flown = 0.0
	flight_state_at = -1.0
	flight_sticks_at = -1.0
	flight_states = 0
	flight_second = 0.0
	flight_frames = 0
	flight_worst = 0.0
	# (and the second's other sums: a new map's first second had the old one's partial second in them)
	flight_worst_cost = {}
	flight_prims = 0
	flight_draws = 0
	flight_sums = [0.0, 0.0, 0.0]
	flight_most = [0.0, 0.0, 0.0, 0.0]


## The flight's file made, the oldest let go (let_go_flights()). None is let go before the new one's there, and where it
## can't be made (a folder that can't be written in) this flight has none: it was tried again every frame, an old one
## let go each time
func begin_flight_log() -> void:
	DirAccess.make_dir_recursive_absolute(flights)
	var kept: Array = Array(DirAccess.get_files_at(flights)).filter(func(f): return f.ends_with(".jsonl"))
	# (named by the second it began in, or the next that's free: one begun again within a second took the name of the
	# flight before it, and that was gone, till 28 December 2026)
	var at := Time.get_unix_time_from_datetime_string(Time.get_datetime_string_from_system())
	var path := ""
	while path == "" or FileAccess.file_exists(path):
		flight_header = Time.get_datetime_string_from_unix_time(at).replace("-", "").replace(":", "").replace("T", "-")
		path = flights.path_join("%s_%s.jsonl" % [flight_header, map_path.get_file().get_basename()])
		at += 1
	flight_log = FileAccess.open(path, FileAccess.WRITE)
	if flight_log == null:
		flight_wanted = false
		push_warning("this flight isn't logged: %s (%s)" % [path, error_string(FileAccess.get_open_error())])
		return
	kept.sort()
	flights_before = kept.map(func(f: String) -> Array: return [f, FileAccess.get_size(flights.path_join(f))])
	flights_size = flights_before.reduce(func(sum: int, f: Array) -> int: return sum + f[1], 0)
	let_go_flights()
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)


## The oldest flights let go past FLIGHTS_KEPT or flights_room, as a flight begins and each second as its log grows. (Not
## for a test's own log, --flight-log's, which its runner takes away again: each one made let go of the pilot's oldest
## flight, pulled or not, the review of 18 December 2026.)
func let_go_flights() -> void:
	if Args.user().has("--flight-log"):
		return
	while not flights_before.is_empty() and (flights_before.size() >= FLIGHTS_KEPT or flights_size + flight_log.get_position() > flights_room):
		var oldest: Array = flights_before.pop_front()
		flights_size -= oldest[1]
		DirAccess.remove_absolute(flights.path_join(oldest[0]))


## The frame written to the flight's log: its state every FLIGHT_STATE s and its sticks every frame (less often in a big
## one: flight_full), its numbers every second
func log_flight(delta: float) -> void:
	# (the header with the first frame: the headset's side is up by then, and says its display's rate)
	if flight_header != "":
		var settings := {}
		for id in ["detail", "piece_px", "far_arches", "view_reach", "auto_resolution", "smooth_edges", "quest_foveation", "quest_antialiasing", "fog", "wind", "drone_sound"]:
			settings[id] = ui.app(id)
		flight_log.store_string(JSON.stringify({"h": {"game": Menu.version(), "map": map_path.get_file(), "when": flight_header, "headset": xr != null,
			"device": OS.get_model_name(), "app": settings,
			"refresh": xr.refresh if xr != null else DisplayServer.screen_get_refresh_rate()}}) + "\n")
		flight_header = ""
	flight_flown += delta
	flight_frames += 1
	# The second's longest frame, with where its time went: the map's own tick by its parts (a surface map's
	# tick_cost(): the tick that ran in the frame just drawn), all the frame's work before drawing (Godot's process
	# time), and the drawing (the renderer's CPU time and the GPU's, measured for the log)
	# (the most triangles and draw calls of the second's frames)
	var view_rid := get_viewport().get_viewport_rid()
	flight_sums[0] += RenderingServer.viewport_get_measured_render_time_cpu(view_rid) + RenderingServer.get_frame_setup_time_cpu()
	var gpu := RenderingServer.viewport_get_measured_render_time_gpu(view_rid)
	flight_sums[1] += gpu
	for late in gpu_late:
		late[0].append(snappedf(gpu, 0.01))
		late[1] -= 1
	gpu_late = gpu_late.filter(func(late: Array) -> bool: return late[1] > 0)
	write_held(false)
	if map.has_method("tick_ms"):
		flight_sums[2] += map.tick_ms()
	else:
		flight_sums[2] = NAN
	flight_prims = maxi(flight_prims, RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_PRIMITIVES_IN_FRAME))
	flight_draws = maxi(flight_draws, RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_DRAW_CALLS_IN_FRAME))
	# (the frame just over by its own count, frame_begin()'s; Godot's where it wasn't drawn)
	var took := frame_took / 1000.0 if frame_took > 0.0 else delta
	if frame_took > 0.0:
		flight_most[0] = maxf(flight_most[0], frame_scripts)
		flight_most[1] = maxf(flight_most[1], frame_between)
		flight_most[2] = maxf(flight_most[2], frame_draw)
		flight_most[3] = maxf(flight_most[3], frame_wait)
	if took > flight_worst:
		flight_worst = took
		var view := get_viewport().get_viewport_rid()
		# (the frame that took it is the one before this: its scripts' time, and its tick's cost if they were long;
		# when it was, to the millisecond, to find it in the headset's own log)
		flight_worst_cost = {"scripts_ms": frame_scripts, "between_ms": frame_between, "draw_ms": frame_draw,
			"wait_ms": frame_wait, "paced_ms": null if is_nan(frame_paced) else frame_paced,
			"at": Time.get_unix_time_from_system() - frame_wait / 1000.0,
			# (of the renderer's turn: the headset's frame begun and the scene's update, that frame's; with the
			# viewport's own time, as the renderer measured it some frames back)
			"setup_ms": RenderingServer.get_frame_setup_time_cpu(),
			"render_ms": RenderingServer.viewport_get_measured_render_time_cpu(view) + RenderingServer.get_frame_setup_time_cpu(),
			"gpu_ms": RenderingServer.viewport_get_measured_render_time_gpu(view),
			# (what that frame drew, to hold the GPU's time against: by the triangles it's steady, tests/xr_yoyo.gd's
			# rounds each at a place of their own, a held view's 7.9 ms for 45 s, 19 December 2026)
			"prims": RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_PRIMITIVES_IN_FRAME),
			"draws": RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_DRAW_CALLS_IN_FRAME)}
		if not frame_tick.is_empty():
			var parts := {}
			for part in frame_tick:
				if frame_tick[part] is float and frame_tick[part] >= 1.0:
					parts[part] = snappedf(frame_tick[part], 0.1)
			flight_worst_cost["tick"] = parts
		var next := []
		flight_worst_cost["gpu_next"] = next
		gpu_late.append([next, GPU_LATE])
	var thinned := pow(2.0, flight_log.get_position() / flight_full)
	log_sticks(FLIGHT_STICKS * thinned)
	if flight_flown - flight_state_at >= FLIGHT_STATE * thinned:
		flight_state_at = flight_flown
		var state: String = map.logged_state(flight_states % FLIGHT_WHOLE == 0) if map.has_method("logged_state") else map.flight_state()
		flight_states += 1
		flight_log.store_string("{\"t\":%s,\"state\":%s}\n" % [flight_flown, state])
		flight_log.store_string("{\"o\":%s,\"own\":%s}\n" % [flight_flown, own_line()])
		write_sticks()
	if flight_flown - flight_second >= 1.0:
		var process_mb := ErProcess.memory_mb()
		# (a second whose longest frame's late readings aren't in yet is held for them, write_held())
		write_held(true)
		flight_held = {"s": flight_flown, "wall": Time.get_unix_time_from_system(),
			"fps": flight_frames / (flight_flown - flight_second), "worst_ms": 1000.0 * flight_worst,
			# (the headset's display's rate this second: it has gone from 72 to 90 Hz by itself on a table)
			"hz": xr.refresh if xr != null else DisplayServer.screen_get_refresh_rate(),
			"prims_most": flight_prims, "draws_most": flight_draws,
			# (the view's pixels, and the share of them across and down its picture is drawn in)
			"pixels": [get_viewport().get_visible_rect().size.x, get_viewport().get_visible_rect().size.y],
			"resolution": resolution.share if resolution != null else null,
			# (what the app holds: memory, nodes, objects and the renderer's video memory, for what grows over a long
			# flight; nothing tested ran past 2 minutes nor kept these till 14 December 2026)
			"mem_mb": Performance.get_monitor(Performance.MEMORY_STATIC) / 1048576.0,
			# (and the whole process's, the engine's heap with it, which Godot's count never sees: null where it
			# can't be read)
			"process_mb": process_mb if process_mb >= 0.0 else null,
			"nodes": int(Performance.get_monitor(Performance.OBJECT_NODE_COUNT)),
			"objects": int(Performance.get_monitor(Performance.OBJECT_COUNT)),
			"video_mb": Performance.get_monitor(Performance.RENDER_VIDEO_MEM_USED) / 1048576.0,
			# (the pipelines the renderer has compiled so far: as a mesh or a surface came, ahead of their drawing;
			# at a draw, which holds the frame for it; and each one's special version, behind the frames)
			"pipelines": [RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_MESH),
				RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_SURFACE),
				RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_DRAW),
				RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_SPECIALIZATION)],
			"worst": flight_worst_cost,
			"most": {"scripts_ms": flight_most[0], "between_ms": flight_most[1], "draw_ms": flight_most[2], "wait_ms": flight_most[3]},
			# (no tick time where the map tells none: null, not 0 as if free)
			"means": {"render_ms": flight_sums[0] / maxi(flight_frames, 1), "gpu_ms": flight_sums[1] / maxi(flight_frames, 1),
				"tick_ms": null if is_nan(flight_sums[2]) else flight_sums[2] / maxi(flight_frames, 1)},
			"stats": String(map.stats()) if map.has_method("stats") else ""}
		write_held(false)
		let_go_flights()
		flight_second = flight_flown
		flight_frames = 0
		flight_worst = 0.0
		flight_worst_cost = {}
		flight_prims = 0
		flight_draws = 0
		flight_sums = [0.0, 0.0, 0.0]
		flight_most = [0.0, 0.0, 0.0, 0.0]


## This frame's sticks kept for the flight's log, if the last were taken so long ago (apart, s): those the state of this
## frame was flown by (the controllers and the flight have had their turn by now: process_priority). None of a flight
## followed: nobody here flies it
func log_sticks(apart: float) -> void:
	if camera.spectator or flight_flown - flight_sticks_at < apart:
		return
	var sticks: Array = helm.sticks()
	if sticks.size() != 4:
		return
	var with := String(ui.app("fly_with"))
	if with != flight_sticks_with:
		write_sticks()
		flight_sticks_with = with
	if flight_sticks.is_empty():
		flight_sticks_from = flight_flown
	flight_sticks_at = flight_flown
	flight_sticks.append(roundi(1000.0 * (flight_flown - flight_sticks_from)))
	for at: float in sticks:
		flight_sticks.append(roundi(1000.0 * at))


## The sticks kept (log_sticks()) written to the flight's log
func write_sticks() -> void:
	if flight_log != null and not flight_sticks.is_empty():
		flight_log.store_string("{\"k\":%s,\"with\":\"%s\",\"sticks\":%s}\n" % [flight_sticks_from, flight_sticks_with, JSON.stringify(flight_sticks)])
	flight_sticks.clear()


## The second held (flight_held) written to the flight's log once its longest frame's late GPU readings are in, or
## now with all: the next second's line is due, or the log is let go
func write_held(all: bool) -> void:
	if flight_held.is_empty() or flight_log == null:
		flight_held = {}
		return
	if not all and flight_held["worst"].get("gpu_next", []).size() < GPU_LATE:
		return
	flight_log.store_string(JSON.stringify(flight_held) + "\n")
	flight_log.flush()
	flight_held = {}


## The fog shown or hidden (the map's, if it has one, as the panel's Fog has it): each material's own (fog.gdshaderinc's
## er_material_fog()), on the screen as in the headset. A headset's two eyes have no one screen's depth to read, and
## the floor's levels, ordered by the stencil, are drawn after every solid thing: a fog drawn over the screen from its
## depth, as it was on the Mac till 17 December 2026, has neither (tests/fog_match.gd still draws that one, to hold
## the materials' against)
func show_fog() -> void:
	set_fog("er_fog_in_materials", map_fog and ui.app("fog"))


## One of the fog's global uniforms (fog.gdshaderinc's) set, and kept for the lines (lines.gd)
func set_fog(name: String, value: Variant) -> void:
	fog_own[name] = value
	fog_set[name] = BLACK_FOG[name] if unseen >= 0.0 and name in BLACK_FOG else value
	RenderingServer.global_shader_parameter_set(name, fog_set[name])


## The view as the map's picture in the panel's Maps: drawn once without the panel, the HUD, the text, the notice and the
## lesson's words
## (not while the map's held over black as it loads, nor kept if another map was loaded before it was drawn). Read back
## and kept while the frames go on
func take_thumbnail() -> void:
	if taking or keeping or load_hold >= 0.0 or DisplayServer.get_name() == "headless":
		return
	taking = true
	keeping = true
	var of := loads
	var name: String = ui.map_name
	var picture: Image
	if xr != null:
		# The headset's frames go to its display, not to a texture to read: drawn offscreen from the drone's camera
		picture = await xr.picture(THUMBNAIL_SIZE)
		taking = false
		if of != loads:
			picture = null
	else:
		var over := [ui.panel, hud, readout, notice] + ([lesson] if lesson != null else [])
		var shown := over.map(func(part: Node) -> bool: return part.visible)
		for part in over:
			part.visible = false
		await RenderingServer.frame_post_draw
		for k in range(over.size()):
			# (the lesson may have ended meanwhile)
			if is_instance_valid(over[k]):
				over[k].visible = shown[k]
		taking = false
		if of == loads:
			picture = await picture_of(get_viewport())
	if picture != null and not picture.is_empty():
		await ui.keep_thumbnail(picture, name)
	keeping = false


## A view's picture as it was last drawn (right after a frame is), read from the graphics card a few frames later, with
## none of them waiting for it. (Godot's own get_image() has the frame wait till the card has drawn all it was given and
## handed the picture over.)
func picture_of(view: Viewport) -> Image:
	var device := RenderingServer.get_rendering_device()
	var texture := RenderingServer.texture_get_rd_texture(view.get_texture().get_rid()) if device != null else RID()
	var kept: RDTextureFormat = device.texture_get_format(texture) if texture.is_valid() else null
	if kept == null or kept.format != RenderingDevice.DATA_FORMAT_R8G8B8A8_UNORM:
		return view.get_texture().get_image()
	var read := []
	# (the list's own append(), no function of a script's: with the app closed before the picture's in, Godot lets go of
	# what it was to call only after its scripts' language is gone, and a script let go then crashes it)
	if device.texture_get_data_async(texture, 0, Callable.create(read, &"append")) != OK:
		return view.get_texture().get_image()
	while read.is_empty():
		await get_tree().process_frame
	return Image.create_from_data(kept.width, kept.height, false, Image.FORMAT_RGBA8, read[0])


## The panel opened or shut by a controller (gamepad.gd: a gamepad's Panel button, a radio's stick command): in the
## headset where the head looks (xr.gd's), on the screen with the first setting given the focus
func toggle_panel() -> void:
	if xr != null:
		xr.set_panel(not ui.is_open)
		if ui.is_open:
			ui.nav("down")
	else:
		ui.toggle(true)


## Whether something's open over the flight that has the controls: the panel or the menu
func busy() -> bool:
	return ui.is_open or menu.is_open


## What a controller works while one's open: the menu, else the panel (both by the panel's names: nav(), nav_sticks(),
## nav_back(), is_open)
func front() -> CanvasLayer:
	return menu if menu.is_open else ui


## The button of a controller that opens what's over the flight: with the Easy controls the menu (the settings are a
## line of it), for a pilot the panel, as ever. Pressed again it shuts it
func menu_button() -> void:
	if menu.is_open:
		menu.nav_back()
	elif lesson != null and not ui.is_open:
		leave_lesson()
	elif ui.is_open or not easy.on():
		toggle_panel()
	else:
		menu.open()


## The game closed and started over, in a PC's headset or on its screen: which it is, and what draws it, is settled
## before any of these scripts runs. (docs/pc-vr.md has the same words for Steam's launch option)
const VR_START := ["--xr-mode", "on", "--rendering-method", "mobile"]

func start_over(vr: bool) -> void:
	# (Godot's own program needs the project's folder said, an exported game has it in it)
	var words := [] if OS.has_feature("template") else ["--path", ProjectSettings.globalize_path("res://")]
	var asked := Array(Args.user()).filter(func(a: String) -> bool: return a != "--vr")
	if vr:
		words.append_array(VR_START)
		asked.append("--vr")
	OS.set_restart_on_exit(true, PackedStringArray(words + (["--"] + asked if not asked.is_empty() else [])))
	get_tree().quit()


## The first lesson (lesson.gd), from the menu, on a world of its own
func start_lesson() -> void:
	menu.leave()
	# (the menu can be open over one: it ended itself a frame later, and took the new one for its own)
	if lesson != null:
		lesson.finish()
	lesson = Lesson.new()
	add_child(lesson)
	lesson.start(self)


## The lesson left before its end, for the menu
func leave_lesson() -> void:
	lesson.finish()
	menu.open()


## A page of the menu in the panel's place: its list (the panel's Menu button) or the credits
func menu_from_panel(page: String) -> void:
	menu.behind = page
	toggle_panel()


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo and event.keycode == KEY_F1:
		ui.change("app", "text", not bool(ui.app("text")))
	elif event is InputEventKey and event.pressed and not event.echo and event.keycode == KEY_ESCAPE and not busy() and lesson != null:
		leave_lesson()
	elif event is InputEventKey and event.pressed and not event.echo and event.keycode == KEY_ESCAPE and not busy() and menu.alone():
		menu.open("following")
	elif event is InputEventKey and event.pressed and not event.echo and event.keycode == KEY_ESCAPE and not busy() and not camera.spectator:
		# (whatever flies, the free camera too: with the radio or the gamepad gone Esc only hid the mouse, and the menu,
		# where another device is picked, couldn't be come to)
		menu.open()
	elif event is InputEventKey and event.pressed and not event.echo and event.keycode == KEY_ESCAPE and busy() and xr != null:
		# (what's open is in a picture of its own for the headset, where the window's keys don't go)
		menu_button()
	elif event is InputEventKey and event.pressed and not event.echo and event.keycode == KEY_N and not maps.is_empty():
		# (a press a map: held, its repeats went through 30 maps a second)
		load_map(earth_key.next_map(map_path))


## Whether it's a pilot's flight that's flown here, followed (--spectator or the panel's Follow a Pilot): never the
## headset's, nor with --no-link
func follows() -> bool:
	return (bool(ui.app("spectator")) or "--spectator" in Args.user()) and not "--no-link" in Args.user() and xr == null


## The link and the spectator view as the launch arguments and the panel have them now: a pilot that sends its flight
## (--send-state, --send-state=<host> for a machine named outright, or the panel's Send to Spectators), a spectator
## that follows one (--spectator or the panel's Follow a Pilot; --no-link: a spectator given its states by a test or a
## file, tests/follow_check.gd's, which takes none in and keeps its window as it is). Following wins over sending.
## Leaving the spectator view, the map is loaded again: its node has given its flight up for the pilot's (but not when
## another's about to be: leaving, stop_following()'s).
func apply_link(leaving := false) -> void:
	var host := ""
	var drop := 0.0
	var sends: bool = ui.app("send_state")
	var following := follows()
	for argument in Args.user():
		if argument == "--send-state" or argument.begins_with("--send-state="):
			sends = true
			host = argument.trim_prefix("--send-state").trim_prefix("=")
		elif argument.begins_with("--link-drop="):
			drop = float(argument.trim_prefix("--link-drop="))
	sends = sends and not following
	var has := 0 if link == null else 1 if link.pilot else 2
	var wants := 2 if following else 1 if sends else 0
	if has != wants:
		if link != null:
			link.stop()
			link.queue_free()
			link = null
		if spectating != null:
			spectating.stop()
			spectating = null
		camera.link = null
		if wants != 0:
			link = Node.new()
			link.set_script(load("res://link.gd"))
			# (before the camera's frame: a spectator follows the state that came in this frame)
			link.process_priority = -10
			add_child(link)
		if wants == 1:
			link.drop = drop
			link.start_pilot(host)
		elif wants == 2:
			link.start_spectator()
			link.raw = "--link-raw" in Args.user()
			link.loaded = map_path.get_file()
			map_missing = ""
			camera.link = link
			camera.spectator = true
			camera.following = ""
			spectating = Node.new()
			spectating.set_script(load("res://spectator.gd"))
			add_child(spectating)
			spectating.start(self)
			# (the flight flown here is over: the pilot's was logged on into its file till 28 December 2026)
			start_flight_log()
		if has == 2 and not "--spectator" in Args.user():
			camera.spectator = false
			camera.following = ""
			if not leaving:
				load_map(map_path)
	elif spectating != null:
		spectating.settings()


## Follow a Pilot off, for a flight of this app's own on a map that's loaded next: a world or the lesson picked in the
## start menu (menu.gd's leave()). Not when it was asked for as the app was started
func stop_following() -> void:
	if not camera.spectator or "--spectator" in Args.user():
		return
	ui.profile["app"]["spectator"] = false
	apply_link(true)
	ui.save()
	ui.refresh()


## What the map is drawn at now: 1 / the viewer's size (the drone's times its camera's own, the Camera control's).
## render_scale is this as the last frame was drawn, till scale_view()
func map_scale() -> float:
	var drone: float = map.view_scale() if map.has_method("view_scale") else (map.drone_scale() if map.has_method("drone_scale") else 1.0)
	return 1.0 / drone if drone > 0.0 and is_finite(drone) else 1.0


## The map scaled to the drone about the camera (render_scale), and the fog's distance with it: the frame's, set
## after its flight and the map's tick (in the headset by xr.gd's place(), just before the frame is drawn, the view
## ending no further than far_most drawn units)
func scale_view(far_most := INF) -> void:
	render_scale = map_scale()
	map.scale = Vector3.ONE * render_scale
	if lines != null:
		lines.bent = map.drawn_bent() * Vector3(render_scale, 1.0, 1.0) if map.has_method("drawn_bent") else Vector3.ZERO
	if map_fog:
		# (a view ended short of the map's clip end, far_most drawn units, has its fog brought in by as much: the fog
		# always hides where the view ends)
		var end: float = map.clip_end() * render_scale
		var share: float = minf(1.0, far_most / end) if end > 0.0 else 1.0
		fog_drawn = map.fog_distance() * fog_scale * render_scale * share
		set_fog("er_fog_distance", fog_drawn)


## A pilot's own line of each packet (link.gd): the view it asks its spectators for, and in the headset the head's
## turn from the drone's camera (a quaternion), for the views that follow it
func own_line() -> String:
	var own := {"view": pilot_view}
	if xr != null:
		var turn: Quaternion = (camera.global_transform.basis.orthonormalized().inverse()
			* xr.head.global_transform.basis.orthonormalized()).get_rotation_quaternion()
		own["head"] = [turn.x, turn.y, turn.z, turn.w]
	return JSON.stringify(own)


## The new map's hold counted, and let go once its first picture is whole; in the flight's pause too (Held, below), where
## the map picked is shown as its flight will start, since nothing else places it then
func held_frame(delta: float) -> void:
	if map == null or hud == null:
		return
	var held := load_hold >= 0.0
	if held and not (map.has_method("loading") and map.loading()):
		load_hold += delta
		var whole: bool = not map.has_method("first_surface_in") or map.first_surface_in()
		if unseen >= 0.0:
			if unseen_done(delta, frame_took):
				print("then drawn unseen %.2f s (%s)" % [unseen, "in time" if steady >= STEADY_FRAMES else "at the most"])
				hold_load(false)
		elif whole or load_hold >= LOAD_HOLD_MOST:
			print("load held %.2f s (%s)" % [load_hold, "its first surface in" if whole else "at the most"])
			if seen_late():
				draw_unseen(true)
			else:
				hold_load(false)
	# (unseen it's drawn the way it will be seen, and so is its first frame that's seen: the camera, which flies nothing
	# that's held, faced the world's own way till the next)
	if unseen >= 0.0 or (held and load_hold < 0.0) or (get_tree().paused and load_hold < 0.0 and map.process_mode == Node.PROCESS_MODE_ALWAYS):
		camera.stand()
		show_view()
		show_readout()


## The view placed on the map: its scale, clip planes, lens and fog, what its materials are lit by, whose tiles it's of
func show_view() -> void:
	# The view's clip planes and lens, and the fog's distance, as the frame's flight and the map's tick left the drone
	# (this runs after both: process_priority): a surface map's loop or recenter rescales the world in its tick, and set
	# before it, both were a loop's factor off for that frame
	if xr == null:
		scale_view()
	camera.view(render_scale)
	# The camera the materials' MatCap is looked up from (look.gdshaderinc): the one the picture is drawn from, in the
	# headset the drone's (the light turns with the drone, as in Blender, never with the head)
	var looking: Camera3D = camera if xr != null else get_viewport().get_camera_3d()
	if looking != null:
		RenderingServer.global_shader_parameter_set("er_look_view", looking.global_transform.basis.orthonormalized().inverse())
	# A map of Google's tiles says whose they are, always (their terms), text shown or not
	var credit: String = map.attribution() if map.has_method("attribution") else ""
	if google_mark.visible != googles():
		show_mark(googles())
	if credit != attribution.text:
		attribution.text = credit
		# (its height fitted to its lines anew: a control grows to fit what it holds and never shrinks back)
		attribution.offset_top = attribution.offset_bottom
	if sky_material != null:
		# (set only when it changes: a sky material's change has its radiance map made again)
		# (a pixel of the picture's, wider than the view's while it's drawn in fewer: resolution.gd)
		var angle: float = (map.pixel_angle() if map.has_method("pixel_angle") else 0.001) / get_viewport().scaling_3d_scale
		if not is_equal_approx(angle, sky_pixel_angle):
			sky_pixel_angle = angle
			sky_material.set_shader_parameter("pixel_angle", angle)


## Google's logo drawn as many times its size (LOGO_HIGH)
static func google_logo(times: float) -> Texture2D:
	var image := Image.new()
	image.load_svg_from_buffer(FileAccess.get_file_as_bytes(GOOGLE_LOGO), times)
	return ImageTexture.create_from_image(image)


## Whether it's a map of Google's tiles that's flown
func googles() -> bool:
	return map.has_method("of_google") and map.of_google()


## Google's logo at the bottom left, with the tiles' credits beside it at a size to be read; or no logo
func show_mark(shown: bool) -> void:
	# (a screen's points: 2 pixels each on a Mac's)
	var point := DisplayServer.screen_get_scale()
	google_mark.visible = shown
	google_mark.texture = google_logo(point) if shown else null
	var size := google_mark.texture.get_size() if shown else Vector2.ZERO
	google_mark.offset_left = 10.0 * point
	google_mark.offset_right = google_mark.offset_left + size.x
	google_mark.offset_bottom = -5.0 * point
	google_mark.offset_top = google_mark.offset_bottom - size.y
	attribution.add_theme_font_size_override("font_size", roundi(12.0 * (point if shown else 1.0)))
	attribution.offset_left = google_mark.offset_right + 10.0 * point if shown else 10.0


func _process(delta: float) -> void:
	# (Loading a big scene's glTF lets frames go by before _ready has made the map and the text)
	if map == null or hud == null:
		return
	# (a map just loaded has gone on in a pause till here: load_map())
	if load_hold < 0.0 and map.process_mode != Node.PROCESS_MODE_INHERIT:
		map.process_mode = Node.PROCESS_MODE_INHERIT
	if flight_wanted and map.has_method("flight_state"):
		# (nothing logged till the pilot touches a control, fly.gd's handled; a test's --flight-log logs from the start)
		if flight_log == null and (camera.handled or Args.user().has("--flight-log")):
			begin_flight_log()
		if flight_log != null:
			log_flight(delta)
	var sends: bool = link != null and link.pilot
	if (record != null or sends) and map.has_method("flight_state"):
		# (the state's text as the map wrote it: its floats exact)
		var state: String = map.flight_state()
		if sends:
			link.send(state, map_path.get_file(), own_line())
		if record != null:
			recorded += delta
			record.store_string("{\"t\":%s,\"state\":%s}\n" % [recorded, state])
			if recorded - record_flushed >= 1.0:
				record_flushed = recorded
				record.flush()
	# A spectator on another map than its pilot's loads the pilot's, if it has it: whenever it is, one of its own picked
	# meanwhile or not. (Asked for once a map, one that had flown its own never came back to the pilot's)
	if link != null and not link.pilot and link.map_file != "" and link.map_file != map_path.get_file() \
			and link.map_file != map_missing:
		var path: String = "res://maps/".path_join(link.map_file)
		if FileAccess.file_exists(path) and not earth_key.locked(path):
			load_map(path)
			return
		map_missing = link.map_file
		push_warning("link: the pilot's map %s %s" % [link.map_file, "needs a Google key on this machine too" if FileAccess.file_exists(path) else "isn't among this machine's"])
	# Google doesn't give its tiles to this key: another map, and why
	if googles() and map.refused() in EarthKey.NO_USE:
		earth_key.refused(map.refused())
		return
	# A map with no picture yet gets one of its view a few seconds in (not a headless run's: it draws nothing; nor one
	# that can't be opened, which is no world to open the app on next time either)
	if load_hold < 0.0 and map.problem() == "":
		since_load += delta
	# (the world the app opens on next time, once it's been up long enough to say it can be; not while the first question
	# waits for its answer: a profile kept says it has been asked)
	# (nor one of Google's: the app doesn't open on those)
	if since_load >= LAST_AFTER and not (ui.first_start and menu.home) and ui.profile["app"].get("last_map", "") != map_path and not earth_key.of_google(map_path):
		ui.profile["app"]["last_map"] = map_path
		ui.save()
	# (once a load, once the view has all it takes, or without it after THUMBNAIL_MOST; the Earth's waits for its tiles.
	# None by itself of Google's: its terms let nobody keep its pictures)
	if not pictured and since_load >= THUMBNAIL_AFTER and (not map.has_method("settled") or map.settled() \
			or (since_load >= THUMBNAIL_MOST and not map.is_class("ErEarth"))):
		pictured = true
		if not busy() and DisplayServer.get_name() != "headless" and not ui.has_thumbnail() and not googles():
			take_thumbnail()
	show_view()
	show_readout()


## The text lines on the screen. (In the headset they aren't seen: xr.gd draws them, and asks for them as often as it does)
func show_readout() -> void:
	if text_shown and xr == null:
		readout.text = engine_stats()


## The Engine Stats: the map's name, the controller and what the map says of itself
func engine_stats() -> String:
	var pad: int = helm.joypad()
	var line := "no controller"
	if pad >= 0:
		var axes := []
		for a in range(8):
			axes.append("%d:%+.2f" % [a, Pads.position(pad, a)])
		line = "%s   %s" % [Pads.name_of(pad), "  ".join(axes)]
		for stick in ["throttle", "yaw", "pitch", "roll"]:
			line += "\n%s on axis %d" % [stick, map.stick_axis(stick)] if stick == "throttle" else ", %s on %d" % [stick, map.stick_axis(stick)]
	# (and how much of its resolution the view is drawn at, while that isn't all of it)
	var drawn := "" if resolution == null or resolution.share == 1.0 else "\nresolution %d%%" % roundi(100.0 * resolution.share)
	# (and what Google counts, on a map of its)
	var starts := "\n" + str(earth_key.starts_line()) if googles() else ""
	return "%s   (N: next map, F1: hide these lines)\n%s\n%s%s%s" % [ui.name_of(map_path), line, map.stats(), starts, drawn]


## What goes on for a map just loaded while the flight's paused (held_frame()), after the map's tick as main's own frame is
class Held extends Node:
	func _process(delta: float) -> void:
		get_parent().held_frame(delta)
