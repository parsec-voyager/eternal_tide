extends "res://tests/profile_kept.gd"
## A settings' file with values of another kind than the settings are (godot --headless --path godot --script
## res://tests/profile_kinds.gd): edited by hand, or written by a later version. The game started in a home of its own
## (never yours), as profile_kept.gd does, with every setting there is as text, as a number, as a list and so on, and
## with whole groups that are none: it flies each time with no script error, and the file's lines are left as they are
## but for the one changed. And of a file with one such value all the others count. (Till 25 December 2026 a switch that
## was null, or a map's group that was a number, stopped the game at its start: a gray window.)
## Prints a PROFILE KEPT line a check, and PROFILE KEPT PASS or FAIL.

const CHANGE := "--set=app.outlines=true"


## The game started plain with that as your settings' file: whether it got to flying (it saves the map flown for the next
## start), with no error of its scripts and the rest of the file as it was
func flies(settings: Dictionary, what: String) -> void:
	var file := FileAccess.open(folder.path_join("profile.json"), FileAccess.WRITE)
	file.store_string(JSON.stringify(settings))
	file.close()
	var said := []
	var all := ["--headless", "--audio-driver", "Dummy", "--fixed-fps", "60", "--quit-after", str(FRAMES), "--path",
		ProjectSettings.globalize_path("res://"), "--", CHANGE]
	var code := OS.execute(OS.get_executable_path(), all, said, true)
	var errors := PackedStringArray()
	for line in "".join(said).split("\n"):
		if line.contains("SCRIPT ERROR") or line.contains("at: ") and line.contains(".gd:"):
			errors.append(line.strip_edges())
	var after = JSON.parse_string(kept("profile.json"))
	var app: Dictionary = after["app"] if after is Dictionary and after.get("app") is Dictionary else {}
	check(code == 0 and errors.is_empty() and app.get("last_map") is String and app.get("outlines") == true,
		"%s: it flies%s" % [what, "" if errors.is_empty() else " (%s)" % " ".join(errors.slice(0, 4))])
	# (null: JSON's own, the same as none)
	var left := true
	for kind in ["settings", "maps", "devices"]:
		left = left and after is Dictionary and after.get(kind) == settings.get(kind)
	if settings.get("app") is Dictionary:
		for id in settings["app"]:
			left = left and (id in ["last_map", "outlines"] or app.has(id) and app[id] == settings["app"][id])
	check(left, "%s: the file's lines left as they were" % what)


func tries(map: String) -> void:
	var name := map.get_file().get_basename()
	var groups: Dictionary = JSON.parse_string(FileAccess.get_file_as_string("res://settings_schema.json"))["groups"]
	var layout: Dictionary = JSON.parse_string(FileAccess.get_file_as_string("res://ui_layout.json"))
	for value in [null, 5.0, "x", [], {}, true]:
		# Every setting that isn't of this kind, given it
		var wrong := {}
		for group in groups:
			wrong[group] = {}
			for entry in groups[group]:
				if typeof(entry["default"]) != typeof(value) or value is Array:
					wrong[group][entry["id"]] = value
		var app := {}
		for entry in layout["app"] + [{"id": "last_map", "default": ""}, {"id": "lesson_done", "default": false}]:
			if typeof(entry["default"]) != typeof(value):
				app[entry["id"]] = value
		var here := wrong.duplicate(true)
		here["app"] = app.duplicate(true)
		flies({"settings": wrong, "maps": {name: here}, "devices": {"": wrong, "A radio": wrong}, "app": app},
			"every setting as %s" % JSON.stringify(value))
	flies({"settings": 5.0, "maps": "x", "devices": [], "app": null}, "no groups at all")
	flies({"settings": {"control_settings": 5.0, "drone_hud": null}, "maps": {name: "x"}, "devices": {"": [], "A radio": true},
		"app": {}}, "groups that are none")
	flies({"settings": {}, "maps": {name: {"app": 5.0, "control_settings": [1.0]}}, "devices": {"": {"control_axes": "x"}}, "app": {}},
		"a map's that are none")
	# One wrong among many: the others count
	var ui: CanvasLayer = load("res://ui.gd").new()
	ui.schema = ui.load_schema()
	var good := {"settings": {"control_settings": {"loop_factor": 9.0}, "a later version's": {"b": [1.0]}},
		"maps": {name: {"drone_physics": {"max_thrust": 20.0, "a later one": "y"}}}, "devices": {}, "app": {"last_map": map}}
	var mixed := good.duplicate(true)
	mixed["settings"]["control_settings"]["zoom_factor"] = "x"
	mixed["maps"][name]["drone_hud"] = 5.0
	mixed["maps"]["another"] = null
	mixed["app"]["lesson_done"] = "yes"
	var got: Dictionary = ui.fitting(mixed)
	check(got == good, "one wrong among others: those are kept%s" % ("" if got == good else " (%s)" % got))
	ui.free()
