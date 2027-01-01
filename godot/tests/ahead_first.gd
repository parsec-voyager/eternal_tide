extends Node
## Auto Scale's Ahead First on a map full of things to fly past (main.gd --map=res://maps/sierpinski.fractal.json
## --test=res://tests/ahead_first.gd --profile=<a test's own>, --headless too; --seconds=, --thrust=, --turns=): the same
## flight, straight on from where the map starts, with the switch off and on, and on with the slider at STEADIER, each
## with the switch as the panel sets it. --turns=<n> flies it so many ways more, each turned about the drone. Switched on,
## the drone's size is halved and doubled less than LESS of the times as often as without it, and changes less in all, the
## less the more the slider says; no flight logs an error or comes to a size that's no number. It prints what the
## flight's steps cost. Prints AHEAD FIRST PASS or FAIL.

const Args := preload("res://args.gd")
const DT := 1.0 / 72.0
const STEADIER := 40.0
const LESS := 0.75

var main: Node
var seconds := 8.0
var thrust := 30.0
var turns := 1
var errors := Errors.new()


class Errors extends Logger:
	var lock := Mutex.new()
	var found := PackedStringArray()

	func _log_error(function: String, file: String, line: int, code: String, rationale: String, _editor_notify: bool,
			error_type: int, _script_backtraces: Array) -> void:
		if error_type == Logger.ERROR_TYPE_WARNING:
			return
		lock.lock()
		found.append("%s %s:%d %s %s" % [function, file, line, code, rationale])
		lock.unlock()


func _ready() -> void:
	main = get_parent()
	OS.add_logger(errors)
	for argument in Args.user():
		if argument.begins_with("--seconds="):
			seconds = float(argument.trim_prefix("--seconds="))
		elif argument.begins_with("--thrust="):
			thrust = float(argument.trim_prefix("--thrust="))
		elif argument.begins_with("--turns="):
			turns = int(argument.trim_prefix("--turns="))
	run.call_deferred()


## The same flight with the switch off or on: how often the size was halved or doubled before it went the other way, how
## much it changed in all (doublings), the drone's height in its own meters in the middle of its frames, and a step's cost
func flown(turn: int, on: bool, smoothing: float) -> Dictionary:
	main.load_map(main.map_path)
	main.camera.set_process(false)
	var map = main.map
	for k in 3:
		await get_tree().process_frame
	main.ui.change("control_settings", "auto_scale", true)
	main.ui.change("control_settings", "auto_scale_ahead_first", on)
	main.ui.change("control_settings", "auto_scale_side_smoothing", smoothing)
	# (the brake's air is thin enough to fly through at the thrust; each of the flights the same but for the switch)
	for k in int(turn / DT / 4.0):
		map.fly_controls(PackedFloat64Array(), {"yaw": 0.6}, DT)
	var low := INF
	var high := -INF
	var way := 0
	var out := {"swings": 0, "doublings": 0.0, "heights": [], "cost": 0.0, "good": true}
	var last := NAN
	for frame in int(seconds / DT):
		var began := Time.get_ticks_usec()
		map.fly_controls(PackedFloat64Array(), {"thrust": thrust}, DT)
		out["cost"] += (Time.get_ticks_usec() - began) / 1000.0
		if frame % 4 == 0:
			await get_tree().process_frame
		# (decades smaller, in doublings)
		var size: float = -map.zoom() * log(10.0) / log(2.0)
		out["good"] = out["good"] and is_finite(size) and is_finite(map.height())
		out["heights"].append(map.height() / map.drone_scale())
		out["doublings"] += 0.0 if is_nan(last) else absf(size - last)
		last = size
		low = minf(low, size)
		high = maxf(high, size)
		if way <= 0 and size >= low + 1.0:
			out["swings"] += 1 if way < 0 else 0
			way = 1
			high = size
		elif way >= 0 and size <= high - 1.0:
			out["swings"] += 1 if way > 0 else 0
			way = -1
			low = size
	out["cost"] /= seconds / DT
	return out


func run() -> void:
	while main.map == null or main.load_hold >= 0.0 or main.map.height() <= 0.0:
		await get_tree().process_frame
	main.gamepad.set_process(false)
	var sums := []
	var good := true
	for how in [[false, 12.0], [true, 12.0], [true, STEADIER]]:
		var sum := {"swings": 0, "doublings": 0.0, "cost": 0.0}
		var heights := []
		for turn in turns + 1:
			var one: Dictionary = await flown(turn, how[0], how[1])
			good = good and one["good"]
			for key in sum:
				sum[key] += one[key]
			heights.append_array(one["heights"])
		heights.sort()
		sums.append(sum)
		print("AHEAD FIRST %s: %d swings of two times or more, %.1f doublings in all in %.0f s; %.1f m off in the middle, %.2f at the nearest; %.3f ms a frame" % [
			"at %d" % how[1] if how[0] else "off", sum["swings"], sum["doublings"], seconds * (turns + 1), heights[heights.size() / 2],
			heights[0], sum["cost"] / (turns + 1)])
	for error in errors.found:
		print("AHEAD FIRST error: %s" % error)
	var less: bool = sums[1]["swings"] <= LESS * sums[0]["swings"] and sums[2]["doublings"] < sums[1]["doublings"]
	less = less and sums[1]["doublings"] < sums[0]["doublings"] and sums[0]["swings"] >= 4
	var passed := good and less and errors.found.is_empty()
	print("AHEAD FIRST %s" % ("PASS" if passed else "FAIL"))
	get_tree().quit(0 if passed else 1)
