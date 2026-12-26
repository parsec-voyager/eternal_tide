extends Node
## The Easy controls (the panel's Controls): one hand pushes the drone, the other looks, the same on every device. The
## drone goes the way it's pushed, as the view has it, with its own momentum, and stops by itself once it's let go; the
## view turns outright, never rolls, and keeps itself level over the ground below (the engine's look.rs), so there's no
## throttle, pitch, roll or yaw to learn. On the screen the keyboard with its mouse and a gamepad both fly at any time,
## the one touched last being what flies (Fly With), so nothing has to be chosen first; in the headset it's xr.gd's
## Pointed throttle, the head looking about, the right stick turning in steps. A radio always flies as a pilot's.
##
##   keyboard  W S A D ahead, back, left, right; E Q up, down; Shift harder; the mouse (or the arrows) looks; the wheel
##             (or X Z) grows and shrinks the drone by hand
##   gamepad   the left stick pushes, the right stick looks, the triggers push up (right) and down (left), the D-pad up
##             and down grows and shrinks
##
## It makes the flight's effects each frame as gamepad.gd and xr.gd do (fly.gd's extra), after both (process_priority).

const Pads := preload("res://pads.gd")
const Bindings := preload("res://bindings.gd")

## How far the view turns: rad a pixel of the mouse, and rad a second with a stick or an arrow all the way over
const MOUSE_TURN := 0.0022
const STICK_TURN := Vector2(2.6, 1.9)
const KEY_TURN := Vector2(1.6, 1.2)
## The view tips no further than this from level (rad): short of straight down, where which way is ahead is lost
const TIP_MOST := 1.5
## A push's share of the full thrust (bindings.gd's THRUST_FULL), and one with Shift: enough to go somewhere, gentle
## enough to stop in time. The Quest controllers' own throttle, a third of it by the grip and all of it with both
## triggers, is halved to the same two
const PUSH := 1.0 / 6.0
const PUSH_HARDER := 0.5
## How long a notch of the wheel holds the scale control (s), and the most that waits
const NOTCH := 0.12
const NOTCHES_MOST := 0.6
## The headset's step: how far the stick goes over to turn one, and back to be ready for the next
const STEP_AT := 0.6
const STEP_AGAIN := 0.3
## How far a mouse moves (pixels) or a stick goes before what flies changes to it
const MOUSE_MEANT := 8.0
const STICK_MEANT := 0.4

var main
## The mouse's move since the last frame (pixels), the scale the wheel still owes (s, over 0: bigger)
var moved := Vector2.ZERO
var owed := 0.0
## The mouse's move since what flies last changed: a nudge of the table isn't a hand on the mouse
var meant := 0.0
var stepped := false


func start(owner_main) -> void:
	main = owner_main
	# After xr.gd (-10) and gamepad.gd (-9), whose controls it takes up; before fly.gd reads them
	process_priority = -8


## Whether the drone is flown by the Easy controls now (in the first lesson whatever the settings say)
func on() -> bool:
	return (main.ui.app("controls") == "easy" or main.lesson != null) and main.ui.app("fly_with") != "joypad"


## The mouse is the flight's: its cursor hidden and held in the window, while nothing's open over the flight
func hold_mouse() -> bool:
	return on() and main.xr == null and not main.busy() and not get_tree().paused


func _input(event: InputEvent) -> void:
	if not main.camera.easy or Input.mouse_mode != Input.MOUSE_MODE_CAPTURED:
		return
	if event is InputEventMouseMotion:
		# (in the screen's own pixels: the window's size changes nothing)
		moved += event.screen_relative
		meant += event.screen_relative.length()
	elif event is InputEventMouseButton and event.pressed and event.button_index in [MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN]:
		scrolled((1.0 if event.button_index == MOUSE_BUTTON_WHEEL_DOWN else -1.0) * (event.factor if event.factor > 0.0 else 1.0))
	elif event is InputEventPanGesture:
		# (a trackpad's two fingers)
		scrolled(event.delta.y)
	else:
		return
	get_viewport().set_input_as_handled()


## The wheel turned so many notches toward the hand (bigger; under 0: smaller)
func scrolled(notches: float) -> void:
	owed = clampf(owed + notches * NOTCH, -NOTCHES_MOST, NOTCHES_MOST)


func key(code: Key) -> float:
	return float(Input.is_physical_key_pressed(code))


## The push the keys ask for (right, up off the ground, ahead) and its thrust, and how far they turn the view
func keyboard(delta: float) -> Dictionary:
	var push := Vector3(key(KEY_D) - key(KEY_A), key(KEY_E) - key(KEY_Q), key(KEY_W) - key(KEY_S))
	var arrows := Vector2(key(KEY_RIGHT) - key(KEY_LEFT), key(KEY_UP) - key(KEY_DOWN))
	return {"push": push.limit_length(), "harder": key(KEY_SHIFT), "look": arrows * KEY_TURN * delta,
		"scale": key(KEY_X) - key(KEY_Z), "used": push != Vector3.ZERO or arrows != Vector2.ZERO}


## The same of a gamepad (now: gamepad.gd's inputs()), each stick with the panel's deadzone and expo
func pad(now: Dictionary, delta: float) -> Dictionary:
	var binds: RefCounted = main.gamepad.binds
	binds.dead = clampf(float(main.ui.app("pad_deadzone")) / 100.0, 0.0, 0.9)
	var expo := clampf(float(main.ui.app("pad_expo")) / 100.0, 0.0, 1.0)
	var push := Vector3(binds.axis(now["left_x"], expo), float(now["right_trigger"]) - float(now["left_trigger"]), binds.axis(now["left_y"], expo))
	var look := Vector2(binds.axis(now["right_x"], expo), binds.axis(now["right_y"], expo))
	var used := false
	for id in now:
		used = used or (absf(now[id]) > STICK_MEANT if now[id] is float else bool(now[id]))
	return {"push": push.limit_length(), "harder": 0.0, "look": look * STICK_TURN * delta, "scale": now["dpad_y"], "used": used}


func _process(delta: float) -> void:
	var camera: Camera3D = main.camera
	var was: bool = camera.easy
	camera.easy = on()
	if hold_mouse():
		Input.mouse_mode = Input.MOUSE_MODE_CAPTURED
	elif was and not camera.easy and Input.mouse_mode == Input.MOUSE_MODE_CAPTURED:
		Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
	if not camera.easy:
		return
	var headset: bool = main.xr != null
	var effects := {}
	if headset and main.ui.app("fly_with") == "quest":
		effects = hands()
	elif not main.busy():
		effects = screen(delta)
	moved = Vector2.ZERO
	if headset:
		in_headset(effects)
	# Level with the ground under it, whichever way that is here
	var up: Vector3 = ground()
	effects["up_x"] = up.x
	effects["up_y"] = up.y
	effects["up_z"] = up.z
	effects.merge({"look_x": 0.0, "look_y": 0.0, "tip_most": TIP_MOST})
	camera.extra = effects


## The kinds of map with walls all round the drone and no ground: a scene of objects, the fractals, the endless rooms, the
## trees. The nearest wall changes at every turn
const WALLED := ["ErScene", "ErMarch", "ErRooms", "ErCopies"]


func walled() -> bool:
	return WALLED.any(func(kind: String) -> bool: return main.map.is_class(kind))


## The way up off the ground at the drone; with walls all round, the map's own up
func ground() -> Vector3:
	var up: Vector3 = main.map.up()
	return Vector3.UP if up == Vector3.ZERO or walled() else up


## The screen's: the keyboard, its mouse and a gamepad together, and what flies the one touched
func screen(delta: float) -> Dictionary:
	var keys := keyboard(delta)
	var held: Dictionary = main.gamepad.easy_inputs
	var gamepad: Dictionary = {} if held.is_empty() else pad(held, delta)
	var with := String(main.ui.app("fly_with"))
	if gamepad.get("used", false) and with != "gamepad":
		main.ui.change("app", "fly_with", "gamepad")
	elif (keys["used"] or meant > MOUSE_MEANT) and not gamepad.get("used", false) and with != "keyboard":
		main.ui.change("app", "fly_with", "keyboard")
	meant = 0.0 if with == "keyboard" else meant
	var speed := float(main.ui.app("look_speed")) / 100.0
	var look: Vector2 = Vector2(moved.x, -moved.y) * MOUSE_TURN + keys["look"] + gamepad.get("look", Vector2.ZERO)
	look *= speed * Vector2(1.0, -1.0 if main.ui.app("look_invert") else 1.0)
	var push: Vector3 = (keys["push"] + gamepad.get("push", Vector3.ZERO)).limit_length()
	var effects := {"look_x": look.x, "look_y": look.y}
	if push.length() > 0.01:
		# (up and down off the ground, whichever way the view's tipped; the rest as the view has it)
		var way: Vector3 = Vector3(push.x, 0.0, -push.z) + push.y * (main.camera.global_transform.basis.orthonormalized().inverse() * ground())
		var thrust: float = Bindings.THRUST_FULL * lerpf(PUSH, PUSH_HARDER, keys["harder"]) * push.length()
		effects.merge({"thrust": thrust, "thrust_x": way.x, "thrust_y": way.y, "thrust_z": way.z})
	var size: float = clampf(keys["scale"] + float(gamepad.get("scale", 0.0)), -1.0, 1.0)
	if owed != 0.0 and size == 0.0:
		size = signf(owed)
		owed = move_toward(owed, 0.0, delta)
	if size != 0.0:
		effects["scale"] = size
	return effects


## The Quest controllers': xr.gd's effects of theirs (the throttle where the hand points, the size by its stick), the
## turns by their sticks left out: in_headset() turns the right one's
func hands() -> Dictionary:
	var effects := {}
	if main.busy():
		return effects
	for name in main.camera.extra:
		if name in ["scale", "brake"] or name.begins_with("thrust"):
			effects[name] = main.camera.extra[name] * (PUSH_HARDER if name == "thrust" else 1.0)
	return effects


## What the headset asks of whatever flies: the view all level (the wearer's head does the looking), turned a step a push
## of the right stick (the panel's Turning Step) rather than smoothly, which many can't bear; and the head's own move
func in_headset(effects: Dictionary) -> void:
	var over := float((main.ui.quest_state if main.xr.quest_flies else main.gamepad.easy_inputs).get("right_x", 0.0))
	effects["look_x"] = 0.0
	effects["look_y"] = 0.0
	effects["tip_most"] = 0.0
	if main.busy():
		# (a stick still over as the panel or the menu shuts was moving through it: it's let go first, then it turns)
		stepped = true
	elif absf(over) > STEP_AT and not stepped:
		stepped = true
		effects["look_x"] = signf(over) * deg_to_rad(float(main.ui.app("turning_step")))
	elif absf(over) < STEP_AGAIN:
		stepped = false
	effects.merge(main.xr.head_shift)
