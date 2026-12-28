extends Node
## The floor in dives and a climb, tick by tick (main.gd --map=<a surface map> --test=res://tests/floor_in_dives.gd
## [--maps=<name>,...: more maps of godot/maps, in turn, or tests/<name>] [--small=<name>: that one again, SMALL its size]
## [--parts=<speed>:<s>,...] --profile=<a test's own>): each map flown by FLIGHT, or by those parts.
## No level goes for a frame: one that's wanted and was drawn, or lay under a bar that holds the view, the tick before is
## so in this one, or has nothing in sight any more (the stats' "gone for a frame"). On a substitution map a level whose
## tiles were to give way to its cut near the drone, but was too bent for one, was drawn by nothing till its build was
## there: one of the smooth Penrose monkey's, 1.5 s into the dive, two flights in three (25 December 2026). By a sharp
## smooth tip (floor_by_a_tip, a cone's) a level is flat enough one tick and far too bent the next, and went the same
## way, on a cells map too: 5 of them, and 19 of the Penrose one's (28 December 2026).
## And no tick cuts more than MOST polygons of a cells map's levels near the drone (the stats' "cuts so far"): in a dive
## the coarsest come to be cut together, each on every face about the foot, and all in one tick they were 8,000 polygons
## on the smooth knot, a frame of 58 ms on the user's Mac (25 December 2026; the maps in git cut no more than half that).
## Nor does one tick cut more than MOST_TILES tiles of a substitution map's rungs (tick_cost()'s sub_rung_tiles): on the
## smooth Penrose monkey, whose faces are squeezed here and there, they were cut up to 4 times as wide as the sight asks,
## several levels in one tick, 24,744 tiles at the most (26 December 2026; now 2,415; the maps in git never show it).
## And a map is drawn the same whatever its size: a level's unit was taken as on faces 1 across, and with a Penrose floor
## on something 20 cm big, whose faces are a hundredth of that, a tick cut up to 942,000 tiles, 1 to 2 seconds a frame
## (27 December 2026: --small's torus 960,000, now 850).
## "FLOOR IN DIVES PASS", or how many of each and FAIL.

const Args := preload("res://args.gd")
const Crossing := preload("res://tests/crossing_parts.gd")
## How fast (heights a second, a climb's under 0) and how long (s) each part of the flight is
const FLIGHT := [[2.0, 8.0], [6.0, 12.0], [-8.0, 8.0]]
const MOST := 5000
const MOST_TILES := 8000
## The least levels a flight goes through: less, and it wasn't flown
const DEEP := 20
## --small's size beside the map's own (torus_penrose's faces are 8 to 11 across, its 0.01)
const SMALL := 0.001

var main: Node
var parts := FLIGHT
var failed := 0
var watching := false
## The polygons cut so far, the most in a tick, and the deepest the drone was (levels)
var polygons := 0.0
var most := 0.0
var deepest := 0
## The most tiles of rungs cut in a tick
var most_tiles := 0.0
var cuts := RegEx.create_from_string("cuts so far of (\\d+) polygons")
var gone := RegEx.create_from_string("(\\d+) gone for a frame")
var level := RegEx.create_from_string("finest Some\\((\\d+)\\)")


func _ready() -> void:
	main = get_parent()
	# (after the map's tick)
	process_priority = 5000
	run.call_deferred()


func _process(_delta: float) -> void:
	if not watching:
		return
	var stats := String(main.map.stats())
	var found := cuts.search(stats)
	if found:
		var so_far := found.get_string(1).to_float()
		most = maxf(most, so_far - polygons)
		polygons = so_far
	most_tiles = maxf(most_tiles, main.map.tick_cost().get("sub_rung_tiles", 0.0))
	var finest := level.search(stats)
	deepest = maxi(deepest, finest.get_string(1).to_int() if finest else 0)


func fly(path: String) -> void:
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	polygons = 0.0
	most = 0.0
	most_tiles = 0.0
	deepest = 0
	var camera: Node = main.camera
	camera.drone = false
	camera.look = 90.0
	camera.autopilot = INF
	watching = true
	for part in parts:
		camera.dive = part[0]
		await get_tree().create_timer(part[1]).timeout
	watching = false
	camera.autopilot = 0.0
	var found := gone.search(String(main.map.stats()))
	var blinks := found.get_string(1).to_int() if found else -1
	var passed := blinks == 0 and most < MOST and most_tiles < MOST_TILES and deepest > DEEP
	failed += 0 if passed else 1
	print("FLOOR IN DIVES %s: %s: %d levels gone for a frame, at most %d polygons cut near in a tick (of %d) and %d tiles of rungs, down to level %d" % ["ok" if passed else "NOT",
			path.get_file(), blinks, most, polygons, most_tiles, deepest])


## The map again, SMALL its size: a file of the test's own
func small(map_name: String) -> String:
	var map: Dictionary = Crossing.whole(
			JSON.parse_string(FileAccess.get_file_as_string("res://maps/%s.json" % map_name)))
	var lengths := {
		"mesh": ["positions", "middle", "radius", "sigma_lo", "sigma_hi", "bend"],
		"faces": ["middle", "radius", "sigma", "sigma_hi"],
		"search": ["patches"],
	}
	map["corner_edges"] = map["corner_edges"].map(func(x: float) -> float: return x * SMALL)
	for part: String in lengths:
		for key: String in lengths[part]:
			map[part][key] = map[part][key].map(func(x: float) -> float: return x * SMALL)
	var path := "user://small_%s.json" % map_name
	var file := FileAccess.open(path, FileAccess.WRITE)
	file.store_string(JSON.stringify(map, "", false, true))
	file.close()
	return path


func run() -> void:
	Engine.max_fps = 72
	var paths: Array[String] = [main.map_path]
	for argument in Args.user():
		if argument.begins_with("--maps="):
			for name in argument.trim_prefix("--maps=").split(",", false):
				paths.append("res://%s.json" % (name if "/" in name else "maps/" + name))
		if argument.begins_with("--parts="):
			parts = []
			for part in argument.trim_prefix("--parts=").split(","):
				parts.append([part.get_slice(":", 0).to_float(), part.get_slice(":", 1).to_float()])
		if argument.begins_with("--small="):
			paths.append(small(argument.trim_prefix("--small=")))
	for path in paths:
		if path != main.map_path:
			main.load_map(path)
		await fly(path)
	print("FLOOR IN DIVES PASS" if failed == 0 else "FLOOR IN DIVES FAIL (%d)" % failed)
	get_tree().quit(0 if failed == 0 else 1)
