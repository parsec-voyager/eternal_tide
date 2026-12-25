extends Node
## The floor in dives and a climb, tick by tick (main.gd --map=<a surface map> --test=res://tests/floor_in_dives.gd
## [--maps=<name>,...: more maps of godot/maps, in turn] --profile=<a test's own>): each map flown by FLIGHT.
## No level goes for a frame: one that's wanted and was drawn, or lay under a bar that holds the view, the tick before is
## so in this one (the stats' "gone for a frame"). On a substitution map a level whose cut near the drone was put off for
## a tick was drawn by nothing in it, 7 to 10 times in 20 s on the Penrose torus (found by the code review of 25 December
## 2026), and on the smooth Penrose monkey one that had to be built once it was too near for tiles was drawn by nothing
## for its build's time.
## And no tick cuts more than MOST polygons of a cells map's levels near the drone (the stats' "cuts so far"): in a dive
## the coarsest come to be cut together, each on every face about the foot, and all in one tick they were 8,000 polygons
## on the smooth knot, a frame of 58 ms on the user's Mac (25 December 2026; the maps in git cut no more than half that).
## "FLOOR IN DIVES PASS", or how many of each and FAIL.

const Args := preload("res://args.gd")
## How fast (heights a second, a climb's under 0) and how long (s) each part of the flight is
const FLIGHT := [[2.0, 8.0], [6.0, 12.0], [-8.0, 8.0]]
const MOST := 5000
## The least levels a flight goes through: less, and it wasn't flown
const DEEP := 20

var main: Node
var failed := 0
var watching := false
## The polygons cut so far, the most in a tick, and the deepest the drone was (levels)
var polygons := 0.0
var most := 0.0
var deepest := 0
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
	var finest := level.search(stats)
	deepest = maxi(deepest, finest.get_string(1).to_int() if finest else 0)


func fly(path: String) -> void:
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	polygons = 0.0
	most = 0.0
	deepest = 0
	var camera: Node = main.camera
	camera.drone = false
	camera.look = 90.0
	camera.autopilot = INF
	watching = true
	for part in FLIGHT:
		camera.dive = part[0]
		await get_tree().create_timer(part[1]).timeout
	watching = false
	camera.autopilot = 0.0
	var found := gone.search(String(main.map.stats()))
	var blinks := found.get_string(1).to_int() if found else -1
	var passed := blinks == 0 and most < MOST and deepest > DEEP
	failed += 0 if passed else 1
	print("FLOOR IN DIVES %s: %s: %d levels gone for a frame, at most %d polygons cut near in a tick (of %d), down to level %d" % ["ok" if passed else "NOT",
			path.get_file(), blinks, most, polygons, deepest])


func run() -> void:
	Engine.max_fps = 72
	var paths: Array[String] = [main.map_path]
	for argument in Args.user():
		if argument.begins_with("--maps="):
			for name in argument.trim_prefix("--maps=").split(",", false):
				paths.append("res://maps/%s.json" % name)
	for path in paths:
		if path != main.map_path:
			main.load_map(path)
		await fly(path)
	print("FLOOR IN DIVES PASS" if failed == 0 else "FLOOR IN DIVES FAIL (%d)" % failed)
	get_tree().quit(0 if failed == 0 else 1)
