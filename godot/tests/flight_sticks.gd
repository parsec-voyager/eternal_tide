extends Node
## The sticks in a flight's log (main.gd's log_sticks()), flown by each controller the game takes (main.gd --map=<map>
## --test=res://tests/flight_sticks.gd --profile=<a test's own>, headless with --fixed-fps 72: a frame under 10 ms has
## none of its own; the logs in a folder of its own): a radio, a gamepad, the Quest controllers (xr.gd without its
## headset), and the last two by the Easy controls. The four sticks are moved every frame, each its own way, and every frame's must be in the log, at that
## frame's time, as the HUD's gimbals had them (right x, right y, left y, left x, up and right positive). The keyboard has
## none, nor a flight followed; a log grown big has fewer; and its states are read back for a replay as ever. Prints a line
## a check, then "FLIGHT STICKS PASS" or FAIL. (Till 28 December 2026 no log had them: a flight filmed again from its log
## couldn't show the pilot's gimbals)

const Joypads := preload("res://tests/joypads.gd")
const Bindings := preload("res://bindings.gd")
const FOLDER := "user://test_flight_sticks"
const RADIO := 7
const GAMEPAD := 8

var main: Node
var failed := 0
## The sticks moved to, frame by frame ([right x, right y, left y, left x]), and the log's clock then
var moved := []
var times := []
## The share of their travel they're moved by
var gentle := 1.0
## What moves them (given their places), while a flight's flown
var mover := Callable()


func _ready() -> void:
	main = get_parent()
	# (before the controllers' turn, xr.gd's first)
	process_priority = -20
	run.call_deferred()


func check(passed: bool, text: String) -> void:
	failed += 0 if passed else 1
	print("FLIGHT STICKS %s: %s" % ["ok" if passed else "NOT", text])


func frames(count: int) -> void:
	for k in count:
		await get_tree().process_frame


func logs() -> Array:
	return Array(DirAccess.get_files_at(FOLDER)).map(func(f: String) -> String: return FOLDER.path_join(f))


func clear() -> void:
	for file in logs():
		DirAccess.remove_absolute(file)


## Where the sticks are in a frame of the test's: each its own way, to its ends too
func place(k: int) -> Array:
	return [sin(k * 0.31), clampf(1.4 * cos(k * 0.17), -1.0, 1.0), -0.8 * sin(k * 0.05), 0.6 * cos(k * 0.43)].map(
		func(at: float) -> float: return gentle * at)


func _process(_delta: float) -> void:
	if not mover.is_valid():
		return
	# (the log's clock as the last frame left it)
	if not moved.is_empty():
		times.append(main.flight_flown)
	moved.append(place(moved.size()))
	mover.call(moved[-1])
	Input.flush_buffered_events()


## A new flight's log begun, flown for so many frames with the sticks moved by a controller (move: given their places),
## and ended: its path
func flight(count: int, move: Callable) -> String:
	clear()
	main.start_flight_log()
	main.begin_flight_log()
	moved = []
	times = []
	mover = move
	await frames(count)
	mover = Callable()
	times.append(main.flight_flown)
	var path: String = main.flight_log.get_path()
	main.start_flight_log()
	main.flight_wanted = false
	return path


## A log's sticks: [what they flew by, [[time, the four], ...]]
func read(path: String) -> Array:
	var with := ""
	var out := []
	for line in FileAccess.get_file_as_string(path).split("\n", false):
		var entry = JSON.parse_string(line)
		if entry is Dictionary and entry.has("k"):
			with = entry["with"]
			for k in range(0, entry["sticks"].size(), 5):
				out.append([entry["k"] + entry["sticks"][k] / 1000.0, entry["sticks"].slice(k + 1, k + 5).map(func(at: float) -> float: return at / 1000.0)])
	return [with, out]


## A controller's flight checked: each frame's sticks in the log once, as they were moved, at the frame's time
func flown(what: String, with: String, move: Callable) -> void:
	var told := read(await flight(120, move))
	var had: Array = told[1]
	var off := 0.0
	var late := 0.0
	for k in mini(had.size(), moved.size()):
		for a in 4:
			off = maxf(off, absf(had[k][1][a] - moved[k][a]))
		late = maxf(late, absf(had[k][0] - times[k]))
	check(told[0] == with and had.size() == moved.size() and off < 0.001 and late < 0.001,
		"%s: %d positions in %d frames, by \"%s\", at most %.4f off and %.4f s" % [what, had.size(), moved.size(), told[0], off, late])


## xr.gd with what its frame needs of start()'s, the headset's session and layers left out (tests/easy_controls.gd's)
func stand_in() -> Node:
	var made = load("res://xr.gd").new()
	made.main = main
	made.binds = Bindings.new(main, "quest_", made.QUEST_CONTROLS)
	made.process_priority = -10
	made.origin = XROrigin3D.new()
	made.head = XRCamera3D.new()
	made.beam = OpenXRCompositionLayerQuad.new()
	made.origin.add_child(made.head)
	made.origin.add_child(made.beam)
	for side in ["left", "right"]:
		var hand := XRController3D.new()
		made.origin.add_child(hand)
		made.set(side, hand)
	add_child(made.origin)
	add_child(made)
	return made


func run() -> void:
	await frames(2)
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	DirAccess.make_dir_recursive_absolute(FOLDER)
	main.flights = FOLDER
	# (a test's flights aren't logged)
	main.testing = false
	Joypads.none()
	Joypads.plug(RADIO, "Test Radio")
	Joypads.plug(GAMEPAD, "Test Gamepad", true)
	var radio := func(at: Array) -> void:
		for a in 4:
			Joypads.move(RADIO, a, at[a])
	# (Godot's own way with a gamepad: down positive)
	var gamepad := func(at: Array) -> void:
		for pair in [[JOY_AXIS_RIGHT_X, at[0]], [JOY_AXIS_RIGHT_Y, -at[1]], [JOY_AXIS_LEFT_Y, -at[2]], [JOY_AXIS_LEFT_X, at[3]]]:
			Joypads.move(GAMEPAD, pair[0], pair[1])
	fly_with("joypad")
	await flown("a radio", "joypad", radio)
	fly_with("gamepad")
	await flown("a gamepad", "gamepad", gamepad)
	main.ui.toggle()
	await flown("a gamepad, the panel open", "gamepad", gamepad)
	main.ui.toggle()
	main.ui.change("app", "controls", "easy")
	await frames(3)
	await flown("a gamepad by the Easy controls", "gamepad", gamepad)
	# (pushed so little that Fly With stays the keyboard, easy.gd's STICK_MEANT)
	fly_with("keyboard")
	gentle = 0.3
	await flown("a gamepad pushed gently beside the keyboard", "keyboard", gamepad)
	gentle = 1.0
	main.ui.change("app", "controls", "pilot")
	fly_with("quest")
	var xr := stand_in()
	main.xr = xr
	var quest := func(at: Array) -> void:
		xr.test_inputs = {"right_x": at[0], "right_y": at[1], "left_y": at[2], "left_x": at[3]}
	await flown("the Quest controllers", "quest", quest)
	main.ui.change("app", "controls", "easy")
	await frames(3)
	await flown("the Quest controllers by the Easy controls", "quest", quest)
	main.ui.change("app", "controls", "pilot")
	fly_with("joypad")
	await flown("a radio in the headset", "joypad", radio)
	main.xr = null
	xr.queue_free()
	await changed(radio, gamepad)
	fly_with("keyboard")
	var none := read(await flight(30, radio))
	check(none[1].is_empty(), "the keyboard, a radio beside it: no sticks (%d)" % none[1].size())
	fly_with("joypad")
	main.camera.spectator = true
	none = read(await flight(30, radio))
	main.camera.spectator = false
	check(none[1].is_empty(), "a flight followed: none (%d)" % none[1].size())
	await long(radio)
	clear()
	DirAccess.remove_absolute(FOLDER)
	Joypads.real()
	print("FLIGHT STICKS %s" % ("PASS" if failed == 0 else "FAIL (%d)" % failed))
	get_tree().quit()


func fly_with(what: String) -> void:
	main.ui.change("app", "fly_with", what)


## The radio let go for the gamepad within a flight: each one's under its own name. And that log followed: every state in
## it, and nothing else, taken for the replay
func changed(radio: Callable, gamepad: Callable) -> void:
	fly_with("joypad")
	var path := await flight(60, func(at: Array) -> void:
		if moved.size() == 31:
			fly_with("gamepad")
		radio.call(at)
		gamepad.call(at))
	var by := {}
	var states := 0
	for line in FileAccess.get_file_as_string(path).split("\n", false):
		var entry: Dictionary = JSON.parse_string(line)
		if entry.has("k"):
			by[entry["with"]] = by.get(entry["with"], 0) + entry["sticks"].size() / 5
		states += int(entry.has("t"))
	check(by == {"joypad": 30, "gamepad": 30}, "a radio and then a gamepad in one flight: %s" % by)
	main.camera.load_replay(path)
	check(states > 0 and main.camera.replay_states.size() == states, "the log's %d states read for a replay: %d" % [states, main.camera.replay_states.size()])
	main.camera.replay_states.clear()
	main.camera.replay_times.clear()


## A log grown big, its size made small: how far apart its sticks are
func long(radio: Callable) -> void:
	clear()
	main.start_flight_log()
	main.begin_flight_log()
	var full: int = main.flight_full
	main.flight_full = 100_000
	radio.call(place(1))
	await frames(2)
	for k in 6000:
		main.log_flight(0.01)
	var path: String = main.flight_log.get_path()
	main.start_flight_log()
	main.flight_full = full
	var had: Array = read(path)[1]
	var first: float = had[3][0] - had[2][0]
	var last: float = had[-1][0] - had[-2][0]
	check(first < 0.012 and last > 0.035, "a minute's log, full at 100 KB: its sticks %.3f s apart and then %.3f" % [first, last])
