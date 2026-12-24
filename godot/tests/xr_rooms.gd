extends Node
## Endless rooms in the headset (main.gd --map=res://maps/rooms.rooms.json --test=res://tests/xr_rooms.gd, by
## tools/quest_test.sh, no one need wear it; tools/rooms_map.py makes the map). Held still in the first room and then
## close to a corner ("XR SHOT rooms_start", "XR SHOT rooms_corner": both eyes must show the same beams), then two rooms
## and more from the first one, turned from the way home and toward it ("XR SHOT rooms_arrow", "XR SHOT rooms_house": the
## HUD's mark that way from the crosshairs, an arrow, and on the place, a house), then flown from
## window to window, whichever is most ahead of the head, at each of SPEEDS, then with the map hidden, LEG s each: "XR
## ROOMS <leg>" with its frames a second, the longest frame, the GPU's time a frame and what was drawn. Then XR ROOMS PASS,
## or FAIL if the way home's mark was wrong or a leg but the hidden one had under FPS frames a second (--fps=<n> in its place: 0 on a stand-in for a
## headset, which can't tell) or no window was flown through.

const Args := preload("res://args.gd")
const LEG := 12.0
const SHOT := 3.0
## Meters a second
const SPEEDS := [8.0, 25.0]
const FPS := 70.0
## How fast the flight turns toward the next window (rad/s)
const TURN := 1.5

var main
var heading := Vector3.FORWARD
var aim := -1
var room := PackedInt32Array()
var passed := 0


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func wait(seconds: float) -> void:
	var until := Time.get_ticks_msec() + seconds * 1000.0
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame


## The window of the room most ahead of the head
func ahead() -> int:
	var look: Vector3 = -get_viewport().get_camera_3d().global_basis.z
	var best := -1
	var most := -INF
	var wall := 0
	while main.map.window(wall) != Vector3.ZERO or wall == 0:
		var along: float = main.map.window(wall).normalized().dot(look)
		if along > most:
			most = along
			best = wall
		wall += 1
	return best


## A frame's flight at so many meters a second, toward the window aimed at; the next one's once it's through
func fly(speed: float, dt: float) -> void:
	if main.map.windows() != room:
		room = main.map.windows()
		passed += 1
		aim = -1
	if aim < 0:
		aim = ahead()
	var way: Vector3 = main.map.window(aim)
	# (close to the window straight on: the way to its middle turns too fast to follow)
	if way.length() > 2.0 and way.angle_to(heading) > 1e-4:
		heading = heading.slerp(way.normalized(), minf(1.0, TURN * dt / way.angle_to(heading))).normalized()
	main.map.fly(heading * speed * dt, dt)


func leg(name: String, speed: float) -> float:
	var view := get_viewport().get_viewport_rid()
	var frames := 0
	var longest := 0.0
	var gpu := 0.0
	var began := Time.get_ticks_usec()
	var last := began
	while last - began < LEG * 1.0e6:
		await get_tree().process_frame
		var now := Time.get_ticks_usec()
		var dt := (now - last) / 1.0e6
		last = now
		frames += 1
		longest = maxf(longest, dt)
		gpu += RenderingServer.viewport_get_measured_render_time_gpu(view)
		if speed > 0.0:
			fly(speed, minf(dt, 0.05))
	var fps := frames * 1.0e6 / (last - began)
	print("XR ROOMS %s: %.1f fps, the longest frame %.1f ms, the GPU %.1f ms a frame; %s"
		% [name, fps, 1000.0 * longest, gpu / frames, main.map.stats()])
	return fps


## The way home's mark, from where the head is: where it's drawn, and as what
func home() -> bool:
	var map = main.map
	var xr = main.xr
	var good: bool = not xr.home_layer.visible
	for shot: Array in [["rooms_arrow", Vector3(-1.0, 0.4, 0.3)], ["rooms_house", Vector3(0.08, 0.05, -1.0)]]:
		# (away from there, so home is toward it, as the drone's camera has it)
		map.put(main.camera.global_basis.orthonormalized() * -shot[1].normalized() * 45.0)
		await wait(1.0)
		var layer: Node3D = xr.home_layer
		var way: Vector3 = (layer.transform.origin - xr.head.transform.origin).normalized()
		var wanted: Vector3 = shot[1].normalized()
		var near: bool = shot[0] == "rooms_house"
		if not near:
			wanted = Vector3(wanted.x, wanted.y, 0.0).normalized() * xr.HUD.HOME_RING + Vector3.FORWARD
		var off: float = rad_to_deg(way.angle_to(wanted))
		# (its picture's up the way home, across the view)
		var up := Vector2(layer.transform.basis.y.x, layer.transform.basis.y.y).normalized()
		var turned: float = 0.0 if near else rad_to_deg(absf(up.angle_to(Vector2(wanted.x, wanted.y))))
		print("XR ROOMS %s: the mark %s, %.2f degrees off, turned %.2f off, a house: %s" % [
			shot[0], "shown" if layer.visible else "hidden", off, turned, xr.home_near])
		# (from the head, a step from the drone's camera, the place is a little aside: it's 12 m off as drawn)
		good = good and layer.visible and off < 3.0 and turned < 3.0 and xr.home_near == near
		print("XR SHOT %s" % shot[0])
		await wait(SHOT)
	return good


func run() -> void:
	# (the headset's log is followed from a few seconds in)
	await wait(9.0)
	var map = main.map
	if map == null or not map.has_method("windows"):
		print("XR ROOMS FAIL: no rooms loaded")
		return
	var least := FPS
	for argument in Args.user():
		if argument.begins_with("--fps="):
			least = float(argument.trim_prefix("--fps="))
	main.camera.drone = false
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)
	map.put(Vector3.ZERO)
	await wait(1.0)
	print("XR SHOT rooms_start")
	await wait(SHOT)
	var slowest: float = await leg("still", 0.0)
	map.put(Vector3(6.0, 5.0, -3.0))
	await wait(1.0)
	print("XR SHOT rooms_corner")
	await wait(SHOT)
	var marked: bool = await home()
	map.put(Vector3.ZERO)
	for speed: float in SPEEDS:
		slowest = minf(slowest, await leg("at %.0f m/s" % speed, speed))
	map.visible = false
	await leg("hidden", 0.0)
	map.visible = true
	print("XR ROOMS %s: %d windows flown through, %.1f fps at the slowest"
		% ["PASS" if marked and passed > 0 and slowest >= least else "FAIL", passed, slowest])
	if "--quit-after" in Args.user():
		get_tree().quit()
