extends Node
## A Mac that watches a pilot (main.gd --test=res://tests/menu_watching.gd --menu --spectator, any map with a floor, a
## test's own profile): the app opens on the picture, not on the start menu; Esc leaves it be, with the keyboard or the
## Easy controls set too; the menu asked for from the panel lies over the picture without stopping it, and Fly takes it
## off again. "WATCHING PASS", or what's NOT so and FAIL.

const Controls := preload("res://tests/easy_controls.gd")

var main
var failures := 0
var errors := Controls.Errors.new()


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	get_tree().create_timer(40.0).timeout.connect(func() -> void:
		print("WATCHING FAIL (stuck)")
		get_tree().quit(1))
	run.call_deferred()


## A script error may leave the test waiting for ever: it ends there
func _process(_delta: float) -> void:
	if not errors.found.is_empty():
		print("WATCHING FAIL (%s)" % ", ".join(errors.found))
		get_tree().quit(1)
		set_process(false)


func frames(n: int) -> void:
	for i in range(n):
		await get_tree().process_frame


func check(what: String, ok: bool, got = null) -> void:
	print("WATCHING %s: %s%s" % ["ok" if ok else "NOT", what, "" if ok else " (got %s)" % [got]])
	if not ok:
		failures += 1


func escape() -> void:
	for down in [true, false]:
		var event := InputEventKey.new()
		event.keycode = KEY_ESCAPE
		event.physical_keycode = KEY_ESCAPE
		event.pressed = down
		Input.parse_input_event(event)
	Input.flush_buffered_events()
	await frames(3)


func run() -> void:
	while main.map == null or main.menu == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	OS.add_logger(errors)
	await frames(3)
	var menu = main.menu
	check("the app opens on the pilot's picture, no menu over it", main.camera.spectator and not menu.is_open and not menu.home and not main.camera.plain, [main.camera.spectator, menu.is_open, menu.home])
	for controls in ["pilot", "easy"]:
		main.ui.change("app", "fly_with", "keyboard")
		main.ui.change("app", "controls", controls)
		await frames(3)
		await escape()
		check("Esc leaves it be (Controls: %s)" % controls, not menu.is_open and not get_tree().paused, [menu.is_open, get_tree().paused])
		if menu.is_open:
			menu.fly()
	# The menu from the panel's own button
	main.ui.set_open(true)
	main.ui.menu_wanted.emit("list")
	await frames(3)
	check("the panel's Menu button opens it, the picture going on under it", menu.is_open and not get_tree().paused, [menu.is_open, get_tree().paused])
	menu.fly()
	await frames(3)
	check("and it goes", not menu.is_open and not main.camera.plain)
	check("no errors or warnings", errors.found.is_empty(), errors.found)
	print("WATCHING %s" % ("PASS" if failures == 0 else "FAIL (%d)" % failures))
	await frames(3)
	get_tree().quit()
