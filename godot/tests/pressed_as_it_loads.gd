extends Node
## A key, a mouse button and a controller's button pressed while the game loads (main.gd
## --test=res://tests/pressed_as_it_loads.gd, any map): they come to it in its first frame, in which the node that looked
## at the computer (start.gd) is still there, and that one closed the game by them (a trigger held as it loaded in the
## headset, 2 starts of 2, 25 December 2026). Here they're given before that frame, and the game has to fly its map well
## after it. "PRESSED PASS", or what's NOT so and FAIL; closed by them it says neither.

## So many frames later the game's still there
const FRAMES := 60

var main: Node
var failures := 0


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	check("the node of the start is still there as they're pressed", at_start())
	var key := InputEventKey.new()
	key.keycode = KEY_SPACE
	key.physical_keycode = KEY_SPACE
	var mouse := InputEventMouseButton.new()
	mouse.button_index = MOUSE_BUTTON_LEFT
	var pad := InputEventJoypadButton.new()
	pad.button_index = JOY_BUTTON_A
	for event: InputEvent in [key, mouse, pad]:
		# (and let go: nothing's to stay held in the flight)
		var let_go: InputEvent = event.duplicate()
		event.pressed = true
		Input.parse_input_event(event)
		Input.parse_input_event(let_go)
	Input.flush_buffered_events()
	print("PRESSED a key, a mouse button and a controller's button, before the first frame")
	run.call_deferred()


## Whether the node of the game's start is there yet
func at_start() -> bool:
	return main.get_children().any(func(node: Node) -> bool:
		return node.get_script() != null and node.get_script().resource_path == "res://start.gd")


func check(what: String, ok: bool) -> void:
	print("PRESSED %s: %s" % ["ok" if ok else "NOT", what])
	if not ok:
		failures += 1


func run() -> void:
	for i in range(FRAMES):
		await get_tree().process_frame
	check("the game's still there %d frames later, flying its map" % FRAMES, main.map != null)
	check("the node of the start is gone", not at_start())
	print("PRESSED %s" % ("PASS" if failures == 0 else "FAIL"))
	get_tree().quit(1 if failures > 0 else 0)
