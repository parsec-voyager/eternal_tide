extends Node
## The lens clip held out over a map the drone's kept off the surface of (main.gd --map=<a .march, .copies, .rooms,
## .sphere, .mandelbrot or .earth map> --test=res://tests/fractal_lens_clip.gd --profile=<a test's own> [--camera],
## --headless too): the drone stays where it is. Its floor keeps it a share of the clip start off the surface, so that the
## near plane never cuts it; by the clip start as held out, near the surface, that was more than the distance: the floor
## pushed the drone away, auto scale grew it, the clip start with it, and so on (24 December 2026: 17 times as high over
## the sponge in three seconds, and among the Cantor cubes thrown from speck to speck; the review of 25 December: 86 times
## as high over a sphere and the Mandelbrot floor in two, and in the endless rooms from room to room for as long as it was
## held). With --camera the Camera control is held up instead, for longer, with the clip start growing with it: nothing in
## the rooms may throw the drone then either. Prints LENS CLIP PASS or FAIL.

const Args := preload("res://args.gd")
const SECONDS := 3.0
## The Camera control's: 512 times the drone's own size
const CAMERA_SECONDS := 9.0
## The clip start gets this near the surface at the least, or the control wasn't held: Bounded stops it short of it
const REACHED := 0.5
const STILL := 1.0e-6

var main: Node
var control := "lens_clip"
var holding := false


func _ready() -> void:
	main = get_parent()
	# (after the controls are read, before fly.gd uses them: tests/xr_panel.gd's way)
	process_priority = -5
	run.call_deferred()


func _process(_delta: float) -> void:
	if holding:
		main.camera.extra = {control: 1.0 if control == "camera" else 0.5}


func wait(seconds: float) -> void:
	var left := seconds
	while left > 0.0:
		await get_tree().process_frame
		left -= get_process_delta_time()


func run() -> void:
	while main.map == null or main.load_hold >= 0.0 or main.map.height() <= 0.0:
		await get_tree().process_frame
	var map = main.map
	if Args.user().has("--camera"):
		control = "camera"
	main.gamepad.set_process(false)
	main.camera.drone = true
	main.ui.change("control_settings", "auto_scale", true)
	main.ui.change("control_settings", "bounded", true)
	main.ui.change("drone_physics", "gravity", 0.0)
	await wait(0.5)
	var height: float = map.height()
	holding = true
	await wait(CAMERA_SECONDS if control == "camera" else SECONDS)
	holding = false
	main.camera.extra = {}
	await wait(0.2)
	var clip: float = JSON.parse_string(map.flight_state())["drone"]["clip"][0].to_float()
	var moved := absf(map.height() / height - 1.0)
	var reached := clip / height
	# (the camera's clip start isn't Bounded by the distance, only the control's)
	var passed := moved < STILL and reached > REACHED and (reached < 1.0 or control == "camera")
	print("LENS CLIP %s: %.7f of its height nearer or further, the clip start out to %.2f of it" % [
		"PASS" if passed else "FAIL", moved, reached])
	get_tree().quit(0 if passed else 1)
