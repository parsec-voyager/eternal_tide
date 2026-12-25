extends "res://tests/copies_flight.gd"
## A map drawn whole, all dust (the Sierpinski tetrahedron, the Cantor cubes: main.gd --map=<its map>
## --test=res://tests/copies_selected.gd --profile=<a test's own>; it looks at no picture, so without a window too), let
## go of, flown up to without the drone shrinking, and selected again there. The drone is then many times bigger than
## it's far from the nearest speck, and there are others nearer than its own size all round it. At rest nothing may
## change: it stays where it is, as big as it was. Flown on every which way, it keeps its size in shares of its distance,
## as anywhere, and none of it jumps. (Held off the nearest speck it was at the next, auto scale went by how far that one
## was, and it grew by itself: 24 December 2026.) At so many times bigger as BIGGER says, one after the other. Prints
## COPIES PASS or FAIL.

const BIGGER := [3.0, 10.0, 30.0, 100.0]
const REST := 72
const ONWARDS := 720
## How far off a number may be that has to be the same, in shares of it (told down to 1e-4 of the drone's meter, a
## distance of a hundredth of that is within so much)
const SAME := 0.01


func let_go() -> void:
	main.ui.change("control_settings", "select_nearest", false)
	main.ui.change("control_settings", "auto_deselect", true)
	map.click_released()
	await get_tree().process_frame
	main.ui.change("control_settings", "auto_scale", false)


## How many times bigger the drone's meter is than it's far from the nearest thing
func bigger() -> float:
	return map.drone_scale() / map.height()


func run() -> void:
	map = main.map
	if map == null or map.get_class() != "ErCopies":
		check(false, "no copies map loaded from %s" % main.map_path)
		return finish()
	main.camera.set_process(false)
	for i in 4:
		await get_tree().process_frame
	var random := RandomNumberGenerator.new()
	random.seed = 1
	for times: float in BIGGER:
		await let_go()
		check(JSON.parse_string(map.flight_state())["selected"] == null, "let go of")
		var frames := 0
		while bigger() < times:
			map.fly(-map.up() * map.height() * DIVE * STEP, STEP)
			await get_tree().process_frame
			frames += 1
			if frames > 20000:
				check(false, "never %.0f times bigger than far: %s" % [times, map.stats()])
				return finish()
		var before := bigger()
		# (by Select Nearest: a click's ray may go by every speck)
		main.ui.change("control_settings", "select_nearest", true)
		map.fly(Vector3.ZERO, STEP)
		await get_tree().process_frame
		check(map.selected_name() != "", "%.0f times bigger than it's far: selected again" % times)
		var start: float = map.zoom()
		var size := bigger()
		check(absf(size / before - 1.0) < SAME, "it's as much bigger as it was: %.3f times, %.3f before" % [size, before])
		for i in REST:
			map.fly(Vector3.ZERO, STEP)
			await get_tree().process_frame
		check(absf(map.zoom() - start) < SAME, "at rest its size changed by %.4f decades" % (map.zoom() - start))
		var worst := 0.0
		var off := 0.0
		var way := Vector3.ZERO
		for i in ONWARDS:
			if i % REST == 0:
				way = Vector3(random.randfn(), random.randfn(), random.randfn()).normalized()
			var zoom: float = map.zoom()
			map.fly(way * map.height() * STEP, STEP)
			await get_tree().process_frame
			worst = maxf(worst, absf(map.zoom() - zoom))
			off = maxf(off, absf(bigger() / size - 1.0))
		check(off < SAME, "flown on, it's as much bigger still: %.3f%% off at the most" % (100.0 * off))
		check(worst < JUMP, "its size changed by %.4f decades a frame at the most: %s" % [worst, map.stats()])
	finish()
