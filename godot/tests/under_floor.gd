extends Node
## A sphere map's floor or the Mandelbrot floor seen and selected from under it (main.gd --map=<one of them>
## --test=res://tests/under_floor.gd --profile=<a test's own> [--shots=<folder>], in a window; --headless leaves the
## pictures out): from under it only the frames and the sky were drawn, and as the floor was selected again there, the
## drone was put over it (found by the user's flight, 26 December 2026), where a surface map is the same from both
## sides. The test flies the map itself, straight down till the floor is all but flat, and, let go of, through it to as
## far under it as it was over it:
## - looking straight at the floor, the floor fills the picture (sphere_shader_check.gd has what it looks like there);
## - selected there, by a click or by Select Nearest, the drone stays where it is, and auto scale takes hold;
## - flown toward the floor, nearer by a tenth of its distance a frame, it stays under it, its size in step, the world's
##   loops going on; stepped through the floor, it's put back under it;
## - let go of, it flies out again.
## Prints a line a check and UNDER FLOOR PASS or FAIL.

const Args := preload("res://args.gd")
## The floor's share of the picture, straight at it, at least (a pixel more than LEVELS off without it is the floor's: the
## frames' feet reach through a sphere's)
const FILLED := 0.7
const LEVELS := 3
## Toward the floor, so many frames of this share of the distance
const NEARER := 0.1
const LOW_FRAMES := 60
const NEARER_FRAMES := 160
## A drone selected is moved less than this of its height
const MOVED := 0.02
const TURN_FRAMES := 900
const PICTURE_FRAMES := 12

var main: Node
var folder := ""
var failures := 0


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--shots="):
			folder = argument.trim_prefix("--shots=")
	run.call_deferred()


func check(what: String, ok: bool, detail := "") -> void:
	print("UNDER FLOOR %s: %s%s" % ["ok" if ok else "FAIL", what, "" if detail == "" else " (%s)" % detail])
	failures += 0 if ok else 1


## So many frames, the drone at rest, or with these controls held
func frames(count: int, keys := {}) -> void:
	for k in range(count):
		main.map.fly_controls(PackedFloat64Array(), keys, 1.0 / 60.0)
		await get_tree().process_frame
		main.camera.global_transform.basis = main.map.camera_basis()


## The view turned straight onto the floor by the sticks that turn it across and up (probed: the camera sits on the
## drone as the scene's rig has it), each by its angle in the camera's own frame (deselect_check.gd's turn_to())
func look_at_floor() -> void:
	var moves := {}
	for stick in ["yaw", "roll", "pitch"]:
		var before: Basis = main.map.camera_basis()
		await frames(10, {stick: 0.3})
		var view: Vector3 = -main.map.camera_basis().z
		moves[stick] = Vector2(view.dot(before.x), view.dot(before.y))
	var across := "yaw" if absf(moves["yaw"].x) > absf(moves["roll"].x) else "roll"
	var upward := "pitch" if absf(moves["pitch"].y) > absf(moves["roll"].y) else "roll"
	for k in range(TURN_FRAMES):
		var b: Basis = main.map.camera_basis()
		var way: Vector3 = -main.map.up()
		var angles := Vector2(rad_to_deg(atan2(way.dot(b.x), way.dot(-b.z))), rad_to_deg(atan2(way.dot(b.y), way.dot(-b.z))))
		if angles.length() < 2.0:
			break
		var held := {}
		held[across] = signf(moves[across].x) * signf(angles.x) * clampf(0.02 * absf(angles.x), 0.05, 0.5)
		held[upward] = signf(moves[upward].y) * signf(angles.y) * clampf(0.02 * absf(angles.y), 0.05, 0.5)
		await frames(1, held)
	await frames(30)


func selected() -> bool:
	return main.map.selected_name() != ""


## The picture after a few frames, saved as label if there's a folder to save to
func picture(label := "") -> PackedByteArray:
	RenderingServer.render_loop_enabled = true
	await frames(PICTURE_FRAMES)
	await RenderingServer.frame_post_draw
	var image := get_viewport().get_texture().get_image()
	RenderingServer.render_loop_enabled = false
	if folder != "" and label != "":
		DirAccess.make_dir_recursive_absolute(folder)
		image.save_png(folder.path_join(label + ".png"))
	image.convert(Image.FORMAT_RGB8)
	return image.get_data()


## The share of the picture that's the floor: the pixels that are another color without it
func floor_share(label: String) -> float:
	var with := await picture(label)
	var floor_node: VisualInstance3D = main.map.get_node("sphere" if main.map.has_node("sphere") else "floor")
	floor_node.layers = 0
	var without := await picture()
	floor_node.layers = 1
	var changed := 0
	for i in range(0, with.size(), 3):
		changed += int(maxi(absi(with[i] - without[i]), maxi(absi(with[i + 1] - without[i + 1]), absi(with[i + 2] - without[i + 2]))) > LEVELS)
	return changed / (with.size() / 3.0)


## Nearer the floor by NEARER of the distance a frame, so many frames; whether it's been on the same side all along
func nearer(count: int) -> bool:
	var over: bool = main.map.height() > 0.0
	var stayed := true
	for k in range(count):
		main.map.fly(-main.map.up() * NEARER * absf(main.map.height()), 1.0 / 60.0)
		await get_tree().process_frame
		stayed = stayed and (main.map.height() > 0.0) == over
	await frames(240)
	return stayed


## Let go of, and through the floor to the same distance on its other side
func through() -> void:
	main.ui.change("control_settings", "select_nearest", false)
	main.map.click_released()
	await frames(2)
	main.map.fly(-main.map.up() * 2.0 * absf(main.map.height()), 0.0)
	await frames(2)


func run() -> void:
	main.camera.set_process(false)
	main.gamepad.set_process(false)
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	var map = main.map
	var drawn := DisplayServer.get_name() != "headless"
	main.hud.visible = false
	main.show_text(false)
	# (nothing drawn but the pictures: where the processor draws, a frame takes it a while)
	RenderingServer.render_loop_enabled = false
	main.ui.change("control_settings", "select_nearest", false)
	main.ui.change("control_settings", "auto_deselect", true)
	main.ui.change("drone_physics", "gravity", 0.0)
	await frames(30)
	await nearer(LOW_FRAMES)
	await look_at_floor()
	if drawn:
		await picture("over")
	await through()
	check("let go of, through the floor", map.height() < 0.0 and not selected(), "height %s" % map.height())
	await look_at_floor()
	if drawn:
		var share: float = await floor_share("under")
		check("the floor from under it", share > FILLED, "%.0f%% of the picture" % (100.0 * share))
	for way in ["a click", "Select Nearest"]:
		main.map.click_released()
		await frames(2)
		var height: float = map.height()
		if way == "a click":
			map.select_center()
		else:
			main.ui.change("control_settings", "select_nearest", true)
		await frames(2)
		check("selected by %s" % way, selected())
		check("%s leaves the drone where it is" % way, absf(map.height() / height - 1.0) < MOVED, "height %s, was %s" % [map.height(), height])
		main.ui.change("control_settings", "select_nearest", false)
	await frames(240)
	var size: float = map.drone_scale() / map.height()
	var loops := RegEx.create_from_string("(-?\\d+) loops")
	var before := int(loops.search(map.stats()).get_string(1))
	var stayed: bool = await nearer(NEARER_FRAMES)
	check("flown toward the floor, under it all the way", stayed and map.height() < 0.0, "height %s" % map.height())
	check("the world's loops go on", int(loops.search(map.stats()).get_string(1)) > before, map.stats())
	check("its size in step with its height", absf(map.drone_scale() / map.height() / size - 1.0) < 0.1,
		"%s of its height, was %s" % [map.drone_scale() / map.height(), size])
	map.fly(-map.up() * 1.5 * absf(map.height()), 1.0 / 60.0)
	await frames(2)
	check("stepped through the floor, put back under it", map.height() < 0.0, "height %s" % map.height())
	if drawn:
		var share: float = await floor_share("deep")
		check("the floor from under it, deep down", share > FILLED, "%.0f%% of the picture" % (100.0 * share))
	await through()
	check("let go of, out again", map.height() > 0.0, "height %s" % map.height())
	print("UNDER FLOOR %s" % ("PASS" if failures == 0 else "FAIL (%d)" % failures))
	get_tree().quit()
