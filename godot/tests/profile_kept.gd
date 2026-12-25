extends SceneTree
## Your settings' file (user://profile.json) is written by a change of yours and by nothing else (godot --headless
## --path godot --script res://tests/profile_kept.gd): the game started in a home of its own (never yours), whose
## settings are from before a map was renamed, for some seconds each: by a test with a profile of its own, which keeps
## its change there; by a test without one; and plain, as a pilot does (and as tools/quest_test.sh does after each test
## in the headset: on 24 December 2026 that alone wrote the renaming into the user's file, seconds after a test). The
## file is the same to the byte after each. Then with a change made, which is saved with the map under its name now.
## Prints a PROFILE KEPT line a check, and PROFILE KEPT PASS or FAIL.

const OWN := "test_profile_kept.json"
## The maps to start on, the first that's there
const MAPS := ["plane_2x2_strapwork.json", "torus_strapwork.json", "plane_penrose_frames.json"]
## A start's frames, each taken for a 60th of a second: past all that a start does by itself (main.gd's LAST_AFTER, 5 s)
const FRAMES := 480

var failed := 0
var folder := ""


func check(passed: bool, text: String) -> void:
	failed += 0 if passed else 1
	print("PROFILE KEPT %s: %s" % ["ok" if passed else "NOT", text])


## The game started, and waited for till it has quit: whether it did as asked
func start(arguments: Array) -> bool:
	var all := ["--headless", "--audio-driver", "Dummy", "--fixed-fps", "60", "--quit-after", str(FRAMES),
		"--path", ProjectSettings.globalize_path("res://"), "--"]
	return OS.execute(OS.get_executable_path(), all + arguments) == 0


func kept(name: String) -> String:
	return FileAccess.get_file_as_string(folder.path_join(name))


func _init() -> void:
	run()
	print("PROFILE KEPT %s" % ("PASS" if failed == 0 else "FAIL (%d)" % failed))
	quit(0 if failed == 0 else 1)


## A home of its own put in place of yours, and taken away again
func run() -> void:
	# (your home, which Godot finds its folder by, has another name on Windows)
	var variable := "APPDATA" if OS.get_name() == "Windows" else "HOME"
	var home := OS.get_environment(variable).replace("\\", "/")
	var here := OS.get_user_data_dir()
	var other := OS.get_cache_dir().path_join("eternal_tide_profile_kept_%d" % OS.get_process_id())
	folder = other + here.trim_prefix(home)
	var map := ""
	for name in MAPS:
		if map == "" and FileAccess.file_exists("res://maps/" + name):
			map = "res://maps/" + name
	if home == "" or not here.begins_with(home + "/") or map == "":
		check(false, "a home to put another in place of, and one of its maps")
		return
	DirAccess.make_dir_recursive_absolute(folder)
	OS.set_environment(variable, other)
	tries(map)
	OS.set_environment(variable, home)
	clear(other)


## What's tried in that home, on that map (profile_whole.gd tries others)
func tries(map: String) -> void:
	var yours := JSON.stringify({"app": {"fly_with": "keyboard", "last_map": map}, "devices": {},
		"maps": {"gem_galaxy": {"control_settings": {"loop_factor": 9.0}}}, "settings": {}})
	var file := FileAccess.open(folder.path_join("profile.json"), FileAccess.WRITE)
	file.store_string(yours)
	file.close()
	var change := "--set=app.outlines=true"
	var test := ["--map=" + map, "--test=res://tests/quit.gd", "--after=3", change]
	check(start(test + ["--profile=user://" + OWN]) and kept("profile.json") == yours, "a test with a profile of its own leaves yours")
	check(kept(OWN).contains("outlines"), "and keeps its change in its own")
	check(start(test) and kept("profile.json") == yours, "a test without one leaves it too")
	check(start([]) and kept("profile.json") == yours, "a start of the game does, though a map of yours has another name now")
	var changed: bool = start([change])
	var after = JSON.parse_string(kept("profile.json"))
	check(changed and after is Dictionary and after["app"].get("outlines") == true, "a change of yours is kept")
	check(after is Dictionary and not after["maps"].has("gem_galaxy")
		and after["maps"].get("cantor_cubes", {}).get("control_settings", {}).get("loop_factor") == 9.0,
		"and that map's settings with it, under its name now")


func clear(path: String) -> void:
	var inside := DirAccess.open(path)
	inside.include_hidden = true
	for name in inside.get_files():
		inside.remove(name)
	for name in inside.get_directories():
		clear(path.path_join(name))
	DirAccess.remove_absolute(path)
