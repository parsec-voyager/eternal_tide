extends Node
## A click at a solid fractal's wall selects it (main.gd --map=<a .march.json> --test=res://tests/march_click.gd
## --profile=<a test's own> [--seed=<another dive's>], --headless too). A minute's wandering dive, and 6 times a second a
## click straight ahead, held against the engine's own marching of that ray (ErMarch.meets()): where it meets the wall by a
## finer pixel than a window's, the click has to select the fractal; where it meets nothing by a coarser one, to let go of
## it. Clicks used to look for the wall by shorter steps than the picture's and to want it a thousand times as near, and ran
## out of steps: 1 in 3 at the Mandelbulb's wall let go of it, more the deeper, and the drone flew on through it (the
## review of 25 December 2026). Prints a line and CLICK PASS or FAIL.

const Args := preload("res://args.gd")
const SECONDS := 60
## A finer pixel than any window's or headset's, and a coarser one (radians)
const FINE := 0.0002
const COARSE := 0.02
## How far of the view's depth a wall is looked for
const END := 0.95
## The share of the clicks at the sky that may be at the wall's horizon all the same: a ray along it runs out of steps, and
## counts as having met it, as in the picture
const HORIZON := 0.02

var main: Node


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func run() -> void:
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	var map: Node = main.map
	main.camera.set_process(false)
	# (headless, the window is 64 pixels wide, too wide a pixel to click by)
	get_window().size = Vector2i(1280, 720)
	# (let go by a click at the sky, it's selected again before the next frame is flown)
	map.set_setting("control_settings", "select_nearest", "true")
	var random := RandomNumberGenerator.new()
	random.seed = 5
	for argument in Args.user():
		if argument.begins_with("--seed="):
			random.seed = argument.trim_prefix("--seed=").to_int()
	var keys := {}
	var walls := 0
	var let_go := 0
	var skies := 0
	var taken := 0
	for i in 60 * SECONDS:
		if i % 45 == 0:
			keys = {
				"thrust": random.randf_range(20.0, 100.0),
				"yaw": random.randf_range(-0.6, 0.6),
				"pitch": random.randf_range(-0.6, 0.6),
			}
		# (toward the wall, whichever way the view has turned)
		var toward: Vector3 = map.camera_basis().inverse() * -map.up()
		keys.merge({"thrust_x": toward.x, "thrust_y": toward.y, "thrust_z": toward.z}, true)
		map.fly_controls(PackedFloat64Array(), keys, 1.0 / 60.0)
		await get_tree().process_frame
		if i % 10:
			continue
		var ahead: Vector3 = -map.camera_basis().z
		var far: PackedFloat64Array = map.meets(
			Vector3.ZERO, PackedVector3Array([ahead, ahead]), PackedFloat64Array([FINE, COARSE])
		)
		map.select_center()
		var hit: bool = map.selected_name() != ""
		# (a wall right at the view's end, all fog, may be on either side of it)
		if far[0] > END * main.camera.far:
			continue
		if far[0] >= 0.0:
			walls += 1
			let_go += int(not hit)
		elif far[1] < 0.0:
			skies += 1
			taken += int(hit)
	print("%d clicks at a wall, %d let go of it; %d at the sky, %d took it for a wall" % [walls, let_go, skies, taken])
	var passed := walls > 100 and skies > 20 and let_go == 0 and taken <= HORIZON * skies
	print("CLICK %s: %s" % ["PASS" if passed else "FAIL", map.stats()])
	get_tree().quit(0 if passed else 1)
