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
