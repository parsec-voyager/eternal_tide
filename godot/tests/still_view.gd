extends "res://tests/xr_loops.gd"
## The loops test's still view judged (main.gd --test=res://tests/still_view.gd, in a window, on a surface map with
## frames): DIVE s down as the loops test flies, then the drone still, and its camera turned in one frame, TURNS times,
## as the autopilot's aim snaps to another surface point: by TURN degrees, then by WIDE. Nothing in the map changes, so
## the still view may differ from the frame before by QUIET at most. The light, which turns with the drone's camera,
## once made it 2 to 9% of the picture here (22 December 2026), and what a view turned by WIDE leaves out of the frames
## up to 1.1%. Then the turn again with a level of the floor or of the frames not drawn from that frame on, one level
## after another till SEEN of them were over STILL, as a pop is: a still view that sees none is blind. STILL VIEW PASS
## or FAIL.

const TURN := 28.0
const WIDE := 75.0
const TURNS := 12
const DIVE := 4.0
const SETTLE := 12.0
const QUIET := 0.002
const SEEN := 3

## What turns the camera: after its own frame, before main.gd's says its turn to the look (10)
class Turner extends Node:
	var camera: Camera3D
	var facing := Basis.IDENTITY

	func _process(_delta: float) -> void:
		camera.global_transform.basis = facing


func _ready() -> void:
	super._ready()
	span = INF
	if held == null:
		print("STILL VIEW FAIL: a map without a still view (view_before())")
		get_tree().quit()
		return
	judge()


## The camera turned to `facing` in one frame, `level` of the map (its nodes) not drawn from that frame on: how much of
## the picture the still view says the map changed
func turn_to(turner: Turner, facing: Basis, level := []) -> float:
	turner.facing = facing
	for node in level:
		if is_instance_valid(node):
			node.layers = 0
	# (the frame that turns, drawn at its end; then the one that reads its pictures)
	await get_tree().process_frame
	still_start = 0.0
	still_most = 0.0
	await get_tree().process_frame
	var seen := maxf(still_start, still_most)
	for node in level:
		if is_instance_valid(node):
			node.layers = 1
	if not level.is_empty():
		await get_tree().process_frame
	return seen


## The map's levels, the nodes that draw each: all of a node's (the frames', the finest first: the most of the picture
## beside the drone), then the map's own nodes (the floor's)
func levels() -> Array:
	var found := []
	for child in main.map.get_children():
		var nodes: Array = child.find_children("*", "GeometryInstance3D", true, false)
		if child is GeometryInstance3D:
			nodes.append(child)
		nodes = nodes.filter(func(node): return node.is_visible_in_tree() and node.get_aabb().size.length() > 0.0)
		if nodes.is_empty():
			continue
		if child is GeometryInstance3D:
			found.append(nodes)
		else:
			found.push_front(nodes)
	return found


func judge() -> void:
	while main.load_hold >= 0.0:
		await get_tree().process_frame
	# Down among the frames and the floor's levels, as the loops test dives, then still till the builds are in
	main.camera.drone = false
	main.camera.dive = 3.0
	main.camera.autopilot = INF
	while main.camera.flown < DIVE:
		await get_tree().process_frame
	main.camera.autopilot = 0.0
	var until := Time.get_ticks_msec() + SETTLE * 1000.0
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame
	var turner := Turner.new()
	turner.process_priority = 5
	turner.camera = main.camera
	var from: Basis = main.camera.global_transform.basis.orthonormalized()
	turner.facing = from
	add_child(turner)
	for i in range(5):
		await get_tree().process_frame
	var random := RandomNumberGenerator.new()
	random.seed = 7
	var most := 0.0
	var sum := 0.0
	for i in range(TURNS):
		# (away from the way the drone faces, then back to it: by TURN, then by WIDE)
		var angle := TURN if i % 4 < 2 else WIDE
		var axis := Vector3(random.randfn(), random.randfn(), random.randfn()).normalized()
		var still := await turn_to(turner, from * Basis(axis, deg_to_rad(angle)) if i % 2 == 0 else from)
		most = maxf(most, still)
		sum += still
		print("STILL VIEW turn %d, %.0f degrees: %.5f" % [i, angle, still])
	var caught := 0
	var largest := 0.0
	var tried := 0
	for level in levels():
		# (seen from the way the drone faces, where the still view is as the camera turns away)
		var still := await turn_to(turner, from * Basis(Vector3.UP, deg_to_rad(TURN)), level)
		await turn_to(turner, from)
		tried += 1
		largest = maxf(largest, still)
		caught += int(still > STILL)
		print("STILL VIEW level %d taken away (%d nodes): %.5f" % [tried, level.size(), still])
		if caught >= SEEN:
			break
	var problems: Array[String] = []
	if most > QUIET:
		problems.append("a turn alone counted as %.4f of the picture changed" % most)
	if caught == 0:
		problems.append("no level taken away was seen")
	print("STILL VIEW %s: %d turns of %.0f and %.0f degrees changed %.5f of the picture on average, %.5f at most (%.3f allowed); of %d levels taken away as it turned, %d changed over %.2f, %.4f at most%s" % [
		"PASS" if problems.is_empty() else "FAIL", TURNS, TURN, WIDE, sum / TURNS, most, QUIET, tried, caught, STILL, largest,
		"" if problems.is_empty() else " (%s)" % ", ".join(problems)])
	get_tree().quit()
