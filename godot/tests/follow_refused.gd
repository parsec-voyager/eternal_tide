extends Node
## A pilot's state refused leaves a follower as it was (main.gd --map=<a map> --test=res://tests/follow_refused.gd
## --profile=<a test's own> [--maps=<name>,...: more maps of godot/maps, or res:// paths, in turn after it], in a
## window). A state is taken whole or not at all: one with a good world and a bad drone left a follower in the pilot's
## new world with the drone where it was in the old one (the code review of 17 December 2026: the world entered before
## the drone was read), on every kind of map whose world changes.
## The map node is flown by the test itself (fly.gd and the controllers' node stopped): straight at the surface by a
## share of its distance a frame till its world is another (a loop or a recenter), its states before and after kept.
## A second node of the map (as the spectator view's) follows the first state; then is handed the second with its
## drone's position gone, on a Mandelbrot the second with its look gone, and on a scene map (whose world never changes:
## flown for SCENE_FRAMES) the second with an object selected that the follower hasn't got (the drone was moved, then the
## state refused: the code review of 22 December 2026): each refused, the follower's state what it was before. So is the
## second with its world's depth made absurd (absurd()), at once: each such number was worked out till 25 December 2026,
## and one packet from anyone on the network hung a spectator or filled its memory. Then the second as it is: taken, the
## follower's state the pilot's.
## Prints REFUSED lines, a check each, and REFUSED PASS or FAIL (with how many failed), then quits.

const Args := preload("res://args.gd")

## The free flight's share of the distance a frame toward the surface
const SHARE := 0.05
## The longest a map is waited for, and its world for another (s)
const LOAD_LIMIT := 20.0
const WORLD_LIMIT := 30.0
## How long a scene map's pilot is flown between its two states (frames)
const SCENE_FRAMES := 30

var main: Node
var failures := 0
var title := ""


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func check(what: String, ok: bool, detail := "") -> void:
	print("REFUSED %s %s: %s%s" % [title, "ok" if ok else "FAILED", what, "" if detail == "" else " (%s)" % detail])
	if not ok:
		failures += 1


func run() -> void:
	main.camera.set_process(false)
	main.gamepad.set_process(false)
	var paths: Array[String] = [main.map_path]
	for argument in Args.user():
		if argument.begins_with("--maps="):
			for name in argument.trim_prefix("--maps=").split(",", false):
				paths.append(name if name.begins_with("res://") else "res://maps/%s.json" % name)
	for path in paths:
		if path != main.map_path:
			main.load_map(path)
		title = path.get_file().trim_suffix(".json")
		await map_check()
	print("REFUSED PASS" if failures == 0 else "REFUSED FAIL (%d)" % failures)
	get_tree().quit(0 if failures == 0 else 1)


## A node's state: what a follower is held to, as text
func held(node: Node) -> String:
	return held_of(node.flight_state())


## The state's text with an object selected that no map has
func with_no_such_object(state: String) -> String:
	var found := RegEx.create_from_string("\"selected\":(null|\"[^\"]*\")").search(state)
	return "" if found == null else state.replace(found.get_string(), "\"selected\":\"no such object\"")


## The state's text with a key renamed, so the state has none of that name (the text itself: read and written again,
## its whole numbers would come back as floats, and be refused for that)
func without(state: String, key: String) -> String:
	return state.replace("\"%s\":" % key, "\"%s_gone\":" % key)


## The state's text with its world's depth one that no flight comes to, or a little past what a follower takes: what's
## wrong with each, and the text. (None for a scene's or the Earth's, whose worlds have no depth)
func absurd(state: String, kind: String) -> Dictionary:
	var numbers := {"ErSurfaceMap": ['("world":")\\d+', ["17000", "4000000000", "9223372036854775807"]],
		"ErSphere": ['("world":"\\D*)\\d+', ["4000000000", "9223372036854775807"]],
		"ErCopies": ['("exponent":)-?\\d+', ["-40000000000", "2000000", "40000000000", "-9223372036854775808"]],
		"ErMarch": ['("exponent":)-?\\d+', ["-16384", "-40000000000", "40000000000"]],
		"ErMandelbrot": ['("exponent":)-?\\d+', ["-40000000000", "40000000000"]]}
	var out := {}
	if numbers.has(kind):
		for number in numbers[kind][1]:
			var bad := RegEx.create_from_string(numbers[kind][0]).sub(state, "${1}" + number)
			out["its world's depth %s" % number] = bad
	if kind == "ErRooms":
		# (the pose's last four numbers are the drone's place in its room)
		var pose := RegEx.create_from_string('("pose":\\[(?:[^,\\]]+,){12})[^\\]]+')
		for place in ['0.0,0.1,0.05,-1.0', '1e12,0.0,0.0,1.0', '1e12,0.0,0.0,1e12']:
			out["its place %s" % place] = pose.sub(state, "${1}" + ",".join(Array(place.split(",")).map(func(x: String) -> String: return x if not '"pose":["' in state else '"%s"' % x)))
		out["200,000 walls crossed"] = RegEx.create_from_string('("walls":\\[)[^\\]]*').sub(state, "${1}" + ",".join(PackedStringArray(range(200000).map(func(k: int) -> String: return str(k % 3)))))
	return out


## The state's text with its drone in a piece thousands of times its size, or thousands of times within the one it's said
## to be in, on a map of copies: what's wrong with each, and the text. One may be a place on the map like another, with
## nothing about it, and is taken then; where each piece is within the last, one ended a follower's game and another hung it
func far_off(state: String, kind: String) -> Dictionary:
	var out := {}
	if kind == "ErCopies":
		for halvings in [1000, 4000, 100000]:
			out["%d halvings under its piece" % halvings] = RegEx.create_from_string('("exponent":)-?\\d+').sub(state, "${1}-%d" % halvings)
		for up in [4000, 30000, 1000000]:
			out["its piece %d up" % up] = RegEx.create_from_string('("up":)\\d+').sub(state, "${1}%d" % up)
	return out


func loaded(node: Node) -> bool:
	var waited := 0.0
	while waited < LOAD_LIMIT and not (node.has_flight() and node.flight_state() != ""):
		await get_tree().process_frame
		waited += get_process_delta_time()
	return waited < LOAD_LIMIT


func map_check() -> void:
	var map = main.map
	if not await loaded(map):
		check("the map loaded", false)
		return
	# The pilot's state at the start, and once its world is another
	var first: String = map.flight_state()
	var world := world_of(first)
	var second := first
	var waited := 0.0
	var scene: bool = map.get_class() == "ErScene"
	for i in range(SCENE_FRAMES if scene else 0):
		map.fly(-map.up() * SHARE * map.height(), get_process_delta_time())
		await get_tree().process_frame
		second = map.flight_state()
	while not scene and waited < WORLD_LIMIT and world_of(second) == world:
		var distance: float = map.ground_distance() if map.has_method("ground_distance") else map.height()
		map.fly(-map.up() * SHARE * distance, get_process_delta_time())
		await get_tree().process_frame
		waited += get_process_delta_time()
		second = map.flight_state()
	if scene:
		check("the pilot's drone moved", held_of(second) != held_of(first))
	elif not check_world(waited < WORLD_LIMIT, waited):
		return
	var follower = ClassDB.instantiate(map.get_class())
	follower.map_path = main.map_path
	add_child(follower)
	if not await loaded(follower):
		check("the follower's map loaded", false)
		follower.queue_free()
		return
	var taken: String = follower.follow(first)
	await get_tree().process_frame
	var before := held(follower)
	check("the first state taken", taken == "" and before == held_of(first), taken)
	var bad := {"without its drone's position": without(second, "position")}
	if map.get_class() == "ErMandelbrot":
		bad["without its look"] = without(second, "look")
	if scene:
		bad["with an object it hasn't got"] = with_no_such_object(second)
	bad.merge(absurd(second, map.get_class()))
	for what in bad:
		var began := Time.get_ticks_msec()
		taken = follower.follow(bad[what])
		await get_tree().process_frame
		var after := held(follower)
		var took := Time.get_ticks_msec() - began
		check("the next state %s: refused, the follower as it was" % what, taken != "" and after == before,
				"%s%s" % ["taken" if taken == "" else taken, "" if after == before else "; its state changed"])
		check("and that within a second", bad[what] != second and took < 1000, "%d ms" % took)
	var far := far_off(second, map.get_class())
	for what in far:
		var began := Time.get_ticks_msec()
		taken = follower.follow(far[what])
		for k in range(5):
			await get_tree().process_frame
		var took := Time.get_ticks_msec() - began
		check("the next state %s: %s, and that within a second" % [what, "taken" if taken == "" else "refused"], far[what] != second and took < 1000, "%d ms" % took)
	taken = follower.follow(second)
	await get_tree().process_frame
	check("the next state as it is: taken", taken == "" and held(follower) == held_of(second), taken)
	follower.queue_free()


func check_world(found: bool, waited: float) -> bool:
	check("the pilot's world another after %.1f s of flight at the surface" % waited, found)
	return found


## A state's world, in the endless rooms with the room it's in and where in it
func world_of(state: String) -> String:
	var read = JSON.parse_string(state)
	return "%s %s" % [read.get("world"), read.get("place")]


## What a state holds a follower to: its world and its drone's pose (the clip is the follower's own host's in part)
func held_of(state: String) -> String:
	var read = JSON.parse_string(state)
	if not (read is Dictionary and read.get("drone") is Dictionary):
		return ""
	var drone: Dictionary = read["drone"]
	return "%s %s %s %s %s %s" % [read.get("world"), read.get("place"), drone.get("position"), drone.get("orientation"), drone.get("frame"), drone.get("scale")]
