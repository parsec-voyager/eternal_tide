extends Node
## Dives and climbs beside a corner where many faces meet (main.gd --map=res://tests/pole_strapwork.json
## --test=res://tests/by_a_pole.gd --profile=<a test's own>, at --max-fps 72, --headless too): what a smooth map's chart is
## asked for straight down toward the corner is worked out ahead of the drone, and kept for the way back up. Each level
## there is a mesh of all the corner's faces, 2 to 4 ms of a frame: over the pole of a sphere of squares, 24 triangles
## about it, one frame worked out 14 of them on the way down and another 22 on the way back up, and the flight stood still
## for 57 and 97 ms (the user's, 1 January 2027). Counted, not timed (a busy machine's frames are ten times as long): how
## many of them the frames had to work out themselves, all the flight's. Prints BY A POLE PASS or FAIL.
##   --most=<levels>

const Args := preload("res://args.gd")
const THRUST := 30.0
const WARM_UP := 20
## The dives go so many levels down, a climb of CLIMB seconds after each, and not for longer than MOST_SECONDS in all
const DOWN := [14, 20, 26, 32, 38]
const CLIMB := 2.0
const MOST_SECONDS := 90.0

## The most of the corner's levels the frames may work out, all together
var most := 8

var main: Node
var flown := 0.0
var worked := 0
var spent := 0.0


func _ready() -> void:
	main = get_parent()
	# (after the frame's flight, whose cost is read)
	process_priority = 1000
	for arg in Args.user():
		if arg.begins_with("--most="):
			most = int(arg.trim_prefix("--most="))
	run.call_deferred()


## Full thrust straight to the surface (-1) or away from it (1), however the drone is turned
func thrust(way: float) -> Dictionary:
	var to: Vector3 = main.map.camera_basis().orthonormalized().inverse() * (main.map.up() * way)
	return {"thrust": THRUST, "thrust_x": to.x, "thrust_y": to.y, "thrust_z": to.z}


## A frame flown that way: the level it's at then
func frame(way: float) -> int:
	main.camera.held = thrust(way)
	await get_tree().process_frame
	flown += get_process_delta_time()
	var cost: Dictionary = main.map.tick_cost()
	# ("n <levels> (...")
	var level := int(main.map.stats().get_slice(" ", 1))
	worked += cost["crowds"]
	spent += cost["give"]
	if cost["crowds"] > 0:
		print("BY A POLE %d of the corner's levels worked out in a frame, %.1f ms, %.2f s in, %s, level %d"
			% [cost["crowds"], cost["give"], flown, "down" if way < 0.0 else "up", level])
	return level


func run() -> void:
	while main.map == null or main.load_hold >= 0.0 or main.map.height() <= 0.0:
		await get_tree().process_frame
	for _i in WARM_UP:
		await get_tree().process_frame
	main.gamepad.set_process(false)
	main.camera.drone = true
	main.ui.change("control_settings", "auto_scale", true)
	main.ui.change("drone_physics", "gravity", 0.0)
	var level := 0
	var dives := 0
	for down in DOWN:
		while level < down and flown < MOST_SECONDS:
			level = await frame(-1.0)
		if level < down:
			break
		dives += 1
		var till := flown + CLIMB
		while flown < till:
			level = await frame(1.0)
	main.camera.held = {}
	var ok: bool = worked <= most and dives == DOWN.size()
	print("BY A POLE %s: the frames worked out %d of the corner's levels (%d allowed), %.0f ms at exact numbers in all; %d of %d dives, the last to %d levels, in %.0f s"
		% ["PASS" if ok else "FAIL", worked, most, spent, dives, DOWN.size(), DOWN[-1], flown])
	get_tree().quit(0 if ok else 1)
