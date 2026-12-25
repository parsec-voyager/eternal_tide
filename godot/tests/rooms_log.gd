extends Node
## A long flight through the endless rooms: straight on for twenty minutes of it, some 4,000 rooms, its log written as
## main.gd writes one (--map=res://maps/rooms.rooms.json --test=res://tests/rooms_log.gd --flight-log, headless is fine;
## [--minutes=<n>]). The log grows by as much in its last minutes as in its first; each state read back from it
## (fly.gd's replay) is the one the map told whole then, from the log's middle too, and takes a follower there; the way
## home costs a frame no more than it did near the first room; and the state gets to a spectator over the air (link.gd).
## Prints a line a check, and ROOMS LOG PASS or FAIL. (Till 25 December 2026 each line had every wall crossed: 522 MB in
## an hour; and the way home went through them all each frame.)

const Args := preload("res://args.gd")
const Link := preload("res://link.gd")
const FOLDER := "user://test_rooms_log"

var main: Node
var map: Node
var failed := 0
var minutes := 20


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--minutes="):
			minutes = int(argument.trim_prefix("--minutes="))
	run.call_deferred()


func check(passed: bool, text: String) -> void:
	failed += 0 if passed else 1
	print("ROOMS LOG %s: %s" % ["ok" if passed else "NOT", text])


## The way home asked for once a frame, the least of a few goes (us)
func way_home_cost() -> float:
	var least := INF
	for go in 10:
		var began := Time.get_ticks_usec()
		for k in 100:
			map.way_home()
		least = minf(least, (Time.get_ticks_usec() - began) / 100.0)
	return least


func run() -> void:
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	map = main.map
	main.set_process(false)
	main.camera.set_process(false)
	map.set_process(false)
	map.set_setting("control_settings", "auto_scale", "false")
	# (looked away from the beams, and those let go of: it flies on through them)
	for k in 200:
		if map.selected_name() == "":
			break
		map.fly_controls(PackedFloat64Array(), {"yaw": 0.4}, 1.0 / 60.0)
		map.notification(NOTIFICATION_PROCESS)
		map.select_center()
		map.click_released()
	check(map.selected_name() == "", "the beams let go of")
	main.flights = FOLDER
	main.start_flight_log()
	main.begin_flight_log()
	var path: String = main.flight_log.get_path()
	# (a state told whole now and then, by the time it was logged at)
	var truth := {}
	var sizes := []
	var near := 0.0
	for minute in minutes:
		for f in 3600:
			map.fly_controls(PackedFloat64Array(), {"throttle": 1.0}, 1.0 / 60.0)
			map.notification(NOTIFICATION_PROCESS)
			var states: int = main.flight_states
			main.log_flight(1.0 / 60.0)
			if main.flight_states > states and states % 611 == 0:
				truth[states] = map.flight_state()
		sizes.append(main.flight_log.get_position())
		if minute == 0:
			near = way_home_cost()
		await get_tree().process_frame
	var far := way_home_cost()
	var windows: int = map.windows().size()
	main.flight_log.flush()
	main.flight_log = null
	check(windows > 150 * minutes, "%d windows from the first room" % windows)
	var first: float = sizes[1] - sizes[0]
	var last: float = sizes[-1] - sizes[-2]
	check(last < 1.5 * first, "the log: %.2f MB, its second minute %d KB, its last %d" % [sizes[-1] / 1e6, first / 1000, last / 1000])
	check(far < 5.0 * near + 5.0, "the way home: %.1f us a frame, %.1f after a minute" % [far, near])
	read_back(path, truth)
	over_the_air(truth[truth.keys().max()])
	DirAccess.remove_absolute(path)
	DirAccess.remove_absolute(FOLDER)
	print("ROOMS LOG %s" % ("PASS" if failed == 0 else "FAIL (%d)" % failed))
	get_tree().quit()


func read_back(path: String, truth: Dictionary) -> void:
	var camera: Node = main.camera
	camera.load_replay(path)
	check(camera.replay_states.size() == main.flight_states, "%d states in it" % camera.replay_states.size())
	var same := 0
	for at: int in truth:
		same += int(camera.whole_state(at) == truth[at])
	check(same == truth.size() and same > 5, "%d of %d states read back as they were told whole" % [same, truth.size()])
	var end: int = truth.keys().max()
	var middle: int = truth.keys()[truth.size() / 2]
	for at in [end, middle]:
		camera.replay_at = at
		var said: String = map.follow(camera.replay_state())
		var there: Dictionary = JSON.parse_string(truth[at])
		map.notification(NOTIFICATION_PROCESS)
		check(said == "" and Array(map.windows()) == there["place"]["walls"].map(func(w: float) -> int: return int(w)),
			"followed there, %d windows (%s)" % [map.windows().size(), said])
	# (and between two states of it, as a movie is made)
	camera.replay_smooth = true
	camera.replay_at = middle
	camera.replayed = lerpf(camera.replay_times[middle], camera.replay_times[middle + 1], 0.5)
	check(map.follow(camera.replay_state()) == "", "and between two states")
	check(map.follow(camera.replay_states[middle]) != "", "a line of it alone is refused")


## The longest state over a datagram of 9,216 bytes, a Mac's most
func over_the_air(state: String) -> void:
	var plain := ("ER2 7 1 %f rooms.rooms.json\n{}\n%s" % [Time.get_unix_time_from_system(), state]).to_utf8_buffer()
	var sent := Link.packed(plain)
	check(plain.size() > 9216 and sent.size() < 9216, "a state of %d bytes sent as %d" % [plain.size(), sent.size()])
	var link: Node = Link.new()
	link.take(sent, link.by_air)
	check(link.state == state, "and taken in as it was")
	var cut := sent.slice(0, sent.size() / 2)
	link.take(cut, link.by_air)
	check(link.received == 1, "half of it isn't")
	link.free()
