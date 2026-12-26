extends Node
## The settings panel shows Loop and the scale's limits on the maps where they do something, and on no other (main.gd
## --test=res://tests/loop_shown.gd --tiles=synthetic): on a map of each kind, the drone held shrinking (the Z key) with
## the limits half and twice its size, first without Loop and then with it, and what it does is held against what the
## panel shows there. So too Wrap, which is a scene's alone (tests/same_start.gd flies it). The scene, a kind this repo
## has no map of, is made (made_scene.gd). Prints each step and "LOOP SHOWN PASS" or FAIL, then quits.

const MadeScene := preload("res://tests/made_scene.gd")

const MAPS := ["", "res://maps/sphere_cube.sphere.json", "res://maps/mandelbrot.mandelbrot.json", "res://maps/sierpinski.fractal.json",
	"res://maps/fork.copies.json", "res://maps/google_earth.earth.json", "res://maps/rooms.rooms.json", "scene"]
## How far it's held shrinking (of its size, without a limit), and how small it's then still held to be
const SHRUNK := 0.1
const HELD := 0.45
## The seconds of flight it's held shrinking (with no limit it's SHRUNK in one), and the most a map has to come up
const SHRINKING := 3.0
const LONGEST := 60.0

var main: Node
var ui: Node
var failures := 0


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	run.call_deferred()


func check(what: String, ok: bool, got: Variant = null) -> void:
	print("LOOP SHOWN %s: %s%s" % ["ok" if ok else "NOT", what, "" if ok or got == null else " (got %s)" % [got]])
	if not ok:
		failures += 1


func frames(n: int) -> void:
	for k in range(n):
		await get_tree().process_frame


func key(code: Key, down: bool) -> void:
	var event := InputEventKey.new()
	event.keycode = code
	event.physical_keycode = code
	event.pressed = down
	Input.parse_input_event(event)


## Whether a control setting shows on the map flown, and isn't greyed
func shown(id: String) -> bool:
	return ui.widgets.any(func(w: Dictionary) -> bool:
		var box: Node = w["row"]
		while not ui.pages.has(box):
			if not box.visible:
				return false
			box = box.get_parent()
		return w["item"]["group"] == "control_settings" and w["item"]["id"] == id and w["row"].modulate.a == 1.0)


## The map loaded afresh, the limits half and twice the drone's size, and the smallest it got, of what it was, held
## shrinking
func smallest(path: String, loop: bool) -> float:
	main.load_map(path)
	var until := Time.get_ticks_msec() + LONGEST * 1000.0
	await frames(30)
	while Time.get_ticks_msec() < until and (main.map.settings_json() == "" or not main.camera.flies()):
		await frames(1)
	for setting in [["auto_scale", false], ["wrap", false], ["loop", loop], ["loop_factor", 2.0]]:
		ui.change("control_settings", setting[0], setting[1])
	var was: float = main.map.drone_scale()
	ui.change("control_settings", "min_scale", 0.5 * was)
	ui.change("control_settings", "max_scale", 2.0 * was)
	var least := 1.0
	key(KEY_Z, true)
	var flown := 0.0
	while flown < SHRINKING:
		await frames(1)
		flown += get_process_delta_time()
		least = minf(least, main.map.drone_scale() / was)
		if least < SHRUNK:
			break
	key(KEY_Z, false)
	await frames(3)
	return least


func run() -> void:
	ui = main.ui
	await frames(20)
	ui.change("app", "controls", "pilot")
	ui.change("app", "fly_with", "keyboard")
	var first: String = main.map_path
	for path in MAPS:
		path = first if path == "" else MadeScene.write(first, "loop_shown") if path == "scene" else path
		var alone := await smallest(path, false)
		var kind: String = main.map.get_class()
		check("%s: the limits do %s without Loop, and show so" % [kind, "hold" if alone > HELD else "nothing"], shown("min_scale") == (alone > HELD) and shown("max_scale") == (alone > HELD), [alone, shown("min_scale")])
		var looped := await smallest(path, true)
		var loops: bool = looped > HELD and alone < SHRUNK
		check("%s: Loop does %s, and shows so" % [kind, "loop" if loops else "nothing"], shown("loop") == loops and shown("loop_factor") == loops, [looped, shown("loop")])
		check("%s: with it, the limits show if they do anything" % kind, shown("min_scale") == (looped > HELD), [looped, shown("min_scale")])
		check("%s: Wrap shows if this kind of map's world repeats" % kind, shown("wrap") == (kind == "ErScene"), shown("wrap"))
	print("LOOP SHOWN PASS" if failures == 0 else "LOOP SHOWN FAIL (%d)" % failures)
	get_tree().quit()
