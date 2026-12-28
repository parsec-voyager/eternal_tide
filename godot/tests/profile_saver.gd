extends Node
## A second copy of the game that saves to your settings' file again and again, as fast as it can, while profile_two.gd
## does in the first (which starts it): each time one setting more, `theirs_<n>`, till the first's last is there, and
## then how many they were (`theirs`).

const LONGEST := 20.0


func _ready() -> void:
	run.call_deferred()


func run() -> void:
	var ui = get_parent().ui
	while get_parent().map == null or ui.map == null or ui.waiting:
		await get_tree().process_frame
	var count := 0
	var began := Time.get_ticks_msec()
	while Time.get_ticks_msec() - began < 1000.0 * LONGEST:
		ui.profile["app"]["theirs_%d" % count] = count
		ui.write_profile()
		count += 1
		var there = ui.read_whole(ui.profile_path)
		if there != null and there["app"].has("ours"):
			break
	ui.profile["app"]["theirs"] = count
	ui.write_profile()
	get_tree().quit()
