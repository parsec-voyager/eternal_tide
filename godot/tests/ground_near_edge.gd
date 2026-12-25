extends Node
## The ground ends where the view begins (main.gd --map=<a flat map: plane_penrose_frames>
## --test=res://tests/ground_near_edge.gd --profile=<a test's own> [--out=<folder>: its pictures], in a window). The lens
## clip pushed out, both planes (Bounded off), till the view begins PAST of the drone's heights off; then the view to
## the horizon is drawn with the map's own surface alone and with nothing. The ground's near edge is a line there, as far
## down the picture as the ground is PAST heights off, and the surface ends at it, not under it. The surface is drawn pushed
## back, behind the levels, by more the older it is and the further it reaches, and the renderer cut it by its pushed
## depth: it went on under the levels' edge, a dark strip half as tall as the ground (24 December 2026). Prints
## NEAR EDGE PASS or FAIL.

const PAST := 4.0
## How far under the edge the surface may go, and how much of the ground over it is to be there (shares of the way from the
## horizon to the edge)
const UNDER := 0.03
const THERE := 0.95
## Two pixels differ when their channels are this far apart in all
const DIFFERS := 0.06

var main: Node
var folder := ""
var held := {}


func _ready() -> void:
	main = get_parent()
	for argument in preload("res://args.gd").user():
		if argument.begins_with("--out="):
			folder = argument.trim_prefix("--out=")
	# (after the controls are read, before fly.gd uses them: tests/fog_lens_clip.gd's way)
	process_priority = -5
	run.call_deferred()


func _process(_delta: float) -> void:
	if not held.is_empty():
		main.camera.extra = held.duplicate()


func frames(n: int) -> void:
	for i in range(n):
		await get_tree().process_frame


## Everything the map draws in the camera's layers or out of them, but for its own surface (`surface`: in them or not)
func show_map(node: Node, surface: bool) -> void:
	for child in node.get_children():
		if child is VisualInstance3D:
			child.layers = 1 if surface and child.name in ["PlainWhole", "PlainNear"] else 0
		show_map(child, surface)


func picture(surface: bool, called: String) -> Image:
	show_map(main.map, surface)
	await frames(2)
	await RenderingServer.frame_post_draw
	var image: Image = get_viewport().get_texture().get_image()
	if folder != "":
		image.save_png(folder.path_join("near_edge_%s.png" % called))
	return image


func done(passed: bool, what: String) -> void:
	print("NEAR EDGE %s: %s" % ["PASS" if passed else "FAIL", what])
	get_tree().quit()


func run() -> void:
	var map = main.map
	main.gamepad.set_process(false)
	main.hud.visible = false
	main.ui.change("control_settings", "bounded", false)
	main.ui.change("control_settings", "lens_clip_factor", 8.0)
	main.ui.change("drone_physics", "gravity", 0.0)
	main.camera.drone = true
	await frames(60)
	held = {"lens_clip": 1.0}
	var tries := 0
	while map.clip_start() < PAST * map.height() and tries < 3000:
		tries += 1
		await get_tree().process_frame
	held = {}
	main.camera.extra = {}
	await frames(20)
	var past: float = map.clip_start() / map.height()
	if past < PAST or past > 4.0 * PAST:
		done(false, "the view begins %.2f of the drone's heights off, not %.0f or a little more" % [past, PAST])
		return
	main.camera.set_process(false)
	var up: Vector3 = map.up()
	var ahead: Vector3 = up.cross(Vector3.RIGHT if absf(up.x) < 0.9 else Vector3.UP).normalized()
	main.camera.global_transform.basis = Basis.looking_at(ahead, up)
	# (the surface built for the clip planes as they are now)
	await frames(90)
	var with := await picture(true, "surface")
	var without := await picture(false, "nothing")
	# The rows, from the horizon (the picture's middle) down, where most of the row is the surface; the edge a view that
	# begins `past` heights off has the ground at
	var size := with.get_size()
	var middle := 0.5 * size.y
	var edge: float = middle * main.camera.get_camera_projection().y.y / (map.clip_start() / map.height())
	var lowest := 0
	var there := 0
	for y in range(ceili(middle), size.y):
		var found := 0
		for x in range(0, size.x, 8):
			var a := with.get_pixel(x, y)
			var b := without.get_pixel(x, y)
			if absf(a.r - b.r) + absf(a.g - b.g) + absf(a.b - b.b) > DIFFERS:
				found += 1
		if found * 16 > size.x:
			lowest = y + 1 - ceili(middle)
			if lowest <= edge:
				there += 1
	done(lowest <= edge * (1.0 + UNDER) + 1.0 and there >= THERE * edge - 1.0,
		"the view begins %.2f heights off, the ground's edge %.1f rows under the horizon; the map's own surface to row %d, on %d of the rows over the edge" % [past, edge, lowest, there])
