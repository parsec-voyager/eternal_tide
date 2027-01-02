extends Node
## The 3D frames keep up with a dive (main.gd --map=<a map with frames> --test=res://tests/frames_in_time.gd
## --maps=<name>,...: more maps of godot/maps, in turn --profile=<a test's own>): a steady one of DIVE of the drone's heights
## a second on each map, slanting and turning. The frames are behind when a level that's wanted has nothing built round
## the drone yet: the ones nearest it are missing. On the maps on a sphere no level was built before it was wanted, and in
## this dive they were behind from the first to the last; then each level built before was built round where the drone was
## too soon, and they were behind for half of it (2 January 2027: straight down, where it's always the same place, none of
## that showed). The frames' own count of it (pieces_text(): "behind for ... s"). "IN TIME PASS", or how long they were
## behind and FAIL. --reach-most=9.8, the headset's: a desktop's reach has the Penrose plane ask for 9 s of builds in 10,
## and how late they are goes by the machine.

const Args := preload("res://args.gd")
const DIVE := 16.0
## How far down it looks (degrees), and how fast it turns (radians a second)
const LOOK := 40.0
const TURN := 2.0
## How long (s): left out as the dive begins, then looked at
const FROM := 2.0
const LONG := 8.0
## The most of that they may be behind, a share of it. (0 on a quiet machine, all of it with no levels built early)
const MOST := 0.25

var main: Node
var failed := 0


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func seconds(time: float) -> void:
	await get_tree().create_timer(time).timeout


## How long the frames have been behind since the map began (s)
func behind() -> float:
	var found := RegEx.create_from_string("behind for ([\\d.]+) s").search(String(main.map.stats()))
	return found.get_string(1).to_float() if found else 0.0


## The drone's height, a power of 10
func altitude() -> float:
	return JSON.parse_string(main.map.flight_state())["drone"]["readings"]["altitude"].to_float()


func fly(path: String) -> void:
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	var camera: Node = main.camera
	camera.drone = false
	camera.look = LOOK
	camera.dive = DIVE
	camera.autopilot = INF
	await seconds(FROM)
	var before := behind()
	var high := altitude()
	var left := LONG
	while left > 0.0:
		await get_tree().process_frame
		camera.rotate(main.map.up(), TURN * get_process_delta_time())
		left -= get_process_delta_time()
	var late := behind() - before
	var deep := high - altitude()
	camera.autopilot = 0.0
	var passed := late < MOST * LONG and deep > 10.0
	failed += 0 if passed else 1
	print("IN TIME %s: %s: behind for %.1f s of %.0f, 10^%.0f times deeper | %s" % ["ok" if passed else "NOT", path.get_file(), late,
			LONG, deep, String(main.map.stats()).get_slice("frames ", 1).left(160)])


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
	print("IN TIME PASS" if failed == 0 else "IN TIME FAIL (%d)" % failed)
	get_tree().quit(0 if failed == 0 else 1)
