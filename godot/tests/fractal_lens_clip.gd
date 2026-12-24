extends Node
## The lens clip held out over a fractal of one surface (main.gd --map=<a .march.json or a .copies.json>
## --test=res://tests/fractal_lens_clip.gd --profile=<a test's own>, --headless too): the drone stays where it is. Its
## floor keeps it a share of the clip start off the surface, so that the near plane never cuts it; by the clip start as
## held out, near the surface, that was more than the distance: the floor pushed the drone away, auto scale grew it, the
## clip start with it, and so on (24 December 2026: 17 times as high over the sponge in three seconds, and among the
## Cantor cubes thrown from speck to speck). Prints LENS CLIP PASS or FAIL.

const SECONDS := 3.0
## The clip start gets this near the surface at the least, or the control wasn't held: Bounded stops it short of it
const REACHED := 0.5
const STILL := 1.0e-6

var main: Node
var holding := false


func _ready() -> void:
	main = get_parent()
	# (after the controls are read, before fly.gd uses them: tests/xr_panel.gd's way)
	process_priority = -5
	run.call_deferred()


func _process(_delta: float) -> void:
	if holding:
		main.camera.extra = {"lens_clip": 0.5}


func wait(seconds: float) -> void:
	var left := seconds
	while left > 0.0:
		await get_tree().process_frame
		left -= get_process_delta_time()


func run() -> void:
	var map = main.map
	main.gamepad.set_process(false)
	main.camera.drone = true
	main.ui.change("control_settings", "auto_scale", true)
	main.ui.change("control_settings", "bounded", true)
	main.ui.change("drone_physics", "gravity", 0.0)
	await wait(0.5)
	var height: float = map.height()
	holding = true
	await wait(SECONDS)
	holding = false
	main.camera.extra = {}
	await wait(0.2)
	var clip: float = JSON.parse_string(map.flight_state())["drone"]["clip"][0].to_float()
	var moved := absf(map.height() / height - 1.0)
	var reached := clip / height
	var passed := moved < STILL and reached > REACHED and reached < 1.0
	print("LENS CLIP %s: %.7f of its height nearer or further, the clip start out to %.2f of it" % [
		"PASS" if passed else "FAIL", moved, reached])
	get_tree().quit(0 if passed else 1)
