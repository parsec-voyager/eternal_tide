extends Node
## A flight's movie moves as it was flown (main.gd --map=<a map that loops> --test=res://tests/replay_smooth.gd
## [--seconds=<s>], and Godot's own --fixed-fps 72: the autopilot's dive goes by the frame, so a busy machine's slow
## ones make the flight itself uneven, and the curve isn't to blame):
## the map flown here for a while by sticks that sweep (or --autopilot=<longer than that> --dive=<heights a second>:
## through more of its loops), its state kept every frame, and of those the ones a flight log would have kept (main.gd's
## FLIGHT_STATE) put on the curve a movie follows (the map's flight_between()). Every frame between is then compared
## with the state flown then: how far apart the two drones are (in their own size), how much bigger one is, and how far
## one is turned from the other, wherever their worlds are (loops and recenters fall between them). SMOOTH PASS if the
## curve is on the flight's course, across the loops and recenters it came to, else (or with none to cross) SMOOTH FAIL.

const Args := preload("res://args.gd")

## The most the curve may be off: all but a hundredth of the frames, and any (a turn's in degrees). On most maps it's a
## tenth of these; a scene that loops by 4 twice a second comes nearest them. (A state carried wrongly is off by many
## times the drone's size.)
const OFF_MOST := [0.06, 0.25]
const SIZE_MOST := [0.05, 0.15]
const TURN_MOST := [0.2, 0.5]

## The autopilot's dive before its states are kept (s): a map just loaded builds all it draws, and holds the dive still
## in the middle meanwhile. A dead stop is the one thing the curve can't have (it's rounded off), and no drone's.
const WARM_UP := 5.0

var main: Node
var seconds := 20.0
var flown := 0.0
var times := PackedFloat64Array()
var states := PackedStringArray()


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--seconds="):
			seconds = float(argument.trim_prefix("--seconds="))


func _process(delta: float) -> void:
	var camera = main.camera
	if camera == null or main.map == null or main.load_hold >= 0.0:
		return
	# (this node's frame comes after the map's: the state is this frame's)
	flown += delta
	var warm := WARM_UP if camera.autopilot > 0.0 else 0.0
	if flown > warm:
		times.append(flown)
		states.append(main.map.flight_state())
	if camera.autopilot == 0.0:
		camera.drone = true
		camera.extra = {"throttle": 0.6 + 0.4 * sin(0.9 * flown), "pitch": 0.35 * sin(1.3 * flown) - 0.1,
			"yaw": 0.4 * sin(0.7 * flown + 1.0), "roll": 0.3 * sin(1.1 * flown + 2.0)}
	if flown >= warm + seconds:
		set_process(false)
		camera.extra = {}
		compare()


## A state's drone: its place, its size and its turn
func drone(state: String) -> Array:
	var read: Dictionary = JSON.parse_string(state)["drone"]
	var p: Array = read["position"]
	var q: Array = read["orientation"]
	return [Vector3(float(p[0]), float(p[1]), float(p[2])), float(read["scale"]),
		Quaternion(float(q[1]), float(q[2]), float(q[3]), float(q[0])).normalized()]


func compare() -> void:
	var kept_times := PackedFloat64Array()
	var kept := PackedStringArray()
	for k in range(times.size()):
		if kept.is_empty() or times[k] - kept_times[-1] >= main.FLIGHT_STATE:
			kept_times.append(times[k])
			kept.append(states[k])
	# (a scene's world never changes: its loops and wraps are counted)
	var where := Array(kept).map(func(state: String) -> Array:
		var read: Dictionary = JSON.parse_string(state)
		return [read["world"], read["drone"]["jumps"]])
	var crossed := 0
	for k in range(1, where.size()):
		crossed += int(where[k] != where[k - 1])
	var off := []
	var sizes := []
	var turns := []
	var held := 0
	var at := 0
	var spent := 0
	for k in range(times.size()):
		while at + 1 < kept.size() and kept_times[at + 1] <= times[k]:
			at += 1
		# (the ends' few have no state beyond them to curve toward)
		if at < 1 or at > kept.size() - 3 or times[k] == kept_times[at]:
			continue
		var first := at - 1
		var began := Time.get_ticks_usec()
		var made: String = main.map.flight_between(kept_times.slice(first, at + 3), kept.slice(first, at + 3), times[k])
		spent += Time.get_ticks_usec() - began
		held += int(kept[at] != kept[at + 1] and (made == kept[at] or made == kept[at + 1]))
		# The one flown carried into the made one's world by the same call: nearly halfway between the two, there
		var halfway: String = main.map.flight_between(PackedFloat64Array([0.0, 0.001]), PackedStringArray([made, states[k]]), 0.0004999)
		var here := drone(made)
		var there := drone(halfway)
		off.append(2.0 * (there[0] - here[0]).length() / here[1])
		sizes.append(2.0 * absf(log(there[1] / here[1])))
		turns.append(rad_to_deg(2.0 * here[2].angle_to(there[2])))
	var passed := held == 0 and crossed > 0
	var said := PackedStringArray()
	for measure in [["off its course (drone sizes)", off, OFF_MOST], ["its size", sizes, SIZE_MOST], ["turned (degrees)", turns, TURN_MOST]]:
		var sorted: Array = measure[1]
		sorted.sort()
		if sorted.is_empty():
			break
		var most := [sorted[int(0.99 * (sorted.size() - 1))], sorted[-1]]
		passed = passed and most[0] <= measure[2][0] and most[1] <= measure[2][1]
		said.append("%s: 99%% under %.3f, at most %.3f" % [measure[0], most[0], most[1]])
	print("SMOOTH %s: %d frames made from %d states, %d loops and recenters between them, %d not made, %.0f us each; %s" % [
		"PASS" if passed else "FAIL", off.size(), kept.size(), crossed, held, float(spent) / maxi(off.size(), 1), "; ".join(said)])
	get_tree().quit(0 if passed else 1)
