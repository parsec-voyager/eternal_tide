extends Node
## Who has the controls (helm.gd, pads.gd), with a made-up radio and a made-up gamepad (joypads.gd), so with nothing
## plugged in (main.gd --test=res://tests/who_flies.gd --profile=<a test's own>, headless is fine): a radio pulled out and
## plugged in again; a radio beside a gamepad connected before it; a radio set up before it's there; the panel's switch
## and click of a radio; what flies on, and what doesn't, as the panel changes the map or the device; the menu worked by
## either; the keys held as another window comes up; a radio in the headset, where Android gives its Lens Clip
## channel as 0 to 1; and a controller announced again in flight, as Android does. Prints each step and "WHO FLIES PASS"
## or FAIL.

const Pads := preload("res://pads.gd")
const Joypads := preload("res://tests/joypads.gd")
const GAMEPAD := 3
const RADIO := 7
## The radio's channels at rest: its switches (orbit, the click) one-way, at their lower end
const REST := [0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, -1.0]
## The most a frame flies, in seconds, however long it took (features.rs's)
const MOST_FRAME := 0.1

var main: Node
var ui: CanvasLayer
var failures := 0


## Android's input devices as pads.gd asks Java for them (android.view.InputDevice): a keyboard, and once it's `there` a
## radio, whose seventh channel (Android's axis 19, THROTTLE) goes from 0 to 1 and the rest from -1 to 1, with a hat
## between them, which Godot has as buttons
class Devices:
	const AXES := {0: -1.0, 1: -1.0, 11: -1.0, 12: -1.0, 13: -1.0, 14: -1.0, 15: -1.0, 16: -1.0, 19: 0.0, 20: -1.0}
	var there := false

	func getDeviceIds() -> PackedInt32Array:
		return PackedInt32Array([1, 5]) if there else PackedInt32Array([1])

	func getDevice(id: int) -> Device:
		return Device.new("A radio in the headset", AXES) if id == 5 else Device.new("A keyboard", {})


class Device:
	var name := ""
	var ranges := []

	func _init(own_name: String, axes: Dictionary) -> void:
		name = own_name
		for code in axes:
			ranges.append(MotionRange.new(code, axes[code]))

	func getName() -> String:
		return name

	func getMotionRanges() -> JavaList:
		return JavaList.new(ranges)

	func getMotionRange(axis: int, source: int) -> MotionRange:
		for r in ranges:
			if r.getAxis() == axis and r.getSource() == source:
				return r
		return null


class MotionRange:
	var axis := 0
	var least := 0.0

	func _init(code: int, from: float) -> void:
		axis = code
		least = from

	func getAxis() -> int:
		return axis

	func getSource() -> int:
		return 0x01000010

	func isFromSource(source: int) -> bool:
		return getSource() & source == source

	func getMin() -> float:
		return least

	func getMax() -> float:
		return 1.0


## A Java list, as a release build has it: its get() is never reached, Godot's own object's answers
class JavaList:
	var items := []

	func _init(of: Array) -> void:
		items = of

	func size() -> int:
		return items.size()


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	run.call_deferred()


func check(what: String, ok: bool, got = null) -> void:
	print("WHO FLIES %s: %s%s" % ["ok" if ok else "FAIL", what, "" if ok else " (got %s)" % [got]])
	if not ok:
		failures += 1


## So many frames, and no less of the flight than they are at 72 a second: how much of it went by, as it counts it
## itself. (Frames alone say nothing of it. Not drawn, 20 of them can go by within one of its steps, 0.01 s, and the
## radio's throttle has flown nothing yet; on a machine that's busy, one can be ten steps)
func frames(n: int) -> float:
	var flown := 0.0
	var gone := 0
	while gone < n or flown < n / 72.0:
		# (the frame that's about to go by: this goes on before anything else in it)
		flown += minf(get_process_delta_time(), MOST_FRAME)
		await get_tree().process_frame
		gone += 1
	return flown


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
	Joypads.move(RADIO, 7, 1.0)
	await frames(10)
	check("a click in the panel, which stays open: nothing's selected by it", ui.is_open and not selected(), [ui.is_open, main.map.stats()])
	Joypads.move(RADIO, 7, -1.0)
	await frames(5)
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

	await announced_again(throttle)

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

	await in_the_headset()

	Joypads.real()
	print("WHO FLIES %s" % ("PASS" if failures == 0 else "FAIL (%d)" % failures))
	get_tree().quit()


## A controller announced again in mid-flight (Joypads.announce()): what it held is held on, till it's heard from. (Every
## quarter of an hour in the headset an app of its own has Android do so. The click's switch then read 0, as if let go, and
## what was selected was lost: the user, 1 January 2027: "sometimes an object becomes deselected without me doing anything")
func announced_again(throttle: int) -> void:
	# (the radio alone, as in the headset)
	Joypads.pull(GAMEPAD)
	for way in [["announced again", 0, -1], ["announced again, gone for a frame", 1, -1], ["announced again, a stick's event under way", 0, throttle]]:
		var how: String = way[0]
		await again()
		await radio({throttle: 0.5, 7: 1.0})
		await frames(5)
		check("%s: selected before" % how, selected(), main.map.stats())
		var least := speed()
		await Joypads.announce(RADIO, way[1], way[2])
		var lost := 0
		for i in range(40):
			await frames(1)
			lost += int(not selected())
		check("%s, the click's switch on: what's selected stays so" % how, lost == 0, "%d of 40 frames without" % lost)
		check("%s, the throttle on: it flies on" % how, main.camera.axis(RADIO, throttle) == 0.5 and speed() > least, [main.camera.axis(RADIO, throttle), least, speed()])
		# (its next event brings every axis as it is now, a switch turned meanwhile too)
		for a in range(8):
			Joypads.move(RADIO, a, {throttle: 0.25}.get(a, REST[a]))
		await frames(5)
		check("%s, then heard from: its switches as they are" % how, not selected() and main.camera.axis(RADIO, throttle) == 0.25, [main.map.stats(), main.camera.axis(RADIO, throttle)])
	# Pulled out and plugged in while the app sleeps (the headset taken off), no frame between: another flight's sticks
	await again()
	await radio({throttle: 0.5, 7: 1.0})
	await frames(5)
	Pads.last[RADIO][3] -= 5000
	await Joypads.announce(RADIO)
	check("plugged in again after a sleep: nothing's held", is_nan(main.camera.axis(RADIO, throttle)), main.camera.axis(RADIO, throttle))
	await frames(5)
	check("and what its click had selected is let go", not selected(), main.map.stats())
	await radio()

	# The panel open by a switch of the radio's
	ui.change("app", "radio_panel", "button")
	ui.change("app", "radio_panel_button", 11)
	await frames(3)
	Joypads.press(RADIO, 11, true)
	await wait(1.0)
	check("the panel open by its switch", ui.is_open, ui.is_open)
	await Joypads.announce(RADIO)
	await frames(10)
	check("announced again: it stays open", ui.is_open, ui.is_open)
	await shut()
	Joypads.press(RADIO, 11, true)
	await wait(1.0)
	check("open by it again, the sticks still since", ui.is_open and Pads.again.has(RADIO), [ui.is_open, Pads.again])
	Joypads.press(RADIO, 11, false)
	await frames(5)
	check("and shut by it", not ui.is_open, ui.is_open)
	await shut()
	await radio()
	ui.change("app", "radio_panel", "sticks")

	# A gamepad's stick held
	Joypads.plug(GAMEPAD, "Made-up gamepad", true)
	ui.change("app", "fly_with", "gamepad")
	Joypads.move(GAMEPAD, JOY_AXIS_RIGHT_X, 1.0)
	await frames(3)
	await Joypads.announce(GAMEPAD)
	await frames(10)
	check("a gamepad announced again: its stick held on", main.camera.shown_sticks[0] == 1.0, main.camera.shown_sticks)
	Joypads.move(GAMEPAD, JOY_AXIS_RIGHT_X, 0.01)
	await frames(3)
	Joypads.move(GAMEPAD, JOY_AXIS_RIGHT_X, 0.0)
	await frames(3)
	check("and let go", main.camera.shown_sticks[0] == 0.0, main.camera.shown_sticks)
	ui.change("app", "fly_with", "joypad")
	await frames(3)


## How far the view ends, in the drone's own size: Lens Clip moves it
func reach() -> float:
	return main.map.clip_end() / main.map.drone_scale()


## A radio flown in the headset: Android gives its seventh channel, Lens Clip's, as 0 to 1, at rest at a half. (In the
## download, a release build, it had stayed so: the control's whole way was one way, at rest halfway there. The user's,
## 27 December 2026: "the axis are unidirectional instead of bidirectional")
func in_the_headset() -> void:
	Joypads.none()
	var devices := Devices.new()
	Pads.android = devices
	ui.change("app", "fly_with", "joypad")
	ui.change("control_settings", "bounded", false)
	Joypads.plug(RADIO, "A radio in the headset")
	await again()
	var on = setting("control_axes", "lens_clip")
	check("Lens Clip is on the seventh channel", on == "6", on)
	await radio({6: 0.25})
	check("Android hasn't its axes yet: as it's given", Pads.position(RADIO, 6) == 0.25, Pads.position(RADIO, 6))
	devices.there = true
	await wait(0.001 * Pads.ASK_AGAIN + 0.1)
	var at_quarter := Pads.position(RADIO, 6)
	check("asked again once it has: its seventh channel from -1 to 1", at_quarter == -0.5, at_quarter)
	var whole := true
	for a in [0, 1, 2, 3, 4, 5, 7]:
		for at in [-1.0, -0.5, 0.0, 1.0]:
			Joypads.move(RADIO, a, at)
			await frames(1)
			whole = whole and Pads.position(RADIO, a) == at
	check("and the others as they are", whole)
	await radio({6: 0.5})
	var rest := reach()
	await frames(20)
	check("Lens Clip at rest: the view ends where it did", is_equal_approx(reach(), rest), [rest, reach()])
	var speeds := []
	for at in [1.0, 0.0]:
		await radio({6: 0.5})
		var from := reach()
		Joypads.move(RADIO, 6, at)
		var flown: float = await frames(20)
		speeds.append(log(reach() / from) / flown)
	check("at one end it goes one way, at the other the other, as fast", speeds[0] * speeds[1] < 0.0
		and absf(speeds[0] + speeds[1]) < 0.2 * absf(speeds[0]), speeds)
	Joypads.pull(RADIO)
	Pads.android = null
	Pads.ranges.clear()
