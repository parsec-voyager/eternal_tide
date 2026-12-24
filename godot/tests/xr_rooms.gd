extends Node
## Endless rooms in the headset (main.gd --map=res://maps/rooms.rooms.json --test=res://tests/xr_rooms.gd, by
## tools/quest_test.sh, no one need wear it; tools/rooms_map.py makes the map). Held still in the first room and then
## close to a corner ("XR SHOT rooms_start", "XR SHOT rooms_corner": both eyes must show the same beams), then flown from
## window to window, whichever is most ahead of the head, at each of SPEEDS, then with the map hidden, LEG s each: "XR
## ROOMS <leg>" with its frames a second, the longest frame, the GPU's time a frame and what was drawn. Then XR ROOMS PASS,
## or FAIL if a leg but the hidden one had under FPS frames a second (--fps=<n> in its place: 0 on a stand-in for a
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
	map.put(Vector3.ZERO)
	for speed: float in SPEEDS:
		slowest = minf(slowest, await leg("at %.0f m/s" % speed, speed))
	map.visible = false
	await leg("hidden", 0.0)
	map.visible = true
	print("XR ROOMS %s: %d windows flown through, %.1f fps at the slowest"
		% ["PASS" if passed > 0 and slowest >= least else "FAIL", passed, slowest])
	if "--quit-after" in Args.user():
		get_tree().quit()
