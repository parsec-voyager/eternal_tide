extends Node
## Whether a surface map's shaders all have their pipelines by its first picture (main.gd --map=<a surface map>
## --test=res://tests/late_pipelines.gd --profile=<a test's own> [--rounds=<n>, default 2] [--down=<levels, default 6>];
## in a window, or in the headset via tools/quest_test.sh): a pipeline is made at its shader's first draw and the frame
## waits for it, 0.1 to 0.35 s in the headset right after an install (the first supertiles of the user's dives, 22
## December 2026). The drone goes down DOWN levels, glides along the surface, climbs back, ROUNDS times, then goes
## through the surface. Every frame a mesh's pipeline came after the first picture is printed, with where the flight was
## and how long that frame took: LATE PIPELINES PASS if none did, else FAIL. (The renderer's own counts, less its
## special versions: those are made behind the frames.)

const Args := preload("res://args.gd")
## The first picture's frames, not counted
const FIRST := 5
const RATE := 0.2
const GLIDE := 60
const HOPS := 8

var main: Node
var rounds := 2
var down := 6
var part := "start"
var pipelines := 0
var counting := false
var late: Array = []


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--rounds="):
			rounds = int(argument.trim_prefix("--rounds="))
		elif argument.begins_with("--down="):
			down = int(argument.trim_prefix("--down="))
	run.call_deferred()


## The pipelines made so far as a mesh or its surface was added and at a draw
func made() -> int:
	return (RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_MESH)
		+ RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_SURFACE)
		+ RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_DRAW))


func _process(delta: float) -> void:
	var now := made()
	if counting and now != pipelines:
		late.append("%s (n %d): %d, the frame %.0f ms" % [part, depth(), now - pipelines, 1000.0 * delta])
	pipelines = now


func depth() -> int:
	return int(String(main.map.stats()).split(" ")[1])


func fly(by: Vector3) -> void:
	main.map.fly(by, 1.0 / 60.0)
	await get_tree().process_frame


func wait(frames: int) -> void:
	for i in range(frames):
		await fly(Vector3.ZERO)


func glide() -> void:
	for i in range(GLIDE):
		var up: Vector3 = main.map.up()
		var ahead: Vector3 = up.cross(Vector3.RIGHT if absf(up.x) < 0.9 else Vector3.UP).normalized()
		await fly(ahead * 0.1 * main.map.height())


func run() -> void:
	main.camera.set_process(false)
	main.gamepad.set_process(false)
	while main.load_hold >= 0.0 or main.map.loading():
		await get_tree().process_frame
	await wait(FIRST)
	var first := made()
	counting = true
	var map = main.map
	var top: float = map.height()
	var deepest := 0
	for r in range(rounds):
		part = "round %d down" % (r + 1)
		var frames := 0
		while depth() < down and frames < 600:
			await fly(-map.up() * RATE * map.height())
			frames += 1
		deepest = maxi(deepest, depth())
		part = "round %d low" % (r + 1)
		await glide()
		part = "round %d up" % (r + 1)
		frames = 0
		while map.height() < top and frames < 600:
			await fly(map.up() * RATE * map.height())
			frames += 1
	# (let go, through the surface and selected again from inside, as surface_under_design.gd's --inside: the frames have
	# a shader of their own from there. A thin part gone out of again is gone on along to the next.)
	part = "under the surface"
	main.ui.change("control_settings", "auto_deselect", true)
	for k in range(14):
		await fly(-map.up() * RATE * map.height())
	var into: Vector3 = -map.up()
	var under := false
	for hop in range(HOPS):
		main.ui.change("control_settings", "select_nearest", false)
		map.click_released()
		await fly(Vector3.ZERO)
		await fly(into * 1.3 * map.height())
		main.ui.change("control_settings", "select_nearest", true)
		await wait(60)
		if map.under():
			under = true
			break
	counting = false
	for line in late:
		print("LATE PIPELINES ", line)
	# (a flight that never got down, or never under, drew none of the shaders for there: no verdict on them)
	var verdict := "PASS" if late.is_empty() and deepest >= down and under else "FAIL"
	print("LATE PIPELINES %s: %d frames with one after the first picture (its own: %d), down to n %d of %d, %s" % [
		verdict, late.size(), first, deepest, down, "under the surface" if under else "NEVER under the surface"])
	print("XR LATE PIPELINES DONE")
	if Args.user().has("--quit-after") or main.xr == null:
		get_tree().quit()
