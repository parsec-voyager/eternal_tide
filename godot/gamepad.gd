extends Node
## A gamepad flying the drone (the panel's Fly With: A gamepad), on the screen and in the headset: its sticks, triggers
## and buttons by Godot's own names for them, each action on the control the panel's Gamepad bindings have for it
## (bindings.gd, app settings pad_<action>). A pad has six axes and the rest buttons, so the radio's way (an axis a
## control) leaves it short; this is the Quest controllers' way.
##
## The throttle is a switch: a tap of the forward button (the right bumper) starts it forward at a third, of the back
## button (the left bumper) backward (reverse thrust: 3D flight mode's); each trigger adds up to a third more; while
## it's on, a tap of either turns it off, and the next tap starts it that button's way. Thirds of the full thrust
## (Bindings.THRUST_FULL, 100 newtons: 33, 67 and 100), whatever the map's Maximum Thrust, which the panel hides while a
## gamepad flies.
## Its Panel button (Menu / Start unless bound otherwise) opens and shuts the panel. While the panel's open the pad
## works it, and the flight goes on with the pad's controls as they were when it opened (a throttle left on stays
## on): the d-pad or the left stick to the nearest thing up, down, left or
## right (left and right change nothing: to the thing beside it, a map's card, else to the tab before or after), A to
## press or switch it (a choice: its list opens, up and
## down move through it, A takes one; a number: its pad opens to type it), B back out of a list or the pad, else to
## shut the panel, the bumpers to the tab before or after (ui.gd's nav(); its table still shows each control live).
##
## A radio (Fly With: A radio) works the panel too: a switch or button of its own opens and shuts it (the panel's
## Radio Panel and its Assign: a radio sends its first eight channels as axes and the rest as buttons), or its stick
## command (both sticks held down and inward, as the HUD's gimbals show them, for RADIO_HOLD s), and while it's open either
## stick moves through it and its click presses (radio_panel()); the flight goes on meanwhile with the radio's
## controls as they were when the panel opened (fly.gd's radio_rests, helm.gd).
## A press is taken from its event as well as the button's state each frame: a tap shorter than a frame still counts.
## Which joypad flies, what the flight goes on with meanwhile and whose a press is: helm.gd.

const Pads := preload("res://pads.gd")
const Bindings := preload("res://bindings.gd")
const Helm := preload("res://helm.gd")
## The pad's controls by the names the panel's bindings use (inputs()), and the analog ones that add to the throttle
const CONTROLS := ["left_x", "left_y", "right_x", "right_y", "dpad_x", "dpad_y", "left_trigger", "right_trigger", "lb",
	"rb", "a", "b", "x", "y", "left_stick", "right_stick", "back", "menu"]
const ANALOG := ["left_trigger", "right_trigger"]
const BUTTONS := {"lb": JOY_BUTTON_LEFT_SHOULDER, "rb": JOY_BUTTON_RIGHT_SHOULDER, "a": JOY_BUTTON_A, "b": JOY_BUTTON_B,
	"x": JOY_BUTTON_X, "y": JOY_BUTTON_Y, "left_stick": JOY_BUTTON_LEFT_STICK, "right_stick": JOY_BUTTON_RIGHT_STICK,
	"back": JOY_BUTTON_BACK, "menu": JOY_BUTTON_START}
## A radio's stick command: how far each stick is pushed, and for how long (s)
const RADIO_PUSH := 0.75
const RADIO_HOLD := 0.7
## A radio's panel button held this long (s) is a switch: let go, it shuts the panel
const RADIO_SWITCH := 0.8
## The share of a radio stick's travel round its middle that doesn't move the panel (and that a stick without a
## spring is moved for a step), how far off its middle a stick may rest and still be one that springs back, and how
## long after the panel opens the sticks' rests are taken (s)
const RADIO_DEAD := 0.1
const RADIO_SPRUNG := 0.15
const RADIO_SETTLE := 0.3

var main
var binds: RefCounted
## The throttle's switch: 0 off, 1 forward, -1 back
var direction := 0
## The turn it's for (helm.gd's look()): another flight, or another device meanwhile, and it's off
var turn := -1
## Whether the pad flew last frame (its effects are taken back when it stops)
var flying := false
## A test's controls in place of a pad's (tests/bindings_check.gd)
var test_inputs := {}
## The buttons pressed since the last frame (by their events)
var tapped := {}
## A radio's "buttons" (take_radio()): its click, its panel button and its stick command, and the turn they're for
var radio: RefCounted
var radio_turn := -1
## How long a radio's stick command has been held (under 0: it isn't, or it has done its work)
var radio_held := -1.0
## Where each radio stick axis rests ([right x, right y, left y, left x]; empty until taken), where a stick without a
## spring last moved the panel from, and how long the panel has been open
var radio_rest := []
var radio_at := []
var radio_since := 0.0
## A test's radio click in place of a radio's (null: the radio's own)
var test_click = null
## How long the radio's panel button has been down
var radio_switch := 0.0
## radio_note()'s lines so far this run, and the wait till its next
const RADIO_NOTES := 120
## Whether this run is a test's (main.gd --test=)
var testing := false
var radio_notes := 0
var radio_note_wait := 0.0
## A test's radio sticks in place of a radio's ([right x, right y, left y, left x], as the HUD's gimbals)
var test_sticks := []
## The pad's controls this frame for the Easy controls to fly by (easy.gd), while they fly and the panel hasn't the pad
var easy_inputs := {}


func start(owner_main) -> void:
	main = owner_main
	# While the flight's paused too (the panel's Pause): the controller still works the panel, as the headset's
	# pointer does (paused with the rest, it could move through nothing, nor press Pause again). The flight itself
	# stays paused: fly.gd's.
	process_mode = Node.PROCESS_MODE_ALWAYS
	# After xr.gd's controls (-10: it clears the effects while the Quest controllers don't fly), before fly.gd reads them
	process_priority = -9
	binds = Bindings.new(main, "pad_", CONTROLS)
	radio = Helm.Buttons.new(main.helm)
	# (main.gd's, read from the headset's launch file too: the command line alone left a headset's test writing
	# radio_panel.txt with a radio in. The code review of 17 December 2026)
	testing = main.testing


func _input(event: InputEvent) -> void:
	if event is InputEventJoypadButton and event.pressed and event.device == Pads.gamepad():
		tapped[event.button_index] = true


## Whether a button is down, or went down since the last frame
func down(pad: int, button: JoyButton) -> bool:
	return Input.is_joy_button_pressed(pad, button) or tapped.has(button)


## The pad's effects given to the flight, and in the headset the head's own move this frame with them (Head Moves
## Drone: xr.gd's head_shift, worked out in its turn before this one). Given alone they replaced it: the head stayed
## pinned on the drone and leaning moved nothing (the code review of 17 December 2026)
func fly(effects: Dictionary) -> void:
	var given := effects.duplicate()
	if main.xr != null:
		given.merge(main.xr.head_shift)
	main.camera.extra = given


## The pad's controls this frame, a test's in their place, its buttons looked at for presses (binds)
func read(pad: int) -> Dictionary:
	var now: Dictionary = inputs(pad) if test_inputs.is_empty() else test_inputs.duplicate()
	binds.take(now)
	return now


## The pad's controls this frame: the sticks (up and right positive), the D-pad as two axes, the triggers (0 to 1), the
## buttons
func inputs(pad: int) -> Dictionary:
	var out := {
		"left_x": Pads.axis(pad, JOY_AXIS_LEFT_X), "left_y": -Pads.axis(pad, JOY_AXIS_LEFT_Y),
		"right_x": Pads.axis(pad, JOY_AXIS_RIGHT_X), "right_y": -Pads.axis(pad, JOY_AXIS_RIGHT_Y),
		"left_trigger": clampf(Pads.axis(pad, JOY_AXIS_TRIGGER_LEFT), 0.0, 1.0),
		"right_trigger": clampf(Pads.axis(pad, JOY_AXIS_TRIGGER_RIGHT), 0.0, 1.0),
		"dpad_x": float(down(pad, JOY_BUTTON_DPAD_RIGHT)) - float(down(pad, JOY_BUTTON_DPAD_LEFT)),
		"dpad_y": float(down(pad, JOY_BUTTON_DPAD_UP)) - float(down(pad, JOY_BUTTON_DPAD_DOWN)),
	}
	for id in BUTTONS:
		out[id] = down(pad, BUTTONS[id])
	tapped.clear()
	return out


## A radio's two sticks as the HUD's gimbals show them ([right x, right y, left y, left x]: each -1 to 1, right and
## up positive): its first four axes, the right stick's 0 and 1, the left stick's 3 and 2 (hud.gd's gimbals), whatever
## each flies (a layout with scale on the left stick and the throttle on a switch has neither on a "throttle" axis:
## taken by what they fly, the command asked for a switch, and the left stick's up and down did nothing); empty with
## no radio
func radio_sticks() -> Array:
	if not test_sticks.is_empty():
		return test_sticks
	var pad := Pads.radio()
	if pad < 0 or main.map == null:
		return []
	if Pads.is_gamepad(pad):
		return Pads.gimbals(pad)
	var out := []
	for a in [0, 1, 2, 3]:
		var raw: float = main.camera.axis(pad, a)
		out.append(0.0 if is_nan(raw) else clampf(raw, -1.0, 1.0))
	return out


## A radio's presses this frame, whatever has it (sticks: radio_sticks()): its click, the button that opens the panel, and
## its stick command: both sticks down and inward, the left one down and right, the right one down and left. Taken
## whichever way the radio's axes count (one whose sticks read up or left as the greater asks nothing different of the
## hands): both sticks all the way to a corner, the same way up or down, opposite ways across
func take_radio(sticks: Array) -> void:
	var command: bool = (main.ui.app("radio_panel") == "sticks" and sticks.size() == 4
		and sticks.all(func(at: float) -> bool: return absf(at) >= RADIO_PUSH) and sticks[1] * sticks[2] > 0.0 and sticks[0] * sticks[3] < 0.0)
	var button := int(main.ui.app("radio_panel_button"))
	radio.take({"click": radio_click(), "command": command, "button %d" % button: button >= 0 and Input.is_joy_button_pressed(Pads.radio(), button)})


## A radio and the panel: its stick command opens and shuts it, and while it's open its sticks move through it and
## its click presses (ui.gd's nav(): either stick up, down, left and right to the nearest thing that way; the click
## flips a switch, presses a button, opens a number's pad).
## A stick that springs back to its middle moves the panel while it's held off it, past RADIO_DEAD of its travel, the
## faster the further (both sticks off at once move nothing: the command's way in). One that stays where it's put
## (a throttle without a spring: taken as such when it rests more than RADIO_SPRUNG off its middle once the panel has
## been open RADIO_SETTLE s) moves it a step for every RADIO_DEAD of its travel it's moved, either way.
func radio_panel(sticks: Array, delta: float) -> void:
	var way := String(main.ui.app("radio_panel"))
	main.camera.radio_rests = main.ui.is_open and way != "" and not sticks.is_empty()
	if radio_turn != main.helm.look():
		radio_turn = main.helm.turn
		radio_held = -1.0
		radio_switch = 0.0
		radio_rest = []
		radio_since = 0.0
	if sticks.is_empty() or (way == "" and not main.menu.is_open):
		return
	# The radio's panel button (the panel's Radio Panel: a switch or button, learned by its Assign): its press opens
	# the panel and the next shuts it; let go after RADIO_SWITCH s or more, it was a switch flipped back, and the panel
	# shuts with it (a switch: on is open, off is shut; a button: each press the other)
	var button := "button %d" % int(main.ui.app("radio_panel_button"))
	if way == "button" and radio.pressed(button):
		main.menu_button()
	if way == "button" and radio.held(button):
		radio_switch += delta
	else:
		# (not one a radio announced again reads as let go: Pads.again)
		if way == "button" and radio_switch >= RADIO_SWITCH and main.ui.is_open and not Pads.just_back(Pads.radio()):
			main.toggle_panel()
		radio_switch = 0.0
	# The stick command, held long enough
	if not radio.held("command"):
		radio_held = -1.0
	elif radio.pressed("command"):
		radio_held = 0.0
	radio_note(sticks, radio.held("command"))
	if radio_held >= 0.0:
		radio_held += delta
		if radio_held >= RADIO_HOLD:
			radio_held = -1.0
			main.menu_button()
	var front: CanvasLayer = main.front()
	if radio.held("command") or not front.is_open:
		radio_rest = []
		radio_since = 0.0
		return
	# Where each stick rests, taken once the command's sticks have had time to spring back
	radio_since += delta
	if radio_rest.is_empty():
		if radio_since < RADIO_SETTLE:
			return
		radio_rest = sticks.duplicate()
		radio_at = sticks.duplicate()
	if radio.pressed("click"):
		front.nav("press")
	var off := [0.0, 0.0, 0.0, 0.0]
	for k in range(4):
		if absf(radio_rest[k]) <= RADIO_SPRUNG:
			off[k] = sticks[k]
		elif absf(sticks[k] - radio_at[k]) >= RADIO_DEAD:
			# A stick that stays put: a step for this much of its travel
			var up_or_right: bool = sticks[k] > radio_at[k]
			radio_at[k] = sticks[k]
			front.nav((("right" if up_or_right else "left") if k in [0, 3] else ("up" if up_or_right else "down")))
	var right := Vector2(off[0], off[1])
	var left := Vector2(off[3], off[2])
	var right_out: bool = maxf(absf(right.x), absf(right.y)) > RADIO_DEAD
	var left_out: bool = maxf(absf(left.x), absf(left.y)) > RADIO_DEAD
	var push := Vector2.ZERO if right_out and left_out else (right if right_out else left)
	front.nav_sticks(push.x, push.y, delta, RADIO_DEAD)


## What the radio's sticks read while both are well off their middles, kept in the app's data (user://radio_panel.txt,
## a few lines a second, RADIO_NOTES at most a run): what a stick command that doesn't come was made of (a test can
## move a joystick's axes, not say which way a radio's own count)
func radio_note(sticks: Array, command: bool) -> void:
	radio_note_wait -= get_process_delta_time()
	# (not in a test's run: its made-up sticks aren't the radio's)
	if radio_notes >= RADIO_NOTES or radio_note_wait > 0.0 or not test_sticks.is_empty() or testing:
		return
	if minf(maxf(absf(sticks[0]), absf(sticks[1])), maxf(absf(sticks[2]), absf(sticks[3]))) < 0.5:
		return
	radio_note_wait = 0.25
	radio_notes += 1
	var path := "user://radio_panel.txt"
	var file := FileAccess.open(path, FileAccess.READ_WRITE if FileAccess.file_exists(path) else FileAccess.WRITE)
	if file != null:
		file.seek_end()
		file.store_line("%s: right stick (%.2f, %.2f), left stick (%.2f, %.2f): the command %s, held %.2f s, the panel %s" % [
			Time.get_datetime_string_from_system(), sticks[0], sticks[1], sticks[3], sticks[2], "met" if command else "not met",
			radio_held, "open" if main.ui.is_open else "shut"])


## Whether a radio's click is pressed (the flight's click control, by its own axis, invert and deadzone)
func radio_click() -> bool:
	if test_click != null:
		return bool(test_click)
	var pad := Pads.radio()
	if pad < 0 or main.map == null or not main.map.has_method("click_pressed") or main.map.click_axis() < 0:
		return false
	var raw: float = main.camera.axis(pad, main.map.click_axis())
	return not is_nan(raw) and main.map.click_pressed(raw)


## A gamepad and the panel (its controls this frame: inputs()): its Panel button opens and shuts it; while it's open
## the left stick or the D-pad moves through it, A presses, the bumpers change tabs, B shuts it. Whether the panel has
## the pad this frame (open: the pad flies nothing).
func pad_panel(now: Dictionary, delta: float) -> bool:
	if binds.pressed("panel"):
		main.menu_button()
	var front: CanvasLayer = main.front()
	if not front.is_open:
		return false
	var x: float = now["dpad_x"] if absf(now["dpad_x"]) > 0.5 else now["left_x"]
	var y: float = now["dpad_y"] if absf(now["dpad_y"]) > 0.5 else now["left_y"]
	if absf(now["dpad_x"]) + absf(now["dpad_y"]) < 0.5:
		front.nav_sticks(x, y, delta, maxf(0.25, float(main.ui.app("pad_deadzone")) / 100.0))
	else:
		front.nav_sticks(x, y, delta, 0.5, main.ui.NAV_FIRST)
	for pair in [["a", "press"], ["lb", "tab_prev"], ["rb", "tab_next"], ["b", "shut"]]:
		if not binds.buttons.pressed(pair[0]):
			continue
		if pair[1] != "shut":
			front.nav(pair[1])
		elif not front.nav_back():
			# (a choice's list or the number pad first, then the panel)
			main.toggle_panel()
	return true


## Whether anything of a pad is touched
func touched(now: Dictionary) -> bool:
	return now.values().any(func(at) -> bool: return at if at is bool else absf(at) > 0.25)


## A frame of the menu (menu.gd): whatever's connected works it, whichever flies: a gamepad as it does the panel, a radio
## by either stick and its click; with both, the gamepad while it's touched
func work_menu(delta: float) -> void:
	stop()
	main.helm.keep({})
	var sticks := radio_sticks()
	take_radio(sticks)
	var pad := Pads.gamepad() if test_inputs.is_empty() else 0
	var with_radio: bool = not test_sticks.is_empty() or (Pads.radio() >= 0 and not Pads.is_gamepad(Pads.radio()))
	if test_sticks.is_empty() and pad >= 0 and (not test_inputs.is_empty() or Pads.is_gamepad(pad)):
		var now := read(pad)
		if touched(now) or not with_radio:
			pad_panel(now, delta)
			return
	if with_radio:
		tapped.clear()
		radio_panel(sticks, delta)


## A frame of the Easy controls: the pad works the panel as ever, and what it has flies by easy.gd's rules, whichever of
## the keyboard and the pad Fly With says
func easy_process(delta: float) -> void:
	main.camera.radio_rests = false
	main.camera.shown_sticks = []
	stop()
	var pad := Pads.gamepad() if test_inputs.is_empty() else 0
	if pad < 0 or (test_inputs.is_empty() and not Pads.is_gamepad(pad)):
		tapped.clear()
		return
	var now := read(pad)
	if not pad_panel(now, delta):
		easy_inputs = now


## A frame of a radio flown: fly.gd reads its axes, and here it works the panel. (A gamepad flown by its axes works it as
## a gamepad does, its Panel button, its left stick or D-pad, A and B: a radio's way in is by its click's axis and a
## switch of its own, which a gamepad hasn't)
func radio_process(delta: float) -> void:
	var sticks := radio_sticks()
	take_radio(sticks)
	var pad := Pads.radio()
	if test_sticks.is_empty() and pad >= 0 and Pads.is_gamepad(pad):
		main.camera.radio_rests = pad_panel(read(pad), delta)
	else:
		radio_panel(sticks, delta)


## The pad flies no more: its throttle's switch off, and nothing it gave the flight left in it. (Under the menu too: left
## there, its throttle flew on with whichever device was picked in the menu, and no key or stick took it back)
func stop() -> void:
	if flying:
		main.camera.extra = {}
		main.camera.shown_sticks = []
		main.ui.pad_state = {}
	flying = false
	direction = 0


func _process(delta: float) -> void:
	# (every frame, whatever flies: a device picked and the one before picked again is another turn)
	main.helm.look()
	easy_inputs = {}
	if main.menu.is_open:
		work_menu(delta)
		return
	var with: String = main.helm.with()
	if with == "easy":
		easy_process(delta)
		return
	if with == "joypad":
		radio_process(delta)
	else:
		main.camera.radio_rests = false
	var pad := Pads.gamepad() if test_inputs.is_empty() else 0
	if with != "gamepad" or pad < 0:
		# (its buttons pressed meanwhile aren't presses once it flies)
		tapped.clear()
		stop()
		return
	flying = true
	var now := read(pad)
	# The HUD's gimbals: the sticks as they are (the radio's axes: the right gimbal's x, y, the left's y, x)
	main.camera.shown_sticks = [now["right_x"], now["right_y"], now["left_y"], now["left_x"]]
	# The throttle's switch, by its two buttons, is off in a new flight, one started with the panel open too
	# (tests/pad_switches.gd)
	if turn != main.helm.look():
		turn = main.helm.turn
		direction = 0
	# Its Panel button opens and shuts the panel; while it's open the pad works it and flies nothing
	if pad_panel(now, delta):
		# (the flight goes on as the pad's controls were when the panel took it: its throttle, if it was on)
		var kept: Dictionary = main.helm.kept()
		fly(kept)
		now["click"] = binds.clicked
		now["orbit"] = binds.orbiting
		now["throttle"] = float(kept.get("thrust", 0.0)) / Bindings.THRUST_FULL
		main.ui.pad_state = now
		return
	var forward: bool = binds.pressed("throttle_forward")
	var back: bool = binds.pressed("throttle_back")
	if forward or back:
		direction = 0 if direction != 0 else (1 if forward else -1)
	var more := 0.0
	for id in ANALOG:
		if id != binds.bound("brake"):
			more += float(now[id])
	var throttle: float = direction * (1.0 + more) / 3.0
	# As a thrust outright: thirds of Bindings.THRUST_FULL, not of the map's Maximum Thrust (33 newtons by the button, 67 with a
	# trigger squeezed, 100 with both), and evenly (a stick's throttle is squared: a third of it is a ninth of the thrust)
	var effects: Dictionary = binds.effects(now, throttle, func(_id: String) -> bool: return false)
	effects.erase("throttle")
	if throttle != 0.0:
		effects["thrust"] = throttle * Bindings.THRUST_FULL
	fly(effects)
	main.helm.keep(effects)
	binds.switches()
	# The panel's Gamepad table, live
	now["click"] = binds.clicked
	now["orbit"] = binds.orbiting
	now["throttle"] = throttle
	main.ui.pad_state = now
