extends Node
## Fast dives and fast climbs back to a map's top, again and again (main.gd --map=<a surface map>
## --test=res://tests/xr_yoyo.gd --flight-log --profile=<a test's own> [--rounds=<n>, default 3] [--down=<levels,
## default 16>] [--rate=<share of the height a frame, default 0.08>]; in a window, or in the headset via
## tools/quest_test.sh): the user's way of flying a map, which the dive tests never flew (10 December 2026: on the
## smooth Darb torus each climb back to the top cost four seconds at 27 to 54 frames a second, frames of 150 ms: the
## frames' lead and the drone's own point below found in the frame on parts of the chart not asked about before).
## The drone goes down DOWN levels from where the map starts at RATE of its height a frame, glides a second along the
## surface, climbs back to where it started at the same rate, glides a second there, ROUNDS times. Each frame's time
## is kept: prints the longest, how many passed LONG ms and in which part of the flight, each part's frames (their
## mean, 99th centile and longest, and how many passed SLOW ms), and YOYO PASS if none passed LONG after the first
## round (the first builds everything for the first time) else FAIL; the run's flight log (--flight-log) has each
## second.
##
## Down and back up are counted in the map's loops from where it started. Till 22 December 2026 the depth was the
## map's own count and the climb ended at the starting height: a map that starts deep (the Penrose plane, 694 down)
## was "down" before it dived, and a dive past its first loop was "back up" at once, its height being a loop's own
## again, so the flight passed without diving or without climbing.

const Args := preload("res://args.gd")
const LONG := 60.0
const SLOW := 20.0

var main: Node
var rounds := 3
var down := 16
var rate := 0.08
var long_frames: Array = []
var longest := 0.0
var part := "start"
var counting := false
var times := {}
var parts: Array = []


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--rounds="):
			rounds = int(argument.trim_prefix("--rounds="))
		elif argument.begins_with("--down="):
			down = int(argument.trim_prefix("--down="))
		elif argument.begins_with("--rate="):
			rate = float(argument.trim_prefix("--rate="))
	run.call_deferred()


func _process(delta: float) -> void:
	if not counting:
		return
	longest = maxf(longest, 1000.0 * delta)
	if not times.has(part):
		times[part] = []
		parts.append(part)
	times[part].append(1000.0 * delta)
	if 1000.0 * delta > LONG:
		long_frames.append("%s %.0f ms" % [part, 1000.0 * delta])


func depth() -> int:
	return int(String(main.map.stats()).split(" ")[1])


func glide(frames: int) -> void:
	var map = main.map
	for i in range(frames):
		var up: Vector3 = map.up()
		var ahead: Vector3 = up.cross(Vector3.RIGHT if absf(up.x) < 0.9 else Vector3.UP).normalized()
		map.fly(ahead * 0.03 * map.height(), 1.0 / 60.0)
		await get_tree().process_frame


func run() -> void:
	main.camera.set_process(false)
	main.gamepad.set_process(false)
	var map = main.map
	for i in range(120):
		map.fly(Vector3.ZERO, 1.0 / 60.0)
		await get_tree().process_frame
	var top: float = map.height()
	var start := depth()
	var after_first := 0
	# (the rounds that gave up on their dive or their climb: one that never got down passed in silence, the depth
	# aimed at printed as the one reached, till the review of 18 December 2026)
	var short_rounds := 0
	for r in range(rounds):
		counting = true
		part = "round %d down" % (r + 1)
		var frames := 0
		while depth() - start < down and frames < 2000:
			map.fly(-map.up() * rate * map.height(), 1.0 / 60.0)
			await get_tree().process_frame
			frames += 1
		var reached := depth() - start
		part = "round %d low" % (r + 1)
		await glide(72)
		part = "round %d up" % (r + 1)
		frames = 0
		while (depth() > start or map.height() < top) and frames < 2000:
			map.fly(map.up() * rate * map.height(), 1.0 / 60.0)
			await get_tree().process_frame
			frames += 1
		var back: bool = depth() <= start and map.height() >= top
		part = "round %d top" % (r + 1)
		await glide(72)
		if reached < down or not back:
			short_rounds += 1
		print("YOYO round %d: down to n %d of %d and %s, the longest frame so far %.0f ms, %d over %.0f ms" % [r + 1, reached, down, "back" if back else "NOT back up in 2000 frames", longest, long_frames.size(), LONG])
		if r == 0:
			after_first = long_frames.size()
	counting = false
	var later: Array = long_frames.slice(after_first)
	print("YOYO frames over %.0f ms: %s" % [LONG, long_frames])
	for name in parts:
		var list: Array = times[name]
		var ordered := list.duplicate()
		ordered.sort()
		var sum := 0.0
		var slow := 0
		for time in list:
			sum += time
			if time > SLOW:
				slow += 1
		var centile: float = ordered[int(0.99 * (list.size() - 1))]
		var told := [name, list.size(), sum / list.size(), centile, ordered[-1], slow, SLOW]
		print("YOYO part %s: %d frames, mean %.2f ms, 99th centile %.1f, longest %.1f, %d over %.0f ms" % told)
	print("YOYO %s: %d long frames after the first round, the longest of the flight %.0f ms%s" % ["PASS" if later.is_empty() and short_rounds == 0 else "FAIL", later.size(), longest, "" if short_rounds == 0 else "; %d of %d rounds never got down or back" % [short_rounds, rounds]])
	# (surfaces the renderer waited on the GPU to take, a frame each: none, with its staging grown, mesh_data.rs's
	# STAGING)
	if main.map.has_method("tick_cost"):
		print("YOYO uploads waited for: %d" % main.map.tick_cost().get("upload_waits", 0))
	print("XR YOYO DONE")
	if Args.user().has("--quit-after") or main.xr == null:
		get_tree().quit()
