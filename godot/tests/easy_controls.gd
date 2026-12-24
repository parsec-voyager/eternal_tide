extends Node
## The Easy controls on the desktop (main.gd --test=res://tests/easy_controls.gd, any map with a floor, a test's own
## profile), flown by made-up keys, mouse, gamepad and Quest controllers (stand-ins, as tests/pointed_throttle.gd has
## them): each push goes the way it's asked as the view has it, up and down off the ground; let go, the drone stops; the
## view turns as far as it's told, stays level over the ground and never tips over; the wheel and the D-pad change the
## size; what's touched is what flies; the headset turns a step a push; and a pilot's flight has none of it.
## "EASY CONTROLS PASS", or what's NOT so and FAIL.

const Bindings := preload("res://bindings.gd")
## A gamepad with nothing touched (gamepad.gd's inputs())
const STILL := {"left_x": 0.0, "left_y": 0.0, "right_x": 0.0, "right_y": 0.0, "left_trigger": 0.0, "right_trigger": 0.0,
	"dpad_x": 0.0, "dpad_y": 0.0, "a": false, "b": false, "x": false, "y": false, "lb": false, "rb": false,
	"left_stick": false, "right_stick": false, "back": false, "menu": false}

var main
var failures := 0


## Godot's errors and warnings while it runs, its scripts' and its own (a drawing given a point that's no number)
class Errors extends Logger:
	var lock := Mutex.new()
	var found := PackedStringArray()

	func _log_error(function: String, file: String, line: int, code: String, rationale: String, _editor_notify: bool,
			_error_type: int, script_backtraces: Array) -> void:
		var from: String = "" if script_backtraces.is_empty() else ", from " + script_backtraces[0].format().replace("\n", " ")
		lock.lock()
		# (one said each frame, or for each point of a line, is kept a few times)
		if found.size() < 20:
			found.append("%s %s:%d %s %s%s" % [function, file, line, code, rationale, from])
		lock.unlock()

	func _log_message(_message: String, _error: bool) -> void:
		pass


var errors := Errors.new()


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func frames(n: int) -> void:
	for i in range(n):
		await get_tree().process_frame


## Some of the flight's time: its steps are 0.01 s, and a small map's frames without a window shorter than one. A slower
## frame than 0.1 s flies no more than that (features.rs's MOST_FRAME): counted whole, on a machine that slow, the drone
## hadn't stopped when it was looked at
func fly(seconds: float) -> void:
	while seconds > 0.0:
		await get_tree().process_frame
		seconds -= minf(get_process_delta_time(), 0.1)


func check(what: String, ok: bool, got = null) -> void:
	print("EASY CONTROLS %s: %s%s" % ["ok" if ok else "NOT", what, "" if ok else " (got %s)" % [got]])
	if not ok:
		failures += 1


func hold(code: Key, down: bool) -> void:
	var event := InputEventKey.new()
	event.keycode = code
	event.physical_keycode = code
	event.pressed = down
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func view() -> Basis:
	return main.camera.global_transform.basis.orthonormalized()


## How far the view's tipped up from level, and its horizon over to a side (degrees)
func tipped() -> float:
	return rad_to_deg(asin(clampf(-view().z.dot(main.easy.ground()), -1.0, 1.0)))


func leaning() -> float:
	return rad_to_deg(asin(clampf(view().x.dot(main.easy.ground()), -1.0, 1.0)))


## The map from its start again
func rest() -> void:
	main.load_map(main.map_path)
	while main.load_hold >= 0.0:
		await get_tree().process_frame
	await fly(0.3)


## A control held a moment from rest (by: called with true, then false): how far off the way asked the drone went
## (degrees, the view's axes), what it gained, and what a second later is left of it
func push(what: String, by: Callable, way: Callable) -> void:
	await rest()
	var asked: Vector3 = way.call()
	by.call(true)
	await fly(0.12)
	var gained: Vector3 = main.map.velocity()
	var off := rad_to_deg(gained.angle_to(asked)) if gained.length() > 0.0 else 180.0
	by.call(false)
	await fly(1.0)
	var left: float = main.map.velocity().length() / maxf(gained.length(), 1e-9)
	check("%s: the way it's pushed (%.1f degrees off), stopped a second after (%.1f%% left)" % [what, off, 100.0 * left], off < 5.0 and left < 0.05, [gained, asked, left])


func pad(changed: Dictionary) -> void:
	main.gamepad.test_inputs = STILL.merged(changed, true)


## The view turned by what's done (by), checked against so many degrees right and up
func turned(what: String, by: Callable, right: float, up: float) -> void:
	var was := view()
	var level: Vector3 = main.easy.ground()
	var tip := tipped()
	await by.call()
	var ahead := -was.z - level * -was.z.dot(level)
	var now := -view().z - level * -view().z.dot(level)
	var across := -rad_to_deg(ahead.signed_angle_to(now, level))
	check("%s: %.1f degrees right and %.1f up" % [what, across, tipped() - tip], absf(across - right) < 1.0 + 0.05 * absf(right) and absf(tipped() - tip - up) < 1.0 + 0.05 * absf(up), [across, tipped() - tip])


## xr.gd with what its frame needs of start()'s, the headset's session and layers left out (tests/pointed_throttle.gd's)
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
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	OS.add_logger(errors)
	check("a pilot's unless set otherwise", main.ui.app("controls") == "pilot" and not main.camera.easy, main.ui.app("controls"))
	main.ui.change("app", "fly_with", "keyboard")
	main.ui.change("app", "controls", "easy")
	await frames(3)
	check("the drone's flown, by the Easy controls", main.camera.flies() and main.camera.easy)
	var up := func() -> Vector3: return main.easy.ground()
	for pair in [["W", KEY_W, func() -> Vector3: return -view().z], ["S", KEY_S, func() -> Vector3: return view().z],
			["A", KEY_A, func() -> Vector3: return -view().x], ["D", KEY_D, func() -> Vector3: return view().x],
			["E", KEY_E, up], ["Q", KEY_Q, func() -> Vector3: return -main.easy.ground()]]:
		await push(pair[0], func(down: bool) -> void: hold(pair[1], down), pair[2])
	# The view: level, turned as told, never over the top
	await rest()
	var start := tipped()
	check("the view starts level (%.1f degrees over)" % leaning(), absf(leaning()) < 0.5, leaning())
	var nudge := func(by: Vector2) -> Callable:
		return func() -> void:
			for i in range(10):
				main.easy.moved = by / 10.0
				await get_tree().process_frame
			await frames(2)
	var most: float = rad_to_deg(main.easy.MOUSE_TURN)
	await turned("the mouse 300 pixels right", nudge.call(Vector2(300.0, 0.0)), 300.0 * most, 0.0)
	await turned("and 200 up", nudge.call(Vector2(0.0, -200.0)), 0.0, 200.0 * most)
	main.ui.change("app", "look_speed", 200.0)
	main.ui.change("app", "look_invert", true)
	await turned("twice the Look Speed, turned over: 100 up looks down", nudge.call(Vector2(0.0, -100.0)), 0.0, -200.0 * most)
	main.ui.change("app", "look_speed", 100.0)
	main.ui.change("app", "look_invert", false)
	await nudge.call(Vector2(500.0, -9000.0)).call()
	check("looking up as far as it goes: short of overhead (%.1f degrees)" % tipped(), absf(tipped() - rad_to_deg(main.easy.TIP_MOST)) < 0.5, tipped())
	await nudge.call(Vector2(0.0, 9000.0)).call()
	check("and down (%.1f)" % tipped(), absf(tipped() + rad_to_deg(main.easy.TIP_MOST)) < 0.5, tipped())
	# (flown a way over the map and let go, the view's as level as it was)
	await rest()
	hold(KEY_D, true)
	hold(KEY_E, true)
	await fly(1.5)
	hold(KEY_D, false)
	hold(KEY_E, false)
	await fly(4.0)
	check("flown a way and let go: level (%.1f degrees over), tipped as it was (%.1f, %.1f)" % [leaning(), start, tipped()], absf(leaning()) < 1.0 and absf(tipped() - start) < 2.0, [leaning(), start, tipped()])
	# The wheel
	await rest()
	var size: float = main.map.drone_scale()
	for i in range(3):
		main.easy.scrolled(-1.0)
	await fly(0.6)
	var small: float = main.map.drone_scale()
	check("the wheel three notches: smaller (%.0f%% of it)" % [100.0 * small / size], small < 0.97 * size, [size, small])
	# A gamepad picked up: it flies, with nothing chosen
	await rest()
	main.gamepad.test_inputs = STILL.duplicate()
	await frames(3)
	check("a gamepad untouched: still the keyboard", main.ui.app("fly_with") == "keyboard", main.ui.app("fly_with"))
	for test in [["the left stick ahead", {"left_y": 1.0}, func() -> Vector3: return -view().z], ["the left stick right", {"left_x": 1.0}, func() -> Vector3: return view().x],
			["the right trigger", {"right_trigger": 1.0}, up], ["the left trigger", {"left_trigger": 1.0}, func() -> Vector3: return -main.easy.ground()]]:
		await push(test[0], func(down: bool) -> void: pad(test[1] if down else {}), test[2])
	check("and it's what flies now", main.ui.app("fly_with") == "gamepad", main.ui.app("fly_with"))
	await rest()
	size = main.map.drone_scale()
	pad({"dpad_y": -1.0})
	await fly(0.5)
	pad({})
	await frames(3)
	check("the D-pad down: smaller (%.0f%% of it)" % [100.0 * main.map.drone_scale() / size], main.map.drone_scale() < 0.97 * size, main.map.drone_scale())
	var was := view()
	pad({"right_x": 1.0})
	# (the view turns by the whole of a slow frame, which the drone doesn't fly)
	await get_tree().create_timer(0.5).timeout
	pad({})
	await frames(3)
	var turn := rad_to_deg((view() * was.inverse()).get_rotation_quaternion().get_angle())
	check("the right stick over half a second: turned (%.0f degrees)" % turn, turn > 15.0 and turn < 90.0, turn)
	hold(KEY_W, true)
	await frames(3)
	hold(KEY_W, false)
	await frames(3)
	check("a key pressed: the keyboard flies again", main.ui.app("fly_with") == "keyboard", main.ui.app("fly_with"))
	# The panel open: nothing flies
	main.ui.toggle()
	await fly(0.6)
	hold(KEY_D, true)
	await fly(0.3)
	hold(KEY_D, false)
	check("the panel open: the keys fly nothing", main.map.velocity().length() < 0.5, main.map.velocity())
	main.ui.toggle()
	main.gamepad.test_inputs = {}
	# The headset's
	main.ui.change("app", "fly_with", "quest")
	var xr = stand_in()
	main.xr = xr
	await rest()
	check("in the headset the view's all level (%.1f, %.1f)" % [tipped(), leaning()], absf(tipped()) < 1.0 and absf(leaning()) < 1.0, [tipped(), leaning()])
	was = view()
	for i in range(3):
		xr.test_inputs = {"right_x": 1.0}
		await fly(0.2)
		if i == 0:
			turn = rad_to_deg((view() * was.inverse()).get_rotation_quaternion().get_angle())
			check("the right stick held over: one step (%.1f degrees)" % turn, absf(turn - 30.0) < 1.0, turn)
		xr.test_inputs = {"right_x": 0.0}
		await fly(0.1)
	turn = rad_to_deg((view() * was.inverse()).get_rotation_quaternion().get_angle())
	check("three pushes of it: three (%.1f)" % turn, absf(turn - 90.0) < 2.0, turn)
	var way := Vector3(0.3, 1.0, -0.5).normalized()
	xr.right.transform = Transform3D(Basis.looking_at(way, Vector3.RIGHT), Vector3(0.2, -0.3, -0.4))
	await push("a grip squeezed", func(down: bool) -> void: xr.test_grip = {"left": 0.0, "right": 1.0 if down else 0.0}, func() -> Vector3: return view() * way)
	main.xr = null
	xr.queue_free()
	# A pilot's flight has none of it
	main.ui.change("app", "controls", "pilot")
	main.ui.change("app", "fly_with", "keyboard")
	await rest()
	hold(KEY_W, true)
	await frames(3)
	check("Pilot: W is the throttle", main.camera.keys().get("throttle", 0.0) == 1.0 and not main.camera.keys().has("look_x"), main.camera.keys())
	hold(KEY_W, false)
	main.ui.change("app", "controls", "easy")
	main.ui.change("app", "fly_with", "joypad")
	await frames(3)
	check("a radio always flies as a pilot's", not main.camera.easy and not main.camera.keys().has("look_x"), main.camera.keys())
	check("no errors or warnings", errors.found.is_empty(), errors.found)
	print("EASY CONTROLS %s" % ("PASS" if failures == 0 else "FAIL (%d)" % failures))
	await frames(3)
	get_tree().quit()
