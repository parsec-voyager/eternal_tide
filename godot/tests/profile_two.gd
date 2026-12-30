extends Node
## Two copies of the game open at once (a pilot's and a watcher's) both save to your settings' file, and neither undoes
## what was changed in the other. This one has a few settings changed and saved; a second is started on the same file,
## has another changed, and is closed; then this one changes, resets and saves again. The file has each copy's own
## changes. (Till 25 December 2026 each wrote all its settings as it had found them at its start: the last one saved
## undid the other's.) Then both save at the same moments, hundreds of times each: every change of both is there. (Till 28
## December 2026 one of two such saves was lost now and then, and both said they had saved.)
## Prints a PROFILE TWO line a check, and PROFILE TWO PASS or FAIL.

const SAVES := 300

var main: Node
var failed := 0


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func check(passed: bool, text: String) -> void:
	failed += 0 if passed else 1
	print("PROFILE TWO %s: %s" % ["ok" if passed else "NOT", text])


## The file as it is now, read between two saves of the other copy's, as the game reads it (in the middle of one, on
## Windows, there's none now and then)
func kept() -> Dictionary:
	var _held: Variant = main.ui.hold(main.ui.profile_path)
	var saved: Variant = main.ui.read_whole(main.ui.profile_path)
	return saved if saved != null else {}


## What another copy of the game on the same file is started with, to fly a test and stop after so many frames
func beside(test: String, frames: int) -> Array:
	return ["--headless", "--audio-driver", "Dummy", "--fixed-fps", "60", "--quit-after", str(frames), "--path",
		ProjectSettings.globalize_path("res://"), "--", "--no-link", "--map=" + main.map_path, "--test=res://tests/%s.gd" % test,
		"--profile=" + main.ui.profile_path]


## This copy and another saving at once, each a setting more every time, SAVES of them here: whether all are there
func at_once() -> void:
	var ui = main.ui
	var second := OS.create_process(OS.get_executable_path(), beside("profile_saver", 100000))
	var began := Time.get_ticks_msec()
	while not kept().get("app", {}).has("theirs_0") and Time.get_ticks_msec() - began < 30000:
		await get_tree().process_frame
	check(kept().get("app", {}).has("theirs_0"), "a second copy saves again and again")
	for i in SAVES:
		ui.profile["app"]["ours_%d" % i] = i
		ui.write_profile()
		while ui.dirty:
			ui.write_profile()
	ui.profile["app"]["ours"] = SAVES
	ui.write_profile()
	while OS.is_process_running(second) and Time.get_ticks_msec() - began < 45000:
		await get_tree().process_frame
	var app: Dictionary = kept().get("app", {})
	var theirs := int(app.get("theirs", 0))
	var lost := range(SAVES).filter(func(i: int) -> bool: return not app.has("ours_%d" % i)).size()
	var lost_there := range(theirs).filter(func(i: int) -> bool: return not app.has("theirs_%d" % i)).size()
	check(theirs > 20 and app.has("ours"), "both saved at once, %d times here and %d there" % [SAVES, theirs])
	check(lost == 0 and lost_there == 0, "and nothing was lost (%d of these, %d of the other's)" % [lost, lost_there])


## Another copy of the game with these changes made in it, till it has closed
func other(changes: Array) -> bool:
	var all := beside("quit", 30) + ["--after=100"]
	return OS.execute(OS.get_executable_path(), all + changes.map(func(c: String) -> String: return "--set=" + c)) == 0


func run() -> void:
	while main.map == null or main.ui.map == null or main.ui.waiting:
		await get_tree().process_frame
	var ui = main.ui
	var on: String = ui.map_name
	ui.change("app", "wind", true)
	ui.change("control_settings", "zoom_factor", 1.5)
	ui.change("control_settings", "loop_factor", 9.0)
	ui.write_profile()
	check(kept()["app"].get("wind") == true, "a change here is saved")
	check(other(["app.outlines=true", "app.wind_volume=0.25", "control_settings.max_thrust=20.0"]), "a second copy opened, changed and closed")
	var now := kept()
	check(now["app"].get("wind") == true and now["app"].get("outlines") == true, "it saved its own and left this one's")
	ui.change("app", "drone_volume", 0.5)
	ui.change("app", "wind_volume", 0.75)
	ui.write_profile()
	now = kept()
	check(now["app"].get("drone_volume") == 0.5, "another change here is saved")
	check(now["app"].get("outlines") == true, "and leaves the second copy's")
	check(now["app"].get("wind_volume") == 0.75, "one changed in both is as it was changed last")
	check(now["maps"][on]["control_settings"] == {"loop_factor": 9.0, "max_thrust": 20.0, "zoom_factor": 1.5},
		"the map's settings are both copies' (%s)" % now["maps"][on]["control_settings"])
	# What's taken out here (Map Defaults) is taken out there, and no more
	ui.profile["maps"].erase(on)
	ui.write_profile()
	check(kept()["maps"].get(on, {}) == {"control_settings": {"max_thrust": 20.0}}, "reset here, the second copy's own is left")
	# And what's taken out there isn't put back
	var file := FileAccess.open(ui.profile_path, FileAccess.WRITE)
	file.store_string(JSON.stringify({"app": {"outlines": true}, "settings": {}, "maps": {}, "devices": {}}))
	file.close()
	ui.change("app", "wind", false)
	ui.write_profile()
	now = kept()
	check(now["app"] == {"outlines": true, "wind": false}, "what's gone from the file stays gone (%s)" % now["app"])
	# A file that's cut has nothing to be left: all of this copy's settings are saved
	file = FileAccess.open(ui.profile_path, FileAccess.WRITE)
	file.store_string('{"app": {"outl')
	file.close()
	ui.change("app", "wind", true)
	ui.write_profile()
	now = kept()
	check(now.get("app", {}).get("wind") == true and now["app"].get("drone_volume") == 0.5, "over a cut file, all of this copy's")
	await at_once()
	print("PROFILE TWO %s" % ("PASS" if failed == 0 else "FAIL (%d)" % failed))
	get_tree().quit()
