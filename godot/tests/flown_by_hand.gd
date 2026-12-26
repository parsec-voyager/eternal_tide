extends Node
## The game flown as a player flies it, not by the autopilot (main.gd --test=<this file> --profile=<a test's own>; in a
## checkout or an exported app, whose own maps it goes through, so tools/game_release.sh has the download flown by it):
## from the start menu each world is picked and flown by a key, by a radio's sticks (made up: pads.gd's made) and by a
## key of the Easy controls, the first lesson begun and left before that; with nothing touched the drone turns nowhere.
## The first download's check dived by the autopilot alone, which passed while the lesson's first turn went on in every
## map after it (the user, 25 December 2026). A key's pressed before the game's first frame too, which closed the first
## two downloads (tests/pressed_as_it_loads.gd). The Earth isn't flown here: without a key, as a download has it, it has to
## ask for one and stay locked (its key and its flight: tests/google_key.gd); with one it's left out. --maps=<name>,<name>:
## those worlds alone. Prints a line a world and "BY HAND PASS", or what's NOT so and FAIL.

const Args := preload("res://args.gd")
const Pads := preload("res://pads.gd")
const RADIO := 7
const LONGEST := 60.0
## How each way of flying is set: [the app's controls, its fly_with]
const WAYS := {"the pilot's keys": ["pilot", "keyboard"], "a radio": ["pilot", "joypad"], "the Easy keys": ["easy", "keyboard"]}

var main: Node
var failures := 0


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	hold(KEY_SHIFT, true)
	hold(KEY_SHIFT, false)
	run.call_deferred()


func wrong(what: String) -> void:
	print("BY HAND NOT: %s" % what)
	failures += 1


func seconds(long: float) -> void:
	var passed := 0.0
	while passed < long:
		await get_tree().process_frame
		passed += get_process_delta_time()


func loaded() -> bool:
	var end := Time.get_ticks_msec() + int(1000.0 * LONGEST)
	await get_tree().process_frame
	while main.map == null or main.load_hold >= 0.0:
		if Time.get_ticks_msec() > end:
			return false
		await get_tree().process_frame
	return true


func hold(code: Key, down: bool) -> void:
	var event := InputEventKey.new()
	event.keycode = code
	event.physical_keycode = code
	event.pressed = down
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func move(axis: int, value: float) -> void:
	var event := InputEventJoypadMotion.new()
	event.device = RADIO
	event.axis = axis
	event.axis_value = value
	Input.parse_input_event(event)
	Input.flush_buffered_events()


## A control of the flight's pushed or let go: its key, or its stick
func push(way: String, control: String, on: bool) -> void:
	if way == "a radio":
		var axis: int = main.map.stick_axis(control)
		if axis >= 0:
			move(axis, 0.7 if on else 0.0)
	else:
		hold({"throttle": KEY_W, "yaw": KEY_RIGHT if way == "the Easy keys" else KEY_D}[control], on)


func turned(from: Basis) -> float:
	return rad_to_deg(from.get_rotation_quaternion().angle_to(main.map.camera_basis().get_rotation_quaternion()))


## How fast it flies, in its own meters a second
func speed() -> float:
	return main.map.velocity().length() / main.map.drone_scale()


func flown(world: Dictionary, way: String) -> void:
	main.ui.change("app", "controls", WAYS[way][0])
	main.ui.change("app", "fly_with", WAYS[way][1])
	main.menu.go_home()
	main.menu.fly_world(world["path"])
	if not await loaded():
		wrong("%s, by %s: it never loaded" % [world["name"], way])
		return
	# (the Easy controls bring the view level with the ground first)
	await seconds(1.5 if way == "the Easy keys" else 0.2)
	var before: Basis = main.map.camera_basis()
	await seconds(0.5)
	var still := turned(before)
	var resting := speed()
	before = main.map.camera_basis()
	push(way, "yaw", true)
	await seconds(0.5)
	push(way, "yaw", false)
	var by_yaw := turned(before)
	push(way, "throttle", true)
	var fastest := 0.0
	for i in range(5):
		await seconds(0.1)
		fastest = maxf(fastest, speed())
	push(way, "throttle", false)
	var said := "%s, by %s: with nothing touched it turns %.1f degrees and flies %.2f m/s, by the yaw %.0f degrees, by the throttle %.2f m/s" % [world["name"], way, still, resting, by_yaw, fastest]
	# (a world stood close to, the Mandelbrot set's and the sponge's, is flown at slowly: how fast says nothing)
	if still < 1.0 and by_yaw > 5.0 and fastest > 0.02 and fastest > 10.0 * resting:
		print("BY HAND ok: %s" % said)
	else:
		wrong(said)


## A world of Google's picked without a key: the page that asks for one, and the world before it goes on
func locked(world: Dictionary) -> void:
	var before: String = main.map_path
	main.menu.go_home()
	main.menu.open("worlds")
	main.menu.fly_world(world["path"])
	await seconds(1.0)
	if main.menu.is_open and main.menu.page == "key" and main.map_path == before:
		print("BY HAND ok: %s: locked, and it asks for a key" % world["name"])
	else:
		wrong("%s has no key, and picked it doesn't ask for one: the menu's page is %s, the map %s" % [world["name"], main.menu.page, main.map_path])


func run() -> void:
	await loaded()
	main.ui.first_start = false
	Pads.made = {RADIO: ["Made-up radio", false]}
	for axis in range(8):
		move(axis, 0.2)
		move(axis, 0.0)
	if FileAccess.file_exists(main.Lesson.MAP):
		main.ui.change("app", "controls", "pilot")
		main.ui.change("app", "fly_with", "joypad")
		main.start_lesson()
		await loaded()
		await seconds(1.0)
		if main.lesson == null or main.lesson.step != 0:
			wrong("the lesson didn't begin")
		else:
			main.leave_lesson()
	var only := PackedStringArray()
	for argument in Args.user():
		if argument.begins_with("--maps="):
			only = argument.trim_prefix("--maps=").split(",")
	for world in main.menu.worlds():
		if not only.is_empty() and not main.ui.name_of(world["path"]) in only:
			continue
		if main.earth_key.locked(world["path"]):
			await locked(world)
		elif main.earth_key.of_google(world["path"]):
			print("BY HAND left out: %s, which has a key on this machine" % world["name"])
		else:
			for way in WAYS:
				await flown(world, way)
	Pads.made = null
	print("BY HAND %s" % ("PASS" if failures == 0 else "FAIL"))
	get_tree().quit(1 if failures > 0 else 0)
