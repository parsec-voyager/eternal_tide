extends Node
## A drone far too big for where it is, on a map it bumps into (main.gd --map=<a .march, .copies, .rooms, .sphere or
## .mandelbrot map> --test=res://tests/point_drone.gd --profile=<a test's own> [--fixed] [--through] [--as-big],
## --headless too): it's a point. Grown by hand, it stays where it is; flown on, it flies on all the way, scaled down as
## it nears what's ahead of it, and with Auto Scale off it stops there; it never goes in; and the near plane stays short
## of the surface all along. It was kept a share of its size off every surface: in a gap narrower than that each wall
## threw it at the other, auto scale growing it for how far it was thrown, till it was out of the map or inside it (the
## user's flight in the Menger sponge, 25 December 2026). --fixed: with Auto Scale off.
## --through: the map starts it in a hole it looks along, and it flies out of that instead of at the nearest surface.
## --as-big: on a map that doesn't let it grow that much, it stays the size it is. Prints POINT DRONE PASS or FAIL.

const Args := preload("res://args.gd")
## Grown till its meter is this many times how far the surface is (it was kept 0.23 or 2.3 of its meters off)
const TOO_BIG := 200.0
const GROW_SECONDS := 12.0
const FLY_SECONDS := 4.0
## How far it may move meanwhile (its distance from the surface, loops left out), and what's still (drone m/s)
const STILL := 1.0e-6
const STOPPED := 1.0e-3
## The clip start's corners, in clip starts (the engine's CLIP_CORNER)
const CORNER := 2.3
## Flown through the hole, it's this many times as far from any surface as in it
const OUT := 10.0
## Flown at the surface, it's this much nearer at the end (powers of ten), and it stood still, moving less than this share
## of the way to the surface a second, for no longer than this
const NEARS := 1.0
const STANDS := 0.3
const FOR := 0.1

var main: Node
var extra := {}
var watching := false
## The distance from the surface a frame ago, how far off that it has been without flying, and what was seen wrong
var height := 0.0
var moved := 0.0
var cut := 0
var inside := 0
## Where it was a frame ago, and the map's own place then (a loop moves both), and for how long it has stood still
var place := Vector3.ZERO
var world := ""
var standing := 0.0
var stood := 0.0


func _ready() -> void:
	main = get_parent()
	# (after the controls are read, before fly.gd uses them: tests/xr_panel.gd's way)
	process_priority = -5
	run.call_deferred()


func _process(delta: float) -> void:
	if not watching:
		return
	main.camera.extra = extra
	var now: float = main.map.height()
	# (a loop scales the map by a power of two)
	var step := absf(log(now / height) / log(2.0)) if now > 0.0 and height > 0.0 else INF
	moved += absf(step - roundf(step)) if is_finite(step) else 1.0
	if extra.has("thrust"):
		stand(delta, maxf(now, height))
	height = now
	# (in a solid fractal there's no nearest surface, and the height is the DRONE_HEIGHT the drone has with none, to the last
	# digits: flown out of a hole its size goes through 0.1 as well, and within the 1e-5 of is_equal_approx() it was taken for
	# inside now and then, on GitHub's Mac on 27 December 2026)
	inside += int(not now > 0.0 or (extra.has("thrust") and absf(size() - 0.1) < 1.0e-12))
	cut += int(main.map.clip_start() * CORNER > now * (1.0 + STILL))


## Whether it has moved in this frame, by how far the surface is
func stand(delta: float, off: float) -> void:
	var state: Dictionary = JSON.parse_string(main.map.flight_state())
	var at: Array = state["drone"]["position"]
	var now := Vector3(float(at[0]), float(at[1]), float(at[2]))
	var where := str(state["world"])
	if where == world:
		standing = standing + delta if now.distance_to(place) < STANDS * off * delta else 0.0
		stood = maxf(stood, standing)
	place = now
	world = where


func wait(seconds: float) -> void:
	var left := seconds
	while left > 0.0:
		await get_tree().process_frame
		left -= get_process_delta_time()


func size() -> float:
	return main.map.drone_scale() / main.map.height()


## How far the surface is (a power of ten, meters: a map's loops left out)
func altitude() -> float:
	return float(JSON.parse_string(main.map.flight_state())["drone"]["readings"]["altitude"])


func run() -> void:
	while main.map == null or main.load_hold >= 0.0 or main.map.height() <= 0.0:
		await get_tree().process_frame
	var words := Args.user()
	var big := 0.0 if words.has("--as-big") else TOO_BIG
	main.gamepad.set_process(false)
	main.camera.drone = true
	main.ui.change("control_settings", "auto_scale", not words.has("--fixed"))
	main.ui.change("control_settings", "bounded", true)
	main.ui.change("drone_physics", "gravity", 0.0)
	await wait(0.5)
	height = main.map.height()
	watching = true
	extra = {"scale": 1.0}
	var left := GROW_SECONDS
	while left > 0.0 and size() < big:
		await get_tree().process_frame
		left -= get_process_delta_time()
	extra = {}
	await wait(0.5)
	var grown := size()
	var drift := moved
	var before: float = main.map.height()
	# (straight at the nearest surface, in the drone camera's own axes, or ahead)
	var up: Vector3 = main.map.up() if main.map.has_method("up") else Vector3.UP
	var way: Vector3 = Vector3.FORWARD if words.has("--through") else -(up * main.camera.global_transform.basis.orthonormalized())
	extra = {"thrust": 50.0, "thrust_x": way.x, "thrust_y": way.y, "thrust_z": way.z}
	var above := altitude()
	await wait(FLY_SECONDS)
	var nearer := above - altitude()
	var after: float = main.map.height()
	var speed: float = main.map.velocity().length()
	watching = false
	main.camera.extra = {}
	var flown := speed < STOPPED and after < before * (1.0 + STILL)
	if not words.has("--fixed"):
		# (through a hole that happens to be ahead it's no nearer for a while, but it flies)
		flown = nearer > NEARS and stood < FOR
	if words.has("--through"):
		flown = after > OUT * before
	var passed := grown > 0.9 * big and drift < STILL and flown and cut == 0 and inside == 0
	print("POINT DRONE %s: %.0f times too big it moved %.7f doublings; flown on, from %s to %s off the surface (%.1f powers of ten nearer), %.2f s of it standing still, at %.4f m/s; %d frames with the near plane past the surface, %d inside it" % [
		"PASS" if passed else "FAIL", grown, drift, String.num_scientific(before), String.num_scientific(after),
		nearer, stood, speed, cut, inside])
	get_tree().quit(0 if passed else 1)
