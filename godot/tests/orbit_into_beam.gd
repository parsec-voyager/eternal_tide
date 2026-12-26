extends Node
## Orbit let go of in a beam of the endless rooms (main.gd --map=res://maps/rooms.rooms.json
## --test=res://tests/orbit_into_beam.gd --profile=<a test's own>, --headless too): orbit's round goes on through a beam
## that's in its way, and a drone let go of in one is put out of it and flies on. It was held in it for good, whatever the
## controls, till the rooms were let go of or loaded again (26 December 2026). Prints ORBIT INTO BEAM PASS or FAIL.

## So many times flown into the nearest beam, each for so long at most, and so many frames on in it
const TIMES := 5
const INTO_SECONDS := 8.0
const DEEPER := 4
## Out again, in so many seconds, and flown on so long: that it moves, in map units
const OUT_SECONDS := 0.25
const ON_SECONDS := 1.0
const MOVES := 1.0e-3

var main: Node
var extra := {}


func _ready() -> void:
	main = get_parent()
	# (after the controls are read, before fly.gd uses them: tests/xr_panel.gd's way)
	process_priority = -5
	run.call_deferred()


func _process(_delta: float) -> void:
	main.camera.extra = extra


func wait(seconds: float) -> void:
	var left := seconds
	while left > 0.0:
		await get_tree().process_frame
		left -= get_process_delta_time()


## Where the drone is (map units)
func place() -> Vector3:
	var at: Array = JSON.parse_string(main.map.flight_state())["drone"]["position"]
	return Vector3(float(at[0]), float(at[1]), float(at[2]))


## The throttle toward (1) or away from (-1) the nearest beam, in the drone camera's own axes
func throttle(toward: float) -> Dictionary:
	var up: Vector3 = main.map.up()
	var way: Vector3 = -toward * (up * main.camera.global_transform.basis.orthonormalized())
	return {"thrust": 50.0, "thrust_x": way.x, "thrust_y": way.y, "thrust_z": way.z}


func run() -> void:
	while main.map == null or main.load_hold >= 0.0 or main.map.height() <= 0.0:
		await get_tree().process_frame
	main.gamepad.set_process(false)
	main.camera.drone = true
	main.ui.change("drone_physics", "gravity", 0.0)
	main.map.select_center()
	await wait(0.5)
	var into := 0
	var out := 0
	var on := 0
	for k in TIMES:
		var left := INTO_SECONDS
		while left > 0.0 and main.map.height() > 0.0:
			extra = throttle(1.0).merged({"orbit": 0.2})
			await get_tree().process_frame
			left -= get_process_delta_time()
		for i in DEEPER:
			await get_tree().process_frame
		into += int(main.map.height() < 0.0)
		extra = {}
		await wait(OUT_SECONDS)
		out += int(main.map.height() > 0.0)
		var from := place()
		extra = throttle(-1.0)
		await wait(ON_SECONDS)
		extra = {}
		on += int(place().distance_to(from) > MOVES)
	var passed := into == TIMES and out == TIMES and on == TIMES
	print("ORBIT INTO BEAM %s: of %d rounds %d ended in a beam, %d drones came out of it and %d flew on" % [
		"PASS" if passed else "FAIL", TIMES, into, out, on])
	get_tree().quit(0 if passed else 1)
