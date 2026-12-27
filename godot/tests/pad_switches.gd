extends Node
## A gamepad's frame run to its end (main.gd --test=res://tests/pad_switches.gd --profile=<a test's own>, in a window):
## Fly With set to the gamepad, a made-up pad's controls given (gamepad.gd's test_inputs), and after some frames the
## panel's live table of the pad must be filled (the last thing a gamepad's frame does: an action the gamepad has no
## setting for once threw in the frame's switches, every frame, and stopped all after it), and its Next Map button
## must fly the next map, with no script error on the way; and its throttle goes off with a map picked in the panel, and
## with another device picked in the menu. Prints "PAD SWITCHES PASS" or FAIL.

## Godot's script errors while it runs
class Errors extends Logger:
	var lock := Mutex.new()
	var found := PackedStringArray()

	func _log_error(function: String, file: String, line: int, code: String, rationale: String, _editor_notify: bool,
			error_type: int, _script_backtraces: Array) -> void:
		if error_type == Logger.ERROR_TYPE_SCRIPT:
			lock.lock()
			found.append("%s %s:%d %s %s" % [function, file, line, code, rationale])
			lock.unlock()

	func _log_message(_message: String, _error: bool) -> void:
		pass


const Pads := preload("res://pads.gd")

var main: Node
var errors := Errors.new()


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func frames(count: int) -> void:
	for i in range(count):
		await get_tree().process_frame


func run() -> void:
	while main.map == null:
		await get_tree().process_frame
	OS.add_logger(errors)
	main.ui.change("app", "fly_with", "gamepad")
	var now: Dictionary = main.gamepad.inputs(0)
	main.gamepad.test_inputs = now
	await frames(20)
	var filled: bool = main.ui.pad_state.has("throttle")
	print("PAD SWITCHES %s: the gamepad's frame runs to its end (the panel's table of it filled)" % ("ok" if filled else "FAIL"))
	var loads: int = main.loads
	var button := String(main.ui.app("pad_next_map"))
	now = now.duplicate()
	now[button] = true
	main.gamepad.test_inputs = now
	await frames(5)
	now = now.duplicate()
	now[button] = false
	main.gamepad.test_inputs = now
	await frames(40)
	var next: bool = main.loads > loads
	print("PAD SWITCHES %s: its Next Map button (%s) flies the next map" % ["ok" if next else "FAIL", button])
	# The throttle: its button gives a third of the full thrust (33 of 100 newtons) whatever the map's Maximum Thrust,
	# which the panel hides while a gamepad flies
	var forward := String(main.ui.app("pad_throttle_forward"))
	var gained := []
	for most in [30.0, 5.0]:
		main.load_map(main.map_path)
		await frames(30)
		main.ui.change("control_settings", "max_thrust", most)
		now = main.gamepad.inputs(0)
		now[forward] = true
		main.gamepad.test_inputs = now
		await frames(3)
		now = now.duplicate()
		now[forward] = false
		main.gamepad.test_inputs = now
		var until := Time.get_ticks_msec() + 1000
		while Time.get_ticks_msec() < until:
			await get_tree().process_frame
		gained.append([main.camera.extra.get("thrust"), main.map.velocity().length() / main.map.drone_scale()])
	var thirds: bool = gained[0][0] != null and absf(gained[0][0] - 100.0 / 3.0) < 0.01 and absf(gained[1][0] - 100.0 / 3.0) < 0.01
	# (with no controller connected at all the app flies nothing, a made-up pad's effects neither: the speeds then
	# say nothing, and only the thrust asked for is held)
	var flown: bool = not Pads.connected().is_empty()
	var same: bool = not flown or (gained[0][1] > 0.0 and absf(gained[1][1] / gained[0][1] - 1.0) < 0.1)
	print("PAD SWITCHES %s: the throttle's button gives 33.3 newtons, and the same speed after a second with Maximum Thrust at 30 and at 5 (%s)%s" % [
		"ok" if thirds and same else "FAIL", str(gained), "" if flown else " (no controller connected: nothing flew, the speeds not held)"])
	# The throttle on, the panel opened and a map chosen in it: the new flight starts with the throttle off, the panel
	# still open (it flew on with the old flight's throttle until the panel shut: the code review of 17 December 2026)
	if not main.ui.is_open:
		main.toggle_panel()
	await frames(3)
	var held = main.camera.extra.get("thrust")
	main.load_map(main.map_path)
	await frames(5)
	var carried = main.camera.extra.get("thrust")
	var off: bool = held != null and carried == null
	print("PAD SWITCHES %s: a map chosen in the panel with the throttle on starts with it off (thrust %s with the panel open, %s in the new flight)" % ["ok" if off else "FAIL", str(held), str(carried)])
	if main.ui.is_open:
		main.toggle_panel()
	await frames(3)
	var hidden := false
	var shown_for_radio := false
	for pair in main.ui.sometimes:
		if String(pair[1]).begins_with("!gamepad"):
			hidden = not pair[0].visible
	main.ui.change("app", "fly_with", "joypad")
	await frames(5)
	for pair in main.ui.sometimes:
		if String(pair[1]).begins_with("!gamepad"):
			shown_for_radio = pair[0].visible
	print("PAD SWITCHES %s: the panel's Maximum Thrust is hidden while a gamepad flies, and back for a radio" % ("ok" if hidden and shown_for_radio else "FAIL"))
	# The throttle on, the menu opened and another device picked in it: nothing of the pad's flies on with that one
	main.ui.change("app", "fly_with", "gamepad")
	await frames(5)
	now = main.gamepad.inputs(0)
	now[forward] = true
	main.gamepad.test_inputs = now
	await frames(3)
	now = now.duplicate()
	now[forward] = false
	main.gamepad.test_inputs = now
	await frames(3)
	held = main.camera.extra.get("thrust")
	main.menu.open()
	await frames(3)
	main.ui.change("app", "fly_with", "keyboard")
	await frames(3)
	main.menu.fly()
	await frames(5)
	var let_go: bool = held != null and main.camera.extra.is_empty() and main.camera.shown_sticks.is_empty() and main.ui.pad_state.is_empty()
	print("PAD SWITCHES %s: another device picked in the menu with the throttle on flies without it (thrust %s before, then %s)" % ["ok" if let_go else "FAIL", str(held), str(main.camera.extra)])
	filled = filled and thirds and same and off and hidden and shown_for_radio and let_go
	OS.remove_logger(errors)
	var clean := errors.found.is_empty()
	print("PAD SWITCHES %s: no script error on the way%s" % ["ok" if clean else "FAIL", "" if clean else " (%d, the first: %s)" % [errors.found.size(), errors.found[0]]])
	print("PAD SWITCHES PASS" if filled and next and clean else "PAD SWITCHES FAIL")
	get_tree().quit()
