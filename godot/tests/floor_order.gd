extends Node
## The floor's levels are drawn finest first (main.gd --map=<a surface map> --test=res://tests/floor_order.gd
## --profile=<a test's own> [--speed=<share of the height a frame, 0.02>] [--frames=<n>] [--glide=<share sideways a
## frame>], in a window): the drone flown down toward the surface, selected, auto scale shrinking it through loops; each
## frame the levels shown with their draw order as their nodes' materials have it (floor_pushes(): the render_priority).
## The levels are ordered by the stencil: each marks the pixels it covers, and one drawn later is drawn only where none
## before it was, so a coarser level drawn before a finer one hides the finer one's design under its bars. ORDER PASS
## if in every frame a level with a bigger number (a finer one) has a smaller draw order, every level has one, and the
## map's own surface comes after them all; else the first few are printed. (16 December 2026: a substitution map's
## built levels were drawn first, whatever their size.) With --depth-floor, the floor drawn by depth, the old way, the
## levels' pushes are held too: a bigger push with a bigger number is a finer level behind a coarser one. (A level's
## number is its size, whatever world it was built in. From 9 to 11 December 2026 this held the pushes to the node's
## scale over k to the number instead, taken for the size, and the host ranked by that: both wrong together, the test
## passing on the very thing the user saw. What tells is the picture: tests/xr_loops.gd --only=floor in a fast dive,
## its pops.)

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
	var up: Vector3 = map.up()
	var ahead: Vector3 = up.cross(Vector3.RIGHT if absf(up.x) < 0.9 else Vector3.UP).normalized()
	var bad := 0
	var drawn_wrong := 0
	var read := 0
	var shown := 0
	var by_depth := Args.user().has("--depth-floor")
	for f in range(1, frames_total + 1):
		map.fly(-up * speed * map.height() + ahead * glide * map.height(), 1.0 / 60.0)
		await get_tree().process_frame
		var flat: PackedFloat64Array = map.floor_pushes()
		var levels := []
		for i in range(0, flat.size(), 4):
			levels.append([flat[i], flat[i + 1], flat[i + 2], flat[i + 3]])
		if levels.size() < 2:
			continue
		read += 1
		shown += levels.size()
		# (finest first: a bigger number, a smaller draw order, and by depth a smaller push)
		levels.sort_custom(func(a, b): return a[0] > b[0])
		var wrong := false
		var drawn := false
		var most := 0.0
		for i in range(levels.size()):
			most = maxf(most, levels[i][3])
			if levels[i][3] < 1.0:
				drawn = true
			if i == 0:
				continue
			var same: bool = levels[i][0] == levels[i - 1][0]
			if (same and levels[i][3] != levels[i - 1][3]) or (not same and levels[i][3] <= levels[i - 1][3]):
				drawn = true
			if by_depth and ((same and levels[i][1] != levels[i - 1][1]) or (not same and levels[i][1] <= levels[i - 1][1])):
				wrong = true
		if map.has_method("surface_priority") and map.surface_priority() >= 0 and map.surface_priority() <= most:
			drawn = true
		if wrong:
			bad += 1
			if bad <= 3:
				print("ORDER frame %d: (level, push, ln size) finest first: %s" % [f, str(levels.map(func(l): return [int(l[0]), snappedf(l[1], 0.00001), snappedf(l[2], 0.01)]))])
		if drawn:
			drawn_wrong += 1
			if drawn_wrong <= 3:
				print("ORDER frame %d drawn out of order: (level, draw order) finest first: %s, the surface's %d" % [f, str(levels.map(func(l): return [int(l[0]), int(l[3])])), map.surface_priority() if map.has_method("surface_priority") else -1])
	print("ORDER %d frames read (%d levels shown in all), %d with a level drawn out of order%s" % [read, shown, drawn_wrong, (", %d with a finer level pushed behind a coarser" % bad) if by_depth else ""])
	print("ORDER PASS" if bad == 0 and drawn_wrong == 0 and read > 100 else "ORDER FAIL")
	print("XR ORDER DONE")
	if Args.user().has("--quit-after") or main.xr == null:
		get_tree().quit()
