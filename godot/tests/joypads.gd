extends RefCounted
## Made-up joypads for the tests (pads.gd's made), so that a radio or a gamepad is flown with nothing plugged in, headless
## too: plugged in, moved and pulled out as Godot tells of a real one. No other joypad is seen till real().

const Pads := preload("res://pads.gd")


## No joypad connected, whatever is
static func none() -> void:
	Pads.made = {}


## The real ones again
static func real() -> void:
	Pads.made = null


## One plugged in, by a number no real one has: a radio, or a gamepad
static func plug(pad: int, name: String, gamepad := false) -> void:
	if Pads.made == null:
		Pads.made = {}
	Pads.made[pad] = [name, gamepad]
	Input.joy_connection_changed.emit(pad, true)


## One pulled out: Godot puts its axes at 0, where they stay till they're moved after it's back
static func pull(pad: int) -> void:
	for a in range(8):
		move(pad, a, 0.0)
	Input.flush_buffered_events()
	Pads.made.erase(pad)
	Input.joy_connection_changed.emit(pad, false)


## One announced again, as Android does with each of them when one of the headset's apps has changed: gone and back before
## the next frame (or `gone` frames later), its axes at 0 and its buttons up till its next event. An event of its own may
## have been under way: that one of its axes (`late`) has its position
static func announce(pad: int, gone := 0, late := -1) -> void:
	var at := Input.get_joy_axis(pad, late as JoyAxis) if late >= 0 else 0.0
	var was: Array = Pads.made[pad]
	for button in range(16):
		if Input.is_joy_button_pressed(pad, button as JoyButton):
			press(pad, button, false)
	pull(pad)
	for i in range(gone):
		await Engine.get_main_loop().process_frame
	if late >= 0:
		move(pad, late, at)
		Input.flush_buffered_events()
	plug(pad, was[0], was[1])


static func move(pad: int, axis: int, value: float) -> void:
	var event := InputEventJoypadMotion.new()
	event.device = pad
	event.axis = axis as JoyAxis
	event.axis_value = value
	Input.parse_input_event(event)


static func press(pad: int, button: int, down: bool) -> void:
	var event := InputEventJoypadButton.new()
	event.device = pad
	event.button_index = button as JoyButton
	event.pressed = down
	Input.parse_input_event(event)
