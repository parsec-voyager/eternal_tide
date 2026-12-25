extends "res://tests/profile_kept.gd"
## Your settings outlast a save that doesn't get to its end (godot --headless --path godot --script
## res://tests/profile_whole.gd): the game started in a home of its own (never yours), as profile_kept.gd does, a change
## made there, and its save cut short by the system: with no room for the file (a full disk), and the game killed in the
## middle of it. The file is the same to the byte after each, the next change is saved with all the others, and nothing's
## left lying about. (Till 25 December 2026 the file was emptied and then written: what was left was cut, the next start
## read it as no settings at all, and its first change wrote that over it.) Then what a start reads where the file was
## cut, or is gone: the save under way, the session's before; and a file you removed yourself stays so.
## Prints a PROFILE KEPT line a check, and PROFILE KEPT PASS or FAIL.

const CHANGE := "--set=app.outlines=true"
## A file the system lets the game write, in the 512 or 1024 bytes a shell counts in: well under the settings below
const ROOM := 64


## The game started with a change to make, by a shell that lets it write no file past ROOM: killed is whether it's
## stopped there, in the middle of the write, or told that there's no room. What it answers with (0: it quit by itself),
## and what it said
func start_cut(killed: bool) -> Array:
	# (a file of its own: Godot starts a program by another shell, which would take the "$@" for its own)
	write("cut.sh", "ulimit -f %d\n%s\"$@\"\nexit $?\n" % [ROOM, "" if killed else "trap '' XFSZ\n"])
	var said := []
	var code := OS.execute("sh", [folder.path_join("cut.sh"), OS.get_executable_path(), "--headless", "--audio-driver",
		"Dummy", "--fixed-fps", "60", "--quit-after", str(FRAMES), "--path", ProjectSettings.globalize_path("res://"),
		"--", CHANGE], said)
	return [code, "".join(said)]


func write(name: String, text: String) -> void:
	var file := FileAccess.open(folder.path_join(name), FileAccess.WRITE)
	file.store_string(text)
	file.close()


## Whether the settings kept have the maps' and the radio's of the start, and (changed) the change made since
func all_there(changed: bool) -> bool:
	var saved = JSON.parse_string(kept("profile.json"))
	return saved is Dictionary and saved["maps"].size() >= 400 and saved["devices"].has("A radio") \
		and saved["app"].get("outlines", false) == changed


func beside() -> Array:
	return Array(DirAccess.get_files_at(folder)).filter(func(name: String) -> bool: return name.begins_with("profile.json."))


func tries(map: String) -> void:
	var maps := {}
	for i in 400:
		maps["a_map_of_yours_%d" % i] = {"control_settings": {"loop_factor": 9.0, "zoom_speed": 1.0 + i, "a line to fill the file": "x".repeat(200)}}
	var yours := JSON.stringify({"app": {"fly_with": "keyboard", "last_map": map}, "devices": {"A radio": {"axes": [3, 1, 0, 2]}},
		"maps": maps, "settings": {}})
	write("profile.json", yours)
	# (Windows has no such shell: there the start's own checks below are all)
	if OS.get_name() != "Windows":
		var full := start_cut(false)
		check(full[0] == 0 and full[1].contains("settings not saved"), "with no room on the disk the game goes on, and says so")
		check(kept("profile.json") == yours and beside().is_empty(), "and your settings are as they were")
		var stopped := start_cut(true)
		check(stopped[0] != 0 and stopped[1].contains("taken"), "stopped by the system in the middle of a save")
		check(kept("profile.json") == yours, "they're as they were too")
	check(start([CHANGE]) and all_there(true), "the next change is kept, with all of them")
	check(kept("profile.json.last") == yours and beside() == ["profile.json.last"], "and the file it began with, beside it")
	var changed := kept("profile.json")
	var back := "--set=app.outlines=false"
	write("profile.json", changed.left(changed.length() / 2))
	check(start([back]) and all_there(false) and kept("profile.json.last") == yours, "a cut file: as they were a session before")
	write("profile.json", "")
	check(start([CHANGE]) and all_there(true), "an empty one too")
	DirAccess.rename_absolute(folder.path_join("profile.json"), folder.path_join("profile.json.part"))
	check(start([back]) and all_there(false), "one written whole and not yet put in place: read as it is")
	DirAccess.remove_absolute(folder.path_join("profile.json"))
	var anew = JSON.parse_string(kept("profile.json")) if start([CHANGE]) else null
	check(anew is Dictionary and anew["devices"].is_empty(), "one you removed yourself: they begin anew")
