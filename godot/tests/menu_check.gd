extends Node
## The start menu (main.gd --test=res://tests/menu_check.gd --menu, any map with a floor, a test's own profile): the very
## first start asks what to fly with, again the next time if it's left unanswered, and takes what's touched, with no lines
## of numbers on any world from then on; a pilot who changes the device stays a pilot; the world drifts by behind the list,
## nobody flying, and Fly begins the flight, a pilot's from the map's own start and with its view; Esc pauses a flight under the list and goes on with it; the
## keyboard, a gamepad and a radio's steps go down the list and round, and press it; each page opens and goes back; the
## settings come back to the menu, the credits to the settings; no page is too wide for the view; a world picked is flown; the Easy controls' menu button
## opens the menu, a pilot's the panel. "MENU PASS", or what's NOT so and FAIL.

const Args := preload("res://args.gd")
const Controls := preload("res://tests/easy_controls.gd")

var main
var menu
var failures := 0
var errors := Controls.Errors.new()


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	get_tree().create_timer(100.0).timeout.connect(func() -> void:
		print("MENU FAIL (stuck)")
		get_tree().quit(1))
	run.call_deferred()


## A script error may leave the test waiting for ever: it ends there
func _process(_delta: float) -> void:
	if not errors.found.is_empty():
		print("MENU FAIL (%s)" % ", ".join(errors.found))
		get_tree().quit(1)
		set_process(false)


func frames(n: int) -> void:
	for i in range(n):
		await get_tree().process_frame


func seconds(of: float) -> void:
	await get_tree().create_timer(of).timeout


func check(what: String, ok: bool, got = null) -> void:
	print("MENU %s: %s%s" % ["ok" if ok else "NOT", what, "" if ok else " (got %s)" % [got]])
	if not ok:
		failures += 1


func key(code: Key) -> void:
	for down in [true, false]:
		var event := InputEventKey.new()
		event.keycode = code
		event.physical_keycode = code
		event.pressed = down
		Input.parse_input_event(event)
	Input.flush_buffered_events()
	await frames(3)


## A gamepad's control held for a few frames, then let go
func pad(changed: Dictionary) -> void:
	main.gamepad.test_inputs = Controls.STILL.merged(changed, true)
	await frames(3)
	main.gamepad.test_inputs = Controls.STILL.duplicate()
	await frames(3)


## What's lit now, by its words
func lit() -> String:
	var at: Control = menu.get_viewport().gui_get_focus_owner()
	return at.text if at is Button and menu.root.is_ancestor_of(at) else ""


func press(text: String) -> bool:
	for button in menu.buttons():
		if button.text.begins_with(text):
			button.pressed.emit()
			await frames(3)
			return true
	check("%s is there to press" % text, false, menu.buttons().map(func(b: Button) -> String: return b.text))
	return false


func loaded() -> void:
	await frames(1)
	while main.load_hold >= 0.0:
		await get_tree().process_frame
	await frames(3)


## How high the view is as the HUD tells it, loops and all (log10 of m): the map's own height() is as many times more
## after a loop
func altitude() -> float:
	return float(JSON.parse_string(main.map.flight_state())["drone"]["readings"]["altitude"])


## The menu's pages whose sheet goes past the view's right margin (as wide as its left one), each with how far: with
## worlds of long names, and under the words the lesson ends on. In the headset the right end of the user's list of worlds
## was cut off so (26 December 2026). For xr_first_start.gd too
static func too_wide(menu) -> Array:
	var maps: Array = menu.main.maps
	var there := maps.size()
	for i in range(4):
		maps.append("res://maps/world_%d_of_a_name_far_too_long_for_its_card.json" % i)
	# (the page that says no pilot's found shuts itself with nobody followed)
	menu.set_process(false)
	var out := []
	for to in ["devices", "list", "worlds", "own", "credits", "following"]:
		menu.worlds_title = "That's all you need. Fly anywhere."
		menu.show_page(to)
		for i in range(3):
			await menu.get_tree().process_frame
		for sheet in menu.root.get_children():
			if sheet is PanelContainer and sheet.position.x + sheet.size.x > menu.root.size.x - sheet.position.x + 0.5:
				out.append("%s by %.0f of %.0f" % [to, sheet.position.x + sheet.size.x - menu.root.size.x + sheet.position.x, menu.root.size.x])
	menu.worlds_title = "Worlds"
	menu.set_process(true)
	maps.resize(there)
	return out


func run() -> void:
	while main.map == null or main.menu == null:
		await get_tree().process_frame
	OS.add_logger(errors)
	menu = main.menu
	var ui = main.ui
	var first: String = main.map_path
	await loaded()
	# The first start
	check("the app opens on the menu, asking what to fly with", menu.is_open and menu.home and menu.page == "devices", [menu.is_open, menu.home, menu.page])
	await key(KEY_ESCAPE)
	check("which Esc doesn't pass", menu.page == "devices", menu.page)
	main.since_load = main.LAST_AFTER
	await seconds(1.0)
	check("left there, it asks again the next time: nothing's kept yet", not FileAccess.file_exists(ui.profile_path))
	await key(KEY_K)
	check("a key pressed: the keyboard it is, by the Easy controls", menu.page == "list" and ui.app("fly_with") == "keyboard" and ui.app("controls") == "easy" and not ui.app("text"), [menu.page, ui.app("fly_with"), ui.app("controls")])
	# At home
	var high := altitude()
	await seconds(1.5)
	check("the world drifts by behind it, the view nearing the ground", not get_tree().paused and main.camera.adrift and altitude() < high, [high, altitude()])
	check("with no pilot's lines over it", main.camera.plain and not main.readout.visible)
	var home := func(learned: bool) -> void:
		ui.profile["app"]["lesson_done"] = learned
		menu.show_page("list")
		await frames(2)
	await home.call(false)
	var there: bool = FileAccess.file_exists(main.Lesson.MAP)
	check("a newcomer's list starts on the lesson", lit() == ("First lesson" if there else "Fly"), lit())
	await home.call(true)
	check("one who's had it: on Fly", lit() == "Fly", lit())
	# Worked by the keyboard, a gamepad and a radio
	await key(KEY_DOWN)
	check("the arrows go down it", lit() == "Worlds", lit())
	await pad({"dpad_y": -1.0})
	check("a gamepad's D-pad too", lit() == "Make your own world", lit())
	await pad({"a": true})
	check("its A presses", menu.page == "own", menu.page)
	await pad({"b": true})
	check("its B goes back", menu.page == "list", menu.page)
	# (the same with a headset's program on the computer, whose Fly in VR comes before it)
	menu.buttons()[0].grab_focus()
	menu.nav("up")
	check("round from the first to the last", lit().begins_with("Flying with"), lit())
	menu.show_page("list")
	await frames(2)
	for i in range(3):
		menu.nav_sticks(0.0, -1.0, 0.01)
		menu.nav_sticks(0.0, 0.0, 0.01)
	check("a radio's stick steps down it", lit() != "Fly" and lit() != "", lit())
	await press("Flying with")
	var event := InputEventJoypadButton.new()
	event.button_index = JOY_BUTTON_A
	event.pressed = true
	Input.parse_input_event(event)
	Input.flush_buffered_events()
	await pad({"a": true})
	event = event.duplicate()
	event.pressed = false
	Input.parse_input_event(event)
	check("a gamepad's A says what to fly with, and presses nothing of the list that comes", menu.is_open and menu.page == "list" and ui.app("fly_with") != "keyboard", [menu.is_open, menu.page, ui.app("fly_with")])
	ui.change("app", "fly_with", "keyboard")
	# The sound, all of it at once
	ui.change("app", "wind", false)
	ui.change("app", "drone_sound", "")
	menu.show_page("list")
	await frames(2)
	var says := func() -> String:
		for button in menu.buttons():
			if button.text == "Sound":
				return (button.get_child(0) as Label).text
		return ""
	check("Sound is off till it's pressed", says.call() == "off", says.call())
	await press("Sound")
	check("pressed: the wind", says.call() == "on" and ui.app("wind") and ui.app("drone_sound") == "", [says.call(), ui.app("wind"), ui.app("drone_sound")])
	ui.change("app", "wind", false)
	ui.change("app", "drone_sound", "spaceship")
	menu.show_page("list")
	await frames(2)
	check("on with the drone's sound alone", says.call() == "on", says.call())
	await press("Sound")
	check("off: that too", says.call() == "off" and not ui.app("wind") and ui.app("drone_sound") == "", [says.call(), ui.app("wind"), ui.app("drone_sound")])
	await press("Sound")
	check("on again: what it was", says.call() == "on" and not ui.app("wind") and ui.app("drone_sound") == "spaceship", [says.call(), ui.app("wind"), ui.app("drone_sound")])
	ui.change("app", "drone_sound", "")
	# The pages
	await press("Worlds")
	check("the worlds' page", menu.page == "worlds", menu.page)
	var cards := 0
	for folder in ui.folders() if not ui.folders().is_empty() else [ui.folder]:
		ui.show_folder(folder)
		menu.show_page("worlds")
		cards += menu.cards.size()
	check("a card for each world (%d)" % cards, cards == main.maps.size(), [cards, main.maps.size()])
	var names := {}
	for world in menu.worlds():
		names[world["name"]] = true
	check("each by a name of its own", names.size() == cards, names.keys())
	check("the first of them is what a build without the app's own first map opens on", main.Menu.first_world(main.maps) == menu.worlds()[0]["path"], main.Menu.first_world(main.maps))
	var wide: Array = await too_wide(menu)
	check("no page is too wide for the view", wide.is_empty(), wide)
	menu.show_page("worlds")
	await key(KEY_ESCAPE)
	check("Esc: back to the list", menu.page == "list", menu.page)
	await press("Settings")
	await seconds(0.4)
	check("the settings open, the menu behind them", ui.is_open and not menu.is_open)
	ui.menu_wanted.emit("credits")
	await frames(3)
	check("the version is the project's", main.Menu.version().begins_with("Version %s" % ProjectSettings.get_setting("application/config/version")), main.Menu.version())
	check("the credits in the settings' place, the licenses in them", menu.is_open and menu.page == "credits" and not ui.is_open and menu.scrolls.text.length() > 10000, [menu.page, menu.scrolls.text.length() if menu.scrolls != null else 0])
	await key(KEY_ESCAPE)
	check("back from them: the settings", ui.is_open and not menu.is_open)
	await key(KEY_ESCAPE)
	check("and from those: the list", menu.is_open and menu.page == "list" and not ui.is_open, [menu.page, ui.is_open])
	# The flight
	await key(KEY_ESCAPE)
	check("at home, nowhere behind the list", menu.is_open)
	high = main.map.height()
	await press("Fly")
	check("Fly: the drone's flown on from there", not menu.is_open and not main.camera.adrift and not main.camera.plain and main.camera.easy and absf(main.map.height() / high - 1.0) < 0.3, [main.map.height(), high])
	await key(KEY_ESCAPE)
	check("Esc in a flight: paused under the menu", menu.is_open and not menu.home and get_tree().paused)
	await key(KEY_ESCAPE)
	check("and again: it goes on", not menu.is_open and not get_tree().paused)
	await pad({"menu": true})
	check("a gamepad's menu button opens the menu, by the Easy controls", menu.is_open and not ui.is_open)
	await pad({"menu": true})
	check("and shuts it", not menu.is_open and not ui.is_open)
	# A world picked
	var other: String = main.maps[(main.maps.find(main.map_path) + 1) % main.maps.size()]
	if main.maps.size() > 1:
		await key(KEY_ESCAPE)
		ui.show_folder(ui.folder_of(other))
		await press("Worlds")
		menu.cards[other].pressed.emit()
		await loaded()
		check("a world picked is flown (%s)" % other.get_file(), main.map_path == other and not menu.is_open and not get_tree().paused, main.map_path)
		check("with no lines of numbers there either", not ui.app("text") and not main.readout.visible)
		await key(KEY_F1)
		check("till F1", ui.app("text") and main.readout.visible)
	# A pilot's, one from before there were Easy controls first
	ui.profile["app"].erase("controls")
	await key(KEY_ESCAPE)
	await press("Flying with")
	await press("Gamepad")
	check("a pilot who picks another device stays a pilot", ui.app("fly_with") == "gamepad" and ui.app("controls") == "pilot", [ui.app("fly_with"), ui.app("controls")])
	await press("Go on flying")
	ui.change("app", "controls", "pilot")
	if main.map_path != first:
		main.load_map(first)
		await loaded()
	await pad({"menu": true})
	await seconds(0.3)
	check("a pilot's menu button opens the panel, as ever", ui.is_open and not menu.is_open)
	await pad({"menu": true})
	await seconds(0.3)
	# (on the first lesson's world too, whose flight begins looking almost straight down)
	for path in [first] + ([main.Lesson.MAP] if there else []):
		main.load_map(path)
		await loaded()
		var began: float = main.map.height()
		var size: float = main.map.drone_scale()
		var view: Basis = main.map.camera_basis()
		menu.go_home()
		await seconds(1.5)
		var drifted: float = menu.drifted
		await press("Fly")
		await loaded()
		check("the lines of a pilot's flight are back (%s)" % path.get_file(), not menu.home and not main.camera.plain)
		check("it begins where the map does (%.4f high, %.1f s of drift, %.4f high again)" % [began, drifted, main.map.height()], drifted > 1.0 and absf(main.map.height() / began - 1.0) < 0.02 and absf(main.map.drone_scale() / size - 1.0) < 0.05,
			[began, drifted, main.map.height(), size, main.map.drone_scale()])
		var turned := rad_to_deg(view.get_rotation_quaternion().angle_to(main.map.camera_basis().get_rotation_quaternion()))
		check("and looks as it does there (%.2f degrees off)" % turned, turned < 0.2, turned)
	check("no errors or warnings", errors.found.is_empty(), errors.found)
	print("MENU %s" % ("PASS" if failures == 0 else "FAIL (%d)" % failures))
	await frames(3)
	get_tree().quit()
