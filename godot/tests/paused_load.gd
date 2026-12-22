extends Node
## A map picked while the flight's paused (the panel's Pause) is shown, not black till Pause is let go (main.gd
## --map=<a map> --test=res://tests/paused_load.gd --profile=<a test's own>). Each of MAPS (--maps=<names>, comma
## separated, in their place) is loaded in a pause, and the first again with the pause coming in its load's hold: it's to
## be let go of the hold and shown under its own sky within LOAD_LIMIT s, the drone not flown, and placed as its flight
## starts: the first frame once Pause is let go draws it at the scale, the view and the clip planes the pause did. The text
## lines, where they're shown, name it.
## Prints a PAUSED line a check, and PAUSED PASS or FAIL, then quits.

const Args := preload("res://args.gd")
const MAPS := ["torus_strapwork", "darb_torus_smooth_frames", "sphere_cube_sierpinski.sphere", "sierpinski.fractal"]
const LOAD_LIMIT := 20.0
## How long a map stands in the pause once it's shown (s)
const STANDS := 1.5

var main: Node
var failed := false


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	run.call_deferred()


func check(name: String, what: String, good: bool) -> void:
	print("PAUSED %s, %s: %s" % [name, what, "yes" if good else "NO"])
	failed = failed or not good


func wait(seconds: float) -> void:
	var until := Time.get_ticks_msec() + seconds * 1000.0
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame


## The view as it's drawn: the map's scale, the camera's turn and its clip planes
func view() -> Array:
	return [main.map.scale.x, main.camera.global_basis.get_rotation_quaternion(), main.camera.near, main.camera.far]


func one(name: String, pause_first: bool) -> void:
	var title := name if pause_first else name + " (paused in its hold)"
	get_tree().paused = pause_first
	main.load_map("res://maps/%s.json" % name)
	if not pause_first:
		get_tree().paused = true
	var began := Time.get_ticks_msec()
	await get_tree().process_frame
	while main.load_hold >= 0.0 and Time.get_ticks_msec() - began < LOAD_LIMIT * 1000.0:
		await get_tree().process_frame
	check(title, "shown in the pause (%.1f s)" % ((Time.get_ticks_msec() - began) / 1000.0),
		main.load_hold < 0.0 and main.map.visible and main.world_environment.environment == main.environment)
	await wait(STANDS)
	check(title, "named in the text lines", not main.text_shown or main.readout.text.begins_with(main.ui.name_of(main.map_path) + " "))
	var height: float = main.map.height()
	await wait(0.3)
	check(title, "the drone not flown", main.map.height() == height and height != 0.0)
	var stood := view()
	get_tree().paused = false
	await get_tree().process_frame
	await get_tree().process_frame
	var flown := view()
	var same: bool = stood[1].angle_to(flown[1]) < 0.02
	for i in [0, 2, 3]:
		same = same and absf(flown[i] / stood[i] - 1.0) < 0.1
	check(title, "placed as its flight starts", same)
	if not same:
		print("PAUSED   %s, then %s" % [stood, flown])
	check(title, "stopped by the next pause as any map", main.map.process_mode == Node.PROCESS_MODE_INHERIT)


func run() -> void:
	var names := MAPS
	for argument in Args.user():
		if argument.begins_with("--maps="):
			names = Array(argument.trim_prefix("--maps=").split(","))
	await wait(1.0)
	for name in names:
		await one(name, true)
	await one(names[0], false)
	print("PAUSED %s" % ("FAIL" if failed else "PASS"))
	get_tree().quit()
