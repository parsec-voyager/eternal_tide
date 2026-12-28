extends Node
## A replay stops where it's told to, whatever the frames' times (main.gd --map=<map> --test=res://tests/replay_exact.gd,
## headless is fine): the map flown here for some two seconds by an autopilot's dive, its states kept ten a second as a
## flight's log has them, and those followed again in frames of 10 to 700 ms. The state shown at the end (--replay-to's, and
## the flight's own), at --replay-hold and as --replay-fly takes the drone is the one of that moment, on the curve of a
## movie's too (--replay-smooth); and --replay-loop starts over. Prints a line a check, then EXACT PASS or FAIL. (Till 28
## December 2026 a replay told to stop at 1 s followed the flight's state at 1.5 s, where a frame had taken so long.)

const FRAMES := [0.01, 0.07, 0.35, 0.7]
## A replay's switches, none given
const AT_FIRST := {"replayed": 0.0, "replay_to": 0.0, "replay_hold": 0.0, "replay_fly": -1.0, "replay_smooth": false, "replay_loop": false}

var main: Node
var failed := 0
var flown := 0.0
var times := PackedFloat64Array()
var states := PackedStringArray()


func _ready() -> void:
	main = get_parent()


func check(passed: bool, text: String) -> void:
	failed += 0 if passed else 1
	print("EXACT %s: %s" % ["ok" if passed else "NOT", text])


func _process(delta: float) -> void:
	if main.camera == null or main.map == null or main.load_hold >= 0.0:
		return
	# (this node's frame comes after the map's: the state is this frame's)
	if flown >= 0.1 * times.size():
		times.append(0.1 * times.size())
		states.append(main.map.flight_state())
	flown += delta
	if states.size() > 20:
		set_process(false)
		run()


## The replay begun anew, and its clock run by frames of so long till it has gone 5 s on: the states followed last
func replay(frame: float, options: Dictionary) -> Node:
	var camera = main.camera
	camera.spectator = true
	camera.replay_times = times.duplicate()
	camera.replay_states = states.duplicate()
	camera.replay_at = 0
	for option: String in AT_FIRST:
		camera.set(option, options.get(option, AT_FIRST[option]))
	for k in ceili(5.0 / frame):
		if not camera.spectator:
			break
		camera.follow_frame(frame)
	return camera


func run() -> void:
	# (its own frames would run the clock too)
	main.camera.set_process(false)
	for frame: float in FRAMES:
		var at := "in frames of %d ms" % roundi(1000.0 * frame)
		var camera := replay(frame, {"replay_to": 1.0})
		check(camera.following == states[10] and camera.replayed > 2.0, "%s, told to end at 1 s: at %.2f s of the flight, its clock at %.2f s" % [at, times[camera.replay_at], camera.replayed])
		camera = replay(frame, {})
		check(camera.following == states[20], "%s, to the flight's end: %.2f s" % [at, times[camera.replay_at]])
		camera = replay(frame, {"replay_hold": 1.0})
		check(camera.following == states[10] and camera.replayed == 1.0, "%s, held at 1 s: at %.2f s, its clock at %.2f s" % [at, times[camera.replay_at], camera.replayed])
		camera = replay(frame, {"replay_hold": 1.05, "replayed": 0.8, "replay_smooth": true})
		var held: String = camera.following
		check(camera.replayed == 1.05 and held == between(1.05), "%s, held on the curve at 1.05 s: its clock at %.2f s" % [at, camera.replayed])
		camera = replay(frame, {"replay_to": 1.05, "replay_smooth": true})
		check(camera.following == between(1.05), "%s, the curve told to end at 1.05 s" % at)
		camera = replay(frame, {"replay_fly": 1.0})
		check(not camera.spectator and camera.following == states[10] and camera.replayed == 1.0, "%s, flown on from 1 s: from %.2f s" % [at, camera.replayed])
		camera.drone = false
		camera = replay(frame, {"replay_to": 1.0, "replay_loop": true})
		check(camera.replayed <= 1.0, "%s, over and over: its clock at %.2f s" % [at, camera.replayed])
	print("EXACT PASS" if failed == 0 else "EXACT FAIL (%d)" % failed)
	get_tree().quit()


## The flight on its curve at that moment, between the states kept at 1 s and 1.1 s
func between(at: float) -> String:
	return main.map.flight_between(times.slice(9, 13), states.slice(9, 13), at)
