extends Node
## A solid fractal opened in a headset (main.gd --map=<a .march.json> --test=res://tests/xr_open.gd, on a stand-in for
## one: tools/stand_in_headset.sh): it's held, drawn unseen till it's known how many pixels of it can be drawn
## (crates/godot/src/march_share.rs), and no frame of that has every pixel of the view marched, as the first had till 1
## January 2027: 80 to 315 ms of the Mandelbox.
##
## The map is loaded three times: once for its shaders to be made, then for the view's own GPU time in each frame till
## some after it's shown, held against what it is with all of the view marched (WHOLE of that at the most), then for the
## pictures: black in both eyes while it's held, with the flight where it starts, and then not. Meanwhile the view must
## face the way it does once it's shown: how much of it can be drawn is another way's otherwise. And the map the app
## itself opened on must be held too: it's loaded before there's a headset's node.
## XR OPEN PASS, or FAIL and why.

const EyePictures := preload("res://tests/eye_pictures.gd")
const WHOLE := 0.5
## Frames looked at once it's shown, and those of the view marched whole (the GPU's time is told some frames late)
const AFTER := 6
const MARCHED := 8

var main: Node
var problems := PackedStringArray()


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	run.call_deferred()


func check(right: bool, what: String) -> void:
	print("XR OPEN %s: %s" % ["ok" if right else "NOT", what])
	if not right:
		problems.append(what)


## The view's own GPU time, without the smaller picture's (ms)
func view_time() -> float:
	return RenderingServer.viewport_get_measured_render_time_gpu(get_viewport().get_viewport_rid())


func open() -> void:
	main.load_map(main.map_path)
	main.map.set_frozen(true)


func shown() -> void:
	while main.load_hold >= 0.0:
		await get_tree().process_frame


func brightest(pictures: Array[Image]) -> float:
	var most := 0.0
	for picture in pictures:
		for y in range(0, picture.get_height(), 3):
			for x in range(0, picture.get_width(), 3):
				var c := picture.get_pixel(x, y)
				most = maxf(most, maxf(c.r, maxf(c.g, c.b)))
	return most


func run() -> void:
	var xr := XRServer.find_interface("OpenXR") as OpenXRInterface
	if xr == null or not xr.is_initialized():
		print("XR OPEN FAIL: no headset")
		get_tree().quit(1)
		return
	xr.render_target_size_multiplier = 3.0
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)
	check(main.load_hold >= 0.0, "held as the app opens on it")
	await get_tree().create_timer(1.0).timeout
	open()
	await shown()
	await get_tree().create_timer(1.0).timeout

	# (what the last map's frames took is told for some more: the first of these aren't its own)
	open()
	check(main.load_hold >= 0.0, "held as it's loaded")
	var longest := 0.0
	var frames := 0
	var after := 0
	var faced: Array[Basis] = []
	var held := 0.0
	while after < AFTER:
		await RenderingServer.frame_pre_draw
		if main.unseen >= 0.0 or after > 0 or main.load_hold < 0.0:
			faced.append(main.camera.global_transform.basis.orthonormalized())
		frames += 1
		after = after + 1 if main.load_hold < 0.0 else 0
		held = maxf(held, main.load_hold)
		if after == 1:
			# (or at the most it may take, on a busy computer)
			check(not main.map.settling() or held >= main.LOAD_HOLD_MOST - 0.2,
					"shown once its share is known: %.3f, after %d frames, %.2f s" % [main.map.resolution(), frames, held])
		longest = maxf(longest, view_time())
	var turned := 0.0
	for basis in faced:
		turned = maxf(turned, rad_to_deg(basis.get_rotation_quaternion().angle_to(faced[-1].get_rotation_quaternion())))
	check(turned < 0.1, "facing one way from its first frame drawn on (%.2f degrees off at the most)" % turned)
	main.map.set_resolution(1.0)
	var whole := INF
	for k in MARCHED:
		await get_tree().process_frame
		if k >= MARCHED / 2:
			whole = minf(whole, view_time())
	check(longest < WHOLE * whole, "the view's own GPU time %.1f ms at the most as it opens, %.1f with all of it marched" % [
			longest, whole])

	var eyes := EyePictures.new()
	eyes.on(get_viewport())
	open()
	# (from its first tick on, which may tell the same place in other units)
	var state := ""
	var last := ""
	var most := 0.0
	var count := 0
	while true:
		var taken := await eyes.take()
		if main.load_hold < 0.0:
			break
		count += 1
		most = maxf(most, brightest(taken))
		last = main.map.flight_state()
		state = last if state == "" else state
	check(count > 3 and most == 0.0, "black while it's held (%d pictures, the brightest %.4f)" % [count, most])
	check(state == last, "not flown meanwhile")
	var pictures := await eyes.take()
	pictures = await eyes.take()
	for eye in pictures.size():
		var one: Array[Image] = [pictures[eye]]
		check(brightest(one) > 0.1, "then there in eye %d" % eye)
	print("XR OPEN %s" % ("PASS" if problems.is_empty() else "FAIL: %s" % "; ".join(problems)))
	get_tree().quit(0 if problems.is_empty() else 1)
