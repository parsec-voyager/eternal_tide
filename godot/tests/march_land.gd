extends "res://tests/march_still.gd"
## A land's points on the graphics chip held against the processor's, by which the drone flies (main.gd --map=<a land's
## .march.json> --test=res://tests/march_land.gd --drone): the two work out the same ground by the same whole numbers
## (crates/godot/src/land.glsl, march::land::point), and a single point that differs is a wrong one: each level's are made
## from the one's before, so it would be twice as far off in the next, and the drone would stop in the air or go through
## the ground. And each cell of eight by eight points has its highest one told, by which rays pass over it: where that's
## another's, they go through the ground.
##
## The drone's put NEARER times nearer a place of its view DOWN times, each time another one, so along over the ground too,
## then back up the same way, and back to the start at once from the deepest. Then straight down by a tenth of the height
## SLOWLY times, staying at each: levels worked out ahead come to be drawn there with no new point worked out (they were
## drawn by other ground's highest points then, 2 January 2027). At each stop, once the picture has had a while, all the
## points that both have are compared, and all the cells drawn by. PASS if none is wrong, everywhere there were LEAST points
## or more, and back at the start at once the height is what it was, from the first frame on.

const DOWN := 18
const SLOWLY := 24
const LEAST := 30000
const WHERE: Array[Vector2] = [Vector2(0.5, 0.75), Vector2(0.35, 0.7), Vector2(0.65, 0.8)]
## Frames waited at a stop: enough for some levels, not for all; and for all of them
const WHILE := 4
const LONGER := 8

var least := 1 << 62
var stops := 0
var wrong := 0


func hold(what: String, frames: int) -> void:
	for i in frames:
		await RenderingServer.frame_post_draw
	var counted: PackedInt64Array = map.land_points()
	stops += 1
	if counted.is_empty():
		print("no points: not a land, or no graphics chip to ask")
		wrong += 1
		return
	least = mini(least, counted[0])
	if counted[1] + counted[3] > 0:
		wrong += 1
		print("%s: %d of %d points differ, the highest of %d of %d cells" % [what, counted[1], counted[0], counted[3],
			counted[2]])


func put(problem: String) -> void:
	if problem != "":
		print(problem)
		wrong += 1


func check() -> void:
	main = get_parent()
	map = main.map
	map.set_frozen(true)
	await hold("the start", WHILE)
	var states: Array[String] = [map.flight_state()]
	var high: float = map.height()
	for stop in DOWN:
		var at := WHERE[stop % WHERE.size()]
		var way := get_viewport().get_camera_3d().project_ray_normal(at * get_viewport().get_visible_rect().size)
		var far: float = map.meets(Vector3.ZERO, [way], [1.0e-4])[0]
		if far <= 0.0:
			# (past the ground: straight down then, half of how far that's sure to be clear)
			way = Vector3.DOWN
			far = 0.5 * map.clears(Vector3.ZERO, [way], [0.0])[0]
		put(go(states.back(), way * far))
		await hold("down %d" % stop, WHILE)
		states.append(map.flight_state())
	for back in DOWN:
		put(map.follow(states[DOWN - 1 - back]))
		await hold("up %d" % back, WHILE)
	put(map.follow(states[DOWN]))
	await hold("down at once", WHILE)
	put(map.follow(states[0]))
	await RenderingServer.frame_post_draw
	# (a little else: by a finer or a coarser level)
	if absf(map.height() / high - 1.0) > 0.02:
		print("up at once: %s high for %s" % [map.height(), high])
		wrong += 1
	await hold("up at once", WHILE)
	var state: Dictionary = JSON.parse_string(states[0])
	state["v"] = int(state["v"])
	for number in ["bits", "exponent"]:
		state["world"][number] = int(state["world"][number])
	for stop in SLOWLY:
		var drone: Dictionary = state["drone"]
		drone["position"][2] = String.num_scientific(float(drone["position"][2]) - 0.1 * map.height())
		drone["scale"] = String.num_scientific(float(drone["scale"]) * 0.9)
		for k in 2:
			drone["clip"][k] = String.num_scientific(float(drone["clip"][k]) * 0.9)
		put(map.follow(JSON.stringify(state)))
		await hold("slowly down %d" % stop, LONGER)
	var passed := wrong == 0 and least >= LEAST
	print("%s: %d stops, %d points at the least, %d things wrong" % [main.ui.name_of(main.map_path), stops, least, wrong])
	print("PASS" if passed else "FAIL")
	get_tree().quit(0 if passed else 1)
