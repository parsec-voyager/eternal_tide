extends "res://tests/march_still.gd"
## A land's points on the graphics chip held against the processor's, by which the drone flies (main.gd --map=<a land's
## .march.json> --test=res://tests/march_land.gd --drone): the two work out the same ground by the same whole numbers
## (crates/godot/src/land.glsl, march::land::point), and a single point that differs is a wrong one: each level's are made
## from the one's before, so it would be twice as far off in the next, and the drone would stop in the air or go through
## the ground. The drone's put NEARER times nearer a place of its view DOWN times, each time another one, so along over the
## ground too, and then back up the same way, and at each stop, once the picture has had a while, all the points that
## both have are compared. PASS if none differs, and everywhere there were LEAST of them or more.

const DOWN := 18
const LEAST := 30000
const WHERE: Array[Vector2] = [Vector2(0.5, 0.75), Vector2(0.35, 0.7), Vector2(0.65, 0.8)]
## Frames waited at a stop: enough for some levels, not for all
const WHILE := 4


func check() -> void:
	main = get_parent()
	map = main.map
	map.set_frozen(true)
	var least := 1 << 62
	var wrong := 0
	var stops := 0
	var states: Array[String] = []
	for stop in 2 * DOWN + 1:
		for i in WHILE:
			await RenderingServer.frame_post_draw
		var counted: PackedInt64Array = map.land_points()
		if counted.is_empty():
			print("FAIL: no points: not a land, or no graphics chip to ask")
			get_tree().quit(1)
			return
		least = mini(least, counted[0])
		wrong += counted[1]
		stops += 1
		if counted[1] > 0:
			print("stop %d: %d of %d points differ" % [stop, counted[1], counted[0]])
		if stop >= DOWN:
			if states.is_empty():
				break
			map.follow(states.pop_back())
			continue
		states.append(map.flight_state())
		var at := WHERE[stop % WHERE.size()]
		var way := get_viewport().get_camera_3d().project_ray_normal(at * get_viewport().get_visible_rect().size)
		var far: float = map.meets(Vector3.ZERO, [way], [1.0e-4])[0]
		if far <= 0.0:
			# (past the ground: straight down then, half of how far that's sure to be clear)
			way = Vector3.DOWN
			far = 0.5 * map.clears(Vector3.ZERO, [way], [0.0])[0]
		var problem := go(states.back(), way * far)
		if problem != "":
			print("FAIL: %s" % problem)
			get_tree().quit(1)
			return
	var passed := wrong == 0 and least >= LEAST
	print("%s: %d stops, %d points at the least, %d differ" % [main.ui.name_of(main.map_path), stops, least, wrong])
	print("PASS" if passed else "FAIL")
	get_tree().quit(0 if passed else 1)
