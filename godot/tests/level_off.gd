extends Node
## A dive that turns into level flight keeps every bar of the floor (main.gd --test=res://tests/level_off.gd
## --map=res://maps/monkey_triangles_smooth.json --window --no-link --profile=user://test_profile_off.json; a screen
## needed): a flight recorded by the hunt of 23 December 2026 (level_off_flight.json: the drone's state and view, 332
## frames, a dive, then level flight some 90 of its heights off the dive's course) replayed, resting where it rested.
## Its last view, once every build is in, against the same place come to with the map loaded anew: at most MOST of the
## picture may differ. A level built for the dive's course, or far aside of where the drone now was, kept its bars
## there as long straight pieces lying under the map's own surface, and wasn't asked for again: a wide bar was missing,
## 14.6% of the picture (settle.rs, Levels::due()). Which builds land when differs from run to run and the fault with
## it, so the flight's flown TIMES times (--times=<n>; --out=<folder>: the pictures kept). Prints "LEVEL OFF PASS", or
## FAIL and how much differed.
## On res://maps/knot_smooth.json its own flight (level_off_knot.json): a dive, a rest, and the drone put 18.5 of its
## heights aside, looking down, the floor alone in the picture. A level built again only from 20 heights aside on left a
## wide bar missing there, 3.5% of the picture (24 December 2026).
## On res://maps/knobs_triangles.json and knobs.json (vectors/maps/: flown in the place of the two above where those
## aren't, regress.sh's `public`) a flight made up for each: a dive, a rest, and the drone put 18.5 heights aside one way
## after another, a rest at each, the floor alone in the picture. With no level built again for being aside (settle.rs,
## aside_follow at 0) a wide bar was missing there too, 17% and 10% of the picture.

const Args := preload("res://args.gd")
## The flight of each map
const FLIGHTS := {
	"monkey_triangles_smooth.json": "res://tests/level_off_flight.json",
	"knot_smooth.json": "res://tests/level_off_knot.json",
	"knobs_triangles.json": "res://tests/level_off_knobs_triangles.json",
	"knobs.json": "res://tests/level_off_knobs.json",
}
const SIZE := Vector2i(480, 270)
const TIMES := 4
const MOST := 0.03
## (of the floor alone)
const MOST_FLOOR := 0.015
## A pixel differs if one of its channels does by this much (of 255)
const DIFFERS := 24
## A rest is over once nothing has been under way for this many frames, a load that never settles after this long (s)
const QUIET := 20
const LONGEST := 60.0

var main: Node
var flight: Dictionary
var floor_only := false
var view: SubViewport
var eye: Camera3D


func _ready() -> void:
	main = get_parent()
	process_priority = 5
	var map: String = main.map_path.get_file()
	floor_only = map != "monkey_triangles_smooth.json"
	flight = JSON.parse_string(FileAccess.get_file_as_string(FLIGHTS[map]))
	# (the game's own picture isn't looked at: drawn by a processor it'd take most of the test's time)
	get_viewport().disable_3d = true
	view = SubViewport.new()
	view.size = SIZE
	view.world_3d = get_viewport().world_3d
	view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	eye = Camera3D.new()
	view.add_child(eye)
	add_child(view)
	eye.make_current()
	# (what this camera sees is drawn too: what's outside the game's own view isn't, and the last view isn't the drone's)
	main.frames_also.append(eye)
	run.call_deferred()


## The drone put where the flight's frame has it, as a follower's is (fly.gd's replay)
func place(frame: Array) -> void:
	var v: Array = frame[0]
	var basis := Basis(Vector3(v[0], v[1], v[2]), Vector3(v[3], v[4], v[5]), Vector3(v[6], v[7], v[8]))
	var state: Dictionary = flight["state"].duplicate(true)
	state["drone"].merge({"clip": frame[1], "position": frame[2], "scale": frame[3]})
	state["world"] = frame[4]
	# (Godot reads every number as a float; the state's whole ones are written as such)
	state["v"] = int(state["v"])
	state["drone"]["jumps"] = int(state["drone"]["jumps"])
	var camera = main.camera
	camera.spectator = true
	camera.replay_times = PackedFloat64Array([0.0])
	camera.replay_states = PackedStringArray([JSON.stringify(state)])
	camera.replayed = 0.0
	camera.replay_at = 0
	await get_tree().process_frame
	camera.global_transform.basis = basis
	eye.global_transform = Transform3D(basis, camera.global_transform.origin)
	eye.keep_aspect = camera.keep_aspect
	eye.fov = camera.fov
	eye.near = main.map.clip_start() * main.render_scale
	eye.far = main.map.clip_end() * main.render_scale


## Held where the frame has it till every build is in
func rest(frame: Array) -> void:
	var quiet := 0
	var began := Time.get_ticks_msec()
	while quiet < QUIET and Time.get_ticks_msec() - began < LONGEST * 1000.0:
		await place(frame)
		var stats: String = main.map.stats()
		var busy: bool = not stats.contains("builds waiting 0 under way 0 uploading 0") or stats.contains(" behind,")
		quiet = 0 if busy else quiet + 1


func loaded() -> void:
	main.load_map(main.map_path)
	await get_tree().process_frame
	while main.load_hold >= 0.0:
		await get_tree().process_frame


## The floor alone in every camera's picture: what isn't drawn by its materials (they have a floor_color) on no layer
func floor_alone(node: Node) -> void:
	for child in node.get_children():
		if child is GeometryInstance3D:
			var material = child.material_override
			var of_floor: bool = material is ShaderMaterial and material.get_shader_parameter("floor_color") != null
			child.layers = 1 if of_floor else 0
		floor_alone(child)


func picture(frame: Array) -> Image:
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	for i in range(3):
		await place(frame)
		if floor_only:
			floor_alone(main.map)
	await RenderingServer.frame_post_draw
	view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	var image := view.get_texture().get_image()
	image.convert(Image.FORMAT_RGB8)
	return image


func differing(a: Image, b: Image) -> float:
	var x := a.get_data()
	var y := b.get_data()
	var count := 0
	for i in range(0, x.size(), 3):
		if absi(x[i] - y[i]) > DIFFERS or absi(x[i + 1] - y[i + 1]) > DIFFERS or absi(x[i + 2] - y[i + 2]) > DIFFERS:
			count += 1
	return count / float(SIZE.x * SIZE.y)


func run() -> void:
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	var out := ""
	var times := TIMES
	for argument in Args.user():
		if argument.begins_with("--out="):
			out = argument.trim_prefix("--out=")
		elif argument.begins_with("--times="):
			times = int(argument.trim_prefix("--times="))
	var frames: Array = flight["frames"]
	var last: Array = frames[-1]
	await loaded()
	await rest(last)
	var fresh := await picture(last)
	if out != "":
		fresh.save_png(out.path_join("fresh.png"))
	var shares: Array[float] = []
	for time in range(times):
		await loaded()
		for i in range(frames.size()):
			if float(i) in flight["rests"]:
				await rest(frames[i])
			else:
				await place(frames[i])
		var flown := await picture(last)
		if out != "":
			flown.save_png(out.path_join("flown%d.png" % time))
		shares.append(differing(flown, fresh))
		print("flown %d: %.2f%% of the picture differs from the place come to fresh" % [time, 100.0 * shares[-1]])
	var most := MOST_FLOOR if floor_only else MOST
	print("LEVEL OFF %s" % ("PASS" if shares.max() <= most else "FAIL: %.1f%% of the picture differs" % (100.0 * shares.max())))
	get_tree().quit()
