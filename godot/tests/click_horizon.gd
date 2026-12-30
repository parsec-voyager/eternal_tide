extends Node
## A click at the ground a little under the horizon selects the map, and one a little over it lets go (main.gd --map=<a
## Mandelbrot floor, a sphere or the Earth> --test=res://tests/click_horizon.gd --profile=<a test's own> [--maps=<name>,...:
## more maps of godot/maps, in turn] [--tiles=synthetic: ALWAYS with an Earth map], --headless too). The drone is put low
## over the ground and its view turned to a few angles from the horizon, which on a ball is a little under level: the way
## there is worked out here, by the ball's own size. The click looked for the ground in 256 steps, each as long as it was
## high, and a view that comes down to it by less than 2.3 degrees takes more: at the ground from 25 heights on, all of
## the picture's strip under the horizon, it let go of the map (the review of 27 December 2026). Prints a line a map and
## HORIZON PASS or FAIL.

const Args := preload("res://args.gd")
## Degrees under the horizon, and over it
const ANGLES := [0.02, 0.1, 0.5, 1.0, 2.0, 5.0, 40.0]
## Out over the sea, where the synthetic tiles have no ground (degrees east on the equator)
const SEA := -140.0
const EARTH := 6378137.0

var main: Node
var failures := 0


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func numbers(of: Array) -> PackedFloat64Array:
	return PackedFloat64Array(of.map(func(x: Variant) -> float: return float(x)))


## A state read, its few whole numbers whole again (JSON's are all floats)
func whole(of: Variant) -> Variant:
	if of is Dictionary:
		for key: String in of:
			of[key] = whole(of[key])
	return int(of) if of is float else of


## Numbers as a state has them
func texts(of: Array) -> Array:
	return of.map(func(x: float) -> String: return "%.12f" % x)


## a + s b, each of three numbers
func added(a: PackedFloat64Array, b: PackedFloat64Array, s: float) -> PackedFloat64Array:
	return PackedFloat64Array([a[0] + s * b[0], a[1] + s * b[1], a[2] + s * b[2]])


## Godot's axes to the maps', z up
func map_axes(v: Vector3) -> PackedFloat64Array:
	return PackedFloat64Array([v.x, -v.z, v.y])


## Whether a click selects the map, the drone so placed, its view along `way` and the map selected before or not
func clicked(state: Dictionary, way: PackedFloat64Array, selected: bool) -> bool:
	var map = main.map
	var drone: Dictionary = state["drone"]
	var camera := numbers(drone["camera"])
	var ahead := Quaternion(camera[1], camera[2], camera[3], camera[0]).normalized() * Vector3(0.0, 0.0, -1.0)
	var turn := Quaternion(ahead, Vector3(way[0], way[1], way[2]).normalized())
	drone["orientation"] = texts([turn.w, turn.x, turn.y, turn.z])
	drone["frame"] = drone["orientation"]
	state["selected"] = String(state["map"]) if selected else null
	var refused: String = map.follow(JSON.stringify(state, "", false, true))
	if refused != "":
		print("HORIZON FAIL: %s" % refused)
		failures += 1
	map.take_flight()
	map.select_center()
	return map.selected_name() != ""


## The map's drone where it's to look from: its state, the way up there, the ball's radius (INF: a plane) and its height
func placed() -> Array:
	var map = main.map
	if map is ErSphere:
		# (down till the globe is some thousands of heights across, as in any flight over it)
		map.descend(12.0)
	var state: Dictionary = whole(JSON.parse_string(map.flight_state()))
	var place := numbers(state["drone"]["position"])
	if map is ErSphere:
		var file: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(main.map_path))
		var radius: float = file["rho"] * pow(2.0, float(String(state["world"]).trim_prefix("ico ").get_slice(" ", 0)))
		return [state, map_axes(map.up()), radius, map.height()]
	if map is ErEarth:
		var up := PackedFloat64Array([cos(deg_to_rad(SEA)), sin(deg_to_rad(SEA)), 0.0])
		state["drone"]["position"] = texts(added(PackedFloat64Array([0.0, 0.0, 0.0]), up, EARTH + 1000.0))
		state["drone"]["scale"] = "100"
		return [state, up, EARTH, 1000.0]
	return [state, PackedFloat64Array([0.0, 0.0, 1.0]), INF, place[2]]


func run() -> void:
	main.camera.set_process(false)
	main.gamepad.set_process(false)
	var paths: Array[String] = [main.map_path]
	for argument in Args.user():
		if argument.begins_with("--maps="):
			for name in argument.trim_prefix("--maps=").split(",", false):
				paths.append("res://maps/%s.json" % name)
	for path in paths:
		if path != main.map_path:
			main.load_map(path)
		while main.map == null or main.load_hold >= 0.0:
			await get_tree().process_frame
		var title := path.get_file().trim_suffix(".json")
		var at := placed()
		var up: PackedFloat64Array = at[1]
		# (level, any way)
		var side := PackedFloat64Array([up[1], -up[0], 0.0]) if absf(up[2]) < 0.9 else PackedFloat64Array([0.0, up[2], -up[1]])
		side = added(PackedFloat64Array([0.0, 0.0, 0.0]), side, 1.0 / sqrt(side[0] ** 2 + side[1] ** 2 + side[2] ** 2))
		var horizon := 0.0 if at[2] == INF else rad_to_deg(acos(at[2] / (at[2] + at[3])))
		var wrong := []
		for angle: float in ANGLES:
			for under: bool in [true, false]:
				var down := deg_to_rad(horizon + (angle if under else -angle))
				var way := added(added(PackedFloat64Array([0.0, 0.0, 0.0]), side, cos(down)), up, -sin(down))
				if clicked(at[0], way, not under) != under:
					wrong.append("%s degrees %s" % [angle, "under" if under else "over"])
		failures += wrong.size()
		print("HORIZON %s %s: the horizon %.2f degrees down%s" % [title, "ok" if wrong.is_empty() else "FAIL", horizon,
			"" if wrong.is_empty() else ", the click wrong at %s" % ", ".join(wrong)])
	print("HORIZON %s" % ("PASS" if failures == 0 else "FAIL (%d)" % failures))
	get_tree().quit(0 if failures == 0 else 1)
