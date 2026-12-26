extends Node
## One start of a flight for the game and Blender: the same map, the same sticks, and what the pilot sees and how the
## drone goes the same in both, in every flight mode. This is the game's part; Blender's is
## blender/tools/checks/same_start.py, which flies the add-on's own Fly and writes the file of flights both are held to,
## vectors/starts/flights.json (main.gd --test=res://tests/same_start.gd --map=<any map> --tiles=synthetic
## --profile=<a test's own>; no picture's looked at, so headless will do). The maps are the repo's own (vectors/maps/);
## others with --flights=<a file the check wrote of them> --maps-in=<their folder>.
##
## Each flight's map is loaded anew, its settings are put on as the panel puts them, and the test flies the map itself, a
## frame of the file's after another: hands off, all four sticks moved, let go, and Camera Tilt changed on the way.
## What's held: where the camera looks, the drone's velocity, and where Blender had the map too, its height and the
## drone's size as the readouts have them. Prints a SAME START line a map, then SAME START PASS or FAIL.

const Args := preload("res://args.gd")
## How far apart a flight may be from the file's: the way the camera looks (its axes' ends; Blender keeps its rig in
## 32-bit numbers), the velocity (a share of the file's, or of 1 m/s), the readouts' height and size (log10)
const NEAR := {"view": 5e-6, "velocity": 5e-6, "readouts": 1e-6}
## A map that hasn't loaded after this long (s) never does
const LONGEST := 30.0

var main: Node


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


## A number of the file or of the flight's state, whose own are kept as text; NAN for none
func number(value: Variant) -> float:
	return NAN if value == null else float(value)


## A direction of Godot's in the map's axes, as Blender has them
func in_map(v: Vector3) -> Vector3:
	return Vector3(v.x, -v.z, v.y)


func vector(of: Array) -> Vector3:
	return Vector3(number(of[0]), number(of[1]), number(of[2]))


## The map loaded anew, its own first pieces in and nothing flown yet; "" or what went wrong
func start(path: String) -> String:
	# (the test flies: a frame of the camera's own would be the flight's first)
	main.camera.set_process(false)
	main.load_map(path)
	if main.map.problem() != "":
		return main.map.problem()
	var until := Time.get_ticks_msec() + 1000.0 * LONGEST
	while main.load_hold >= 0.0:
		if Time.get_ticks_msec() > until:
			return "not loaded after %d s" % LONGEST
		await get_tree().process_frame
	return ""


## How far the flight is from the file's, at its worst, by kind: {kind: [off, frame]}; a "wrong" one says why it
## couldn't be flown
func flown(flight: Dictionary, fps: float, folder: String) -> Dictionary:
	var wrong := await start(folder.path_join(flight["map"]))
	if wrong != "":
		return {"wrong": wrong}
	var map = main.map
	for setting in flight["settings"]:
		wrong = map.set_setting(setting[0], setting[1], JSON.stringify(setting[2]))
		if wrong != "":
			return {"wrong": "%s.%s: %s" % [setting[0], setting[1], wrong]}
	var worst := {}
	var frame := 0
	var axes := PackedFloat64Array()
	for row in flight["seen"]:
		while frame < int(row["frame"]):
			for change in flight["axes"]:
				if int(change[0]) == frame:
					axes = PackedFloat64Array(change[1])
			for change in flight["tilt"]:
				if int(change[0]) == frame:
					map.set_setting("drone_physics", "camera_tilt", JSON.stringify(change[1]))
			map.fly_controls(axes, {}, 1.0 / fps)
			frame += 1
			# (the map's own work goes on with the game's frames, as in a flight)
			await get_tree().process_frame
		var eye: Basis = map.camera_basis()
		var drone: Dictionary = JSON.parse_string(map.flight_state())["drone"]
		var velocity := vector(row["velocity"])
		var off := {
			"view": maxf(in_map(eye.x).distance_to(vector(row["right"])), in_map(-eye.z).distance_to(vector(row["ahead"]))),
			"velocity": vector(drone["velocity"]).distance_to(velocity) / maxf(1.0, velocity.length()),
		}
		if row.has("height"):
			var readings: Dictionary = drone["readings"]
			off["readouts"] = maxf(absf(number(readings["altitude"]) - row["height"]), absf(number(readings["scale"]) - row["size"]))
		for kind in off:
			# (no number at all is as wrong as can be)
			var far: float = INF if is_nan(off[kind]) else off[kind]
			if far >= worst.get(kind, [-1.0])[0]:
				worst[kind] = [far, frame]
	return worst


func run() -> void:
	var folder := ProjectSettings.globalize_path("res://").path_join("../vectors")
	var flights := folder.path_join("starts/flights.json")
	folder = folder.path_join("maps")
	for argument in Args.user():
		if argument.begins_with("--flights="):
			flights = argument.trim_prefix("--flights=")
		elif argument.begins_with("--maps-in="):
			folder = argument.trim_prefix("--maps-in=")
	var file: Variant = JSON.parse_string(FileAccess.get_file_as_string(flights))
	if not file is Dictionary or file["flights"].is_empty():
		print("SAME START FAIL: no flights in %s" % flights)
		get_tree().quit(1)
		return
	var failed := false
	# Each map's worst, its flights with the map there in Blender and without told apart: {title: {kind: [off, mode, frame]}}
	var lines := {}
	for flight in file["flights"]:
		var title: String = flight["map"] + (", the map there" if flight["there"] else "")
		var line: Dictionary = lines.get_or_add(title, {})
		var worst: Dictionary = await flown(flight, file["fps"], folder)
		if worst.has("wrong"):
			failed = true
			print("SAME START WRONG: %s, %s: %s" % [title, flight["mode"], worst["wrong"]])
			continue
		for kind in worst:
			if worst[kind][0] >= line.get(kind, [-1.0])[0]:
				line[kind] = [worst[kind][0], flight["mode"], worst[kind][1]]
	for title in lines:
		var ok := true
		var said := PackedStringArray()
		for kind in lines[title]:
			var worst: Array = lines[title][kind]
			ok = ok and worst[0] <= NEAR[kind]
			said.append("%s %s off (%s, frame %d)" % [kind, String.num_scientific(worst[0]), worst[1], worst[2]])
		failed = failed or not ok
		print("SAME START %s: %s: %s" % ["ok" if ok else "WRONG", title, ", ".join(said)])
	print("SAME START %s" % ("FAIL" if failed else "PASS"))
	get_tree().quit(1 if failed else 0)
