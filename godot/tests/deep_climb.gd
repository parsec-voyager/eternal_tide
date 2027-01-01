extends Node
## A fast climb out of a deep dive with the drone grown by hand (main.gd --map=<a surface map>
## --test=res://tests/deep_climb.gd --surface-every=0 --profile=<a test's own>, --headless too, at --fixed-fps 60; the
## map's own surface is built each frame, or the dive is held up by it the more the faster the machine is): the world
## comes up with the drone, however fast it grows. It came up a level a frame at the most, and a drone grown to 15 times
## what its height makes it left it behind within a second: its height came to 10^12 of the map's units here, and the map
## was gone from the view for seconds (for two in the user's flight of 28 December 2026). Prints DEEP CLIMB PASS or FAIL.

const THRUST := 30.0
const WARM_UP := 20
## How much bigger the drone is made than its height makes it (log10), and the seconds down at the most, up, and at rest
## after
const GROWN := 1.2
const GROW_MOST := 15.0
const DOWN_MOST := 15.0
const UP := 5.0
const REST := 3.0
## The most the height may come to while the world has levels left to come up (map units, log10): 1.6 with the world
## keeping up, 10 to 12 when it didn't
const MOST := 4.0
## How deep the dive goes from where the map starts (levels): from 100 or so the climb passed with the world left behind
const DEEP := 300

var main: Node
var worst := -INF
var at := ""
var started := 0
var deep := 0
var flown := 0.0


func _ready() -> void:
	main = get_parent()
	process_priority = 1000
	run.call_deferred()


## log10 of the height over the drone's size
func ratio() -> float:
	return (log(main.map.height()) - log(main.map.drone_scale())) / log(10.0)


## The levels the world is down ("n <levels> (...")
func levels() -> int:
	return int(main.map.stats().get_slice(" ", 1))


func fly(held: Callable, seconds: float, phase: String, down := INF) -> void:
	var left := seconds
	while left > 0.0 and deep < down:
		main.camera.held = held.call()
		await get_tree().process_frame
		left -= get_process_delta_time()
		flown += get_process_delta_time()
		var level := levels()
		deep = maxi(deep, level - started)
		if level == 0:
			continue
		var height: float = log(maxf(main.map.height(), 1e-300)) / log(10.0)
		if not is_finite(height) or height > worst:
			worst = height if is_finite(height) else INF
			at = "%.2f s in, the %s, %d levels left" % [flown, phase, level]


## Full thrust straight to the surface (-1) or away from it (1), however the drone is turned
func thrust(way: float) -> Dictionary:
	var to: Vector3 = main.map.camera_basis().orthonormalized().inverse() * (main.map.up() * way)
	return {"thrust": THRUST, "thrust_x": to.x, "thrust_y": to.y, "thrust_z": to.z}


func run() -> void:
	while main.map == null or main.load_hold >= 0.0 or main.map.height() <= 0.0:
		await get_tree().process_frame
	for _i in WARM_UP:
		await get_tree().process_frame
	main.gamepad.set_process(false)
	main.camera.drone = true
	main.ui.change("control_settings", "auto_scale", true)
	main.ui.change("drone_physics", "gravity", 0.0)
	var wanted := ratio() - GROWN
	while ratio() > wanted and flown < GROW_MOST:
		main.camera.held = {"scale": 1.0}
		await get_tree().process_frame
		flown += get_process_delta_time()
	var grown := ratio() <= wanted
	started = levels()
	await fly(thrust.bind(-1.0), DOWN_MOST, "dive", DEEP)
	await fly(thrust.bind(1.0), UP, "climb")
	await fly(func() -> Dictionary: return {"brake": 1.0}, REST, "rest")
	main.camera.held = {}
	var ok := grown and deep >= DEEP and worst <= MOST
	print("DEEP CLIMB %s: the height came to 10^%.1f map units (%s; 10^%.0f allowed), %d levels down%s"
		% ["PASS" if ok else "FAIL", worst, at, MOST, deep, "" if grown else ", the drone never grown"])
	get_tree().quit(0 if ok else 1)
