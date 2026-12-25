extends Node
## What keeps the game from flying is said over the view, and Esc is always the way out (main.gd
## --test=res://tests/cant_fly.gd --map=<a surface map>, a test's own profile, with no controller connected; notice.gd).
## With the radio or the gamepad gone the view stood still without a word, and Esc only hid the mouse; a map that
## couldn't be opened was an empty sky (the whole repo's review, 25 December 2026). Here: a gamepad and a radio that
## aren't there are said to be missing after a while, once, and again when one's lost again; Esc opens the menu with the
## free camera too, which a click gives the mouse, and gets it back; a file of each kind of map cut short, or empty, is
## said to be unopenable, over the view and in the panel, with why; one that breaks while it's flown leaves the flight as it was
## and says so, till it's mended. --shots=<folder>: a picture of each line there. Prints "CANT FLY PASS" or what's NOT so
## and FAIL.

const Args := preload("res://args.gd")
const Pads := preload("res://pads.gd")
const RADIO := 7
const LONGEST := 40.0
const FOLDER := "user://cant_fly"
## Each kind of map by its file's ending
const KINDS := [".json", ".scene.json", ".sphere.json", ".earth.json", ".mandelbrot.json", ".march.json", ".rooms.json", ".copies.json", ".fractal.json"]

var main: Node
var failures := 0
var shots := ""


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	for argument in Args.user():
		if argument.begins_with("--shots="):
			shots = argument.trim_prefix("--shots=")
	# (nothing here looks at the world: undrawn, a PC that draws by its processor is done three times as soon)
	get_viewport().disable_3d = shots == ""
	run.call_deferred()


func check(what: String, ok: bool, got = null) -> void:
	print("CANT FLY %s: %s%s" % ["ok" if ok else "NOT", what, "" if ok else " (got %s)" % [got]])
	if not ok:
		failures += 1


func frames(count: int) -> void:
	for i in range(count):
		await get_tree().process_frame


func until(so: Callable, seconds := LONGEST) -> bool:
	var end := Time.get_ticks_msec() + int(1000.0 * seconds)
	while not so.call():
		if Time.get_ticks_msec() > end:
			return false
		await get_tree().process_frame
	return true


func press(code: Key) -> void:
	for down in [true, false]:
		var event := InputEventKey.new()
		event.keycode = code
		event.physical_keycode = code
		event.pressed = down
		Input.parse_input_event(event)
		Input.flush_buffered_events()
		await frames(2)


func click() -> void:
	for down in [true, false]:
		var event := InputEventMouseButton.new()
		event.button_index = MOUSE_BUTTON_LEFT
		event.position = get_viewport().get_visible_rect().size / 2.0
		event.global_position = event.position
		event.pressed = down
		get_viewport().push_input(event, true)
		await frames(2)


## What's written over the view now, line by line; "" with nothing
func said() -> String:
	await frames(3)
	if not main.notice.visible or not main.notice.sheet.visible:
		return ""
	return "\n".join(main.notice.column.get_children().map(func(line: Label) -> String: return line.text))


func shot(name: String) -> void:
	if shots != "":
		await frames(3)
		await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_png(shots.path_join(name + ".png"))


## Godot's errors in the log or not: each map that can't be opened is one, as it must be, but not this test's nor
## tools/regress.sh's
func quietly(on: bool) -> void:
	Engine.print_error_messages = not on


func write(path: String, text: String) -> void:
	var file := FileAccess.open(path, FileAccess.WRITE)
	file.store_string(text)
	file.close()


## Esc opens the menu, with the mouse's cursor there, and Esc again goes back
func escapes(how: String) -> void:
	var mouse := Input.mouse_mode
	await press(KEY_ESCAPE)
	check("%s: Esc opens the menu, the mouse to be seen" % how, main.menu.is_open and main.menu.page == "list" and Input.mouse_mode == Input.MOUSE_MODE_VISIBLE, [main.menu.is_open, Input.mouse_mode])
	check("%s: with nothing written over it" % how, await said() == "", await said())
	await press(KEY_ESCAPE)
	check("%s: and Esc again shuts it, the mouse as it was" % how, not main.menu.is_open and Input.mouse_mode == mouse, [main.menu.is_open, Input.mouse_mode])


func controllers() -> void:
	check("no controller's connected (this test needs none)", Pads.connected().is_empty(), Pads.connected())
	main.ui.change("app", "controls", "pilot")
	main.ui.change("app", "fly_with", "gamepad")
	main.notice.looks = true
	await get_tree().create_timer(0.5 * main.notice.FIND_FOR).timeout
	check("a gamepad to fly with and none there: nothing said at once", await said() == "", await said())
	await until(func() -> bool: return main.notice.sheet.visible)
	check("in a while: it isn't connected, and what to do", (await said()).begins_with("No gamepad connected\n") and "Esc" in await said(), await said())
	await shot("no gamepad")
	await escapes("no gamepad")
	check("said once: not over the free camera's flight after that", await said() == "", await said())
	# The free camera's mouse: a click takes it, the menu lets go of it, and so does a drone that's flown again
	await click()
	check("a click gives the free camera the mouse", Input.mouse_mode == Input.MOUSE_MODE_CAPTURED, Input.mouse_mode)
	await escapes("the mouse the free camera's")
	Pads.made = {RADIO: ["Made-up radio", false]}
	main.ui.change("app", "fly_with", "joypad")
	await frames(3)
	check("a radio there: the mouse is let go", Input.mouse_mode == Input.MOUSE_MODE_VISIBLE, Input.mouse_mode)
	await click()
	check("and a click leaves it be while the drone's flown", Input.mouse_mode == Input.MOUSE_MODE_VISIBLE, Input.mouse_mode)
	Pads.made = null
	await until(func() -> bool: return main.notice.sheet.visible)
	check("the radio lost: it's said", (await said()).begins_with("No radio connected\n"), await said())
	await shot("no radio")
	Pads.made = {RADIO: ["Made-up radio", false]}
	check("the radio back: nothing more", await said() == "", await said())
	Pads.made = null
	main.ui.change("app", "fly_with", "gamepad")
	main.ui.change("app", "controls", "easy")
	await get_tree().create_timer(main.notice.FIND_FOR + 1.0).timeout
	check("the Easy controls fly by the mouse and the keys: nothing said", await said() == "", await said())
	main.ui.change("app", "controls", "pilot")
	main.ui.change("app", "fly_with", "keyboard")
	main.notice.looks = false


## A file of each kind cut short, loaded: said over the view and in the panel, and N goes on
func unopened(whole: String) -> void:
	for ending in KINDS:
		var path: String = FOLDER.path_join("half" + ending)
		write(path, whole.left(whole.length() / 2) if ending == ".json" else "{\"format\": 1")
		quietly(true)
		main.load_map(path)
		quietly(false)
		var says := await said()
		check("half%s: it can't be opened, and why" % ending, says.begins_with("half%s can't be opened\n" % ending) and says.get_slice_count("\n") == 3 and says.get_slice("\n", 2).length() > 10, says)
		check("half%s: the panel says so too" % ending, "half%s can't be opened" % ending in main.ui.message.text, main.ui.message.text)
		check("half%s: not loaded, by the map's own word" % ending, not main.map.loaded() and main.map.problem() != "", main.map.problem())
	write(FOLDER.path_join("nothing.json"), "")
	quietly(true)
	main.load_map(FOLDER.path_join("nothing.json"))
	quietly(false)
	check("a file with nothing in it: that's what's said", "it's empty" in await said(), await said())
	var view := get_viewport().get_visible_rect()
	check("the sheet's whole in the view", view.encloses(main.notice.sheet.get_global_transform_with_canvas() * Rect2(Vector2.ZERO, main.notice.sheet.size)), main.notice.sheet.get_global_rect())
	await escapes("a map that can't be opened")
	check("it's no picture of a world, nor the one to open on next", main.since_load == 0.0, main.since_load)


## The map's file broken while it's flown, and mended
func broken(whole: String) -> void:
	var path := FOLDER.path_join("flown.json")
	write(path, whole)
	main.load_map(path)
	await until(func() -> bool: return main.load_hold < 0.0)
	check("a whole file: nothing said", await said() == "", await said())
	# (a file's time is in whole seconds: reload.gd)
	await get_tree().create_timer(2.0).timeout
	var flown: int = main.map.get_instance_id()
	write(path, whole.left(whole.length() / 2))
	quietly(true)
	await until(func() -> bool: return main.reload.problem != "")
	quietly(false)
	check("cut short in flight: said, with why", (await said()).begins_with("flown.json has changed, and can't be opened\n") and (await said()).get_slice_count("\n") == 3, await said())
	check("and the map from before flown on", main.map.get_instance_id() == flown and main.map.loaded())
	await shot("changed")
	await get_tree().create_timer(2.0).timeout
	write(path, whole + "\n")
	check("mended: taken, and nothing more said", await until(func() -> bool: return main.map.get_instance_id() != flown) and await said() == "", await said())
	# And one that couldn't be opened to begin with
	var late := FOLDER.path_join("late.json")
	write(late, "{")
	quietly(true)
	main.load_map(late)
	quietly(false)
	check("one cut short from the start: said", (await said()).begins_with("late.json can't be opened\n"), await said())
	await shot("cant be opened")
	await get_tree().create_timer(2.0).timeout
	write(late, whole)
	check("mended: it opens by itself", await until(func() -> bool: return main.map.loaded()) and await until(func() -> bool: return main.load_hold < 0.0) and await said() == "", await said())


func run() -> void:
	await until(func() -> bool: return main.map != null and main.load_hold < 0.0)
	main.menu.shut()
	check("a map that's flown: nothing said", await said() == "", await said())
	await controllers()
	DirAccess.make_dir_recursive_absolute(FOLDER)
	var whole := FileAccess.get_file_as_string(main.map_path)
	await unopened(whole)
	await broken(whole)
	print("CANT FLY %s" % ("PASS" if failures == 0 else "FAIL"))
	get_tree().quit(1 if failures > 0 else 0)
