extends Node
## The height kept as the drone orbits a globe from near its ground (main.gd --map=<a sphere map>
## --test=res://tests/orbit_height.gd --profile=<a test's own>): after each of DIVES the drone stands with the brake on,
## then orbits by the yaw stick and by the pitch stick, half over. An orbit goes round the globe's center, so the height
## stays as it is. It was drawn between two of the flight's steps on the straight line between them, not on their arc: under
## the ground of a big globe, by thousands of heights on one frame and back on the next; and past some 40 loops of 2 the
## height itself went, in the rounding of numbers so far from the center. Then each orbit once more as a movie of its log
## has it (the map's flight_between()): from the states a flight log keeps of it, the height at every frame as flown.
## "ORBIT PASS", or what's NOT so and FAIL.

## How long each dive is (s), one after the other, DIVE of the drone's heights a second: the last ends some 10^17 times
## nearer the ground than the first, where the globe's center is past what its numbers hold the height at
const DIVES := [2.0, 3.0, 5.5]
const DIVE := 3.0
## Frames looked at in each hold
const FRAMES := 120
## The most the height may change from one frame to the next, a share of it
const MOST := 0.01

var main: Node
var failed := 0
## The orbits flown: each what it was, its frames' times, flight states and heights
var orbits := []


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func check(text: String, passed: bool, got: Variant = "") -> void:
	failed += 0 if passed else 1
	print("ORBIT %s: %s%s" % ["ok" if passed else "NOT", text, "" if passed else " (got %s)" % [got]])


func seconds(time: float) -> void:
	await get_tree().create_timer(time).timeout


func hold(what: String, controls: Dictionary) -> void:
	main.camera.extra = controls
	await seconds(0.5)
	var jump := 0.0
	var before: float = main.map.height()
	var first: float = before
	var state: String = main.map.flight_state()
	var times := PackedFloat64Array()
	var states := PackedStringArray()
	var heights := PackedFloat64Array()
	var flown := 0.0
	for i in range(FRAMES):
		await get_tree().process_frame
		flown += get_process_delta_time()
		times.append(flown)
		states.append(main.map.flight_state())
		var height: float = main.map.height()
		heights.append(height)
		jump = maxf(jump, absf(height / before - 1.0))
		before = height
	if controls.has("orbit"):
		check("%s: it turns" % what, main.map.flight_state() != state)
		orbits.append([what, times, states, heights])
	check("%s: the height stays, from frame to frame" % what, jump < MOST, "a change of %.3f heights" % jump)
	check("%s: and all along" % what, absf(before / first - 1.0) < 0.1, [first, before])


## An orbit from its log's states: the height at each of its frames with two states on either side, held against the flown
func movie(what: String, times: PackedFloat64Array, states: PackedStringArray, heights: PackedFloat64Array) -> void:
	var kept_times := PackedFloat64Array()
	var kept := PackedStringArray()
	for k in range(times.size()):
		if kept.is_empty() or times[k] - kept_times[-1] >= main.FLIGHT_STATE:
			kept_times.append(times[k])
			kept.append(states[k])
	var off := 0.0
	var made := 0
	var at := 0
	for k in range(times.size()):
		while at + 1 < kept.size() and kept_times[at + 1] <= times[k]:
			at += 1
		if at < 1 or at > kept.size() - 3:
			continue
		var from := at - 1
		var state: String = main.map.flight_between(kept_times.slice(from, at + 3), kept.slice(from, at + 3), times[k])
		if main.map.follow(state) == "":
			made += 1
			off = maxf(off, absf(main.map.height() / heights[k] - 1.0))
	check("%s: a movie of it has the height too" % what, made > FRAMES / 2 and off < MOST,
			"%d frames, %.3f heights off" % [made, off])


func run() -> void:
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	var camera: Node = main.camera
	for k in range(DIVES.size()):
		camera.drone = false
		camera.extra = {}
		camera.look = 90.0
		camera.dive = DIVE
		camera.autopilot = INF
		await seconds(DIVES[k])
		camera.autopilot = 0.0
		camera.drone = true
		camera.extra = {"brake": 1.0}
		await seconds(1.0)
		var altitude: float = JSON.parse_string(main.map.flight_state())["drone"]["readings"]["altitude"].to_float()
		var where := "dive %d, 10^%.1f m up" % [k + 1, altitude]
		await hold(where + ", standing", {"brake": 1.0})
		await hold(where + ", orbiting by yaw", {"brake": 1.0, "orbit": 1.0, "yaw": 0.5})
		await hold(where + ", orbiting by pitch", {"brake": 1.0, "orbit": 1.0, "pitch": 0.5})
	for orbit in orbits:
		movie.callv(orbit)
	print("ORBIT PASS" if failed == 0 else "ORBIT FAIL (%d)" % failed)
	get_tree().quit()
