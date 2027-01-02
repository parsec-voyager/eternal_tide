extends Node
## A copies map (a tree of copies of itself) flown deep and back up (main.gd --map=<a .copies.json>
## --test=res://tests/copies_flight.gd --out=<folder> --profile=<a test's own>, in a window; without a screen it flies
## the same and compares no pictures). The drone's moved by the test itself, STEP seconds a frame: at the nearest point
## of the tree at DIVE of its distance a second, gliding along the view as it goes, through LOOPS loops (--loops=), then
## away from it, back up to near the size it started at (its scale is bounded there). Every frame: no error logged, the
## distance a number, the drone's size over the tree's never jumping (a loop or another piece holding the place relabels
## the world, nothing moves), and nothing waited for but the flight's first picture. At SHOTS moments down and up the
## drone's held and the view taken twice: as the flight has it, picked a little way back and maybe a loop ago, and
## picked again for just where it is; the two must be alike but for SPECKS of the pixels (--specks= for a view that's
## nearly all boxes a few pixels wide, each drawn more exactly from some width on: cut.rs's CHIP). Then the flight is
## followed back from its own states, last to first, as a spectator's map follows a pilot's: each view on the way back
## must be the one it was on the way there. Prints COPIES PASS or FAIL.

const Args := preload("res://args.gd")
const STEP := 1.0 / 72.0
const DIVE := 2.0
const GLIDE := 0.6
const SHOTS := 4
## Pixels this far apart in a channel (of 1) are two; a line a pixel thick may fall a hair to the side
const APART := 0.12
const SPECKS := 0.0005
const JUMP := 0.05
## In the middle of a hollow (the Sierpinski's have dust all round) every way off what's nearest comes nearer to something
## else: no farther up in so many frames, the drone's flown any one way for a while, and so out of it sooner or later
const HOLLOW := 60
const ONWARD := 100
## Frames between the states kept to follow back
const KEPT := 24

var main: Node
var map: Node
var out := ""
var loops := 24
var specks := SPECKS
var failed := false
var errors := Errors.new()
var most := 0
var solids := 0


class Errors extends Logger:
	var lock := Mutex.new()
	var found := PackedStringArray()

	func _log_error(function: String, file: String, line: int, code: String, rationale: String, _editor_notify: bool,
			_error_type: int, _script_backtraces: Array) -> void:
		lock.lock()
		found.append("%s %s:%d %s %s" % [function, file, line, code, rationale])
		lock.unlock()


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--out="):
			out = argument.trim_prefix("--out=")
		elif argument.begins_with("--loops="):
			loops = int(argument.trim_prefix("--loops="))
		elif argument.begins_with("--specks="):
			specks = argument.trim_prefix("--specks=").to_float()
	OS.add_logger(errors)
	run.call_deferred()


func check(passed: bool, text: String) -> void:
	print("COPIES %s%s" % [text, "" if passed else " (FAIL)"])
	failed = failed or not passed


func drawing() -> bool:
	return DisplayServer.get_name() != "headless"


## The view as it's drawn now, once the change before it has been, and what's drawn is picked for about where the camera
## is: that's a thread's work, and a flight's frames don't wait for it. On a busy machine it came later than the two frames
## did, and a view on the way back was still what was picked for the state after it.
func view() -> Image:
	# (a tick has gone by after the second, whatever moment of a frame this is asked at)
	for i in 2:
		await get_tree().process_frame
	while not map.settled():
		await get_tree().process_frame
	for i in 2:
		await RenderingServer.frame_post_draw
	return get_viewport().get_texture().get_image()


## The share of two pictures' pixels that aren't alike
func unlike(a: Image, b: Image) -> float:
	var count := 0
	for y in a.get_height():
		for x in a.get_width():
			var c := a.get_pixel(x, y) - b.get_pixel(x, y)
			if maxf(absf(c.r), maxf(absf(c.g), absf(c.b))) > APART:
				count += 1
	return count / float(a.get_width() * a.get_height())


## The view kept (<name>.png) and held against the same picked again at once
func shot(title: String) -> Image:
	if not drawing():
		return null
	var flown: Image = await view()
	map.pick_again()
	var again: Image = await view()
	if out != "":
		again.save_png("%s/%s_%s.png" % [out, main.ui.name_of(main.map_path), title])
	var share := unlike(flown, again)
	check(share <= specks, "%s: %.4f%% of the view as flown isn't as picked there (%s)" % [
		title, 100.0 * share, map.stats()])
	if share > SPECKS and out != "":
		flown.save_png("%s/%s_%s_flown.png" % [out, main.ui.name_of(main.map_path), title])
	# (the next step is asked for from what the map has measured here. Right after the picture that was the step before's, and
	# the dive went elsewhere by a hair whenever the map told it in another way: 27 December 2026)
	await get_tree().process_frame
	return again


## A frame flown along way (Godot's axes) at so many of the distance a second: false if something's wrong
func flown(way: Vector3) -> bool:
	var zoom: float = map.zoom()
	var height: float = map.height()
	map.fly(way * height * STEP, STEP)
	await get_tree().process_frame
	var now: float = map.height()
	if not is_finite(now) or now <= 0.0:
		check(false, "the distance is %s: %s" % [now, map.stats()])
		return false
	if absf(map.zoom() - zoom) > (DIVE + GLIDE) * STEP + JUMP:
		check(false, "the drone jumped %.3f decades in a frame: %s" % [map.zoom() - zoom, map.stats()])
		return false
	var drawn: Dictionary = map.drawn()
	most = maxi(most, drawn["triangles"])
	solids = maxi(solids, drawn["solids"])
	return true


## What the flight's drawing took: nothing waited for but the views compared, each picked anew, and the first
func picked(pictures: int) -> void:
	var drawn: Dictionary = map.drawn()
	var told := "%d pictures picked, %d of them waited for; %.2f ms each, %.2f at the most; "
	told += "%d solids and %d triangles at the most"
	check(int(drawn["waited"]) <= pictures + 1, told % [
		drawn["batches"], drawn["waited"], drawn["mean"], drawn["most"], solids, most])


func run() -> void:
	map = main.map
	if map == null or map.get_class() != "ErCopies":
		check(false, "no copies map loaded from %s" % main.map_path)
		return finish()
	if out != "":
		DirAccess.make_dir_recursive_absolute(out)
	main.camera.set_process(false)
	main.show_text(false)
	main.hud.visible = false
	# (what's drawn is picked for the map's own lens once that's set, a frame or two in)
	for i in 4:
		await get_tree().process_frame
	main.camera.global_transform.basis = map.camera_basis()
	print("COPIES start: %s" % map.stats())
	var states: Array[String] = []
	var bases: Array[Basis] = []
	var pictures := {}
	pictures[0] = await shot("start")
	states.append(map.flight_state())
	bases.append(main.camera.global_transform.basis)
	var start: float = map.zoom()
	var random := RandomNumberGenerator.new()
	random.seed = 1
	for leg in ["down", "up"]:
		var frames := 0
		var taken := 0
		var bottom: int = map.loops()
		var best: float = map.zoom()
		var since := 0
		var onward := Vector3.ZERO
		while (map.loops() < loops) if leg == "down" else (map.zoom() < start - 0.3):
			var away: Vector3 = map.up()
			if away == Vector3.ZERO:
				check(false, "no way up: %s" % map.stats())
				return finish()
			# (looking down at the tree, as fly.gd's autopilot does, turning no faster than a flight would)
			var before: Basis = main.camera.global_transform.basis
			main.camera.look_ahead(away)
			var turned: Basis = main.camera.global_transform.basis.orthonormalized()
			main.camera.global_transform.basis = before.orthonormalized().slerp(turned, 0.1)
			var ahead: Vector3 = -main.camera.global_transform.basis.z
			var way := -away * DIVE + ahead * GLIDE
			if leg == "up":
				since += 1
				if map.zoom() > best + 0.01 or since == HOLLOW + ONWARD:
					best = maxf(best, map.zoom())
					since = 0
					onward = Vector3.ZERO
				elif since == HOLLOW:
					onward = Vector3(random.randfn(), random.randfn(), random.randfn()).normalized()
				way = (away if onward == Vector3.ZERO else onward) * DIVE
			if not await flown(way):
				return finish()
			frames += 1
			var due: bool = taken < SHOTS and ((map.loops() >= (taken + 1) * loops / SHOTS) if leg == "down"
				else (map.loops() <= bottom - (taken + 1) * bottom / (SHOTS + 1)))
			if frames % KEPT == 0 or due:
				states.append(map.flight_state())
				bases.append(main.camera.global_transform.basis)
			if due:
				taken += 1
				pictures[states.size() - 1] = await shot("%s%d" % [leg, taken])
			if frames > 200000:
				check(false, "stuck: %s" % map.stats())
				return finish()
		print("COPIES %s, %d frames: %s" % [leg, frames, map.stats()])
	picked(pictures.size())
	# Back through the flight's own states, last to first
	for i in range(states.size() - 1, -1, -1):
		var problem: String = map.follow(states[i])
		if problem != "":
			check(false, "state %d not followed: %s" % [i, problem])
			break
		main.camera.global_transform.basis = bases[i]
		if JSON.parse_string(map.flight_state()) != JSON.parse_string(states[i]):
			check(false, "state %d followed is another: %s" % [i, map.stats()])
			break
		if pictures.get(i) != null:
			var share := unlike(pictures[i], await view())
			check(share <= specks, "back at state %d: %.4f%% of the view isn't as it was" % [i, 100.0 * share])
		else:
			await get_tree().process_frame
	print("COPIES back at the start by its states: %s" % map.stats())
	finish()


func finish() -> void:
	OS.remove_logger(errors)
	for text in errors.found:
		print("COPIES error: %s" % text)
	check(errors.found.is_empty(), "%d errors logged" % errors.found.size())
	print("COPIES %s" % ("FAIL" if failed else "PASS"))
	get_tree().quit(1 if failed else 0)
