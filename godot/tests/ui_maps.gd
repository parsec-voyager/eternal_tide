extends Node
## The settings panel's two saved layers (main.gd --test=res://tests/ui_maps.gd, with --profile=<a test's own>, which
## it starts over): a change to a map's setting (scope map) is kept for that map only, under its name, and comes back
## when the map is flown again; a change to one of your own (scope user) is kept for every map; the HUD's displays
## are kept by map, the app's own among them; a tab's Map Defaults
## puts its settings back to the map's own and forgets them; the Scaling tab's options are greyed while their switches
## are off, all the way up (an axis under Split Axes under Auto Scale); a setting a map was exported without is there at
## its default; Bounded is off however a map was exported, but on the two maps named for it, and the HUD's horizon on
## every map, clicked or not, till it's turned on there; the crosshairs and the velocity marker are on, the same way; a
## map's card in Maps flies it, and Back to Start flies it again; a renamed map keeps its settings and its picture; each
## tab says where its settings are saved as the map flown has them (the View tab's for every map, its Mandelbrot
## section's for the map). Prints each step and PASS or FAIL, then quits. Headless is fine.

var main
var failures := 0


## Script errors while it runs count against it (a step that erred used to leave the checks after it to pass)
class Errors extends Logger:
	var found := 0

	func _log_error(_function: String, _file: String, _line: int, _code: String, _rationale: String, _editor_notify: bool,
			error_type: int, _script_backtraces: Array) -> void:
		if error_type != Logger.ERROR_TYPE_WARNING:
			found += 1

	func _log_message(_message: String, _error: bool) -> void:
		pass


var errors := Errors.new()


func _ready() -> void:
	main = get_parent()
	OS.add_logger(errors)
	# Stuck (a step that errs stops the test before it quits): FAIL, not a run that never ends
	get_tree().create_timer(30.0).timeout.connect(func() -> void:
		print("UI MAPS FAIL (stuck)")
		get_tree().quit(1))
	run.call_deferred()


func check(what: String, ok: bool) -> void:
	print("UI MAPS %s: %s" % ["ok" if ok else "WRONG", what])
	if not ok:
		failures += 1


func setting(ui, group: String, id: String) -> Variant:
	return ui.current().get(group, {}).get(id)


## A setting of a map's flight as the map was exported
func exported(map, id: String, group := "control_settings") -> Variant:
	return JSON.parse_string(map.defaults_json()).get(group, {}).get(id)


## Whether the crosshairs and the velocity marker are on, as the HUD is told
func aims(map) -> Array:
	return [map.hud()["crosshairs"], map.hud()["velocity"]]


## The map clicked (on: a follower made to select it, as its pilot's click does), or let go of, then whether auto scale
## and the horizon are on: a map's settings for being selected have both on, those for being let go of both off
func clicked(map, on: bool) -> Array:
	var state: Dictionary = JSON.parse_string(map.flight_state())
	# (its whole numbers, floats once read)
	state["v"] = int(state["v"])
	state["drone"]["jumps"] = int(state["drone"]["jumps"])
	state["selected"] = "Plane" if on else null
	state["released"] = not on
	check("the map follows a click", map.follow(JSON.stringify(state)) == "")
	var now: Dictionary = JSON.parse_string(map.settings_json())["control_settings"]
	return [now["auto_scale"], now["horizon"]]


func page_named(ui, name: String) -> Control:
	for k in range(ui.tab_buttons.size()):
		if ui.tab_buttons[k].text == name:
			return ui.pages[k]
	return null


## A tab's line saying where its settings are saved, and whether its Map Defaults is shown (the line is the page's
## first child: ui.gd build_page())
func note_text(ui, tab: String) -> String:
	return (page_named(ui, tab).get_child(0).get_child(0) as Label).text


func note_back_shown(ui, tab: String) -> bool:
	var line: Control = page_named(ui, tab).get_child(0)
	return line.get_child_count() > 1 and (line.get_child(1) as Control).visible


func row_of(ui, group: String, id: String) -> Control:
	for w in ui.widgets:
		if w["item"]["group"] == group and w["item"]["id"] == id:
			return w["row"]
	return null


func run() -> void:
	await get_tree().create_timer(0.5).timeout
	var ui = main.ui
	# Start over: nothing saved yet
	ui.profile = {"settings": {}, "maps": {}, "devices": {}, "app": {}}
	var name: String = ui.map_name
	check("the map's name is known (%s)" % name, name != "")
	var own_factor = setting(ui, "control_settings", "loop_factor")
	check("a setting the map was exported without is there at its default (Select Nearest off)",
		setting(ui, "control_settings", "select_nearest") == false)

	# A map's setting: kept for this map only
	ui.change("control_settings", "loop_factor", 16.0)
	check("a map setting changed", setting(ui, "control_settings", "loop_factor") == 16.0)
	check("kept for this map", ui.profile["maps"].get(name, {}).get("control_settings", {}).get("loop_factor") == 16.0)
	check("not for every map", not ui.profile["settings"].get("control_settings", {}).has("loop_factor"))
	# One of your own: kept for every map
	ui.change("control_settings", "flight_mode", "ANGLE")
	check("your own setting kept for every map", ui.profile["settings"].get("control_settings", {}).get("flight_mode") == "ANGLE")
	check("and not for the map", not ui.profile["maps"].get(name, {}).get("control_settings", {}).has("flight_mode"))

	# The HUD's displays: kept for this map only (the user's, 7 December 2026: the horizon's mesh on some maps, off
	# on others), the map's own settings and the app's own alike
	var own_mesh = setting(ui, "control_settings", "horizon_mesh")
	ui.change("control_settings", "horizon_mesh", not own_mesh)
	check("a HUD display changed: kept for this map", ui.profile["maps"].get(name, {}).get("control_settings", {}).get("horizon_mesh") == (not own_mesh)
		and not ui.profile["settings"].get("control_settings", {}).has("horizon_mesh"))
	ui.change("app", "horizon_line", false)
	check("one of the app's (the horizon's line): kept for this map, not for every map",
		ui.profile["maps"].get(name, {}).get("app", {}).get("horizon_line") == false and not ui.profile["app"].has("horizon_line"))
	check("and off on the HUD", main.hud.horizon_parts["line"] == false)
	main.map.set_setting("control_settings", "horizon_mesh", JSON.stringify(own_mesh))
	ui.attach(main.map, "another_map")
	check("another map: the line on, as everywhere else", ui.app("horizon_line") == true and main.hud.horizon_parts["line"] == true)
	check("and the mesh its own", setting(ui, "control_settings", "horizon_mesh") == own_mesh)
	ui.attach(main.map, name)
	check("this map again: the line off, the mesh as changed", ui.app("horizon_line") == false and main.hud.horizon_parts["line"] == false
		and setting(ui, "control_settings", "horizon_mesh") == (not own_mesh))
	# What was kept for every map before the HUD's were by map is still what every map starts from
	ui.profile["settings"]["drone_hud"] = {"ring": false}
	ui.attach(main.map, name)
	check("a HUD display kept for every map before: still where every map starts", setting(ui, "drone_hud", "ring") == false)
	ui.change("drone_hud", "ring", true)
	check("changed here: for this map", ui.profile["maps"].get(name, {}).get("drone_hud", {}).get("ring") == true and ui.profile["settings"]["drone_hud"]["ring"] == false)
	ui.map_defaults(page_named(ui, "HUD"))
	check("the HUD's Map Defaults: the ring as it was for every map, the line on, the mesh the map's own, all forgotten",
		setting(ui, "drone_hud", "ring") == false and ui.app("horizon_line") == true and main.hud.horizon_parts["line"] == true
		and setting(ui, "control_settings", "horizon_mesh") == own_mesh
		and not ui.profile["maps"].get(name, {}).has("app") and not ui.profile["maps"].get(name, {}).has("drone_hud"))
	ui.profile["settings"].erase("drone_hud")
	# Readouts off hides the Engine Stats too (the top left's lines), and its switch is greyed; on again, they're back
	check("the Engine Stats shown", main.readout.visible and main.text_shown)
	ui.change("app", "readouts", false)
	check("Readouts off: the Engine Stats hidden too, their switch greyed", not main.readout.visible and not main.text_shown
		and row_of(ui, "app", "text").modulate.a < 1.0)
	ui.change("app", "readouts", true)
	check("Readouts on again: back", main.readout.visible and row_of(ui, "app", "text").modulate.a == 1.0)
	ui.change("app", "text", false)
	check("the Engine Stats off by their own switch, the readouts on", not main.readout.visible and main.hud.readouts_shown)
	ui.map_defaults(page_named(ui, "HUD"))
	check("Map Defaults: shown again", main.readout.visible)

	# Flown again: the map's own changed back behind the panel's back, then attached as a map is
	main.map.set_setting("control_settings", "loop_factor", JSON.stringify(own_factor))
	ui.attach(main.map, name)
	check("the map's saved setting comes back when it's flown again",
		setting(ui, "control_settings", "loop_factor") == 16.0)
	ui.attach(main.map, "another_map")
	check("another map's settings don't carry it", ui.profile["maps"].get("another_map", {}).is_empty())
	ui.attach(main.map, name)

	# Greyed all the way up: an axis under Split Axes under Auto Scale
	ui.change("control_settings", "auto_scale_split_axes", true)
	ui.change("control_settings", "auto_scale", false)
	check("an axis greyed while Auto Scale is off", row_of(ui, "control_settings", "auto_scale_x").modulate.a < 1.0)
	ui.change("control_settings", "auto_scale", true)
	check("and shown once it's on", row_of(ui, "control_settings", "auto_scale_x").modulate.a == 1.0)
	check("Gravity's To Surface greyed with no gravity (a switch in another group)",
		setting(ui, "drone_physics", "gravity") != 0.0 or row_of(ui, "control_settings", "gravity_mesh").modulate.a < 1.0)

	# Map Defaults on the Scaling tab: its settings back to the map's own, and forgotten; the Flight tab's kept
	ui.change("control_settings", "auto_brake", true)
	ui.map_defaults(page_named(ui, "Scaling"))
	check("Map Defaults puts the loop factor back to the map's own (%s)" % own_factor,
		setting(ui, "control_settings", "loop_factor") == own_factor)
	check("and forgets it", not ui.profile["maps"].get(name, {}).get("control_settings", {}).has("loop_factor"))
	check("another tab's change for the map kept",
		ui.profile["maps"].get(name, {}).get("control_settings", {}).get("auto_brake") == true)
	check("your own settings untouched", ui.profile["settings"].get("control_settings", {}).get("flight_mode") == "ANGLE")
	ui.map_defaults(page_named(ui, "Flight"))
	check("nothing left saved for the map", not ui.profile["maps"].has(name))

	# A number with the log slider: its exact value as text, the slider in powers of ten
	ui.change("control_settings", "min_scale", 0.001)
	check("Min Scale set to 0.001", is_equal_approx(setting(ui, "control_settings", "min_scale"), 0.001))
	ui.map_defaults(page_named(ui, "Scaling"))

	# The Maps tab: a card flies its map; Back to Start flies the one flown again from its start
	var other := "res://maps/plane_2x2_strapwork.json"
	ui.map_cards[other].emit_signal("pressed")
	await get_tree().create_timer(0.3).timeout
	check("a map's card flies it", main.map_path == other and ui.map_name == "plane_2x2_strapwork")
	# Bounded: off on every map whatever it was exported with, but on the two the layout names (own_on)
	check("a map exported with Bounded on starts with it off", exported(main.map, "bounded") == true
		and setting(ui, "control_settings", "bounded") == false)
	ui.change("control_settings", "bounded", true)
	main.load_map(other)
	await get_tree().create_timer(0.3).timeout
	check("turned on there: on when it's flown again", setting(ui, "control_settings", "bounded") == true)
	ui.map_defaults(page_named(ui, "Flight"))
	check("Map Defaults: off again, and forgotten", setting(ui, "control_settings", "bounded") == false
		and not ui.profile["maps"].has(ui.map_name))
	# The horizon: off on every map, whatever it was exported with and whatever was kept for every map before the HUD's
	# displays were by map; a click on the map, whose settings for being selected have it on, leaves it as it is
	check("a map exported with the horizon on starts with it off", exported(main.map, "horizon") == true
		and setting(ui, "control_settings", "horizon") == false)
	check("let go, then clicked: still off", clicked(main.map, false) == [false, false] and clicked(main.map, true) == [true, false])
	ui.profile["settings"]["control_settings"] = {"horizon": true}
	main.load_map(other)
	await get_tree().create_timer(0.3).timeout
	check("on for every map in an old profile: off all the same", setting(ui, "control_settings", "horizon") == false)
	ui.change("control_settings", "horizon", true)
	check("turned on here: kept for this map", ui.profile["maps"].get(ui.map_name, {}).get("control_settings", {}).get("horizon") == true)
	main.load_map(other)
	await get_tree().create_timer(0.3).timeout
	check("on when it's flown again", setting(ui, "control_settings", "horizon") == true)
	check("let go, then clicked: still on", clicked(main.map, false) == [false, true] and clicked(main.map, true) == [true, true])
	ui.map_defaults(page_named(ui, "HUD"))
	check("Map Defaults: off again, and forgotten", setting(ui, "control_settings", "horizon") == false
		and not ui.profile["maps"].has(ui.map_name))
	ui.profile["settings"].erase("control_settings")
	# The crosshairs and the velocity marker: on on every map, the same way (the crosshairs off in the map's file and by
	# the add-on's own default)
	check("a map exported with the crosshairs off starts with them on, and the velocity marker",
		exported(main.map, "crosshairs", "drone_hud") == false and aims(main.map) == [true, true])
	clicked(main.map, false)
	check("let go, then clicked: still on", aims(main.map) == [true, true] and clicked(main.map, true)[0] and aims(main.map) == [true, true])
	ui.profile["settings"].merge({"drone_hud": {"crosshairs": false}, "control_settings": {"velocity": false}})
	main.load_map(other)
	await get_tree().create_timer(0.3).timeout
	check("off for every map in an old profile: on all the same", aims(main.map) == [true, true])
	ui.change("drone_hud", "crosshairs", false)
	ui.change("control_settings", "velocity", false)
	main.load_map(other)
	await get_tree().create_timer(0.3).timeout
	check("turned off here: off when it's flown again", aims(main.map) == [false, false])
	ui.map_defaults(page_named(ui, "HUD"))
	check("Map Defaults: on again, and forgotten", aims(main.map) == [true, true] and not ui.profile["maps"].has(ui.map_name))
	ui.profile["settings"].erase("drone_hud")
	ui.profile["settings"].erase("control_settings")
	var zoom := "user://zoom.json"
	DirAccess.copy_absolute(other, zoom)
	main.load_map(zoom)
	await get_tree().create_timer(0.3).timeout
	check("on the map zoom it's on, as exported", ui.map_name == "zoom" and setting(ui, "control_settings", "bounded") == true)
	ui.change("control_settings", "bounded", false)
	ui.map_defaults(page_named(ui, "Flight"))
	check("and Map Defaults there: on again", setting(ui, "control_settings", "bounded") == true)
	DirAccess.remove_absolute(zoom)
	main.load_map(other)
	await get_tree().create_timer(0.3).timeout
	# (a sphere's and a fractal's cards showed "sphere cube.sphere" and "sierpinski.fractal" until 18 December 2026)
	var plain := true
	for path in ["res://maps/sphere_cube.sphere.json", "res://maps/sierpinski.fractal.json", "res://maps/zoom.scene.json", "res://maps/google_earth.earth.json", "res://maps/mandelbrot.mandelbrot.json"]:
		plain = plain and not "." in ui.name_of(path)
	check("a map's name is its file's without its kind", plain and ui.name_of("res://maps/sphere_cube.sphere.json") == "sphere_cube")
	# A map renamed: its file as it was exported, its settings and its picture kept under the old name taken over
	check("a renamed map goes by its new name", ui.name_of("res://maps/gem_galaxy.fractal.json") == "cantor_cubes"
		and ui.name_of("res://maps/cantor_cubes.fractal.json") == "cantor_cubes")
	ui.profile["maps"]["gem_galaxy"] = {"control_settings": {"loop_factor": 9.0}}
	var old_picture: String = ui.thumbnail_path("gem_galaxy")
	DirAccess.make_dir_recursive_absolute(ui.thumbnails_dir())
	Image.create(4, 4, false, Image.FORMAT_RGB8).save_png(old_picture)
	ui.adopt_old_names()
	check("its settings come with it", not ui.profile["maps"].has("gem_galaxy")
		and ui.profile["maps"].get("cantor_cubes", {}).get("control_settings", {}).get("loop_factor") == 9.0)
	check("and its picture", FileAccess.file_exists(ui.thumbnail_path("cantor_cubes"))
		and not FileAccess.file_exists(old_picture))
	ui.profile["maps"].erase("cantor_cubes")
	DirAccess.remove_absolute(ui.thumbnail_path("cantor_cubes"))
	check("its card lit, the last one's not", ui.map_cards[other].button_pressed
		and not ui.map_cards["res://maps/%s.json" % name].button_pressed)
	var flown = main.map
	ui.map_chosen.emit(ui.map_path)
	await get_tree().create_timer(0.3).timeout
	check("Back to Start loads the map again", main.map != flown and main.map_path == other)

	# Where each tab's settings are saved, as the map flown has them: the View tab's are yours for every map, but on a
	# map with a section of its own (the Mandelbrot's: kept for the map), which is told apart
	check("the View tab on a surface map: saved for every map, no Map Defaults",
		note_text(ui, "View") == "Saved for every map" and not note_back_shown(ui, "View"))
	check("the Scaling tab: saved for this map",
		note_text(ui, "Scaling") == "Saved for this map" and note_back_shown(ui, "Scaling"))
	var mandelbrot := "res://maps/mandelbrot.mandelbrot.json"
	if FileAccess.file_exists(mandelbrot):
		main.load_map(mandelbrot)
		await get_tree().create_timer(0.5).timeout
		check("the View tab on the Mandelbrot: its own section for this map (%s)" % note_text(ui, "View"),
			note_text(ui, "View") == "Mandelbrot saved for this map, the rest for every map" and note_back_shown(ui, "View"))
		main.load_map(other)
		await get_tree().create_timer(0.3).timeout
		check("and back on a surface map: for every map again", note_text(ui, "View") == "Saved for every map")
	else:
		check("the Mandelbrot map is there to fly (%s)" % mandelbrot, false)

	# Nothing of this test left in its profile
	ui.profile = {"settings": {}, "maps": {}, "devices": {}, "app": {}}
	ui.write_profile()
	OS.remove_logger(errors)
	print("UI MAPS %s" % ("PASS" if failures == 0 and errors.found == 0 else "FAIL (%d wrong, %d errors)" % [failures, errors.found]))
	get_tree().quit()
