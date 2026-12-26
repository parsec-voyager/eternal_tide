extends Node
## A drone grown by hand all through a dive (main.gd --map=res://maps/menger.march.json --test=res://tests/grown_dive.gd
## --profile=<a test's own>, --headless too, on any map it bumps into), at the headset's clip start: it flies on at full
## throttle, however big it's made, and shrunk again it slows down. Once it was too big for how near the surface was (2.3
## of its meters in the headset), what it flew at stopped it, and it stood still in the middle of the dive till it was
## shrunk (the user's flight in the Menger sponge, 26 December 2026). Prints GROWN DIVE PASS or FAIL.

## The clip start in the headset (drone meters), and how many of them off the surface the drone is too big from
const CLIP := 1.0
const CORNER := 2.3
const THRUST := 30.0
const GROW_SECONDS := 4.0
const SHRINK_SECONDS := 4.0
## Too big for so long at the least, or nothing was tried
const LEAST_BIG := 1.0
## Standing still: less than this share of the way to the surface a second, for longer than this
const STILL := 0.3
const FOR := 0.1
## Shrunk, a meter of it is at the most this share of what's too big, on the last frame
const SHRUNK := 0.5

var main: Node
var extra := {}
## The drone's place and how far the surface is, a frame ago, and the map's own place then (a loop moves both)
var place := Vector3.ZERO
var height := 0.0
var world := ""
var standing := 0.0
var stood := 0.0
var big := 0.0


func _ready() -> void:
	main = get_parent()
	# (after the controls are read, before fly.gd uses them: tests/xr_panel.gd's way)
	process_priority = -5
	run.call_deferred()


func _process(_delta: float) -> void:
	main.camera.extra = extra


## How big the drone is, as a share of what's too big for how far the surface is
func size() -> float:
	return main.map.drone_scale() * CLIP * CORNER / main.map.height()


func fly(seconds: float) -> void:
	var left := seconds
	while left > 0.0:
		await get_tree().process_frame
		var delta := get_process_delta_time()
		left -= delta
		var state: Dictionary = JSON.parse_string(main.map.flight_state())
		var at: Array = state["drone"]["position"]
		var now := Vector3(float(at[0]), float(at[1]), float(at[2]))
		var where := str(state["world"])
		big += delta if size() > 1.0 else 0.0
		if where == world:
			var share: float = now.distance_to(place) / delta / maxf(height, main.map.height())
			standing = standing + delta if share < STILL else 0.0
			stood = maxf(stood, standing)
		place = now
		height = main.map.height()
		world = where


func run() -> void:
	while main.map == null or main.load_hold >= 0.0 or main.map.height() <= 0.0:
		await get_tree().process_frame
	main.gamepad.set_process(false)
	main.camera.drone = true
	main.ui.change("control_settings", "auto_scale", true)
	main.ui.change("drone_physics", "gravity", 0.0)
	main.map.set_clip_start(CLIP)
	extra = {"thrust": THRUST}
	await fly(1.0)
	standing = 0.0
	stood = 0.0
	extra["scale"] = 1.0
	await fly(GROW_SECONDS)
	var held := stood
	extra["scale"] = -1.0
	await fly(SHRINK_SECONDS)
	var shrunk := size()
	main.camera.extra = {}
	var passed := big > LEAST_BIG and held <= FOR and shrunk < SHRUNK
	print("GROWN DIVE %s: %.1f s too big for how near the surface was, stood still for %.2f s at the longest as it grew; shrunk, a meter of it is %.3f of what's too big there" % [
		"PASS" if passed else "FAIL", big, held, shrunk])
	get_tree().quit(0 if passed else 1)
