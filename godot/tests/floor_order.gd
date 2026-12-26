extends Node
## The floor's levels are drawn finest first (main.gd --map=<a surface map> --test=res://tests/floor_order.gd
## --profile=<a test's own> [--speed=<share of the height a frame, 0.02>] [--frames=<n>] [--glide=<share sideways a
## frame>], in a window): the drone flown down toward the surface, selected, auto scale shrinking it through loops; each
## frame the levels shown with their draw order as their nodes' materials have it (floor_drawn(): the render_priority).
## The levels are ordered by the stencil: each marks the pixels it covers, and one drawn later is drawn only where none
## before it was, so a coarser level drawn before a finer one hides the finer one's design under its bars. ORDER PASS
## if in every frame a level with a bigger number (a finer one) has a smaller draw order, every level has one, and the
## map's own surface comes after them all; else the first few are printed. (16 December 2026: a substitution map's
## built levels were drawn first, whatever their size.) (A level's number is its size, whatever world it was built in.
## From 9 to 11 December 2026 this held the levels' order to the node's scale over k to the number instead, taken for
## the size, and the host ranked by that: both wrong together, the test passing on the very thing the user saw. What
## tells is the picture: tests/xr_loops.gd --only=floor in a fast dive, its pops.)

const Args := preload("res://args.gd")

var main: Node
var speed := 0.02
var glide := 0.0
var frames_total := 1800


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--speed="):
			speed = float(argument.trim_prefix("--speed="))
		elif argument.begins_with("--frames="):
			frames_total = int(argument.trim_prefix("--frames="))
		elif argument.begins_with("--glide="):
			glide = float(argument.trim_prefix("--glide="))
	run.call_deferred()


func run() -> void:
	main.camera.set_process(false)
	main.gamepad.set_process(false)
	var map = main.map
	for i in range(60):
		map.fly_controls(PackedFloat64Array(), {}, 1.0 / 60.0)
		await get_tree().process_frame
	# (no way is up until the map's first surface is in, 0.7 s on the smooth Darb torus: the drone stood still)
	for i in range(1800):
		if map.up() != Vector3.ZERO:
			break
		map.fly_controls(PackedFloat64Array(), {}, 1.0 / 60.0)
		await get_tree().process_frame
	var up: Vector3 = map.up()
	var ahead: Vector3 = up.cross(Vector3.RIGHT if absf(up.x) < 0.9 else Vector3.UP).normalized()
	var drawn_wrong := 0
	var read := 0
	var shown := 0
	for f in range(1, frames_total + 1):
		map.fly(-up * speed * map.height() + ahead * glide * map.height(), 1.0 / 60.0)
		await get_tree().process_frame
		# (each level: its number, the log of its size over its number's, its draw order)
		var flat: PackedFloat64Array = map.floor_drawn()
		var levels := []
		for i in range(0, flat.size(), 3):
			levels.append([flat[i], flat[i + 2]])
		if levels.size() < 2:
			continue
		read += 1
		shown += levels.size()
		# (finest first: a bigger number, a smaller draw order)
		levels.sort_custom(func(a, b): return a[0] > b[0])
		var wrong := false
		var most := 0.0
		for i in range(levels.size()):
			most = maxf(most, levels[i][1])
			if levels[i][1] < 1.0:
				wrong = true
			if i == 0:
				continue
			var same: bool = levels[i][0] == levels[i - 1][0]
			if (same and levels[i][1] != levels[i - 1][1]) or (not same and levels[i][1] <= levels[i - 1][1]):
				wrong = true
		if map.has_method("surface_priority") and map.surface_priority() >= 0 and map.surface_priority() <= most:
			wrong = true
		if wrong:
			drawn_wrong += 1
			if drawn_wrong <= 3:
				print("ORDER frame %d drawn out of order: (level, draw order) finest first: %s, the surface's %d" % [f, str(levels.map(func(l): return [int(l[0]), int(l[1])])), map.surface_priority() if map.has_method("surface_priority") else -1])
	print("ORDER %d frames read (%d levels shown in all), %d with a level drawn out of order" % [read, shown, drawn_wrong])
	print("ORDER PASS" if drawn_wrong == 0 and read > 100 else "ORDER FAIL")
	print("XR ORDER DONE")
	if Args.user().has("--quit-after") or main.xr == null:
		get_tree().quit()
