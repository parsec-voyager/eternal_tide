extends Node
## Many maps are in folders, in the settings' Maps tab and on the start menu's page of worlds alike (main.gd
## --test=res://tests/ui_folders.gd, any map of maps/, a test's own profile). The list of maps is made up here, by name
## alone, but the one flown: a dozen are shown together, with no folders; a thirteenth, and a file of each kind is in the
## folder of its kind, one of a kind nobody has heard of in the first; each map is in one folder and shown there. In
## both places a list down the left is worked by steps as the settings' own is: come to is shown, round its ends, right
## goes into the maps and left back to the folder shown, whichever is nearest; the mouse over a folder shows nothing, its
## click does. Both show the same one: the flown map's, when it's loaded, till another's picked. In the headset's narrow
## view too nothing is cut off. "FOLDERS PASS", or what's NOT so and FAIL.

const Controls := preload("res://tests/easy_controls.gd")
const MenuCheck := preload("res://tests/menu_check.gd")
const Xr := preload("res://xr.gd")
## One of each kind, and the folder it belongs in
const KINDS := {"a.json": "Tilings", "b.sphere.json": "Tilings", "c.rooms.json": "Tilings", "d.copies.json": "Fractals",
	"e.fractal.json": "Fractals", "f.march.json": "Fractals", "g.mandelbrot.json": "Fractals", "h.scene.json": "Blender",
	"google_earth.earth.json": "Earth", "j.unheard.json": "Tilings"}

var main
var ui
var menu
var failures := 0
var errors := Controls.Errors.new()


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	get_tree().create_timer(60.0).timeout.connect(func() -> void:
		print("FOLDERS FAIL (stuck)")
		get_tree().quit(1))
	run.call_deferred()


## A script error may leave the test waiting for ever: it ends there
func _process(_delta: float) -> void:
	if not errors.found.is_empty():
		print("FOLDERS FAIL (%s)" % ", ".join(errors.found))
		get_tree().quit(1)
		set_process(false)


func frames(n := 3) -> void:
	for i in range(n):
		await get_tree().process_frame


func check(what: String, ok: bool, got = null) -> void:
	print("FOLDERS %s: %s%s" % ["ok" if ok else "NOT", what, "" if ok else " (got %s)" % [got]])
	if not ok:
		failures += 1


func on() -> Control:
	return main.get_viewport().gui_get_focus_owner()


## What has the focus, by its words
func lit() -> String:
	return on().text if on() is Button else str(on())


## The maps the settings show
func shown() -> Array:
	return ui.map_cards.keys().filter(func(path: String) -> bool: return ui.map_cards[path].visible)


## The menu's cards
func cards() -> Array:
	return menu.cards.values()


func in_folder(name: String) -> Array:
	return main.maps.filter(func(path: String) -> bool: return ui.folder_of(path) == name)


func step(action: String) -> void:
	ui.nav(action) if ui.is_open else menu.nav(action)
	await frames()


func key(code: Key) -> void:
	for down in [true, false]:
		var event := InputEventKey.new()
		event.keycode = code
		event.physical_keycode = code
		event.pressed = down
		Input.parse_input_event(event)
	Input.flush_buffered_events()
	await frames()


## The mouse moved over a button of the menu's, and pressed there
func mouse(over: Control, presses: bool) -> void:
	var at := over.get_global_transform_with_canvas() * (0.5 * over.size)
	var move := InputEventMouseMotion.new()
	move.position = at
	move.global_position = at
	main.get_viewport().push_input(move, true)
	for down in [true, false] if presses else []:
		var event := InputEventMouseButton.new()
		event.position = at
		event.global_position = at
		event.button_index = MOUSE_BUTTON_LEFT
		event.pressed = down
		main.get_viewport().push_input(event, true)
	await frames()


func item(name: String) -> Button:
	for button in menu.buttons():
		if button.text == name and not cards().has(button):
			return button
	return null


func run() -> void:
	while main.map == null or main.menu == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	OS.add_logger(errors)
	ui = main.ui
	menu = main.menu
	ui.first_start = false
	var flown: String = main.map_path
	var own: String = ui.folder_of(flown)
	for file in KINDS:
		check("%s is in %s" % [file, KINDS[file]], ui.folder_of("res://maps/" + file) == KINDS[file], ui.folder_of("res://maps/" + file))
	# A dozen, then one more
	main.maps.assign([flown] + KINDS.keys().map(func(file: String) -> String: return "res://maps/" + file) + ["res://maps/k.scene.json"])
	ui.build_maps()
	ui.set_open(true)
	var tab: int = ui.tab_buttons.find_custom(func(button: Button) -> bool: return button.text == "Maps")
	ui.go_to_tab(tab, false, true)
	await frames()
	check("a dozen maps: all of them in the settings, no folders", main.maps.size() == 12 and shown().size() == 12 and not ui.folder_list.visible, [shown(), ui.folder_list.visible])
	ui.set_open(false)
	menu.open("worlds")
	await frames()
	check("and in the menu", cards().size() == 12 and item("Fractals") == null, cards().size())
	menu.shut()
	main.maps.append("res://maps/a_name_far_too_long_for_its_card_between_the_others.json")
	ui.build_maps()
	var names: Array = ui.folders()
	check("a thirteenth: folders, in worlds.json's order", names == ["Tilings", "Fractals", "Blender", "Earth"], names)
	# The settings
	ui.set_open(true)
	ui.go_to_tab(0, false, true)
	await frames()
	check("the settings' other tabs have no folders beside them", not ui.folder_list.visible)
	ui.go_to_tab(tab, false, true)
	await frames()
	check("the Maps tab has: the flown map's shown (%s)" % own, ui.folder_list.visible and ui.folder == own and shown() == in_folder(own) and ui.folder_buttons[own].button_pressed, [ui.folder, shown()])
	await step("right")
	check("right from the tabs' list: the folder shown", on() == ui.folder_buttons[own], lit())
	var seen := {}
	for i in range(names.size()):
		await step("down")
		seen[ui.folder] = shown() == in_folder(ui.folder) and on() == ui.folder_buttons[ui.folder] and ui.folder_buttons.values().filter(func(button: Button) -> bool: return button.button_pressed) == [on()]
	check("down shows each folder's maps, and goes round to the first", seen.size() == names.size() and not false in seen.values() and ui.folder == own, seen)
	ui.show_folder("Fractals")
	ui.nav_to(ui.folder_buttons["Fractals"])
	await step("right")
	check("right: its first map", on() == ui.map_cards[in_folder("Fractals")[0]], lit())
	await step("right")
	var second := on()
	await step("left")
	await step("left")
	check("left from the maps: the folder shown", second == ui.map_cards[in_folder("Fractals")[1]] and on() == ui.folder_buttons["Fractals"], [second, lit()])
	await step("press")
	check("a press: into the maps, on the one it left", on() == ui.map_cards[in_folder("Fractals")[0]], lit())
	await step("left")
	await step("left")
	check("left twice: the tabs' list", on() == ui.tab_buttons[tab], lit())
	var least: float = ui.pages[tab].get_combined_minimum_size().x
	var room: float = ui.FULL - ui.LIST - ui.FOLDERS - 2.0 * ui.MARGIN - 8.0
	check("the maps fit beside the folders (%d of %d)" % [least, room], least <= room and ui.panel.size.x <= ui.FULL + 0.5, ui.panel.size.x)
	ui.set_open(false)
	await get_tree().create_timer(0.3).timeout
	# The menu
	menu.open("worlds", "Over the worlds")
	await frames()
	check("the menu shows the one picked in the settings", ui.folder == "Fractals" and cards().size() == in_folder("Fractals").size() and lit() == "Fractals", [ui.folder, lit()])
	seen = {}
	for i in range(names.size()):
		await step("down")
		seen[ui.folder] = cards().size() == in_folder(ui.folder).size() and lit() == ui.folder
	check("down shows each, and goes round to the first", seen.size() == names.size() and not false in seen.values() and ui.folder == "Fractals", seen)
	check("the page's words stay", not menu.root.find_children("*", "Label", true, false).filter(func(label: Label) -> bool: return label.text == "Over the worlds").is_empty())
	await key(KEY_DOWN)
	check("the keyboard's arrow too", ui.folder == "Blender" and lit() == "Blender", [ui.folder, lit()])
	await step("right")
	check("right: its first world", on() == cards()[0], lit())
	await step("left")
	check("left: the folder shown", lit() == "Blender" and ui.folder == "Blender", [ui.folder, lit()])
	await step("press")
	check("a press: into its worlds", on() == cards()[0], lit())
	item("Back").grab_focus()
	await step("down")
	check("down from Back: the folder shown, still shown", lit() == "Blender" and ui.folder == "Blender", [ui.folder, lit()])
	await mouse(item("Tilings"), false)
	check("the mouse over another shows nothing", ui.folder == "Blender" and lit() == "Tilings", [ui.folder, lit()])
	await mouse(item("Tilings"), true)
	check("its click does", ui.folder == "Tilings" and cards().size() == in_folder("Tilings").size(), [ui.folder, cards().size()])
	if own == "Tilings":
		await step("right")
		check("right from the flown map's folder: that map", on() == menu.cards[flown], lit())
	cards().filter(func(card: Button) -> bool: return card.position.x == 0.0)[-1].grab_focus()
	await step("left")
	check("left from the last row: the folder shown, not the nearest", lit() == "Tilings" and ui.folder == "Tilings", [ui.folder, lit()])
	menu.shut()
	# A map flown: its folder again, in both
	ui.show_folder("Earth")
	main.choose_map(flown)
	await frames()
	while main.load_hold >= 0.0:
		await get_tree().process_frame
	check("a map flown: its folder's the one shown", ui.folder == own, ui.folder)
	# The headset's view, narrow
	var window := get_window()
	var size := window.size
	window.size = Xr.PANEL_SIZE
	main.set_process(false)
	main.xr = Xr.new()
	menu.show_page("worlds")
	var narrow: Array = await MenuCheck.too_wide(menu)
	check("in the headset's narrow view nothing's cut off", narrow.is_empty(), narrow)
	main.xr.free()
	main.xr = null
	main.set_process(true)
	window.size = size
	await frames()
	check("no errors or warnings", errors.found.is_empty(), errors.found)
	print("FOLDERS %s" % ("PASS" if failures == 0 else "FAIL (%d)" % failures))
	get_tree().quit()
