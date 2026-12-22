extends Node
## The frames' pieces outside the view left out of what's drawn (the map's frames_look(): frames/view.rs), and the
## picture the same (main.gd --test=res://tests/frames_view.gd, in a window): the drone still (where the map starts,
## or a replay held: --replay-state=<log> --replay-from=<s> --replay-hold=<s> with --spectator --no-link), the camera
## turned through some 440 views (a slow turn all the way round, a fast one, up and down, rolls, sudden turns, any
## way at all, then moved off the drone by steps from a millionth of the clip end to a hundredth), a picture each;
## then the same views with everything drawn (main.frames_whole). Then the frames laid out anew five times (their
## level of detail changed: a write while the view is given), each drawn both ways at once. FAIL if any pair
## of pictures differs at a pixel, if nothing was ever left out, or if the view stopped reaching the frames. Prints
## what the choosing cost: its time a frame, the chunks sent again, the share of pieces drawn. --fov=<degrees up and
## down> (104: with a window 9 wide by 8 high, about what both of the headset's eyes see), --out=<folder> for the
## first pictures that differ.
##
## --flight=<s>: no pictures, so without a window too (with --autopilot=<longer> --dive=<heights a second>): the
## drone flown that long while the camera looks about (slow turns, a sudden one every second or so), every frame's
## choosing checked a piece at a time against the view (the map's set_frames_view_check()): the levels built, laid
## out and let go under it as a flight has them. FAIL if a piece in a view wasn't drawn.

const Args := preload("res://args.gd")
const SETTLE := 15.0

var main
var facing: Basis
var turn := Basis.IDENTITY
var moved := Vector3.ZERO
var from: Vector3
var turning := false
var fov := 104.0
var out := ""
var flight := 0.0
var wander := Basis.IDENTITY
var random := RandomNumberGenerator.new()


func _ready() -> void:
	main = get_parent()
	# (after the camera's own frame, which sets its lens; before main's last word to the frames: frames_look())
	process_priority = 1000
	for argument in Args.user():
		if argument.begins_with("--fov="):
			fov = float(argument.trim_prefix("--fov="))
		elif argument.begins_with("--out="):
			out = argument.trim_prefix("--out=")
		elif argument.begins_with("--flight="):
			flight = float(argument.trim_prefix("--flight="))
	random.seed = 3
	run.call_deferred()


func _process(delta: float) -> void:
	if flight > 0.0:
		# The head looking about, on top of the flight's own view: up to 120 degrees a second, and a sudden turn about
		# once a second
		var axis := Vector3(random.randf() - 0.5, random.randf() - 0.5, random.randf() - 0.5).normalized()
		var sudden := random.randf() < delta
		wander = (wander * Basis(axis, deg_to_rad(random.randf_range(30.0, 180.0) if sudden else random.randf_range(0.0, 120.0) * delta))).orthonormalized()
		main.camera.global_transform.basis = main.camera.global_transform.basis.orthonormalized() * wander
		return
	if not turning:
		return
	# (the text and the lines over the picture change with the stats: not the frames')
	for shown in [main.hud, main.readout, main.ui.panel]:
		if shown != null:
			shown.visible = false
	var camera: Camera3D = main.camera
	camera.keep_aspect = Camera3D.KEEP_HEIGHT
	camera.fov = fov
	camera.global_transform = Transform3D(facing * turn, from + moved * camera.far)


## The views: each a turn from the way the camera faced and a move from where it was (in clip ends)
func views() -> Array[Array]:
	var list: Array[Array] = []
	for direction in directions():
		list.append([direction, Vector3.ZERO])
	var random := RandomNumberGenerator.new()
	random.seed = 11
	var facing_now := Basis.IDENTITY
	var place := Vector3.ZERO
	for step in [1e-6, 1e-5, 1e-4, 1e-3, 1e-2]:
		for i in range(16):
			var way := Vector3(random.randf() - 0.5, random.randf() - 0.5, random.randf() - 0.5).normalized()
			place += way * step * random.randf()
			facing_now = (facing_now * Basis(way, deg_to_rad(random.randf_range(0.0, 5.0)))).orthonormalized()
			list.append([facing_now, place])
	return list


func look(view: Array) -> Image:
	turn = view[0]
	moved = view[1]
	return await picture()


func directions() -> Array[Basis]:
	var list: Array[Basis] = []
	for i in range(121):
		list.append(Basis(Vector3.UP, deg_to_rad(3.0 * i)))
	for i in range(30):
		list.append(Basis(Vector3.UP, deg_to_rad(-25.0 * i)))
	for i in range(41):
		list.append(Basis(Vector3.RIGHT, deg_to_rad(-80.0 + 4.0 * i)))
	for i in range(41):
		list.append(Basis(Vector3.RIGHT, deg_to_rad(80.0 - 4.0 * i)))
	for i in range(37):
		list.append(Basis(Vector3.BACK, deg_to_rad(10.0 * i)))
	for degrees in [90.0, 0.0, 180.0, 0.0, -90.0, 0.0, 135.0, 1.0, 0.0]:
		list.append(Basis(Vector3.UP, deg_to_rad(degrees)))
	var random := RandomNumberGenerator.new()
	random.seed = 7
	var any := Basis.IDENTITY
	for i in range(80):
		var axis := Vector3(random.randf() - 0.5, random.randf() - 0.5, random.randf() - 0.5).normalized()
		any = (any * Basis(axis, deg_to_rad(random.randf_range(0.5, 9.0) if i < 50 else random.randf_range(20.0, 180.0)))).orthonormalized()
		list.append(any)
	return list


func picture() -> Image:
	await get_tree().process_frame
	await RenderingServer.frame_post_draw
	return get_viewport().get_texture().get_image()


func fly() -> void:
	while main.map == null or not main.map.has_method("frames_view_stats") or main.map.frames_view_stats().is_empty():
		await get_tree().process_frame
	main.map.set_frames_view_check(true)
	var until := Time.get_ticks_msec() + flight * 1000.0
	var least := 1.0
	var shares := 0.0
	var frames := 0
	var most_written := 0.0
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame
		var now: PackedFloat64Array = main.map.frames_view_stats()
		if now[8] > 0.0:
			least = minf(least, now[9] / now[8])
			shares += now[9] / now[8]
			frames += 1
			most_written = maxf(most_written, now[8])
	var stats: PackedFloat64Array = main.map.frames_view_stats()
	print("FRAMES VIEW choosing: %d frames, %.3f ms a frame (the longest %.2f), %.1f chunks sent again a frame (%.0f kB), %.1f levels chosen again a frame; pieces drawn of up to %d written: %.0f%% on average, %.0f%% at the least" % [stats[0], stats[1] / maxf(stats[0], 1.0), stats[2], stats[4] / maxf(stats[0], 1.0), 4.0 * stats[5] / maxf(stats[0], 1.0) / 1000.0, stats[6] / maxf(stats[0], 1.0), most_written, 100.0 * shares / maxf(frames, 1.0), 100.0 * least])
	var problems: Array[String] = []
	if stats[11] > 0.0:
		problems.append("%d pieces in a view weren't drawn" % stats[11])
	if (frames == 0 or least >= 1.0) and not main.frames_whole:
		problems.append("nothing was ever left out")
	if stats[7] > 0:
		problems.append("the view stopped reaching the frames %d times" % stats[7])
	print("FRAMES VIEW %s: a flight of %d s, every frame's choosing checked a piece at a time%s" % ["PASS" if problems.is_empty() else "FAIL", flight, "" if problems.is_empty() else ": " + "; ".join(problems)])
	get_tree().quit()


func run() -> void:
	if flight > 0.0:
		await fly()
		return
	var camera = main.camera
	while camera.replay_hold > 0.0 and camera.replayed < camera.replay_hold:
		await get_tree().process_frame
	var until := Time.get_ticks_msec() + SETTLE * 1000.0
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame
	if not main.map.has_method("frames_view_stats") or main.map.frames_view_stats().is_empty():
		print("FRAMES VIEW FAIL: a map without frames")
		get_tree().quit()
		return
	facing = camera.global_transform.basis.orthonormalized()
	from = camera.global_transform.origin
	turning = true
	var list := views()
	var cut: Array[Image] = []
	var before: PackedFloat64Array = main.map.frames_view_stats()
	var least := 1.0
	var shares := 0.0
	var triangles := [0, 0]
	for view in list:
		cut.append(await look(view))
		if cut.size() == 1:
			triangles[0] = RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_PRIMITIVES_IN_FRAME)
		var now: PackedFloat64Array = main.map.frames_view_stats()
		var share: float = now[9] / maxf(now[8], 1.0)
		least = minf(least, share)
		shares += share
	var after: PackedFloat64Array = main.map.frames_view_stats()
	var looks: float = maxf(after[0] - before[0], 1.0)
	print("FRAMES VIEW choosing: %.3f ms a frame (the longest %.2f), %.1f chunks sent again a frame (%.0f kB), %.1f levels chosen again a frame; pieces drawn of %d written: %.0f%% on average, %.0f%% at the least" % [(after[1] - before[1]) / looks, after[2], (after[4] - before[4]) / looks, 4.0 * (after[5] - before[5]) / looks / 1000.0, (after[6] - before[6]) / looks, after[8], 100.0 * shares / list.size(), 100.0 * least])
	main.frames_whole = true
	for i in range(3):
		await get_tree().process_frame
	var differing := 0
	var most := 0
	for i in range(list.size()):
		var whole := await look(list[i])
		if i == 0:
			triangles[1] = RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_PRIMITIVES_IN_FRAME)
			print("FRAMES VIEW triangles drawn the way the drone faces, everything in the picture counted: %d, and %d with the frames outside the view drawn too" % triangles)
		var a := whole.get_data()
		var b := cut[i].get_data()
		if a == b:
			continue
		var step: int = a.size() / (whole.get_width() * whole.get_height())
		var pixels := 0
		for k in range(0, a.size(), step):
			if a[k] != b[k] or a[k + 1] != b[k + 1] or a[k + 2] != b[k + 2]:
				pixels += 1
		differing += 1
		most = maxi(most, pixels)
		print("FRAMES VIEW view %d: %d pixels differ" % [i, pixels])
		if out != "" and differing <= 3:
			DirAccess.make_dir_recursive_absolute(out)
			whole.save_png("%s/%d_whole.png" % [out, i])
			cut[i].save_png("%s/%d_cut.png" % [out, i])
	var last: PackedFloat64Array = main.map.frames_view_stats()
	# The frames laid out anew under a view: the picture of the frame they're written in, then with everything drawn
	# (one after the other: the chunks' room and Godot's order for them go by what was written before, so two rounds
	# of writes wouldn't compare)
	var relaid := 0
	var details := [2.0, 0.5, 4.0, 1.0, 3.0]
	for i in range(details.size()):
		main.frames_whole = false
		turn = list[40 * i + 7][0]
		moved = Vector3.ZERO
		for k in range(3):
			await get_tree().process_frame
		main.map.set_frames_lod(details[i])
		var written := await picture()
		var settled := await picture()
		main.frames_whole = true
		for k in range(3):
			await get_tree().process_frame
		var whole := await picture()
		if written.get_data() != whole.get_data() or settled.get_data() != whole.get_data():
			relaid += 1
			print("FRAMES VIEW laid out anew at %.1f pixels of detail: the pictures differ" % details[i])
			if out != "":
				DirAccess.make_dir_recursive_absolute(out)
				written.save_png("%s/relaid%d_written.png" % [out, i])
				settled.save_png("%s/relaid%d_cut.png" % [out, i])
				whole.save_png("%s/relaid%d_whole.png" % [out, i])
	main.map.set_far_arches(bool(main.ui.app("far_arches")))
	var problems: Array[String] = []
	if relaid > 0:
		problems.append("%d of %d new lay-outs differ" % [relaid, details.size()])
	if differing > 0:
		problems.append("%d of %d views differ, by %d pixels at most" % [differing, list.size(), most])
	if least >= 1.0:
		problems.append("nothing was ever left out")
	if last[7] > 0:
		problems.append("the view stopped reaching the frames %d times" % last[7])
	if last[9] != last[8] or last[8] == 0:
		problems.append("with everything drawn, %d of %d pieces are" % [last[9], last[8]])
	print("FRAMES VIEW %s: %d views, each drawn with the pieces outside the view left out and with everything%s" % ["PASS" if problems.is_empty() else "FAIL", list.size(), "" if problems.is_empty() else ": " + "; ".join(problems)])
	get_tree().quit()
