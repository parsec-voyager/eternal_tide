extends Node
## The flights the game keeps the logs of (main.gd's flight log), with twelve kept already (main.gd --map=<map>
## --test=res://tests/flights_kept.gd --profile=<a test's own>, headless is fine; in a folder of its own, not the
## pilot's): one flown lets go of the oldest; N held down opens one map, not one for each of the key's repeats; the maps
## then gone through and only looked at, a radio's throttle left on or not, let go of none; the next one flown is kept
## again; one begun in the same second as the last has a file of its own; where none can be made, none is let go; Follow
## a Pilot ends the flight's log; and a log that has grown big goes on with fewer states. Prints a line a check, and FLIGHTS KEPT PASS or FAIL.
## (Till 25 December 2026 a second of N opened 30 maps, and each map opened after the first control touched had a log.)

const Joypads := preload("res://tests/joypads.gd")
const FOLDER := "user://test_flights_kept"
const RADIO := 7

var main: Node
var failed := 0


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func check(passed: bool, text: String) -> void:
	failed += 0 if passed else 1
	print("FLIGHTS KEPT %s: %s" % ["ok" if passed else "NOT", text])


func frames(count: int) -> void:
	for k in count:
		await get_tree().process_frame


## Till the map is flown, and a few frames of it
func flying() -> void:
	await frames(2)
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	await frames(10)


func key(code: Key, down: bool, echo := false) -> void:
	var event := InputEventKey.new()
	event.keycode = code
	event.physical_keycode = code
	event.pressed = down
	event.echo = echo
	Input.parse_input_event(event)


func logs() -> Array:
	return Array(DirAccess.get_files_at(FOLDER)).filter(func(f: String) -> bool: return f.ends_with(".jsonl"))


## Of the twelve kept before the test's own
func old() -> int:
	return logs().filter(func(f: String) -> bool: return f.begins_with("2025")).size()


func clear() -> void:
	for file in logs():
		DirAccess.remove_absolute(FOLDER.path_join(file))


func run() -> void:
	await flying()
	DirAccess.make_dir_recursive_absolute(FOLDER)
	clear()
	for k in main.FLIGHTS_KEPT:
		FileAccess.open(FOLDER.path_join("20250101-0000%02d_old.jsonl" % k), FileAccess.WRITE).store_string("{}\n")
	Joypads.none()
	main.flights = FOLDER
	# (a test's flights aren't logged)
	main.testing = false
	main.start_flight_log()
	main.maps = main.maps.filter(func(path: String) -> bool: return path.get_file().begins_with("plane_"))
	await frames(10)
	check(old() == 12 and main.flight_log == null, "nothing touched, no log")
	await flown()
	check(old() == 11 and logs().size() == 12, "a flight flown: the oldest let go (%d of 12, %d logs)" % [old(), logs().size()])
	# N and F1 held
	var before: int = main.loads
	var text: bool = main.ui.app("text")
	for k in 40:
		key(KEY_N, true, k > 0)
		key(KEY_F1, true, k > 0)
		await frames(1)
	key(KEY_N, false)
	key(KEY_F1, false)
	await flying()
	check(main.loads - before == 1, "N held for 40 repeats: %d maps opened" % (main.loads - before))
	check(bool(main.ui.app("text")) != text, "F1 held: the text switched once")
	# Maps only looked at
	for k in 14:
		key(KEY_N, true)
		key(KEY_N, false)
		await flying()
	check(old() == 11 and logs().size() == 12, "14 maps looked at: none let go (%d of 11, %d logs)" % [old(), logs().size()])
	Joypads.plug(RADIO, "Test Radio")
	for a in 4:
		Joypads.move(RADIO, a, 0.1)
	await frames(10)
	Joypads.move(RADIO, 0, 0.7)
	await frames(10)
	check(main.helm.with() == "joypad" and old() == 10, "a flight by the radio: one more (%d of 11)" % old())
	for k in 5:
		key(KEY_N, true)
		key(KEY_N, false)
		await flying()
	check(old() == 10, "5 maps looked at, its throttle left on: none (%d of 10)" % old())
	Joypads.none()
	await flown()
	check(old() == 9, "the next flight flown is kept (%d of 10)" % old())
	await again_at_once()
	nowhere()
	await following()
	thinned()
	clear()
	DirAccess.remove_absolute(FOLDER)
	Joypads.real()
	print("FLIGHTS KEPT %s" % ("PASS" if failed == 0 else "FAIL (%d)" % failed))
	get_tree().quit()


## The same map's flight begun again within the second, as a restart does
func again_at_once() -> void:
	# (the last flight's log closed first: Windows takes away no file that's open, and it was one of these)
	main.start_flight_log()
	clear()
	for k in 3:
		main.start_flight_log()
		main.begin_flight_log()
		for frame in 20:
			main.log_flight(0.01 * (k + 1))
	main.start_flight_log()
	var lengths := logs().map(func(f: String) -> float: return float(FileAccess.get_file_as_string(FOLDER.path_join(f)).split("\n", false)[-2].substr(5)))
	check(lengths.size() == 3 and lengths[0] < lengths[1] and lengths[1] < lengths[2], "three flights begun within a second: a log each, in order (they end at %s s)" % [lengths])


## A flight whose log can't be made: no file can have so long a name
func nowhere() -> void:
	clear()
	for k in main.FLIGHTS_KEPT:
		FileAccess.open(FOLDER.path_join("20250101-0000%02d_old.jsonl" % k), FileAccess.WRITE).store_string("{}\n")
	var file: String = main.map_path
	main.map_path = "a_map_whose_name_is_too_long_for_a_file".repeat(10) + ".json"
	main.start_flight_log()
	main.begin_flight_log()
	main.map_path = file
	check(old() == 12 and main.flight_log == null and not main.flight_wanted, "a log that can't be made: none let go (%d of 12), and not tried again" % old())


## Follow a Pilot turned on in a flight, and off again
func following() -> void:
	clear()
	main.start_flight_log()
	await flown()
	var size := func() -> int: return FileAccess.get_file_as_bytes(FOLDER.path_join(logs()[0])).size() if logs().size() == 1 else -1
	check(size.call() >= 0, "a flight flown: its log")
	main.ui.change("app", "spectator", true)
	await frames(2)
	var was: int = size.call()
	key(KEY_W, true)
	await frames(60)
	key(KEY_W, false)
	check(was > 0 and size.call() == was and main.flight_log == null, "a pilot followed: nothing more in it (%d bytes, then %d)" % [was, size.call()])
	main.ui.change("app", "spectator", false)
	await flying()
	await flown()
	check(logs().size() == 2, "flown here again: a log of its own (%d logs)" % logs().size())


## The throttle's key pressed for a moment
func flown() -> void:
	key(KEY_W, true)
	await frames(10)
	key(KEY_W, false)
	await frames(2)


## A log that has grown big, its size made small: how far apart its states are
func thinned() -> void:
	main.start_flight_log()
	main.begin_flight_log()
	main.flight_full = 100_000
	for k in 6000:
		main.log_flight(0.01)
	var path: String = main.flight_log.get_path()
	main.flight_log = null
	var text := FileAccess.get_file_as_string(path)
	var times := []
	for line in text.split("\n", false):
		if line.begins_with("{\"t\":"):
			times.append(float(line.substr(5)))
	var first: float = times[1] - times[0]
	var last: float = times[-1] - times[-2]
	check(first < 0.12 and last > 0.35 and text.length() < 6 * main.flight_full,
		"a minute's log, full at 100 KB: %d KB, its states %.2f s apart and then %.2f" % [text.length() / 1000, first, last])
