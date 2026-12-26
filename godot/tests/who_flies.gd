extends Node
## Who has the controls (helm.gd, pads.gd), with a made-up radio and a made-up gamepad (joypads.gd), so with nothing
## plugged in (main.gd --test=res://tests/who_flies.gd --profile=<a test's own>, headless is fine): a radio pulled out and
## plugged in again; a radio beside a gamepad connected before it; a radio set up before it's there; the panel's switch
## and click of a radio; what flies on, and what doesn't, as the panel changes the map or the device; the menu worked by
## either; the keys held as another window comes up. Prints each step and "WHO FLIES PASS" or FAIL.

const Joypads := preload("res://tests/joypads.gd")
const GAMEPAD := 3
const RADIO := 7
## The radio's channels at rest: its switches (orbit, the click) one-way, at their lower end
const REST := [0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, -1.0]

var main: Node
var ui: CanvasLayer
var failures := 0


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	run.call_deferred()


func check(what: String, ok: bool, got = null) -> void:
	print("WHO FLIES %s: %s%s" % ["ok" if ok else "FAIL", what, "" if ok else " (got %s)" % [got]])
	if not ok:
		failures += 1


func frames(n: int) -> void:
	for i in range(n):
		await get_tree().process_frame


func wait(seconds: float) -> void:
	var until := Time.get_ticks_msec() + int(1000.0 * seconds)
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame


## The map flown again from its start
func again() -> void:
	main.load_map(main.map_path)
	await flying()


func flying() -> void:
	await frames(2)
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	await frames(5)


## Every channel of the radio moved, then at rest, but those given (channel -> position)
func radio(held := {}) -> void:
	for a in range(8):
		Joypads.move(RADIO, a, 0.5)
	await frames(2)
	for a in range(8):
		Joypads.move(RADIO, a, held.get(a, REST[a]))
	await frames(2)


func speed() -> float:
	return main.map.velocity().length() / main.map.drone_scale()


func pivot() -> Vector3:
	return main.map.hud().get("pivot", Vector3.ZERO)


func selected() -> bool:
	return "selected true" in main.map.stats()


func setting(group: String, id: String) -> Variant:
	return ui.current().get(group, {}).get(id)


func shut() -> void:
	if ui.is_open:
		ui.set_open(false)
	await frames(3)


func run() -> void:
	ui = main.ui
	Joypads.none()
	await flying()
	ui.change("app", "controls", "pilot")
	ui.change("app", "fly_with", "joypad")
	ui.change("drone_physics", "gravity", 0.0)
	ui.change("control_settings", "auto_scale", false)
	var throttle: int = main.map.stick_axis("throttle")
	var own_zoom = setting("control_axes", "zoom")

	# A radio set up before it's plugged in
	ui.change("control_axes", "zoom", "6")
	check("set up with no radio connected: it says it's kept", ui.message.text == ui.NO_DEVICE and setting("control_axes", "zoom") == "6", [ui.message.text, setting("control_axes", "zoom")])
	Joypads.plug(GAMEPAD, "Made-up gamepad", true)
	await frames(3)
	check("a gamepad plugged in doesn't take it", setting("control_axes", "zoom") == own_zoom, setting("control_axes", "zoom"))
	Joypads.pull(GAMEPAD)
	Joypads.plug(RADIO, "Made-up radio")
	await frames(3)
	check("the radio plugged in: its axis is as it was set, and kept for it", setting("control_axes", "zoom") == "6"
		and ui.profile["devices"].get("Made-up radio", {}).get("control_axes", {}).get("zoom") == "6" and not ui.profile["devices"].has(""), [setting("control_axes", "zoom"), ui.profile["devices"]])
	ui.forget_device()

	# Pulled out and plugged in again, no channel moved since: Godot has them all at 0, halfway on for a one-way switch
	await radio()
	await again()
	await frames(20)
	check("a radio at rest: no orbit, no move", pivot() == Vector3.ZERO and speed() < 1e-6, [pivot(), speed()])
	Joypads.pull(RADIO)
	await frames(10)
	Joypads.plug(RADIO, "Made-up radio")
	await frames(30)
	check("pulled out and plugged in again: still at rest, every switch", pivot() == Vector3.ZERO and speed() < 1e-6 and is_nan(main.camera.axis(RADIO, 4)), [pivot(), speed(), main.camera.axis(RADIO, 4)])

	# A gamepad connected before the radio
	Joypads.none()
	Joypads.plug(GAMEPAD, "Made-up gamepad", true)
	Joypads.plug(RADIO, "Made-up radio")
	await again()
	await radio({throttle: 1.0})
	await frames(30)
	check("beside a gamepad, the radio flies", speed() > 0.1, speed())
	check("and it's the one the panel sets up", ui.device_name == "Made-up radio", ui.device_name)
	await radio()
	ui.set_open(true)
	ui.start_learn("zoom", Button.new())
	Joypads.move(RADIO, 5, 1.0)
	await frames(4)
	check("Assign hears it", setting("control_axes", "zoom") == "5" and ui.learning == "", [setting("control_axes", "zoom"), ui.message.text])
	ui.stop_learn("")
	ui.forget_device()
	await shut()
	ui.change("app", "fly_with", "gamepad")
	check("with Fly With on the gamepad, the gamepad flies", main.helm.joypad() == GAMEPAD, main.helm.joypad())
	ui.change("app", "fly_with", "joypad")

	# The throttle on, the panel opened, a map picked in it: the new flight isn't pushed by the old one's
	await again()
	await radio({throttle: 1.0})
	await frames(10)
	ui.set_open(true)
	await frames(10)
	var before := speed()
	await wait(0.3)
	check("with the panel open the flight goes on as the radio was", main.camera.radio_rests and before > 0.0 and speed() > before, [main.camera.radio_rests, before, speed()])
	await again()
	await frames(20)
	check("a map picked in the panel begins at rest", main.camera.radio_rests and speed() < 1e-6, [main.camera.radio_rests, speed()])
	await shut()
	await frames(10)
	check("the panel shut, the radio flies it", speed() > 0.0, speed())
	await radio()

	# The panel's switch learned with the panel open: it's on, and the panel stays; flipped back, the panel shuts
	ui.set_open(true)
	await wait(0.4)
	ui.start_learn_button(Button.new())
	Joypads.press(RADIO, 11, true)
	await wait(1.0)
	check("a switch given to the panel: the panel stays open", ui.is_open and ui.app("radio_panel") == "button" and int(ui.app("radio_panel_button")) == 11, [ui.is_open, ui.app("radio_panel"), ui.app("radio_panel_button")])
	Joypads.press(RADIO, 11, false)
	await frames(5)
	check("flipped back: it shuts", not ui.is_open, ui.is_open)
	Joypads.press(RADIO, 11, true)
	await frames(5)
	check("and on again: it opens", ui.is_open, ui.is_open)
	Joypads.press(RADIO, 11, false)
	await frames(5)
	await shut()
	ui.change("app", "radio_panel", "sticks")

	# The panel's X pressed by the radio's click: the click isn't the flight's too
	ui.change("control_settings", "select_nearest", false)
	ui.change("control_settings", "auto_deselect", true)
	await again()
	for at in [1.0, -1.0]:
		Joypads.move(RADIO, 7, at)
		await frames(5)
	check("clicked and let go: nothing selected", not selected(), main.map.stats())
	ui.set_open(true)
	await wait(0.5)
	ui.ready_to_shut()
	await frames(3)
	Joypads.move(RADIO, 7, 1.0)
	await frames(10)
	check("the panel shut by the radio's click: nothing's selected by it", not ui.is_open and not selected(), [ui.is_open, main.map.stats()])
	Joypads.move(RADIO, 7, -1.0)
	await frames(5)
	Joypads.move(RADIO, 7, 1.0)
	await frames(5)
	check("the next click selects", selected(), main.map.stats())
	Joypads.move(RADIO, 7, -1.0)
	await frames(5)

	# The menu, worked by either
	main.menu.open()
	await wait(0.4)
	var view: Viewport = main.menu.get_viewport()
	var first: Control = view.gui_get_focus_owner()
	Joypads.move(RADIO, 1, -0.5)
	await frames(4)
	Joypads.move(RADIO, 1, 0.0)
	await frames(4)
	var second: Control = view.gui_get_focus_owner()
	check("in the menu the radio's stick moves", second != null and second != first, [first, second])
	Joypads.press(GAMEPAD, JOY_BUTTON_DPAD_DOWN, true)
	await frames(4)
	Joypads.press(GAMEPAD, JOY_BUTTON_DPAD_DOWN, false)
	await frames(4)
	check("and the gamepad's D-pad", view.gui_get_focus_owner() != second, second)
	main.menu.fly()
	await frames(5)

	# A gamepad's throttle on, another device picked in the panel and the gamepad again: it's off
	ui.change("app", "fly_with", "gamepad")
	await frames(3)
	Joypads.press(GAMEPAD, JOY_BUTTON_RIGHT_SHOULDER, true)
	await frames(3)
	Joypads.press(GAMEPAD, JOY_BUTTON_RIGHT_SHOULDER, false)
	await frames(3)
	check("the gamepad's throttle on", main.camera.extra.has("thrust"), main.camera.extra)
	ui.set_open(true)
	await frames(3)
	check("and on with the panel open", main.camera.extra.has("thrust"), main.camera.extra)
	ui.change("app", "fly_with", "keyboard")
	await frames(3)
	ui.change("app", "fly_with", "gamepad")
	await frames(3)
	check("the keyboard picked, then the gamepad again: off", not main.camera.extra.has("thrust"), main.camera.extra)
	await shut()
	check("and off with the panel shut", not main.camera.extra.has("thrust"), main.camera.extra)

	# A key held as another window comes up is let go
	ui.change("app", "fly_with", "keyboard")
	await again()
	var key := InputEventKey.new()
	key.keycode = KEY_W
	key.physical_keycode = KEY_W
	key.pressed = true
	Input.parse_input_event(key)
	await frames(10)
	check("W held: it flies", speed() > 0.0 and Input.is_key_pressed(KEY_W), speed())
	get_tree().root.propagate_notification(NOTIFICATION_APPLICATION_FOCUS_OUT)
	await frames(3)
	check("another window comes up: W is let go", not Input.is_key_pressed(KEY_W) and not Input.is_physical_key_pressed(KEY_W), [Input.is_key_pressed(KEY_W), Input.is_physical_key_pressed(KEY_W)])

	Joypads.real()
	print("WHO FLIES %s" % ("PASS" if failures == 0 else "FAIL (%d)" % failures))
	get_tree().quit()
