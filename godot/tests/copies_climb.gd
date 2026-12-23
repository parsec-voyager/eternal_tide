extends "res://tests/copies_flight.gd"
## A copies map without a top climbed and come home in (main.gd --map=<a .copies.json with "endless" on>
## --test=res://tests/copies_climb.gd --out=<folder> --profile=<a test's own>, in a window; without a screen it flies
## the same and compares no pictures). The drone's moved by the test itself, as in copies_flight.gd: from the start
## straight away from it, round whatever branch is in the way, till FORKS (--forks=) bigger branches are under it, then
## back the way to its start by the engine's numbers, round what's in the way again, another flight than the one up.
## Home, the branches must be where they were: the way there down to nothing, the surface as far and the drone as big as
## at the start, and the view the one it was but for SPECKS of the pixels. Every frame as there; at SHOTS moments up and
## down the view as flown against the same picked again, and the flight's state kept (<name>_<moment>.json, for
## march_check.gd's --state=). Prints COPIES PASS or FAIL.

const FORKS := 100
const CLIMB := 6.0
## A branch nearer than this share of the way flown (or left) is flown round, by a side of it
const ROUND := 0.15
const SIDE := 0.3
## No farther (or nearer) in so many frames, between branches there's no way on from that way, so many are flown any way
const STUCK := 200
const AWAY := 60
## Home is this near, in shares of how far the surface is
const HOME := 1.0e-6
const SAME := 1.0e-4

var forks := FORKS


## The way (Godot's axes, a unit vector) that goes along toward, so far off, but round what's near
func round_what_is_near(toward: Vector3, far: float) -> Vector3:
	var ahead := toward.normalized()
	var away: Vector3 = map.up()
	var near: float = map.height() / maxf(ROUND * far, 1.0e-30)
	if near >= 1.0:
		return ahead
	var side := ahead.cross(away)
	var out := minf(1.0 / near - 1.0, 3.0)
	return (ahead - minf(ahead.dot(away), 0.0) * away + SIDE * (1.0 - near) * side + 0.5 * out * away).normalized()


## The view turned toward way a little, as a flight would
func look(way: Vector3) -> void:
	var before: Basis = main.camera.global_transform.basis.orthonormalized()
	var up: Vector3 = before.y if absf(before.y.dot(way)) < 0.99 else before.z
	main.camera.global_transform.basis = before.slerp(Basis.looking_at(way, up), 0.02)


## A moment's picture, and its state kept
func moment(title: String) -> Image:
	if out != "":
		var file := FileAccess.open("%s/%s_%s.json" % [out, main.ui.name_of(main.map_path), title], FileAccess.WRITE)
		file.store_string(map.flight_state())
	return await shot(title)


func run() -> void:
	for argument in Args.user():
		if argument.begins_with("--forks="):
			forks = int(argument.trim_prefix("--forks="))
	map = main.map
	if map == null or map.get_class() != "ErCopies":
		check(false, "no copies map loaded from %s" % main.map_path)
		return finish()
	if out != "":
		DirAccess.make_dir_recursive_absolute(out)
	main.camera.set_process(false)
	main.show_text(false)
	main.hud.visible = false
	await get_tree().process_frame
	# (auto scale goes by how far the surface was at its first frame)
	map.fly(Vector3.ZERO, STEP)
	await get_tree().process_frame
	main.camera.global_transform.basis = map.camera_basis()
	print("COPIES start: %s" % map.stats())
	var began: Basis = main.camera.global_transform.basis
	var first := await moment("start")
	var start: String = map.flight_state()
	var from: Dictionary = map.drawn()
	var high := surface()
	var zoom: float = map.zoom()
	var way: Vector3 = map.up()
	var pictures := 1
	var random := RandomNumberGenerator.new()
	random.seed = 1
	for leg in ["up", "home"]:
		var frames := 0
		var best := 0.0
		var since := 0
		var wander := Vector3.ZERO
		var taken := 0
		var bottom: int = map.drawn()["up"]
		while true:
			var home: Vector3 = map.way_to(start)
			var here: Dictionary = map.drawn()
			if leg == "up":
				if home != Vector3.ZERO:
					way = -home.normalized()
				if int(here["up"]) - int(from["up"]) >= forks:
					break
			elif home.length() <= HOME * map.height():
				break
			# (how far it's come, in decades, up or home)
			var off: float = map.zoom() + log(maxf(home.length(), 1.0e-30) / map.drone_scale()) / log(10.0)
			var come := off if leg == "up" else -off
			since += 1
			if come > best + 0.01 or since == 1 and frames == 0:
				best = come
				since = 0
			elif since == STUCK:
				wander = Vector3(random.randfn(), random.randfn(), random.randfn())
			elif since == STUCK + AWAY:
				wander = Vector3.ZERO
				since = 0
			var ahead: Vector3 = wander if wander != Vector3.ZERO else way if leg == "up" else home
			var toward := round_what_is_near(ahead, maxf(home.length(), map.height()))
			look(toward)
			var by := CLIMB if leg == "up" else minf(CLIMB, home.length() / (map.height() * STEP))
			if not await flown(toward * by):
				return finish()
			frames += 1
			var gone: int = int(here["up"]) - bottom if leg == "up" else bottom - int(here["up"])
			if taken < SHOTS and gone >= (taken + 1) * forks / (SHOTS + 1):
				taken += 1
				pictures += 1
				await moment("%s%d" % [leg, taken])
			if frames > 200000:
				check(false, "stuck: %s" % map.stats())
				return finish()
		print("COPIES %s, %d frames: %s" % [leg, frames, map.stats()])
	# Home, the drone at rest: as far from the surface and as big as at the start
	main.camera.global_transform.basis = began
	for i in 3:
		await get_tree().process_frame
	var off := absf(surface() - high)
	var size: float = absf(map.zoom() - zoom)
	check(maxf(off, size) < SAME, "home: how far the surface is %s decades off what it was, the drone's size %s (%s)" % [
		String.num_scientific(off), String.num_scientific(size), map.stats()])
	if drawing():
		var share := unlike(first, await view())
		check(share <= SPECKS, "home: %.4f%% of the view isn't as it was" % (100.0 * share))
	picked(pictures)
	finish()


## How far the surface is, in decades of the home piece's units
func surface() -> float:
	return map.zoom() + log(map.height() / map.drone_scale()) / log(10.0)
