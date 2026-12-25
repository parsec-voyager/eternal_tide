extends Node
## Maps whose flight starts on their very surface (main.gd --test=res://tests/start_on_surface.gd, headless too): each of
## MAPS is copied to user:// with its camera at a place of the floor's plane, exactly on it, a hair over it and a hair
## under it (HEIGHTS, map units: a cell of the floor's is 1), as a map is exported from Blender with the drone where Add
## Drone put it and a plane added at the same place. The drone must start over the floor, sized for its height as on
## any map, build no more levels than over the map as it is (at most MORE more: most are drawn with no build), and fly:
## at full throttle it moves LEAST_MOVED of its lengths. (Until 25 December 2026 it had no size, its place wasn't a
## number, it couldn't be flown, and the levels and the memory grew every second.)
## START ON SURFACE PASS, or FAIL and why.

const FOLDER := "user://start_on_surface"
const MAPS := ["plane_2x2_strapwork", "plane_penrose_frames"]
const PLACES := {"plane_2x2_strapwork": [0.03, 0.02], "plane_penrose_frames": [-0.2, 0.3]}
const HEIGHTS := [0.0, 1e-9, -1e-9]
const SETTLED := 90
const FRAMES := 40
const MORE := 3
const LEAST_MOVED := 1.0

var main: Node
var problems := PackedStringArray()
var tried := 0


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func wait(frames: int) -> void:
	for i in range(frames):
		await get_tree().process_frame


func drone() -> Dictionary:
	return JSON.parse_string(main.map.flight_state())["drone"]


## The map at path loaded and left till it's settled: how many levels of its floor are built, waited for or under way
func started(path: String) -> int:
	main.load_map(path)
	await wait(2)
	while main.load_hold >= 0.0:
		await wait(1)
	await wait(SETTLED)
	var floor_now = JSON.parse_string(main.map.levels_drawn())
	return floor_now["drawn"].size() + int(floor_now["waiting"]) + int(floor_now["running"])


## A copy of a map that starts on its surface: what's wrong with it ("" if nothing)
func fault(path: String, usual: int) -> String:
	var levels := await started(path)
	var was := drone()
	var height: float = main.map.height()
	if not (height > 0.0 and is_finite(height)):
		return "its height is %s" % height
	if not is_equal_approx(float(was["scale"]) * 10.0, height):
		return "the drone's size is %s at a height of %s" % [was["scale"], height]
	if levels > usual + MORE:
		return "%d levels built or asked for, %d where the map starts" % [levels, usual]
	main.camera.extra = {"thrust": 60.0}
	await wait(FRAMES)
	main.camera.extra = {}
	var now := drone()
	var square := 0.0
	for i in range(3):
		square += pow(float(now["position"][i]) - float(was["position"][i]), 2)
	var moved := sqrt(square) / float(was["scale"])
	print("START ON SURFACE %s: %s up, %d levels (%d), moved %.1f of its lengths" % [path.get_file(), height, levels, usual, moved])
	return "" if moved >= LEAST_MOVED else "moved %.3f of its lengths at full throttle" % moved


func run() -> void:
	DirAccess.make_dir_recursive_absolute(FOLDER)
	while main.map == null or main.load_hold >= 0.0:
		await wait(1)
	main.camera.drone = true
	for map_name: String in MAPS:
		var whole := "res://maps/%s.json" % map_name
		var usual := await started(whole)
		# (its text changed, not its JSON written again: Godot writes every whole number of a file as a fraction)
		var text := FileAccess.get_file_as_string(whole)
		var camera := RegEx.create_from_string('"camera": *\\[[^\\]]*\\]')
		for height: float in HEIGHTS:
			var place: Array = PLACES[map_name] + [height]
			var path := "%s/%s.json" % [FOLDER, map_name]
			var file := FileAccess.open(path, FileAccess.WRITE)
			file.store_string(camera.sub(text, '"camera": %s' % JSON.stringify(place, "", true, true)))
			file.close()
			var wrong: String = await fault(path, usual)
			tried += 1
			if wrong != "":
				problems.append("%s started %s up: %s" % [map_name, height, wrong])
			DirAccess.remove_absolute(path)
	if tried != MAPS.size() * HEIGHTS.size():
		problems.append("only %d starts tried" % tried)
	for problem in problems:
		print("START ON SURFACE FAIL: %s" % problem)
	if problems.is_empty():
		print("START ON SURFACE PASS: %d starts" % tried)
	get_tree().quit()
