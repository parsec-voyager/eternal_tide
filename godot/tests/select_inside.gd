extends Node
## A solid fractal let go of, flown into and selected again there (main.gd --map=res://maps/mandelbulb.march.json
## --test=res://tests/select_inside.gd --profile=<a test's own>, --headless too), or by its surface, which is all
## cracks, with Auto Scale off: the drone flies on. Once a drone too big for its place was made a point, stopped by what
## it flies into alone, each move from inside met the surface where it began, and one from a crack its walls: it was
## held there for good, whatever the controls, in half the tries (26 December 2026). One by a single wall, in no crack
## yet, still was at times, or went so near one that it had no way up and the game flew no drone at all (27 December):
## each flight finds other places, so --seed=<n> has it always find the same, with --fixed-fps. --inside=<n>: so many
## begun inside at the least, or nothing was tried. Prints SELECT INSIDE PASS or FAIL.

const Args := preload("res://args.gd")
## So many times let go of
const TRIES := 24
## Let go of, taken this far off (of its scale) first, then to its surface and on, up to so many times as far
const OFF := 3.0
const FARTHEST := 2.5
## Flown on this way and that so many times, so many frames each: that it moves, of its scale
const PUSHES := 6
const FRAMES := 12
const MOVES := 0.02
## Its height inside, where there's nothing to measure to (of its scale: solid.rs)
const INSIDE := 10.0

var main: Node
var extra := {}
var rng := RandomNumberGenerator.new()
var least_inside := 4


func _ready() -> void:
	main = get_parent()
	# (after the controls are read, before fly.gd uses them: tests/xr_panel.gd's way)
	process_priority = -5
	rng.seed = 1
	for argument in Args.user():
		if argument.begins_with("--seed="):
			rng.seed = int(argument.trim_prefix("--seed="))
		elif argument.begins_with("--inside="):
			least_inside = int(argument.trim_prefix("--inside="))
	run.call_deferred()


func _process(_delta: float) -> void:
	main.camera.extra = extra


func frames(count: int) -> void:
	for k in count:
		await get_tree().process_frame


func drone() -> Dictionary:
	return JSON.parse_string(main.map.flight_state())["drone"]


## Where the drone is (map units), and how big
func place() -> Vector3:
	var at: Array = drone()["position"]
	return Vector3(float(at[0]), float(at[1]), float(at[2]))


func size() -> float:
	return float(drone()["scale"])


func inside() -> bool:
	return is_equal_approx(main.map.height() / size(), INSIDE)


func set_control(name: String, on: bool) -> void:
	main.map.set_setting("control_settings", name, "true" if on else "false")


func run() -> void:
	while main.map == null or main.load_hold >= 0.0 or main.map.height() <= 0.0:
		await get_tree().process_frame
	main.gamepad.set_process(false)
	main.camera.drone = true
	main.ui.change("drone_physics", "gravity", 0.0)
	var began_inside := 0
	var held := 0
	var not_flown := 0
	for k in TRIES:
		# Let go of: a click beside it
		set_control("auto_scale", true)
		set_control("auto_deselect", true)
		main.map.select_center()
		await frames(3)
		main.map.click_released()
		await frames(3)
		for i in 60:
			if not inside() and main.map.height() > OFF * size():
				break
			var way := Vector3(rng.randfn(), rng.randfn(), rng.randfn()).normalized()
			main.map.fly(way * 5.0 * size(), 0.0)
			await frames(1)
		main.map.fly(-main.map.up() * main.map.height() * rng.randf_range(0.95, FARTHEST), 0.0)
		await frames(2)
		set_control("auto_deselect", false)
		main.map.select_center()
		set_control("auto_scale", false)
		await frames(2)
		began_inside += int(inside())
		var furthest := 0.0
		for i in PUSHES:
			extra = {
				"thrust": 60.0 if i % 2 == 0 else -60.0,
				"yaw": rng.randf_range(-1.0, 1.0),
				"pitch": rng.randf_range(-1.0, 1.0),
			}
			var from := place()
			await frames(FRAMES)
			extra = {}
			furthest = maxf(furthest, place().distance_to(from) / size())
		held += int(furthest < MOVES)
		not_flown += int(not main.camera.flies())
	var passed := held == 0 and not_flown == 0 and began_inside >= least_inside
	print("SELECT INSIDE %s: of %d drones %d began inside, %d were held, %d flown no more" % [
		"PASS" if passed else "FAIL", TRIES, began_inside, held, not_flown])
	get_tree().quit(0 if passed else 1)
