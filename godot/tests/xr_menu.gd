extends Node
## The headset's own menu opened in flight (main.gd --map=<any> --test=res://tests/xr_menu.gd --profile=<a test's own>,
## in the headset via tools/quest_test.sh, or in the stand-in for one): OpenXR's session loses its focus and gets it
## back. That's told as Godot tells it, its signals sent by the test; with --real the test asks for the menu itself
## ("XR MENU NOW ..."), to be opened and shut by whoever wears the headset, or by the stand-in's runtime (monado-ctl).
## While the menu's open the drone stands still to the last digit, the picture is still drawn from where the head is,
## and nothing the controllers do is taken: no beam, no panel, not the menu button, not a gamepad's. Then the flight
## still stands, the panel before the head with its Pause on, whatever was held as the menu shut does nothing, and any
## of A, B, X and Y starts it again, with no throttle left on from before. The same with the panel open and a slider
## held, with an Assign waiting (its wait ran out under the menu, and the flight went on), and with a gamepad's
## throttle switched on. With the Easy controls the game's own menu is what's open after, on its Go on flying; opened over
## that menu or over the start menu, it comes back as it was. A setting changed the moment before is saved at once. The
## loss told in several steps (a headset taken off) is one loss, and a run's first frames, before the headset has given
## the controls at all, lose nothing. And last, a radio to fly with that isn't there is said on the screen layer
## (notice.gd). Prints each check, then XR MENU PASS or FAIL.

const Args := preload("res://args.gd")
## How long the menu stays open (s); with an Assign waiting, longer than its wait (ui.gd's LEARN_WAIT)
const MENU := 1.5
const ASKED := 60.0

var main
var openxr
var real := "--real" in Args.user()
var failures := 0
## The head in the frame the controls came back, which the panel is placed by (it moves on, and in the stand-in two frames
## can take a second)
var head_then: Transform3D


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	run.call_deferred()


func wait(seconds: float) -> void:
	var until := Time.get_ticks_msec() + seconds * 1000.0
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame


func frames(count: int) -> void:
	for i in range(count):
		await get_tree().process_frame


func check(what: String, ok: bool, got = null) -> void:
	print("XR MENU %s: %s%s" % ["ok" if ok else "WRONG", what, "" if ok or got == null else " (got %s)" % [got]])
	if not ok:
		failures += 1


## The headset's menu opened (steps: how the session goes, a headset taken off goes through more)
func opened(steps := ["session_visible"]) -> void:
	if real:
		print("XR MENU NOW open the headset's own menu")
		await focus(false)
	else:
		for step in steps:
			openxr.emit_signal(step)
	# (a layer hidden goes some frames later: xr.gd's hide_layer())
	await frames(5)


func shut() -> void:
	if real:
		print("XR MENU NOW shut the headset's own menu")
		await focus(true)
	else:
		openxr.session_focussed.emit()
	head_then = main.xr.head.transform
	while main.xr.away:
		head_then = main.xr.head.transform
		await get_tree().process_frame
	await frames(2)


func focus(wanted: bool) -> void:
	var until := Time.get_ticks_msec() + ASKED * 1000.0
	while (openxr.get_session_state() == OpenXRInterface.SESSION_STATE_FOCUSED) != wanted and Time.get_ticks_msec() < until:
		await get_tree().process_frame
	check("the session %s (its state %d)" % ["focused again" if wanted else "no longer focused", openxr.get_session_state()], Time.get_ticks_msec() < until)


## Whether the drone stands still for so many seconds, to the last digit, or flies
func stands(seconds: float) -> bool:
	await frames(2)
	var before: String = main.map.flight_state()
	await wait(seconds)
	return main.map.flight_state() == before


## A control held for a few frames and let go
func press(id: String) -> void:
	main.xr.test_inputs = {id: true}
	await frames(4)
	main.xr.test_inputs = {}
	await frames(4)


## What the screen layer says of what keeps the game from flying
func said() -> String:
	for text in main.xr.screen_texts(true):
		if text[6] == main.xr.NOTICE_ORDER:
			return text[0]
	return ""


## What holds from the menu's opening to its shutting, whatever the flight was doing
func under_the_menu(where: String, seconds := MENU) -> void:
	var xr = main.xr
	check("%s: the flight stands" % where, get_tree().paused and await stands(seconds))
	check("%s: no beam, no dot, no panel" % where, not (xr.beam.visible or xr.cursor.visible or xr.panel_layer.visible))
	var was_open: bool = main.ui.is_open
	await press("menu")
	check("%s: the menu button does nothing" % where, main.ui.is_open == was_open and get_tree().paused and not xr.panel_layer.visible)
	check("%s: the controllers ask nothing of the drone" % where, main.camera.extra.is_empty(), main.camera.extra)


## What holds once it's shut
func after_the_menu(where: String) -> void:
	var xr = main.xr
	var to: Vector3 = xr.panel_place.origin - head_then.origin / maxf(XRServer.world_scale, 1e-300)
	var ahead: Vector3 = -head_then.basis.z
	var aside := rad_to_deg(Vector2(to.x, to.z).angle_to(Vector2(ahead.x, ahead.z)))
	check("%s: the panel is before the head, its Pause on" % where, main.ui.is_open and xr.panel_layer.visible and main.ui.pause_button.button_pressed
		and absf(aside) < 2.0, "open %s, shown %s, %.0f degrees aside" % [main.ui.is_open, xr.panel_layer.visible, aside])
	check("%s: the flight still stands" % where, get_tree().paused and await stands(0.7))


func run() -> void:
	openxr = XRServer.find_interface("OpenXR")
	var xr = main.xr
	if xr == null:
		print("XR MENU FAIL: no headset")
		get_tree().quit()
		return
	await wait(5.0)
	while main.load_hold >= 0.0:
		await get_tree().process_frame
	main.ui.change("app", "fly_with", "quest")
	xr.set("menu_pauses", true)
	if not real:
		xr.set("focused", false)
		openxr.session_visible.emit()
		await frames(2)
		check("before the headset has given the controls, the flight goes on", not get_tree().paused)
		openxr.session_focussed.emit()
		await frames(2)
		check("and no panel as they come", not main.ui.is_open and not get_tree().paused)

	# Under way, a grip squeezed all the way
	xr.test_grip = {"right": 1.0}
	await wait(1.0)
	check("flying: the throttle is on", main.camera.extra.has("thrust") and not await stands(0.3), main.camera.extra)
	await opened()
	await under_the_menu("in flight")
	# (what the eyes see still follows the drone's camera and the head: the origin is placed each frame)
	xr.origin.global_transform = Transform3D(Basis.IDENTITY, Vector3.ONE * 1e3)
	await frames(3)
	check("in flight: the picture is still placed by the head", xr.origin.global_transform.origin.distance_to(Vector3.ONE * 1e3) > 1.0)
	# B and the trigger that shut the menu are still down
	xr.test_grip = {}
	xr.test_pull = {"right": 1.0}
	xr.test_inputs = {"b": true}
	await shut()
	await after_the_menu("the menu shut, B and a trigger still held")
	check("they pressed nothing", not xr.pressing and main.ui.is_open)
	xr.test_pull = {}
	xr.test_inputs = {}
	await frames(4)
	check("let go, they still press nothing", main.ui.is_open and get_tree().paused)
	await press("b")
	check("B shuts the panel and the flight goes on", not main.ui.is_open and not get_tree().paused and not await stands(0.3))
	check("with no throttle left on", not main.camera.extra.has("thrust"), main.camera.extra)

	# Again at once, the way a headset taken off tells it, and A
	await opened(["session_visible", "session_synchronized", "session_stopping"])
	await under_the_menu("taken off")
	if not real:
		openxr.session_visible.emit()
		await frames(2)
		check("on its way back it still stands", get_tree().paused and not xr.panel_layer.visible)
	await shut()
	await after_the_menu("put on again")
	await press("a")
	check("A shuts the panel and the flight goes on", not main.ui.is_open and not get_tree().paused)

	# The panel open over the flight, a trigger's press held on it
	xr.set_panel(true)
	await wait(0.5)
	xr.pointed = Vector2(700.0, 900.0)
	xr.button(MOUSE_BUTTON_LEFT, true, xr.pointed)
	xr.pressing = true
	main.ui.change("app", "quest_deadzone", 21.0)
	await opened()
	check("with the panel open: its press let go", not xr.pressing)
	check("with the panel open: a setting just changed is saved", not main.ui.dirty)
	await under_the_menu("with the panel open")
	await shut()
	await after_the_menu("the panel as it was open")
	main.toggle_panel()
	await frames(4)
	check("shut, the flight goes on", not get_tree().paused)

	# An Assign waiting for a stick, its wait shorter than the menu's
	xr.set_panel(true)
	main.ui.test_axes.assign([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0])
	main.ui.test_device = "Test Radio"
	await wait(0.5)
	main.ui.start_learn("pitch", main.ui.pause_button if main.ui.learn_button == null else main.ui.learn_button)
	var began: bool = main.ui.learning != ""
	await frames(2)
	await opened()
	check("an Assign under way is given up", began and main.ui.learning == "", [began, main.ui.learning])
	await under_the_menu("with an Assign waiting", main.ui.LEARN_WAIT + 1.0)
	await shut()
	await after_the_menu("the Assign given up")
	main.ui.pause_button.text = "Pause"
	main.ui.test_device = ""
	await press("x")
	check("X shuts the panel and the flight goes on", not main.ui.is_open and not get_tree().paused)

	# A gamepad flying, its throttle switched on
	main.ui.change("app", "fly_with", "gamepad")
	var pad = main.gamepad
	var still: Dictionary = pad.inputs(0)
	pad.test_inputs = still
	await frames(4)
	var throttle := String(main.ui.app("pad_throttle_forward"))
	pad.test_inputs = still.merged({throttle: true}, true)
	await frames(4)
	pad.test_inputs = still
	await frames(4)
	check("a gamepad's throttle switched on", main.camera.extra.has("thrust"), main.camera.extra)
	await opened()
	await under_the_menu("with a gamepad")
	var opens := String(main.ui.app("pad_panel"))
	pad.test_inputs = still.merged({opens: true, "b": true}, true)
	await frames(4)
	check("with a gamepad: its panel button does nothing", not main.ui.is_open)
	await shut()
	await after_the_menu("a gamepad's buttons still held")
	pad.test_inputs = still
	await frames(4)
	pad.test_inputs = still.merged({"a": true}, true)
	await frames(4)
	pad.test_inputs = still
	await frames(4)
	check("its A shuts the panel and the flight goes on, its throttle off", not main.ui.is_open and not get_tree().paused and not main.camera.extra.has("thrust"), main.camera.extra)
	pad.test_inputs = {}
	main.ui.change("app", "fly_with", "quest")

	# The Easy controls, whose button opens the game's menu and not the panel
	main.ui.change("app", "controls", "easy")
	xr.test_grip = {"right": 1.0}
	await wait(0.5)
	await opened()
	await under_the_menu("with the Easy controls")
	xr.test_grip = {}
	xr.test_inputs = {"a": true}
	await shut()
	check("with the Easy controls: the game's menu is open, shown, no panel", main.menu.is_open and xr.panel_layer.visible and not main.ui.is_open)
	check("A still held pressed nothing, the flight still stands", main.menu.is_open and get_tree().paused and await stands(0.7))
	xr.test_inputs = {}
	await frames(4)
	# (and once more, that menu open)
	await opened()
	await under_the_menu("with the game's menu open")
	await shut()
	check("the game's menu is back", main.menu.is_open and xr.panel_layer.visible and get_tree().paused)
	await press("a")
	check("A goes on flying", not main.busy() and not get_tree().paused and not main.ui.pause_button.button_pressed)
	# The start menu, nothing flown behind it
	main.menu.go_home()
	await wait(0.5)
	await opened()
	check("over the start menu: nothing's shown and nothing moves", get_tree().paused and not xr.panel_layer.visible)
	await shut()
	check("the start menu is back, not a paused flight's", main.menu.is_open and main.menu.home and xr.panel_layer.visible and not get_tree().paused)
	# (its page of what to fly with is answered by any gamepad's button: not by one pressed under the headset's menu)
	main.menu.show_page("devices")
	await opened()
	var button := InputEventJoypadButton.new()
	button.button_index = JOY_BUTTON_X
	for down in [true, false]:
		button.pressed = down
		Input.parse_input_event(button.duplicate())
		await frames(3)
	check("over what to fly with: a gamepad's button answers nothing", main.menu.page == "devices", main.menu.page)
	await shut()
	main.menu.fly()
	main.ui.change("app", "controls", "pilot")
	await frames(4)
	# What keeps the game from flying is said here too, on the screen layer (notice.gd), in the headset's own words
	main.ui.change("app", "fly_with", "joypad")
	await frames(2)
	if main.gamepad.device() < 0:
		main.notice.looks = true
		# (its wait is counted in frames' time, which a slow one is told less of than it takes)
		var end := Time.get_ticks_msec() + 40000
		while said() == "" and Time.get_ticks_msec() < end:
			await get_tree().process_frame
		check("a radio to fly with that isn't there is said", said().begins_with("No radio connected\n") and "the menu button" in said() and xr.screen_layer.visible, said())
		main.notice.looks = false
	main.ui.change("app", "fly_with", "quest")
	await frames(2)
	check("and nothing once it's flown by the headset's own controllers", said() == "", said())
	# (the last lines are lost if the app quits as it prints them)
	await wait(1.0)
	print("XR MENU %s" % ("PASS" if failures == 0 else "FAIL (%d)" % failures))
	await wait(1.0)
	get_tree().quit()
