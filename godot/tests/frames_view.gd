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
##
## Each eye by itself: both ways also check what's drawn against each eye's own view, by its place and projection as
## the host gave them to the frames (the headset's two, each lens off its middle) and none of the choosing's working,
## and print the pieces each eye's view reached and those of them not drawn. FAIL if any wasn't. Off the headset,
## --flight with --eyes=<apart, in the camera's near distances> gives the frames two such eyes in place of the camera.
## In a headset the pictures are both eyes', side by side (eye_pictures.gd), and --size=<times> the eyes' pixels (a
## stand-in headset's are few; a real one refuses a size not its own). A picture is kept only as its hash. The head has to hold still for the pictures to compare: a stand-in's does (Monado's
## remote headset), a real one's tracking may not to the pixel: --held-eyes takes them from two cameras of the test's own
## at the eyes' places as it began, and the head doesn't move the drone meanwhile (Head Moves Drone). --flight with --autopilot flies the headset's drone too, and fails if it's to dive
## and doesn't; without, whoever wears it does.
## --views=<n>: only so many of the views, spread over them. --steady: the view isn't turned about on top of the flight's own (what the choosing costs in a plain dive).

const Args := preload("res://args.gd")
const EyePictures := preload("res://tests/eye_pictures.gd")
const SETTLE := 15.0
## The most pixels a view may differ by between the floor's levels in pieces and with their polygons in the order they
## were built in (where two overlap, the first drawn shows): this share of the picture, and this many whatever its size.
## (At the smooth monkey 111 of 779,000 at the most over the 439 views: its eyes, parts of their own, have their
## bars over the head's close behind them. A piece of the floor that's missing is often less than that, 70 pixels
## in the middle of 97 left out in turn, so missing() holds the triangles themselves against each other, and this is
## for anything else amiss. 24 December 2026)
const SEAMS := 300e-6
const SEAMS_LEAST := 12

var main
var facing: Basis
var turn := Basis.IDENTITY
var moved := Vector3.ZERO
var from: Vector3
var turning := false
var fov := 104.0
var out := ""
var flight := 0.0
## The world's level in the map's trace()
var level_told := RegEx.create_from_string("(?:\\bn |2\\^)(-?\\d+)")
## --flight's drone flown by the autopilot (--autopilot), not by whoever wears the headset
var diving := false
var eye_pictures: EyePictures
## --held-eyes, in a headset: the pictures are two cameras' of the test's own (SubViewports), put where the headset's
## eyes were when it began, and so held still however its tracking drifts. What's left out still goes by the headset's
## own eyes. Each camera, and where its eye was from the headset's origin
var hold_eyes := false
## --views=<n>: only so many of the views (a headset takes 2 s a view)
var only := 0
var held: Array[Camera3D] = []
var held_at: Array[Transform3D] = []
## The most the headset's own eyes were off where they began at a picture: near distances, and degrees
var drift := [0.0, 0.0]
var size := 1.0
var wander := Basis.IDENTITY
var random := RandomNumberGenerator.new()


func _ready() -> void:
	main = get_parent()
	# (after the camera's own frame, which sets its lens; before the headset's origin is put at the camera (xr.gd's
	# place(), at 1000: at 1000 too this ran after it, and the headset's view never turned) and before main's last
	# word to the frames: frames_look())
	process_priority = 999
	for argument in Args.user():
		if argument.begins_with("--fov="):
			fov = float(argument.trim_prefix("--fov="))
		elif argument.begins_with("--out="):
			out = argument.trim_prefix("--out=")
		elif argument.begins_with("--flight="):
			flight = float(argument.trim_prefix("--flight="))
		elif argument.begins_with("--autopilot"):
			diving = true
		elif argument.begins_with("--views="):
			only = int(argument.trim_prefix("--views="))
		elif argument == "--held-eyes":
			hold_eyes = true
		elif argument.begins_with("--size="):
			size = float(argument.trim_prefix("--size="))
		elif argument.begins_with("--eyes="):
			main.frames_pair = float(argument.trim_prefix("--eyes="))
	random.seed = 3
	run.call_deferred()


func _process(delta: float) -> void:
	if flight > 0.0:
		# (the drone kept from the controllers, each frame: the headset's start hands it to them, and until 22 December
		# 2026 a dive asked for there hovered instead, with only the view turning. As xr_loops.gd does)
		if main.xr != null and diving:
			main.camera.drone = false
			main.camera.autopilot = flight + 60.0
		if "--steady" in Args.user():
			return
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
	# (the materials' light is the camera's too, and main.gd says it before this turns the camera: a picture was lit by
	# the view of the frame before. On the Mac 304 of 439 views differed between the floor's two ways for that alone,
	# and after a view that differed by a pixel every later one did, by none: 121 of 439. 24 December 2026)
	RenderingServer.global_shader_parameter_set("er_look_view", camera.global_transform.basis.orthonormalized().inverse())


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


## The check of each eye by itself, from the map's stats (with set_frames_view_check()): its line, and its problems
## added to `problems`
func eyes(stats: PackedFloat64Array, problems: Array[String]) -> void:
	if stats.size() < 16 or is_nan(stats[12]):
		problems.append("each eye by itself wasn't checked")
		return
	print("FRAMES VIEW each eye by itself, over every frame: the first eye's view reached %d pieces, %d of them not drawn; the others' %d, %d not drawn" % [stats[12], stats[13], stats[14], stats[15]])
	if stats[13] + stats[15] > 0.0:
		problems.append("%d pieces in the first eye's own view and %d in the others' weren't drawn" % [stats[13], stats[15]])
	if stats[12] <= 0.0:
		problems.append("no eye's own view was checked")
	if (main.xr != null or main.frames_pair > 0.0) and stats[14] <= 0.0:
		problems.append("the second eye's own view was never checked")


## The floor's levels as they're drawn, in pieces, against the same built plain (--floor-both): the triangles of one that
## aren't in the other, whatever their order, a line a level that differs; and how many were compared. Read back from
## what the renderer draws, so with a piece left blanked it's missing here too: with everything drawn (frames_whole)
func missing(levels: Array[MeshInstance3D]) -> Array:
	var parts: Array[Mesh] = []
	for node in levels:
		parts.append(node.mesh)
	main.map.set_floor_plain(true)
	var problems: Array[String] = []
	var compared := 0
	for i in range(levels.size()):
		var plain := levels[i].mesh
		if plain == parts[i]:
			continue
		var whole := triangles_of(plain)
		var laid := triangles_of(parts[i])
		var off := 0
		for triangle in whole:
			off += absi(whole[triangle] - laid.get(triangle, 0))
		for triangle in laid:
			if triangle not in whole:
				off += laid[triangle]
		for triangle in whole:
			compared += whole[triangle]
		if off > 0:
			problems.append("%s: %d triangles of its pieces and the same drawn plain aren't in both" % [levels[i].name, off])
	main.map.set_floor_plain(false)
	return [problems, compared]


## A mesh's triangles by their corners, way out and color, each with how often it's there. One with no size, a blanked
## piece's, is none
func triangles_of(mesh: Mesh) -> Dictionary:
	var counts := {}
	for surface in range(RenderingServer.mesh_get_surface_count(mesh.get_rid())):
		var arrays := RenderingServer.mesh_surface_get_arrays(mesh.get_rid(), surface)
		var corners: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
		var ways: PackedVector3Array = arrays[Mesh.ARRAY_NORMAL]
		var colors: PackedColorArray = arrays[Mesh.ARRAY_COLOR]
		var indices: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
		for k in range(0, indices.size(), 3):
			var a := indices[k]
			var b := indices[k + 1]
			var c := indices[k + 2]
			if a == b and b == c:
				continue
			var key := hash([corners[a], corners[b], corners[c], ways[a], colors[a]])
			counts[key] = counts.get(key, 0) + 1
	return counts


## Where the headset's eyes are now, kept (held_at), and with --held-eyes a camera put at each
func hold() -> void:
	var interface := XRServer.primary_interface
	var origin: Transform3D = main.xr.origin.global_transform
	var pixels := Vector2i(interface.get_render_target_size())
	for view in interface.get_view_count():
		held_at.append(origin.affine_inverse() * interface.get_transform_for_view(view, origin))
		if not hold_eyes:
			continue
		var screen := SubViewport.new()
		screen.size = pixels
		screen.world_3d = get_viewport().world_3d
		screen.msaa_3d = get_viewport().msaa_3d
		screen.render_target_update_mode = SubViewport.UPDATE_ALWAYS
		var camera := Camera3D.new()
		screen.add_child(camera)
		add_child(screen)
		camera.current = true
		held.append(camera)
	if hold_eyes:
		# (after the headset's origin is put at the drone's camera, xr.gd's place() at 1000)
		var late := Late.new()
		late.process_priority = 1001
		late.work = aim_held
		add_child(late)
		aim_held()


class Late extends Node:
	var work: Callable
	func _process(_delta: float) -> void:
		work.call()


## The held cameras this frame: the eyes' places from the headset's origin as it is now, their lenses the headset's
func aim_held() -> void:
	var interface := XRServer.primary_interface
	var head: XRCamera3D = main.xr.head
	var pixels := interface.get_render_target_size()
	for view in held.size():
		var camera := held[view]
		camera.global_transform = main.xr.origin.global_transform * held_at[view]
		camera.environment = head.environment
		camera.cull_mask = head.cull_mask
		var lens := interface.get_projection_for_view(view, pixels.x / maxf(pixels.y, 1.0), head.near, head.far)
		# (a lens off its middle: its height at the near plane, and how far its middle is off there)
		var high := 2.0 * head.near / lens.y.y
		camera.keep_aspect = Camera3D.KEEP_HEIGHT
		camera.set_frustum(high, Vector2(lens.z.x * head.near / lens.x.x, lens.z.y * head.near / lens.y.y), head.near, head.far)


## How far the headset's own eyes are off where they began, as the last picture was drawn (drift)
func drifted() -> void:
	var interface := XRServer.primary_interface
	var origin: Transform3D = main.xr.origin.global_transform
	for view in held_at.size():
		var off: Transform3D = held_at[view].affine_inverse() * (origin.affine_inverse() * interface.get_transform_for_view(view, origin))
		drift[0] = maxf(drift[0], off.origin.length() / main.xr.head.near)
		drift[1] = maxf(drift[1], rad_to_deg(off.basis.orthonormalized().get_rotation_quaternion().get_angle()))


## A picture's hash, to compare it by without keeping it
func hashed(image: Image) -> PackedByteArray:
	var hashing := HashingContext.new()
	hashing.start(HashingContext.HASH_SHA256)
	hashing.update(image.get_data())
	return hashing.finish()


## The next frame's picture: the window's, or in a headset both eyes' side by side (eye_pictures.gd: the viewport's
## texture has none of a headset's frames)
func picture() -> Image:
	await get_tree().process_frame
	if main.xr != null:
		if held_at.is_empty():
			hold()
			# (a new camera's first pictures are drawn by Godot's stand-in shaders till its own are compiled)
			if hold_eyes:
				await get_tree().create_timer(SETTLE).timeout
		if eye_pictures == null and not hold_eyes:
			eye_pictures = EyePictures.new()
			eye_pictures.on(get_viewport())
		var both: Array[Image] = []
		if hold_eyes:
			await RenderingServer.frame_post_draw
			for eye in held:
				both.append(eye.get_viewport().get_texture().get_image())
		else:
			both = await eye_pictures.take()
		drifted()
		var joined := Image.create(both[0].get_width() * both.size(), both[0].get_height(), false, both[0].get_format())
		for eye in both.size():
			joined.blit_rect(both[eye], Rect2i(Vector2i.ZERO, both[eye].get_size()), Vector2i(eye * both[0].get_width(), 0))
		return joined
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
	var floor_most := 0.0
	var floor_sums := [0.0, 0.0]
	# How far the drone came down: the levels of the world it passed, and the times its height halved in the frames that
	# passed none. (Its height jumps up as it passes one, the map its own copy's size again. Told by the height alone, a
	# Penrose map's jump, 1.6 times, less a slow frame's way down, was taken for the drone's own climb)
	var halved := 0.0
	var passed := 0
	var fell_from: float = absf(main.map.height())
	var level_from := world_level()
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame
		var height: float = absf(main.map.height())
		var level := world_level()
		passed += level - level_from
		if level == level_from and height > 0.0 and fell_from > 0.0:
			halved += log(fell_from / height) / log(2.0)
		fell_from = height
		level_from = level
		var now: PackedFloat64Array = main.map.frames_view_stats()
		if now[8] > 0.0:
			least = minf(least, now[9] / now[8])
			shares += now[9] / now[8]
			frames += 1
			most_written = maxf(most_written, now[8])
		if main.map.has_method("floor_view_stats"):
			var floor: PackedFloat64Array = main.map.floor_view_stats()
			floor_most = maxf(floor_most, floor[3])
			floor_sums[0] += floor[6]
			floor_sums[1] += floor[5]
	var stats: PackedFloat64Array = main.map.frames_view_stats()
	print("FRAMES VIEW choosing: %d frames, %.3f ms a frame (the longest %.2f), %.1f chunks sent again a frame (%.0f kB), %.1f levels chosen again a frame; pieces drawn of up to %d written: %.0f%% on average, %.0f%% at the least" % [stats[0], stats[1] / maxf(stats[0], 1.0), stats[2], stats[4] / maxf(stats[0], 1.0), 4.0 * stats[5] / maxf(stats[0], 1.0) / 1000.0, stats[6] / maxf(stats[0], 1.0), most_written, 100.0 * shares / maxf(frames, 1.0), 100.0 * least])
	var problems: Array[String] = []
	print("FRAMES VIEW the drone's way down: %d levels of the world passed in %d s, its height halved %.1f times between them" % [passed, flight, halved])
	if diving and main.camera.dive > 0.0 and passed < 2 and halved < 1.0:
		problems.append("the drone was to dive and didn't")
	if stats[11] > 0.0:
		problems.append("%d pieces in a view weren't drawn" % stats[11])
	eyes(stats, problems)
	if main.map.has_method("floor_view_stats"):
		var floor: PackedFloat64Array = main.map.floor_view_stats()
		print("FRAMES VIEW the floor's built levels: up to %d pieces, %.0f%% of their triangles drawn over the flight; choosing %.3f ms a frame (the longest %.2f), %.1f writes of %.1f kB in all a frame (%.0f kB the most); each eye by itself reached %d and %d pieces, %d and %d of them not drawn" % [floor_most, 100.0 * floor_sums[0] / maxf(floor_sums[1], 1.0), floor[1] / maxf(floor[0], 1.0), floor[2], floor[7] / maxf(floor[0], 1.0), floor[8] / maxf(floor[0], 1.0) / 1000.0, floor[9] / 1000.0, floor[10], floor[12], floor[11], floor[13]])
		if floor[11] + floor[13] > 0.0:
			problems.append("%d pieces of the floor in an eye's own view weren't drawn" % (floor[11] + floor[13]))
	if (frames == 0 or least >= 1.0) and not main.frames_whole:
		problems.append("nothing was ever left out")
	if stats[7] > 0:
		problems.append("the view stopped reaching the frames %d times" % stats[7])
	print("FRAMES VIEW %s: a flight of %d s, every frame's choosing checked a piece at a time%s" % ["PASS" if problems.is_empty() else "FAIL", flight, "" if problems.is_empty() else ": " + "; ".join(problems)])
	await leave()


## The level of its world the drone is in (trace(): "n 12" on a surface, "2^12" on a sphere)
func world_level() -> int:
	var found := level_told.search(str(main.map.trace()))
	return int(found.get_string(1)) if found != null else 0


## The app ended, a little after the last lines are printed: quit at once, the headset's log can lose them
func leave() -> void:
	await get_tree().create_timer(1.0).timeout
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
		await leave()
		return
	if main.xr != null and size != 1.0:
		XRServer.primary_interface.render_target_size_multiplier = size
		for i in range(10):
			await get_tree().process_frame
	facing = camera.global_transform.basis.orthonormalized()
	from = camera.global_transform.origin
	# (with Head Moves Drone on, the head's tracking, never quite still, moved the drone, and the held cameras with it:
	# all 40 views of --held-eyes differed in the headset, 23 December 2026, as they do with everything drawn both
	# times. The head's place is held as it was, for the drone)
	if main.xr != null and main.xr.following:
		main.xr.test_follow = main.xr.follow_at
	# (every face from both sides, both times: with everything drawn they are (no eyes given), and where a beam's faces
	# meet, a pixel or so a view goes by whether the one turned away is there. frames_inside.gd compares that)
	if main.map.has_method("set_frames_both"):
		main.map.set_frames_both(true)
	turning = true
	var list := views()
	if only > 0 and only < list.size():
		# (spread over them all, the first kept: the way the drone faces)
		var some: Array[Array] = []
		for i in range(only):
			some.append(list[i * list.size() / only])
		list = some
	# (each picture's hash, not the picture: a headset's two eyes at full size are 70 MB a view, 30 GB over the views,
	# and Android stops the app long before; a view whose hashes differ is drawn again with the pieces left out, to
	# count its pixels)
	var cut: Array[PackedByteArray] = []
	main.map.set_frames_view_check(true)
	var before: PackedFloat64Array = main.map.frames_view_stats()
	var least := 1.0
	var shares := 0.0
	var triangles := [0, 0]
	# (the floor's built levels' pieces outside the view: floor_view.rs. Each left out in the first view it's outside,
	# so that each picture is drawn in the frame that wrote its own pieces' indices)
	var floored: bool = main.map.has_method("floor_view_stats")
	var floor_pieces := [0.0, 0.0]
	var floor_triangles := [0.0, 0.0]
	var floor_before: PackedFloat64Array = main.map.floor_view_stats() if floored else PackedFloat64Array()
	if floored:
		main.map.set_floor_view_at_once(true)
	for view in list:
		cut.append(hashed(await look(view)))
		if cut.size() == 1:
			triangles[0] = RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_PRIMITIVES_IN_FRAME)
			if floored:
				var ahead: PackedFloat64Array = main.map.floor_view_stats()
				print("FRAMES VIEW the floor the way the drone faces: %d of its %d pieces drawn, %d of %d triangles" % [ahead[4], ahead[3], ahead[6], ahead[5]])
		var now: PackedFloat64Array = main.map.frames_view_stats()
		var share: float = now[9] / maxf(now[8], 1.0)
		least = minf(least, share)
		shares += share
		if floored:
			var floor: PackedFloat64Array = main.map.floor_view_stats()
			floor_pieces[0] += floor[4]
			floor_pieces[1] += floor[3]
			floor_triangles[0] += floor[6]
			floor_triangles[1] += floor[5]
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
		if hashed(whole) == cut[i]:
			continue
		main.frames_whole = false
		for k in range(3):
			await get_tree().process_frame
		var again := await look(list[i])
		main.frames_whole = true
		for k in range(3):
			await get_tree().process_frame
		var a := whole.get_data()
		var b := again.get_data()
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
			again.save_png("%s/%d_cut.png" % [out, i])
	if main.xr != null:
		print("FRAMES VIEW the headset's own eyes were off where they began by %.6f near distances and %.6f degrees at the most as a picture was drawn; the pictures are %s" % [drift[0], drift[1], "held cameras', still however far that is" if hold_eyes else "those eyes' own: they compare only if it's 0 (--held-eyes)"])
	var last: PackedFloat64Array = main.map.frames_view_stats()
	# The floor as it was before its levels were laid in pieces (--floor-both: each build's mesh uploaded that way too):
	# each view drawn with its polygons in the order they were built in, then in pieces, all of them. Without the
	# frames: Godot's order for their chunks goes by the meshes it draws with them (a pixel here and there where two of
	# the frames' faces are in one place: nothing of the floor's)
	var plain_differing := -1
	var plain_pixels := 0
	var plain_most := 0
	var plain_allowed := SEAMS_LEAST
	var lost: Array = [[], 0]
	if floored and "--floor-both" in Args.user():
		var levels: Array[MeshInstance3D] = []
		for child in main.map.get_children():
			if child is MeshInstance3D and child.visible and child.mesh is ArrayMesh:
				levels.append(child)
		lost = missing(levels)
		var hidden: Array[Node3D] = []
		for child in main.map.get_children():
			if child is Node3D and not (child is MeshInstance3D) and child.visible and child.find_children("*", "MultiMeshInstance3D", true, false).size() > 0:
				child.visible = false
				hidden.append(child)
		plain_differing = 0
		for i in range(list.size()):
			main.map.set_floor_plain(true)
			var plain := await look(list[i])
			main.map.set_floor_plain(false)
			var parts := await look(list[i])
			plain_allowed = maxi(SEAMS_LEAST, int(SEAMS * plain.get_width() * plain.get_height()))
			if plain.get_data() != parts.get_data():
				plain_differing += 1
				var a := plain.get_data()
				var b := parts.get_data()
				var step: int = a.size() / (plain.get_width() * plain.get_height())
				var pixels := 0
				for k in range(0, a.size(), step):
					if a[k] != b[k] or a[k + 1] != b[k + 1] or a[k + 2] != b[k + 2]:
						pixels += 1
				plain_pixels += pixels
				plain_most = maxi(plain_most, pixels)
				if out != "" and plain_differing <= 3:
					DirAccess.make_dir_recursive_absolute(out)
					plain.save_png("%s/%d_plain.png" % [out, i])
					parts.save_png("%s/%d_parts.png" % [out, i])
		for node in hidden:
			node.visible = true
	# The frames laid out anew under a view: the picture of the frame they're written in, then with everything drawn
	# (one after the other: the chunks' room and Godot's order for them go by what was written before, so two rounds
	# of writes wouldn't compare)
	var relaid := 0
	var details := [2.0, 0.5, 4.0, 1.0, 3.0]
	for i in range(details.size()):
		main.frames_whole = false
		turn = list[(40 * i + 7) % list.size()][0]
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
	var checked: PackedFloat64Array = main.map.frames_view_stats()
	if checked[11] > 0.0:
		problems.append("%d pieces in a view weren't drawn" % checked[11])
	eyes(checked, problems)
	if floored:
		var floor: PackedFloat64Array = main.map.floor_view_stats()
		var floor_looks: float = maxf(floor[0] - floor_before[0], 1.0)
		print("FRAMES VIEW the floor's built levels: %.0f pieces and %.0f triangles a view, of them drawn %.0f%% and %.0f%% on average; choosing %.3f ms a frame (the longest %.2f); %.1f writes of %.1f kB in all a frame; each eye by itself reached %d and %d pieces, %d and %d of them not drawn; %s" % [floor_pieces[1] / list.size(), floor_triangles[1] / list.size(), 100.0 * floor_pieces[0] / maxf(floor_pieces[1], 1.0), 100.0 * floor_triangles[0] / maxf(floor_triangles[1], 1.0), (floor[1] - floor_before[1]) / floor_looks, floor[2], (floor[7] - floor_before[7]) / floor_looks, (floor[8] - floor_before[8]) / floor_looks / 1000.0, floor[10], floor[12], floor[11], floor[13], "not drawn plain (no --floor-both)" if plain_differing < 0 else "drawn plain as before, %d views differ, by %d pixels in all and %d at the most (where polygons overlap)" % [plain_differing, plain_pixels, plain_most]])
		if floor[11] + floor[13] > 0.0:
			problems.append("%d pieces of the floor in an eye's own view weren't drawn" % (floor[11] + floor[13]))
		# (where two polygons overlap the other one may show: a few pixels a view. More is
		# something of the floor missing or out of place.)
		if plain_differing >= 0:
			print("FRAMES VIEW the floor's built levels, their triangles in pieces against those drawn plain: %d compared, %d levels differ" % [lost[1], lost[0].size()])
			problems.append_array(lost[0])
			# (a map whose floor is all patches or supertiles has no built level: the flat map GitHub's Mac flies here)
			if lost[1] == 0 and floor_pieces[1] > 0.0:
				problems.append("no triangle of the floor's was compared")
		if plain_most > plain_allowed:
			problems.append("a view differs from the floor drawn plain by %d pixels (%d allowed)" % [plain_most, plain_allowed])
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
	await leave()
