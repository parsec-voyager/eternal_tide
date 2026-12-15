extends Node
## The HUD's quad layers with the lens clip pushed far out, and the gimbals' deadzones with a radio flying (main.gd
## --map=<a map> --test=res://tests/xr_hud_far.gd --profile=<a test's own>; tools/quest_test.sh): the user's Earth
## flight of 15 December 2026, "crosshairs disappear after i expand lens clip length enough, and gimbal deadzones dont
## show". Fly With the radio (joypad), the crosshairs, gimbals and deadzones on; the Lens Clip control held out in
## STEPS steps. Each step the HUD's distance and the crosshairs' layer's (room meters) printed, and a picture taken
## (XR SHOT hudfar_<k>): the crosshairs are at each eye's middle, the gimbals' deadzone bands on their squares.
## In-app checks (XR HUDFAR PASS or FAIL): the crosshairs' layer shown and no further than QUAD_FAR (xr.gd), the
## deadzones drawn with the radio flying (the shapes of the screen layer's gimbals count their bands).

const STEPS := 6

var main: Node
var failures := 0
var pushing := 0.0


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	# (after xr.gd's controls, -10, before fly.gd reads them, 0)
	process_priority = -5
	run.call_deferred()


func _process(_delta: float) -> void:
	if pushing != 0.0:
		main.camera.extra["lens_clip"] = pushing


func wait(seconds: float) -> void:
	await get_tree().create_timer(seconds).timeout


func check(what: String, ok: bool, got = null) -> void:
	print("XR HUDFAR %s: %s" % ["ok" if ok else "WRONG (%s)" % str(got), what])
	if not ok:
		failures += 1


func layers(k: int) -> void:
	var xr = main.xr
	var cross: Vector3 = xr.cross_layer.transform.origin - xr.head.transform.origin
	var far: float = xr.get_script().get_script_constant_map().get("QUAD_FAR", INF)
	var bands: int = xr.get("deadzone_bands") if xr.get("deadzone_bands") != null else -1
	check("step %d: the HUD %s m off (the clip start), the crosshairs' layer %s m off, shown %s, %d deadzone bands" % [
		k, String.num_scientific(xr.hud_distance()), String.num_scientific(cross.length()), str(xr.cross_layer.visible), bands],
		xr.cross_layer.visible and cross.length() <= far * 1.001 and bands > 0,
		[cross.length(), xr.cross_layer.visible, bands])
	print("XR SHOT hudfar_%d" % k)


func run() -> void:
	# (the headset's log is followed from a few seconds in)
	await wait(9.0)
	var ui = main.ui
	ui.change("app", "fly_with", "joypad")
	ui.change("control_settings", "bounded", false)
	ui.change("drone_physics", "gravity", 0.0)
	for switch in ["crosshairs", "gimbals", "deadzones"]:
		ui.change("drone_hud", switch, true)
	await wait(2.0)
	layers(0)
	await wait(3.0)
	for k in range(STEPS):
		pushing = 1.0
		await wait(1.0)
		pushing = 0.0
		await wait(1.5)
		layers(k + 1)
		await wait(3.0)
	print("XR HUDFAR %s: %d wrong" % ["PASS" if failures == 0 else "FAIL", failures])
	print("XR HUDFAR DONE")
