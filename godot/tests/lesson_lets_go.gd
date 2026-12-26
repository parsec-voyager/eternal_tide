extends Node
## The first lesson lets go of the drone (main.gd --test=res://tests/lesson_lets_go.gd --map=<the lesson's own world>,
## a test's own profile, with no controller connected): it turns the view itself as it starts and on its swoop down to
## the first gate, and nothing of that may fly on after. With the pilot's own controls it did, for as long as the game
## ran: nothing but the Easy controls, a gamepad and the headset writes a frame's moves anew, so with a radio or the
## pilot's keys the lesson's first turn was made again in every frame, in every map (the user, 25 December 2026: "now
## the drone wont stop spinning"). With each of the pilot's controllers (the radio made up: pads.gd's made) the drone
## holds still with nothing touched after the first turn, with the panel opened over the swoop, after the swoop, and on
## another map once the lesson's left; and the view the Easy controls keep level is the pilot's own again as they're
## changed for the pilot's. Prints "LETS GO PASS" or what's NOT so and FAIL.

const Pads := preload("res://pads.gd")
const RADIO := 7
const OTHER := "res://maps/torus_strapwork.json"
## No more than this is still (degrees a second)
const STILL := 1.0
const LONGEST := 60.0

var main: Node
var failures := 0


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	run.call_deferred()


func check(what: String, ok: bool, got = null) -> void:
	print("LETS GO %s: %s%s" % ["ok" if ok else "NOT", what, "" if ok else " (got %s)" % [got]])
	if not ok:
		failures += 1


## The radio's axis moved to a position, as its own event
func move(axis: int, value: float) -> void:
	var event := InputEventJoypadMotion.new()
	event.device = RADIO
	event.axis = axis
	event.axis_value = value
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func frames(count: int) -> void:
	for i in range(count):
		await get_tree().process_frame


func until(so: Callable) -> bool:
	var end := Time.get_ticks_msec() + int(1000.0 * LONGEST)
	while not so.call():
		if Time.get_ticks_msec() > end:
			return false
		await get_tree().process_frame
	return true


func loaded() -> bool:
	return main.map != null and main.load_hold < 0.0


## How fast the drone turns with nothing touched (degrees a second): the most of any of ten frames in turn
func turning() -> float:
	await frames(3)
	var most := 0.0
	for i in range(10):
		var was: Quaternion = main.map.camera_basis().get_rotation_quaternion()
		await get_tree().process_frame
		var turned := rad_to_deg(was.angle_to(main.map.camera_basis().get_rotation_quaternion()))
		# (two like ones are up to 0.06 degrees apart by their 32-bit numbers)
		if turned > 0.1:
			most = maxf(most, turned / get_process_delta_time())
	return most


func still(what: String) -> void:
	# (the Easy controls, which fly the lesson but with a radio, may still be bringing the view level with the ground)
	var turned: float = await turning()
	var end := Time.get_ticks_msec() + 3000
	while main.camera.easy and turned >= STILL and Time.get_ticks_msec() < end:
		turned = await turning()
	check("%s: the drone holds still" % what, turned < STILL and not get_tree().paused, "%.0f degrees a second%s" % [turned, ", paused" if get_tree().paused else ""])
	if not main.camera.easy:
		check("%s: and its view is the pilot's" % what, not main.camera.keys().has("look_x"), main.camera.keys())


func flown(with: String) -> void:
	main.ui.change("app", "controls", "pilot")
	main.ui.change("app", "fly_with", with)
	Pads.made = {RADIO: ["Made-up radio", false]} if with == "joypad" else null
	if with == "joypad":
		for axis in range(4):
			move(axis, 0.2)
			move(axis, 0.0)
	main.start_lesson()
	var lesson: Node = main.lesson
	check("%s: the lesson starts, and has the drone turned to its first view" % with,
		await until(func() -> bool: return loaded() and lesson.step == 0 and lesson.guiding == ""), [lesson.step, lesson.guiding])
	await still("%s: after the lesson's first turn" % with)
	lesson.praise()
	check("%s: its swoop begins" % with, await until(func() -> bool: return lesson.guiding == "swoop"), lesson.guiding)
	await frames(3)
	main.ui.set_open(true)
	await still("%s: the panel opened over the swoop" % with)
	main.ui.set_open(false)
	check("%s: and ends" % with, await until(func() -> bool: return lesson.guiding == ""), lesson.guiding)
	await still("%s: after the swoop" % with)
	# Left early, in the frame of its turn: started over, and another map picked
	main.start_lesson()
	lesson = main.lesson
	await until(func() -> bool: return loaded() and lesson.step == 0)
	main.leave_lesson()
	main.menu.fly()
	main.load_map(OTHER)
	await until(loaded)
	await still("%s: on another map, the lesson left" % with)


func run() -> void:
	await until(loaded)
	for with in ["joypad", "keyboard", "gamepad"]:
		await flown(with)
	# The Easy controls changed for the pilot's
	main.ui.change("app", "fly_with", "keyboard")
	main.ui.change("app", "controls", "easy")
	await frames(5)
	check("the Easy controls keep the view level", main.camera.easy)
	main.ui.change("app", "controls", "pilot")
	await still("the Easy controls changed for the pilot's")
	Pads.made = null
	print("LETS GO %s" % ("PASS" if failures == 0 else "FAIL"))
	get_tree().quit(1 if failures > 0 else 0)
