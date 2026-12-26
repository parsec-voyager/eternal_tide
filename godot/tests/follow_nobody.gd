extends Node
## Follow a Pilot on with no pilot there (main.gd --test=res://tests/follow_nobody.gd --map=<one whose click is on an
## axis>, a test's own profile, with no controller connected): nothing flies here then, which the menu says once a
## pilot's been looked for a while, with the way out worked by the keyboard, the mouse and a radio (made up: pads.gd's
## made). Kept from another day it had left a world, and a lesson, that answered no control and said nothing of it (the
## user, 25 December 2026). Each way out gives the drone back to the controls; keeping on waiting leaves the picture
## bare, Esc brings the page back, and a pilot found takes it away. A world or the lesson picked in the start menu is
## flown here, whatever was followed. Prints "NOBODY PASS" or what's NOT so and FAIL.

const Pads := preload("res://pads.gd")
const RADIO := 7
const LONGEST := 40.0

var main: Node
var failures := 0


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	run.call_deferred()


func check(what: String, ok: bool, got = null) -> void:
	print("NOBODY %s: %s%s" % ["ok" if ok else "NOT", what, "" if ok else " (got %s)" % [got]])
	if not ok:
		failures += 1


func frames(count: int) -> void:
	for i in range(count):
		await get_tree().process_frame


func until(so: Callable, seconds := LONGEST) -> bool:
	var end := Time.get_ticks_msec() + int(1000.0 * seconds)
	while not so.call():
		if Time.get_ticks_msec() > end:
			return false
		await get_tree().process_frame
	return true


func press(code: Key) -> void:
	for down in [true, false]:
		hold(code, down)
		await frames(2)


func hold(code: Key, down: bool) -> void:
	var event := InputEventKey.new()
	event.keycode = code
	event.physical_keycode = code
	event.pressed = down
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func click(at: Vector2) -> void:
	for down in [true, false]:
		var event := InputEventMouseButton.new()
		event.button_index = MOUSE_BUTTON_LEFT
		event.position = at
		event.global_position = at
		event.pressed = down
		get_viewport().push_input(event, true)
		await frames(2)


func move(axis: int, value: float) -> void:
	var event := InputEventJoypadMotion.new()
	event.device = RADIO
	event.axis = axis
	event.axis_value = value
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func shown() -> bool:
	return main.menu.is_open and main.menu.page == "following"


func button(text: String) -> Button:
	for one in main.menu.buttons():
		if one.text == text:
			return one
	return null


## Follow a Pilot turned on: nothing flies, and the menu says so in a while, not before
func follow(how: String) -> void:
	main.ui.change("app", "spectator", true)
	await frames(3)
	check("%s: Follow a Pilot on, nothing over the picture at once" % how, main.camera.spectator and not main.menu.is_open)
	check("%s: with no pilot found the menu says so" % how, await until(shown), main.menu.page)


## The drone is flown here again: by the key W, which the pilot's controls have as the throttle
func flies(how: String) -> void:
	check("%s: Follow a Pilot is off and the page gone" % how, not main.ui.app("spectator") and not main.camera.spectator and not main.menu.is_open)
	await until(func() -> bool: return main.load_hold < 0.0)
	await frames(3)
	hold(KEY_W, true)
	check("%s: and W flies the drone" % how, await until(func() -> bool: return main.map.velocity().length() > 0.1 * main.map.drone_scale(), 5.0), main.map.velocity())
	hold(KEY_W, false)


func run() -> void:
	await until(func() -> bool: return main.map != null and main.load_hold < 0.0)
	main.menu.shut()
	main.ui.change("app", "controls", "pilot")
	main.ui.change("app", "fly_with", "keyboard")
	# Waited on: the picture bare, Esc for the page again, and a pilot found takes it away
	await follow("waiting")
	await press(KEY_ESCAPE)
	check("Esc: the page goes, still following", not main.menu.is_open and main.camera.spectator and main.ui.app("spectator"))
	await get_tree().create_timer(main.menu.FIND_FOR + 1.0).timeout
	check("and stays away", not main.menu.is_open)
	await press(KEY_ESCAPE)
	check("Esc again: it's back", shown())
	main.link.received = 1
	await frames(3)
	check("a pilot heard from: it goes by itself", not main.menu.is_open and main.camera.spectator)
	main.ui.change("app", "spectator", false)
	await until(func() -> bool: return main.load_hold < 0.0)
	# The three ways out
	await follow("keyboard")
	await press(KEY_ENTER)
	await flies("keyboard, Enter")
	await follow("mouse")
	var on := button("Fly here instead")
	await click(on.get_global_transform_with_canvas() * (on.size / 2.0))
	await flies("mouse, a click")
	Pads.made = {RADIO: ["Made-up radio", false]}
	main.ui.change("app", "fly_with", "joypad")
	var axis: int = main.map.click_axis()
	check("the map's click is on an axis of the radio's", axis >= 0, axis)
	for a in range(4):
		move(a, 0.2)
		move(a, 0.0)
	move(axis, -1.0)
	await follow("radio")
	# (a stick down, then up again, once the menu has seen where it rests)
	await get_tree().create_timer(1.0).timeout
	for to in [[-0.6, "Keep waiting for a pilot"], [0.6, "Fly here instead"]]:
		move(1, to[0])
		await frames(3)
		move(1, 0.0)
		await get_tree().create_timer(0.3).timeout
		check("radio: its stick goes to \"%s\"" % to[1], get_viewport().gui_get_focus_owner() == button(to[1]), get_viewport().gui_get_focus_owner())
	move(axis, 1.0)
	await frames(3)
	move(axis, -1.0)
	await flies("radio, its click")
	# A world picked in the menu's list, and the lesson: flown here, each loaded once
	Pads.made = null
	main.ui.change("app", "fly_with", "keyboard")
	main.ui.change("app", "spectator", true)
	await frames(3)
	var loads: int = main.loads
	main.menu.open("worlds")
	main.menu.fly_world(main.map_path)
	await flies("a world picked in the menu")
	check("a world picked in the menu: loaded once", main.loads == loads + 1, main.loads - loads)
	if FileAccess.file_exists(main.Lesson.MAP):
		main.ui.change("app", "spectator", true)
		await frames(3)
		main.start_lesson()
		check("the lesson picked: flown here", main.lesson != null and not main.camera.spectator and not main.ui.app("spectator"), main.lesson)
		check("its first step comes", await until(func() -> bool: return main.lesson != null and main.lesson.step == 0))
		# (turned on in the panel meanwhile)
		main.ui.change("app", "spectator", true)
		check("Follow a Pilot on in the lesson, and nobody there: the menu says so", await until(shown), main.menu.page)
		await press(KEY_ENTER)
		check("and flown here the lesson begins again", main.lesson != null and not main.camera.spectator, main.lesson)
		check("with its first step", await until(func() -> bool: return main.lesson != null and main.lesson.step == 0))
	print("NOBODY %s" % ("PASS" if failures == 0 else "FAIL"))
	get_tree().quit(1 if failures > 0 else 0)
