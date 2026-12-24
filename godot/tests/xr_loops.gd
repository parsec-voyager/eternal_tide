extends Node
## Jump cuts at loops (main.gd --test=res://tests/xr_loops.gd; on the screen with --autopilot, which dives through
## loops; in the headset via user://launch_args while the user flies through them): the drone camera's view drawn
## offscreen every frame (small), each frame against the one before (how much the picture changed, a channel's share on
## average, and its light), with the clip planes and the fog's distance in drone meters (constant through a loop: a
## jump there is a flash). Whenever the map loops or recenters, or the picture changes SPIKE times its usual (the
## median of the last frames: flying moves it every frame) and by at least JUMP, the frames about it are printed (a
## loop: the map's stats count one, or the drone's size changed LOOPED times or more in a frame, as a scene map's
## loops do)
## ("XR LOOPS"); with --out=<folder>, a jump's frame and the one before are saved there. --light: no picture at all
## (reading one back each frame costs the headset frames), only each loop and recenter logged with the clip planes and
## fog, for the user's own flight beside their marks (X: "XR SHOT mark"). Runs SPAN s (--span=<s>), then
## XR LOOPS DONE. A jump is told by its neighbours: a LONE one (the frames either side changed less than LONE of it) is
## something appearing or vanishing at once, a piece popping in; one SPREAD over frames is the view's own change (the
## camera sweeping past a slab's edge: every jump of a recorded monkey_penrose_smooth dive, 9 December 2026, rose and
## fell over 3 to 5 frames). The first START s (the map's first levels coming) aren't counted, from when the map is
## shown (a new map's hold, main.gd's load_hold, isn't compared at all); with --from=<s> the first s seconds: most of
## a slow dive's jumps are levels landing late in its first 3. The DONE line counts both.
## And the view's own motion taken out (a map with view_before(), the surface maps): a second view drawn each frame from
## where the camera was the frame before (its place, turn and clip planes then, carried through any loop or recenter
## since), held against the frame before's own picture: what differs is what the map changed between the two frames, a
## level landing, a piece appearing or going, a loop that isn't seamless ("still" in each frame's line). A frame whose
## still change is over STILL is a pop ("XR LOOPS pop", its pictures saved with --out: popNN_before.png the frame
## before, popNN_after.png the same view a frame on), counted in the DONE line with the most and whether a loop or
## recenter was in that frame. The fog and the far clip follow the drone's size, so a frame that scales the drone
## changes the far end of the still view a little: under STILL at any rate flown. The light each picture is drawn in is
## its own camera's (light_each_view()), and what each camera sees is drawn whole (main.frames_also): on a frame where
## the autopilot's aim snaps, the still view was once drawn in the light of the turned camera, and 2 to 2.6% of the
## picture counted as a pop with nothing changed in the map (22 December 2026). XR LOOPS AGE: how many loops old the
## floor's levels drawn from builds were over the flight (the loops the drone came down since each was asked), read
## every frame: steadier than pops counted for the builders' lag.

const Args := preload("res://args.gd")
const SPAN := 90.0
const SIZE := Vector2i(256, 144)
const JUMP := 0.02
const SPIKE := 3.0
const KEEP := 4
const STRIP := 6
const LONE := 0.5
const START := 3.0
const LOOPED := 2.0
const STILL := 0.01
const LOOK := "res://look.gdshaderinc"

var main
## --dive: the autopilot flies
var diving := false
## How fast the headset's dive goes (heights a second: --dive=<rate>; --dive alone the slow one the battery flies)
var dive_rate := 0.3
## Seconds at which the headset's picture is taken (--shots=<s>,<s>: "XR SHOT loops_<s>", tools/quest_test.sh's)
var shots: Array = []
var view: SubViewport
var eye: Camera3D
## The still view: the frame again from where the camera was the frame before (see the header), null on a map without
## view_before(); the camera's transform, clip planes (map units) and the drone's size as they were then
var still_view: SubViewport
var held: Camera3D
var held_ready := false
var eye_before := Transform3D.IDENTITY
var clip_before := Vector2.ZERO
var size_before := 0.0
## The look's code as this run has it (light_each_view()), kept so every material made later takes it too
var look: ShaderInclude
var pops := 0
var pops_at_loops := 0
var pop_most := 0.0
var world_changed_before := false
var floors := []
## How much pattern each frame had after the start (see _process): a flight whose floor goes flat or black for
## frames has frames with next to none
var details: Array[float] = []
## --flat-shots=<folder>: where the flat frames' pictures go, and how many have been
var flat_shots := ""
## How old the floor's levels drawn from builds are, in loops the drone came down since each was asked (the map's
## floor_ages()), summed over the frames after START: frames read, levels read, their ages, each frame's oldest, the
## oldest of all. A pop comes with an old build swapped for a newer one, and some 3 dives in 10 have one, so 8 dives
## tell little of a change to the builders' lag; the age is read every frame (XR LOOPS AGE). (Not how many levels up
## the world a level was built in is: the coarse levels' worlds are far up however new their builds, the same with
## the builders 4 times slow, 21 December 2026.)
var age_frames := 0
var age_levels := 0
var age_sum := 0.0
var age_oldest_sum := 0.0
var age_most := -INF
## The map's stats line this frame and last (--pop-stats)
var stats_now := ""
var stats_before := ""
var flat_saved := 0
## Frames still to skip after a new map's hold (main.gd's load_hold: hidden over black till its first picture is whole;
## the pictures read are a frame late, so the last held frame's is read the frame after it ends)
var hold_skip := 0
## The most the still view changed in a frame of the first START s (the map's first levels landing: the detector's own
## check, well over STILL on any map) and after, and the frames it was read on
var still_start := 0.0
var still_most := 0.0
var still_frames := 0
## Whether the still view drawn last frame (the picture read this frame) was placed
var held_was_ready := false
var before: Image
var frames := []
## The last pictures (a jump's strip: with --out, the frames about it are saved whole, STRIP before and after)
var strip := []
var strip_after := 0
var strip_event := 0
## A jump waiting for the next frame's change to tell lone from spread: its event, its change and the frame before's
var pending := {}
var jumps_lone := 0
var jumps_spread := 0
var after := 0
var loops := -1
var recenters := -1
var events := 0
var started := 0
var span := SPAN
## When the counting starts (START, or --from=<s>)
var start := START
var changes := []
var out := ""
var light_only := false
var last_size := 0.0
## The frame's time (s), printed with each frame's line: a picture that jumps on a frame as long as three is a hitch, not a pop
var last_dt := 0.0
## --probe (light): the main thread's time each frame between Godot's groups of _process callbacks, by priority (stamps
## at PROBES' priorities, this node last, at 1001): xr.gd's, link.gd's and gamepad.gd's (-10, -9), the default ones'
## (0: the map's own tick among them, fly.gd, hud.gd, ui.gd), main.gd's (10), xr.gd's late node's (1000), and the rest
## of the frame outside them (Godot's drawing, the headset's frame wait, input): their means a second (XR LOOPS PROBE)
const PROBES := [-1000, -8, 9, 11, 999]
var probes := []
var probe_sums := PackedFloat64Array()
var probe_frames := 0
var probe_last := 0
var probe_second := 0
## --only=floor|frames|nothing: only the floor's levels and plain surface (the materials with a floor_color), only the
## rest drawn (the frames), or none of the map (the sky and the HUD alone: what a frame costs the GPU before the map),
## by their render layers: which of the two a picture's jump is in
var only := ""
## How far the camera turned this frame (degrees): a picture that jumps on a frame that turned it far is the autopilot's aim snapping, not a pop
var last_basis := Basis.IDENTITY
var turned := 0.0
## The same two of the frame whose picture is read this frame (the one before): what a line says beside its picture's changes
var drawn_dt := 0.0
var drawn_turned := 0.0


func _ready() -> void:
	main = get_parent()
	light_only = Args.user().has("--light")
	if light_only:
		process_priority = 1001
		started = Time.get_ticks_msec()
		for argument in Args.user():
			if argument.begins_with("--span="):
				span = float(argument.trim_prefix("--span="))
			elif argument.begins_with("--from="):
				start = float(argument.trim_prefix("--from="))
			# (a light dive with a part hidden: the GPU's time split between the floor and the frames, 16 December)
			elif argument.begins_with("--only="):
				only = argument.trim_prefix("--only=")
		# (--hud-off: every HUD item off in the test's own profile, for what the HUD's layers cost the main thread)
		if Args.user().has("--hud-off"):
			hud_off.call_deferred()
		if Args.user().has("--probe"):
			for priority in PROBES:
				var probe := Node.new()
				probe.set_script(load("res://tests/probe.gd"))
				probe.process_priority = priority
				probe.process_mode = Node.PROCESS_MODE_ALWAYS
				add_child(probe)
				probes.append(probe)
		read_dive()
		return
	view = SubViewport.new()
	view.size = SIZE
	view.world_3d = get_viewport().world_3d
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	eye = Camera3D.new()
	view.add_child(eye)
	add_child(view)
	eye.make_current()
	if main.map.has_method("view_before") and not Args.user().has("--no-still"):
		still_view = SubViewport.new()
		still_view.size = SIZE
		still_view.world_3d = get_viewport().world_3d
		still_view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
		held = Camera3D.new()
		still_view.add_child(held)
		add_child(still_view)
		held.make_current()
		light_each_view()
	var also: Array[Camera3D] = [eye]
	if held != null:
		also.append(held)
	main.frames_also = also
	# After the headset's place() (1000), before the frame's transforms go to the renderer
	process_priority = 1001
	started = Time.get_ticks_msec()
	for argument in Args.user():
		if argument.begins_with("--span="):
			span = float(argument.trim_prefix("--span="))
		elif argument.begins_with("--from="):
			start = float(argument.trim_prefix("--from="))
		elif argument.begins_with("--out="):
			out = argument.trim_prefix("--out=")
		elif argument.begins_with("--only="):
			only = argument.trim_prefix("--only=")
		elif argument.begins_with("--flat-shots="):
			flat_shots = argument.trim_prefix("--flat-shots=")
	read_dive()


func read_dive() -> void:
	for argument in Args.user():
		if argument == "--dive" or argument.begins_with("--dive="):
			diving = true
			if "=" in argument:
				dive_rate = float(argument.trim_prefix("--dive="))
		elif argument.begins_with("--shots="):
			shots = Array(argument.trim_prefix("--shots=").split(",")).map(func(x): return float(x))


## The look's light turned with each view's own camera, for this run: the game says one camera's turn a frame for every
## view (er_look_view, main.gd's: the drone's), so the still view, placed as the camera was a frame ago, was lit as it
## is now. The drone's own view is lit the same either way (its camera is that one). (A headset's own eyes are lit by the
## head's turn meanwhile; nothing here reads their picture.) Changing the code compiles every material that has it again.
func light_each_view() -> void:
	look = load(LOOK)
	var code := look.code.replace("er_look_view * ", "transpose(mat3(inv_view)) * ")
	if code == look.code:
		push_error("XR LOOPS: %s no longer says its light as er_look_view: the still view is lit a frame late" % LOOK)
	look.code = code


## Each of the map's drawn nodes on layer 1 if it's of the part kept (see only), else on none
func _only_before_drawing() -> void:
	if is_instance_valid(main) and main.map != null:
		only_layers(main.map)


func only_layers(node: Node) -> void:
	for child in node.get_children():
		if child is GeometryInstance3D:
			var material = child.material_override
			var floor_part: bool = material is ShaderMaterial and material.get_shader_parameter("floor_color") != null
			child.layers = 1 if only != "nothing" and floor_part == (only == "floor") else 0
		only_layers(child)


## The offscreen camera where the view is this frame (after the headset's place())
func follow() -> void:
	var scale: float = main.render_scale
	eye.global_transform = main.camera.global_transform
	eye.keep_aspect = main.camera.keep_aspect
	eye.fov = main.camera.fov
	eye.near = main.map.clip_start() * scale
	eye.far = main.map.clip_end() * scale
	if held == null:
		return
	# The still view: where the camera was a frame ago, in this frame's world and at this frame's drawn scale
	var was: PackedFloat64Array = main.map.view_before()
	held_ready = was.size() == 4 and size_before > 0.0
	if held_ready:
		# (how many times bigger the world's units before are now: a loop's factor, else 1)
		var carried: float = was[3] / size_before
		held.global_transform = Transform3D(eye_before.basis, eye.global_transform.origin + Vector3(was[0], was[1], was[2]) * scale)
		held.keep_aspect = eye.keep_aspect
		held.fov = eye.fov
		held.near = clip_before.x * carried * scale
		held.far = clip_before.y * carried * scale
	eye_before = eye.global_transform
	clip_before = Vector2(main.map.clip_start(), main.map.clip_end())
	size_before = main.map.drone_scale()


func _process(delta: float) -> void:
	drawn_dt = last_dt
	drawn_turned = turned
	last_dt = delta
	if Args.user().has("--pop-stats") and main.map.has_method("stats"):
		stats_before = stats_now
		stats_now = main.map.stats()
	if only != "":
		only_layers(main.map)
		# (and again just before the frame is drawn: a node the map makes later this frame, a new frames level's, kept
		# the default layer and was drawn for a frame, the floor-alone dive's "pops" as the frames grew, 14 December 2026)
		if not RenderingServer.frame_pre_draw.is_connected(_only_before_drawing):
			RenderingServer.frame_pre_draw.connect(_only_before_drawing)
	var basis: Basis = main.camera.global_transform.basis.orthonormalized()
	turned = rad_to_deg((last_basis.inverse() * basis).get_rotation_quaternion().get_angle())
	last_basis = basis
	if not shots.is_empty() and Time.get_ticks_msec() - started > shots[0] * 1000.0:
		print("XR SHOT loops_%d" % int(shots.pop_front()))
	# --dive in the headset: fly.gd's autopilot dive (free flight) instead of the controllers, through loops on its own
	# (kept so each frame: the headset's start, after this one's, hands the drone to the controllers)
	if diving and main.xr != null:
		main.camera.drone = false
		main.camera.autopilot = span + 60.0
		main.camera.dive = dive_rate
	if Time.get_ticks_msec() - started > span * 1000.0:
		print("XR LOOPS DONE: %d events, %d picture jumps: %d lone (a piece popping in?), %d spread over frames (the view's own change)" % [events, jumps_lone + jumps_spread, jumps_lone, jumps_spread])
		if not details.is_empty():
			# The frames with little pattern: under a half and under a fifth of the flight's median (a floor all one
			# color or black for a frame: its levels at the view's scale not there)
			var sorted := details.duplicate()
			sorted.sort()
			var median: float = sorted[sorted.size() / 2]
			var thin := details.filter(func(x): return x < 0.5 * median).size()
			var flat := details.filter(func(x): return x < 0.2 * median).size()
			print("XR LOOPS FLAT: %d of %d frames with under half the median pattern, %d with under a fifth (the median %.4f, the least %.4f)" % [thin, details.size(), flat, median, sorted[0]])
		if age_frames > 0:
			print("XR LOOPS AGE: the floor's levels drawn %.2f loops old on average, each frame's oldest %.2f on average and %.2f at most (over %d frames, %d levels drawn from builds; a level's age: the loops the drone came down since its build was asked)" % [age_sum / maxi(age_levels, 1), age_oldest_sum / age_frames, age_most, age_frames, age_levels])
		if held != null:
			print("XR LOOPS STILL: %d pops in %d frames (the map changing over %.3f of the picture in a frame, the view's motion taken out), %d of them at a loop or recenter; the most in a frame %.4f (%.4f in the first %.1f s, the map's first levels landing)" % [pops, still_frames, STILL, pops_at_loops, still_most, still_start, start])
		set_process(false)
		if Args.user().has("--quit-after"):
			get_tree().quit()
		return
	if light_only:
		watch_loops()
		if not probes.is_empty():
			sum_probes()
		return
	follow()
	# (a new map held: nothing of it shown, nothing compared; the first START s counted from when it's shown)
	if main.load_hold >= 0.0:
		hold_skip = 2
	if hold_skip > 0:
		if main.load_hold < 0.0:
			hold_skip -= 1
		before = null
		held_was_ready = false
		started = Time.get_ticks_msec()
		return
	var image := view.get_texture().get_image()
	if image == null or image.is_empty():
		return
	image.convert(Image.FORMAT_RGB8)
	var data := image.get_data()
	var change := 0.0
	var light := 0.0
	var old := before.get_data() if before != null else PackedByteArray()
	var previous := before
	# (and how much pattern the frame has: how far each sample is from the one before it along its row, on average)
	var detail := 0.0
	for i in range(0, data.size(), 12):
		light += data[i + 1]
		if i >= 12:
			detail += absi(data[i] - data[i - 12]) + absi(data[i + 1] - data[i - 11]) + absi(data[i + 2] - data[i - 10])
		if not old.is_empty():
			change += absi(data[i] - old[i]) + absi(data[i + 1] - old[i + 1]) + absi(data[i + 2] - old[i + 2])
	var samples := data.size() / 12.0
	change /= samples * 3.0 * 255.0
	light /= samples * 255.0
	if Time.get_ticks_msec() - started > start * 1000.0:
		details.append(detail / (samples * 3.0 * 255.0))
		# --flat-shots=<folder>: a frame with under a fifth of the last two seconds' median pattern saved (the first
		# twelve), with the map's stats then: what the floor drew where it was all one color
		if flat_shots != "" and details.size() > 120 and flat_saved < 12:
			var recent := details.slice(details.size() - 121, details.size() - 1)
			recent.sort()
			if details[-1] < 0.2 * recent[recent.size() / 2]:
				flat_saved += 1
				var name := "%s/flat_%d.png" % [flat_shots, Engine.get_frames_drawn()]
				image.save_png(name)
				print("XR LOOPS flat frame %d at %.2f s: pattern %.4f of %.4f; %s" % [Engine.get_frames_drawn(), (Time.get_ticks_msec() - started) / 1000.0, details[-1], recent[recent.size() / 2], main.map.stats() if main.map.has_method("stats") else ""])
	# The still view's picture (this frame from the last frame's camera) against the last frame's own
	var still := -1.0
	var still_image: Image = null
	if held != null and held_was_ready and not old.is_empty():
		still_image = still_view.get_texture().get_image()
		if still_image != null and not still_image.is_empty():
			still_image.convert(Image.FORMAT_RGB8)
			var held_data := still_image.get_data()
			still = 0.0
			for i in range(0, held_data.size(), 12):
				still += absi(held_data[i] - old[i]) + absi(held_data[i + 1] - old[i + 1]) + absi(held_data[i + 2] - old[i + 2])
			still /= samples * 3.0 * 255.0
	held_was_ready = held_ready
	before = image
	if out != "":
		strip.append(image)
		if strip.size() > STRIP + 1:
			strip.pop_front()
		if strip_after > 0:
			image.save_png("%s/jump%02d_next%d.png" % [out, strip_event, STRIP - strip_after + 1])
			strip_after -= 1
	var stats: String = main.map.stats() if main.map.has_method("stats") else ""
	var found := RegEx.create_from_string("(\\d+) loops, (\\d+) recenters").search(stats)
	var l := int(found.get_string(1)) if found != null else 0
	var r := int(found.get_string(2)) if found != null else 0
	var size: float = main.map.drone_scale()
	var looped := last_size > 0.0 and size > 0.0 and maxf(size / last_size, last_size / size) >= LOOPED
	last_size = size
	var giants := RegEx.create_from_string("\\((\\d+) windows").search(stats)
	var pieces := RegEx.create_from_string("frames (\\d+) levels (\\d+) pieces").search(stats)
	var line := "frame %d (%.1f ms, turned %.2f deg, giant windows %s, %s frame pieces): change %.3f, still %s, light %.3f, loops %d, recenters %d, scale %s, clip %.3f..%.0f drone m, fog %.0f drone m" % [
		Engine.get_frames_drawn(), 1000.0 * drawn_dt, drawn_turned, giants.get_string(1) if giants != null else "-", pieces.get_string(2) if pieces != null else "-", change, ("%.4f" % still) if still >= 0.0 else "-", light, l, r, String.num_scientific(size), main.map.clip_start() / size,
		main.map.clip_end() / size, main.map.fog_distance() / size]
	var usual := 0.0
	if changes.size() >= 4:
		var sorted := changes.duplicate()
		sorted.sort()
		usual = sorted[sorted.size() / 2]
	var jumped := changes.size() >= 4 and change > JUMP and change > SPIKE * usual
	if not pending.is_empty():
		var lone: bool = change < LONE * pending.change and pending.before < LONE * pending.change
		print("XR LOOPS   jump %d: %s (changes %.3f, %.3f, %.3f)" % [pending.event, "lone" if lone else "spread", pending.before, pending.change, change])
		if lone:
			jumps_lone += 1
		else:
			jumps_spread += 1
		pending = {}
	changes.append(change)
	if changes.size() > 8:
		changes.pop_front()
	var world_changed := (loops >= 0 and (l != loops or r != recenters)) or looped
	var event := world_changed or jumped
	# A pop: the map itself changed this much of the picture in one frame, the view's motion taken out. (The pictures
	# read are of the frame before this process: the loop counted now was in the frame after the pop's, so a pop at a
	# loop is told by this frame's or the last's world change.)
	if Time.get_ticks_msec() - started <= start * 1000.0:
		still_start = maxf(still_start, still)
	else:
		still_most = maxf(still_most, still)
		still_frames += int(still >= 0.0)
	# (--frame-stats: every frame's still change and the map's stats line, to read what a jump's frames drew)
	if Args.user().has("--frame-stats") and main.map.has_method("stats"):
		print("XR LOOPS f %d still %.4f loops %d: %s" % [Engine.get_frames_drawn(), still, l, main.map.stats()])
	# (the floor's levels shown each frame, by their cells' size, the last three frames': a pop's line says them, so a
	# level that came or went with it is seen)
	if main.map.has_method("floor_drawn"):
		var flat: PackedFloat64Array = main.map.floor_drawn()
		var sizes := []
		# (each level as its number and how many levels bigger its place's scale makes it: "12+3" is level 12 of a
		# world three levels up, its cells those of today's level 9)
		for i in range(0, flat.size(), 3):
			var d := int(flat[i])
			var up := int(round((flat[i + 1] + d * log(2.0)) / log(2.0)))
			sizes.append("%d%s" % [d, ("+%d" % up) if up != 0 else ""])
		floors.append(sizes)
		if floors.size() > 3:
			floors.pop_front()
	# (the floor's builds drawn: how many loops the drone came down since each was asked)
	if main.map.has_method("floor_ages") and Time.get_ticks_msec() - started > start * 1000.0:
		var ages: PackedFloat64Array = main.map.floor_ages()
		var oldest := -INF
		for i in range(1, ages.size(), 2):
			age_levels += 1
			age_sum += ages[i]
			oldest = maxf(oldest, ages[i])
		if ages.size() > 0:
			age_frames += 1
			age_oldest_sum += oldest
			age_most = maxf(age_most, oldest)
	if still > STILL and Time.get_ticks_msec() - started > start * 1000.0:
		pops += 1
		pop_most = maxf(pop_most, still)
		if world_changed or world_changed_before:
			pops_at_loops += 1
		print("XR LOOPS pop %d: the map changed %.4f of the picture in a frame%s: %s" % [pops, still, " (a loop or recenter)" if world_changed or world_changed_before else "", line])
		# (--pop-stats: the map's stats line too, and the frame before's: what it drew either side)
		if Args.user().has("--pop-stats") and main.map.has_method("stats"):
			print("XR LOOPS pop %d stats before: %s" % [pops, stats_before])
			print("XR LOOPS pop %d stats after: %s" % [pops, stats_now])
		if floors.size() == 3 and (floors[0] != floors[1] or floors[1] != floors[2]):
			print("XR LOOPS   the floor's levels (ln size) three frames back to now: %s | %s | %s" % [str(floors[0]), str(floors[1]), str(floors[2])])
		if out != "" and previous != null and still_image != null and pops <= 40:
			DirAccess.make_dir_recursive_absolute(out)
			previous.save_png("%s/pop%02d_before.png" % [out, pops])
			still_image.save_png("%s/pop%02d_after.png" % [out, pops])
	world_changed_before = world_changed
	loops = l
	recenters = r
	if event:
		events += 1
		print("XR LOOPS event %d (%s):" % [events, "the picture jumped %.1f times its usual" % (change / maxf(usual, 1e-6)) if jumped else "a loop or recenter"])
		for kept in frames:
			print("XR LOOPS   " + kept)
		print("XR LOOPS > " + line)
		after = KEEP
		if jumped and Time.get_ticks_msec() - started > start * 1000.0:
			pending = {"event": events, "change": change, "before": changes[changes.size() - 2]}
		if jumped and out != "" and previous != null:
			DirAccess.make_dir_recursive_absolute(out)
			previous.save_png("%s/jump%02d_before.png" % [out, events])
			image.save_png("%s/jump%02d_after.png" % [out, events])
			for i in range(strip.size() - 1):
				strip[i].save_png("%s/jump%02d_back%d.png" % [out, events, strip.size() - 1 - i])
			strip_event = events
			strip_after = STRIP
	elif after > 0:
		print("XR LOOPS   " + line)
		after -= 1
	frames.append(line)
	if frames.size() > KEEP:
		frames.pop_front()


## --light: each loop and recenter logged (the frame, the time, the drone's scale, the clip planes and fog in drone m)
func watch_loops() -> void:
	var stats: String = main.map.stats() if main.map.has_method("stats") else ""
	var found := RegEx.create_from_string("(\\d+) loops, (\\d+) recenters").search(stats)
	var l := int(found.get_string(1)) if found != null else 0
	var r := int(found.get_string(2)) if found != null else 0
	if loops >= 0 and (l != loops or r != recenters):
		events += 1
		var size: float = main.map.drone_scale()
		print("XR LOOPS %s at frame %d: loops %d, recenters %d, scale %s, clip %.3f..%.0f drone m, fog %.0f drone m" % [
			"loop" if l != loops else "recenter", Engine.get_frames_drawn(), l, r, String.num_scientific(size),
			main.map.clip_start() / size, main.map.clip_end() / size, main.map.fog_distance() / size])
	loops = l
	recenters = r


## This frame's stamps summed by group (ms), and their means a second printed: before the probes (from the last frame's
## end), the groups between them, and the map's own tick among the default ones
func sum_probes() -> void:
	var now := Time.get_ticks_usec()
	if probe_sums.is_empty():
		# (the six spans between the stamps, then the map's tick)
		probe_sums.resize(PROBES.size() + 2)
		probe_second = now
	if probe_last > 0:
		var marks := [probe_last]
		for probe in probes:
			marks.append(probe.stamp)
		marks.append(now)
		# (outside: last frame's end to this frame's first stamp; then each group)
		for k in range(marks.size() - 1):
			probe_sums[k] += (marks[k + 1] - marks[k]) / 1000.0
		probe_sums[PROBES.size() + 1] += main.map.tick_ms() if main.map.has_method("tick_ms") else 0.0
		probe_frames += 1
	probe_last = now
	if now - probe_second >= 1000000 and probe_frames > 0:
		var m := func(k): return probe_sums[k] / probe_frames
		print("XR LOOPS PROBE %d frames: outside %.2f ms, xr/link/gamepad %.2f, default %.2f (the map's tick %.2f), main %.2f, to late %.2f, late %.2f" % [
			probe_frames, m.call(0), m.call(1), m.call(2), m.call(PROBES.size() + 1), m.call(3), m.call(4), m.call(5)])
		probe_sums.fill(0.0)
		probe_frames = 0
		probe_second = now


## Every HUD item off (--hud-off), in the test's profile
func hud_off() -> void:
	for id in ["ring", "crosshairs", "gimbals", "gimbal_values", "deadzones", "orbit_pivot", "altitude", "speed", "scale", "scale_speed", "date_time"]:
		main.ui.change("drone_hud", id, false)
	for id in ["fps", "horizon_dots", "horizon_line", "horizon_rings", "readouts", "text"]:
		main.ui.change("app", id, false)
	print("XR LOOPS the HUD off")
