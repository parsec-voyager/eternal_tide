extends Node
## A free move longer than the drone's height goes through the surface (main.gd --map=<a surface map>
## [--maps=<more of godot/maps, comma-separated>] --test=res://tests/free_through.gd, headless too): the camera flown with
## no pace held (Ease Fast Dives off) down DOWN levels, where the surface is all but flat to it, and the map let go, then
## moved MOVE of its height straight down in one step, as a frame of a second does it. It must end under the surface by the rest of the way, some share of its height (LEAST to MOST),
## no more than LEVELS levels deeper, and the floor's builds all come in within SETTLED seconds. (Until 25 December 2026
## it ended on the surface itself, its height only rounding: the world looped 35 to 50 levels deeper in that frame, and on
## a flat map without end. Moved so again and again, the floor's coarse levels came as meshes of infinite size.)
## FREE THROUGH PASS, or FAIL and why.

const Args := preload("res://args.gd")

const DOWN := 10
const MOVE := 1.3
const LEAST := 0.1
const MOST := 0.5
const LEVELS := 6
const SETTLED := 20.0

var main: Node
var problems := PackedStringArray()


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func depth() -> int:
	return int(String(main.map.stats()).split(" ")[1])


## The drone's height in its own lengths: the world's units change as it loops, this doesn't
func height() -> float:
	return main.map.height() / main.map.drone_scale()


## Whether every build is in, within SETTLED seconds
func settled() -> bool:
	var began := Time.get_ticks_msec()
	# (two ticks: the first asks for what's needed here)
	for i in range(2):
		await get_tree().process_frame
	while not main.map.settled():
		if Time.get_ticks_msec() - began > 1000.0 * SETTLED:
			return false
		await get_tree().process_frame
	return true


func through(name_of: String) -> void:
	while main.load_hold >= 0.0 or main.map.loading():
		await get_tree().process_frame
	# (one that isn't there: the map before it is flown on, and what it does says nothing of this one)
	if main.map.problem() != "":
		problems.append("%s: %s" % [name_of, main.map.problem()])
		return
	main.ui.change("control_settings", "auto_deselect", true)
	main.ui.change("control_settings", "select_nearest", false)
	for i in range(400):
		if depth() >= DOWN:
			break
		main.map.fly(-main.map.up() * 0.2 * main.map.height(), 1.0 / 60.0)
		await get_tree().process_frame
	await settled()
	main.map.click_released()
	var before := height()
	var above := depth()
	var side: bool = main.map.under()
	main.map.fly(-main.map.up() * MOVE * main.map.height(), 1.0 / 60.0)
	var done := await settled()
	var share := height() / before
	print("FREE THROUGH %s: moved %s of its height down, then %s of it off, %s, %d levels deeper%s" % [
		name_of, MOVE, String.num_scientific(snappedf(share, 0.001) if share > 0.001 else share), "on the other side" if main.map.under() != side else "on the SAME side", depth() - above,
		"" if done else ", its builds still out after %.0f s" % SETTLED])
	if main.map.under() == side or share < LEAST or share > MOST or depth() - above > LEVELS or not done:
		problems.append(name_of)


func run() -> void:
	main.camera.set_process(false)
	main.gamepad.set_process(false)
	await through("the map")
	for argument in Args.user():
		if argument.begins_with("--maps="):
			for name_of in argument.trim_prefix("--maps=").split(","):
				main.load_map("res://maps/%s.json" % name_of)
				await get_tree().process_frame
				await through(name_of)
	print("FREE THROUGH %s" % ("PASS" if problems.is_empty() else "FAIL: " + ", ".join(problems)))
	get_tree().quit()
