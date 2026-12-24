extends Node
## Endless rooms flown (main.gd --map=res://maps/rooms.rooms.json --test=res://tests/rooms_flight.gd, in a window:
## headless Godot draws nothing; tools/rooms_map.py makes the map). Six legs, every frame watched (no error logged, the
## nearest beam's distance a number over 0 that changes no faster than the drone moves, the drone's size within the
## scene's limits):
## - the windows: the drone put HAIR this side of a wall and then the other, off the window's middle; the two pictures
##   the same but for a few pixels on edges (UNLIKE of them at most), the room's address one longer;
## - the lines (the panel's Cavity, lines.gd; the screen's renderer only): in the fog as what they're on, however much
##   nearer it's drawn than it is. Each line's strength from two pictures without the fog, the fog there from two without
##   the lines, and the picture with both must be what the two make together (LINE_OFF at the most, on average);
## - round a beam: at a steady distance, from the first room through three others and back into it, by the address, with
##   the same distance kept all the way (the flat place the core has the drone at ends up somewhere else: in curved space
##   the round is longer);
## - by the sticks: FLIGHT s steered from window to window, never the way it came, through ROOMS rooms at least, then
##   straight at a beam at full throttle for RAM s, which it must never reach; a second node follows the flight's states
##   (flight_state(), follow()) and must be in the same place as drawn, and between two of them where the blend has it;
## - clicks: from VIEWS views, a click selects a beam where the middle of the picture is one, and only where one's there;
##   at one some way off orbit goes round it once, through other rooms, as far from it and looking at it all the way, and
##   is back where it began; zoom goes straight to it; and a second node that follows has the same one;
## - home: from places some rooms off, each way round, the way home is the line it came by, and the HUD's mark is drawn
##   that way from the middle, or on the place; in the first room there's none.
## --only=windows, lines, round, sticks, clicks or home flies that leg alone; --shots=<folder> saves the windows' pictures
## and home's. Prints each leg, the sticks' frame rate, then ROOMS PASS or FAIL, and quits.

const Args := preload("res://args.gd")

const HAIR := 1e-5
const UNLIKE := 0.001
const LINE_OFF := 0.01
const ROUND_AT := 3.0
## How far off a place between two frames may be (m)
const BETWEEN_OFF := 0.002
const ROUND_STEP := 0.1
## How many ways it clicks
const VIEWS := 40
const FLIGHT := 12.0
const RAM := 3.0
const ROOMS := 6
## The speed it's steered at (its own meters a second)
const SPEED := 25.0


## Godot's errors while it flies (any error, or a warning of the node's)
class Errors extends Logger:
	var lock := Mutex.new()
	var found := PackedStringArray()

	func _log_error(function: String, file: String, line: int, code: String, rationale: String, _editor_notify: bool,
			error_type: int, _script_backtraces: Array) -> void:
		var text := "%s %s:%d %s %s" % [function, file, line, code, rationale]
		if error_type != Logger.ERROR_TYPE_WARNING or text.contains("ErRooms"):
			lock.lock()
			found.append(text)
			lock.unlock()

	func _log_message(message: String, error: bool) -> void:
		if error:
			lock.lock()
			found.append(message.strip_edges())
			lock.unlock()


var main: Node
var map: Node
## A second node, which follows the flight's states
var follower: Node3D
var errors := Errors.new()
var failed := false
var shots := ""
var only := ""


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--shots="):
			shots = argument.trim_prefix("--shots=")
		elif argument.begins_with("--only="):
			only = argument.trim_prefix("--only=")
	OS.add_logger(errors)
	run()


func check(good: bool, what: String) -> void:
	if not good:
		failed = true
		print("  WRONG: " + what)


func run() -> void:
	for k in 3:
		await get_tree().process_frame
	map = main.map
	main.show_text(false)
	main.hud.visible = false
	# (the drone flown by this test alone)
	main.camera.set_process(false)
	if map == null or not map.has_method("windows") or map.height() <= 0.0:
		check(false, "no rooms loaded: %s" % main.map_path)
	else:
		if only in ["", "windows"]:
			await windows()
		if only in ["", "lines"] and main.lines_on("cavity", map):
			await lines()
		if only in ["", "round"]:
			await round_a_beam()
		if only in ["", "sticks"]:
			await sticks()
		# (last: Auto Deselect lets go of the beams, and sets the scene's own config)
		if only in ["", "clicks"]:
			await clicks()
		if only in ["", "home"]:
			await home()
	errors.lock.lock()
	for text in errors.found:
		check(false, "an error logged: " + text)
	errors.lock.unlock()
	print("ROOMS %s" % ("FAIL" if failed else "PASS"))
	get_tree().quit(1 if failed else 0)


func picture() -> Image:
	for k in 2:
		await get_tree().process_frame
	await RenderingServer.frame_post_draw
	return get_viewport().get_texture().get_image()


## Put this far along a straight line from the first room's middle, and whether that's still in the first room
func put(at: Vector3) -> bool:
	map.put(at)
	return map.windows().is_empty()


func windows() -> void:
	main.camera.global_transform.basis = map.camera_basis()
	for wall in [0, 3]:
		put(Vector3.ZERO)
		var way: Vector3 = map.window(wall)
		var aside := way.cross(Vector3(0.3, 0.5, 0.7)).normalized() * 0.15 * way.length()
		# Where along the way the wall is, by halving
		var near := 0.5
		var far := 1.5
		for k in 40:
			var middle := (near + far) / 2.0
			if put(way * middle + aside):
				near = middle
			else:
				far = middle
		var pictures: Array[Image] = []
		for side in [-HAIR, HAIR]:
			var first := put(way * (near if side < 0.0 else far) + aside + way.normalized() * side)
			check(first == (side < 0.0), "this side of wall %d or the other" % wall)
			check(map.windows().size() == (0 if side < 0.0 else 1), "%d windows away" % map.windows().size())
			pictures.append(await picture())
			if shots != "":
				DirAccess.make_dir_recursive_absolute(shots)
				pictures[-1].save_png("%s/window_%d_%s.png" % [shots, wall, "before" if side < 0.0 else "after"])
		var a := pictures[0].get_data()
		var b := pictures[1].get_data()
		var unlike := 0
		var colors := {}
		for i in range(0, a.size() - 3, 3):
			if absi(a[i] - b[i]) > 8 or absi(a[i + 1] - b[i + 1]) > 8 or absi(a[i + 2] - b[i + 2]) > 8:
				unlike += 1
			if i % 21 == 0:
				colors[(a[i] >> 2) << 16 | (a[i + 1] >> 2) << 8 | (a[i + 2] >> 2)] = true
		var share := 3.0 * unlike / a.size()
		print("through window %d: %.4f%% of the pixels unlike, %d colors, %s" % [wall, 100.0 * share, colors.size(), map.stats()])
		check(share <= UNLIKE, "the picture changes in a window")
		check(colors.size() > 16, "nothing drawn")


func lines() -> void:
	put(Vector3.ZERO)
	main.camera.global_transform.basis = map.camera_basis()
	var pictures := {}
	for fog in [true, false]:
		main.ui.change("app", "fog", fog)
		for cavity in [true, false]:
			main.ui.change("app", "cavity", cavity)
			await picture()
			pictures[[fog, cavity]] = await picture()
	main.ui.change("app", "fog", true)
	main.ui.change("app", "cavity", true)
	# In blue, by how much of a thing's own light the fog leaves: the sky's is the most, so most things are far from it
	var sky: float = map.sky()["color"].b
	var off := [0.0, 0.0, 0.0]
	var strong := [0.0, 0.0, 0.0]
	var count := [0, 0, 0]
	var size: Vector2i = pictures[[true, true]].get_size()
	for y in range(0, size.y, 2):
		for x in range(0, size.x, 2):
			var seen := func(fog: bool, cavity: bool) -> float:
				return pictures[[fog, cavity]].get_pixel(x, y).srgb_to_linear().b
			var clear: float = seen.call(false, false)
			var light: float = seen.call(false, true) / maxf(clear, 1e-4)
			if absf(light - 1.0) < 0.08 or absf(clear - sky) < 0.15:
				continue
			var plain: float = seen.call(true, false)
			var left := (plain - sky) / (clear - sky)
			var lined: float = seen.call(true, true)
			var which := clampi(int(left * 3.0), 0, 2)
			off[which] += lined - (clear * left * light + sky * (1.0 - left))
			strong[which] += absf(lined - plain)
			count[which] += 1
	for k in 3:
		var many := maxi(1, count[k])
		print("the lines where %d to %d%% of a thing's light is left: %d pixels, %.4f strong, %+.4f off" % [
			100 * k / 3, 100 * (k + 1) / 3, count[k], strong[k] / many, off[k] / many])
		check(count[k] > 100, "hardly any lines")
		check(absf(off[k] / many) < LINE_OFF, "the lines take another fog than the beams")


func round_a_beam() -> void:
	# Toward the nearest beam from the middle, then about it: always square to the way there and to its line
	put(Vector3.ZERO)
	map.fly(-map.up() * (map.height() - ROUND_AT), 0.0)
	await get_tree().process_frame
	# (the beam's line: the one way of all square to up() along which up() doesn't change)
	var up: Vector3 = map.up()
	var line := Vector3.ZERO
	var least := INF
	var aside := up.cross(Vector3.RIGHT if absf(up.x) < 0.9 else Vector3.UP).normalized()
	for k in 45:
		var way := aside.rotated(up, PI * k / 45.0)
		map.fly(way * 0.01, 0.0)
		await get_tree().process_frame
		var turned: float = map.up().angle_to(up)
		map.fly(-way * 0.01, 0.0)
		await get_tree().process_frame
		if turned < least:
			least = turned
			line = way
	var passed := [map.windows().duplicate()]
	var flown := 0.0
	var worst := 0.0
	while flown < 200.0 and passed.size() < 5:
		up = map.up()
		map.fly(line.cross(up).normalized() * ROUND_STEP - up * (map.height() - ROUND_AT), 0.0)
		flown += ROUND_STEP
		await get_tree().process_frame
		worst = maxf(worst, absf(map.height() - ROUND_AT))
		if map.windows() != passed[-1]:
			passed.append(map.windows().duplicate())
	print("round a beam %.1f m off: rooms %s after %.1f m, never over %.3f m nearer or farther" % [ROUND_AT, passed, flown, worst])
	check(passed.size() == 5 and passed[4].is_empty(), "not back in the first room")
	check(worst < 0.05, "the round isn't smooth")


## The drone turned where it is by random turns of its sticks, and the view with it
func look_about(random: RandomNumberGenerator) -> void:
	for turn in ["yaw", "pitch", "roll"]:
		var by := random.randf_range(-1.0, 1.0)
		for k in 30:
			map.fly_controls(PackedFloat64Array(), {turn: by}, 1.0 / 60.0)
	for k in 3:
		map.fly_controls(PackedFloat64Array(), {}, 1.0 / 60.0)
	map.put(Vector3(1.0, 2.0, -0.5))
	main.camera.global_transform.basis = map.camera_basis()


## The way to orbit's pivot as the camera has it
func seen_pivot() -> Vector3:
	return map.camera_basis().inverse() * Vector3(map.hud()["pivot"])


func clicks() -> void:
	# (as big as it can be: zoom ends at the least size, wherever it is by then)
	put(Vector3.ZERO)
	for k in 1200:
		if map.drone_scale() > 0.9:
			break
		map.fly_controls(PackedFloat64Array(), {"scale": 1.0}, 1.0 / 60.0)
	check(map.drone_scale() > 0.9, "the drone's still x%.4f" % map.drone_scale())
	main.ui.change("app", "fog", false)
	var random := RandomNumberGenerator.new()
	random.seed = 5
	var sky: Color = map.sky()["color"].linear_to_srgb()
	# (a click takes a beam this near the middle: rooms.rs's POINTED, in pixels, and one more)
	var reach := 1 + ceili(0.003 * main.hud.focal())
	var all := (2 * reach + 1) * (2 * reach + 1)
	var solid := 0
	var none := 0
	for k in VIEWS:
		look_about(random)
		map.select_center()
		var away: float = map.picked_away()
		check((away >= 0.0) == (map.selected_name() != ""), "a point %.1f m off, and selected: %s" % [away, map.selected_name()])
		var image := await picture()
		var beams := 0
		for y in range(-reach, reach + 1):
			for x in range(-reach, reach + 1):
				var at := image.get_pixelv(image.get_size() / 2 + Vector2i(x, y))
				beams += int(Vector3(at.r - sky.r, at.g - sky.g, at.b - sky.b).length() > 0.1)
		solid += int(beams == all)
		none += int(away < 0.0)
		check(beams < all or away >= 0.0, "a click at a beam picks none")
		check(beams > 0 or away < 0.0, "a click at the sky picks one %.1f m off" % away)
		map.click_released()
		check(map.picked_away() < 0.0 and map.selected_name() == "", "the click let go, and a point's still picked")
	main.ui.change("app", "fog", true)
	print("clicks: %d of %d at beams that fill the middle, %d pick none" % [solid, VIEWS, none])
	check(solid > 1 and none > 3, "too few of one kind")
	var away := -1.0
	while away < 20.0 or away > 35.0:
		look_about(random)
		map.select_center()
		away = map.picked_away()
	# (no picture's looked at from here on: drawn by a processor, orbit's 1,400 frames take 5 minutes and more)
	get_viewport().disable_3d = RenderingServer.get_video_adapter_type() == RenderingDevice.DEVICE_TYPE_CPU
	await orbit(away)
	get_viewport().disable_3d = false


## Zoomed by so much of the control for so many frames (some of them drawn); how near a beam it came
func zoom(by: float, frames: int) -> float:
	var least := INF
	for k in frames:
		map.fly_controls(PackedFloat64Array(), {"zoom": by}, 1.0 / 60.0)
		if k % 15 == 14:
			main.camera.global_transform.basis = map.camera_basis()
			await get_tree().process_frame
			least = minf(least, map.height())
	return least


## Orbit, by the pitch, till the drone has turned so far (radians), slower at the end; each drawn frame, watched() is
## called. How far it turned
func go_round(whole: float, watched := func() -> void: pass) -> float:
	var turned := 0.0
	var speed := 0.1
	# (selected as of a step before: else the sticks turn the drone where it is for one more)
	map.fly_controls(PackedFloat64Array(), {}, 1.0 / 60.0)
	for k in 6000:
		var before: Basis = map.camera_basis()
		map.fly_controls(PackedFloat64Array(), {"orbit": 1.0, "pitch": clampf(0.5 * (whole - turned) / speed, 0.02, 0.4)}, 1.0 / 60.0)
		var step := Quaternion(before.inverse() * map.camera_basis()).get_angle()
		turned += step
		speed = maxf(speed, step)
		if k % 10 == 0:
			main.camera.global_transform.basis = map.camera_basis()
			await get_tree().process_frame
			watched.call()
		if whole - turned < 1e-3:
			break
	await get_tree().process_frame
	return turned


## Round the point picked, so far off: the drone turns by the cosh of how far that is (in bend radii) for each radian
## round it
func orbit(away: float) -> void:
	var whole := TAU * cosh(away / map.drawn_bent().x)
	var basis: Basis = map.camera_basis()
	var windows: Array = range(12).map(func(w: int) -> Vector3: return basis.inverse() * map.window(w))
	var rooms := {}
	# (how much nearer or farther it came, the pivot in view, and how far that slipped: from the second frame, since the
	# map knows of orbit from the frame after it's switched on)
	var worst := [0.0]
	var pivot := [Vector3.ZERO]
	var slipped := [0.0]
	var turned: float = await go_round(whole, func() -> void:
		rooms[map.windows()] = true
		worst[0] = maxf(worst[0], absf(map.picked_away() - away))
		if rooms.size() > 1:
			slipped[0] = maxf(slipped[0], seen_pivot().distance_to(pivot[0]))
		else:
			pivot[0] = seen_pivot())
	var back := 0.0
	for w in 12:
		back = maxf(back, (map.camera_basis().inverse() * map.window(w)).distance_to(windows[w]))
	print("round a beam %.1f m off by orbit: %.1f radians of turning, %d rooms, never over %.4f m nearer or farther, the pivot slipped by %.4f in view, %.3f m off where it began" % [
		away, turned, rooms.size(), worst[0], slipped[0], back])
	check(pivot[0].normalized().distance_to(Vector3.FORWARD) < 0.005, "the pivot's not where the view points: %s" % pivot[0])
	check(slipped[0] < 0.01, "the pivot slips in view")
	check(worst[0] < 0.01 and rooms.size() > 2, "orbit isn't round the point")
	# (by 0.1% of the way round, for the turn each frame is told by)
	check(back < 0.5, "not back where it began")
	await zoom(-1.0, 60)
	var nearer: float = map.picked_away()
	await zoom(1.0, 60)
	print("zoomed one way and the other: %.2f m off it, then %.2f" % [nearer, map.picked_away()])
	check(absf(nearer - away) > 1.0, "zoom doesn't go to it")
	# All the way in to it, and from behind the beam it's on: the beam must stop the drone
	for behind: bool in [false, true]:
		if behind:
			await zoom(1.0, 900)
			await go_round(PI * cosh(map.picked_away() / map.drawn_bent().x))
		var least: float = await zoom(-1.0, 1200)
		print("zoomed all the way in%s: %.4f m off it, %.4f off a beam, never nearer than %.4f, the drone x%.4f" % [
			" from behind" if behind else "", map.picked_away(), map.height(), least, map.drone_scale()])
		check(least > 0.0 and map.height() < 0.5 and map.selected_name() != "", "zoomed into a beam")
		check((map.picked_away() > 0.5) == behind, "not zoomed to the point")
	var watcher: Node3D = ClassDB.instantiate("ErRooms")
	watcher.map_path = map.map_path
	watcher.visible = false
	add_child(watcher)
	var said: String = watcher.follow(map.flight_state())
	watcher.notification(NOTIFICATION_PROCESS)
	check(said == "" and absf(watcher.picked_away() - map.picked_away()) < 1e-6, "a follower has a point %.2f m off: %s" % [watcher.picked_away(), said])
	watcher.queue_free()


func home() -> void:
	put(Vector3(1.0, 2.0, -0.5))
	check(map.way_home() == Vector3.ZERO, "a way home in the first room")
	var shown: bool = main.hud.visible
	main.hud.visible = true
	await picture()
	check(not main.hud.home.visible, "home's mark in the first room")
	var bend: float = map.drawn_bent().x
	var kinds := {true: 0, false: 0}
	for toward: Vector3 in [Vector3(0, 0, -1), Vector3(0, 0, 1), Vector3(1, 0, 0), Vector3(-1, 0.2, 0.1), Vector3(0, 1, 0), Vector3(0.1, -1, -0.5), Vector3(0.08, 0.1, -1)]:
		for far: float in [30.0, 200.0, 4000.0]:
			# (away from there, so home is toward)
			var way: Vector3 = (map.camera_basis() * toward).normalized()
			put(-way * far)
			main.camera.global_transform.basis = map.camera_basis()
			var home: Vector3 = map.way_home()
			check(home.distance_to(way * bend * tanh(far / bend)) < 1e-3, "home, %.0f m off, along %s, not %s" % [far, home, way])
			var image := await picture()
			# (main.gd hides the HUD for a frame, for the map list's picture of the map)
			while not main.hud.visible:
				image = await picture()
			var mark: Node2D = main.hud.home
			var aside: Vector2 = mark.position - main.hud.size / 2.0
			var near: bool = -toward.normalized().z > cos(atan(main.hud.HOME_RING))
			kinds[near] += 1
			check(mark.visible and main.hud.home_near == near, "home %s: %s" % [toward, "an arrow" if near else "a house"])
			if Vector2(toward.x, toward.y).length() > 0.0:
				check(absf(aside.angle_to(Vector2(toward.x, -toward.y))) < 0.01, "home toward %s: its mark at %s" % [toward, aside])
			check(aside.length() < main.hud.HOME_RING * main.hud.focal() + 0.5, "its mark %s off" % aside)
			# (it's of its color in the middle, and an arrow farther out too, toward its tip)
			var color: Color = main.hud.HOME_COLOR
			for out: float in [0.0] if near else [0.0, 0.5]:
				var there: Vector2 = mark.position + aside.normalized() * out * main.hud.HOME_SIZE * main.hud.focal()
				var pixel := image.get_pixelv(Vector2i(there))
				check(Vector3(pixel.r - color.r, pixel.g - color.g, pixel.b - color.b).length() < 0.05, "its mark isn't drawn: %s there" % pixel)
			if shots != "":
				image.save_png("%s/home_%s_%d.png" % [shots, toward, far])
	print("home: %d houses, %d arrows" % [kinds[true], kinds[false]])
	main.hud.visible = shown


## The sticks (their effects, -1 to 1) that turn the drone, which looks the way it's pushed, and push it so that it
## comes to fly along way at SPEED
func steer(way: Vector3) -> Dictionary:
	var push: Vector3 = (way.normalized() * SPEED - map.velocity()) / 0.4
	var seen: Vector3 = map.camera_basis().inverse() * push.normalized()
	# (what's behind it: turned to as fast as what's square to it)
	var aside := Vector2(seen.x, seen.y)
	if seen.z > 0.0:
		aside = aside.normalized() if aside.length() > 0.01 else Vector2.RIGHT
	return {
		"roll": clampf(1.5 * aside.x, -1.0, 1.0), "pitch": clampf(1.5 * aside.y, -1.0, 1.0),
		"throttle": clampf(push.length() / 60.0, 0.0, 1.0) * maxf(0.0, -seen.z),
	}


## The window ahead to fly through next: one of the three most ahead, in turn, never the one just come through
func next_window(come: int, count: int) -> int:
	var ahead: Vector3 = map.velocity() if map.velocity().length() > 1.0 else -map.camera_basis().z
	var ways := []
	for wall in 12:
		if wall != come and map.window(wall) != Vector3.ZERO:
			ways.append([-map.window(wall).normalized().dot(ahead.normalized()), wall])
	ways.sort()
	return ways[count % 3][1]


## The follower between two of the pilot's frames, as a watcher's picture has it (ErFlight.blend()): at none of the way
## it's at the first's place, in its room, though it's told the second's; and each quarter of the way takes it a quarter
## of what was flown, by the way to a window of the room, or, with a window crossed between the two, by the nearest beam,
## which gets no more than that nearer or farther
func between(before: String, after: String) -> void:
	var at := func(share: float) -> Array:
		var state: String = ClassDB.class_call_static("ErFlight", "blend", before, after, share) if share < 1.0 else after
		var said: String = follower.follow(state)
		check(said == "", "following between two: " + said)
		follower.notification(NOTIFICATION_PROCESS)
		return [follower.trace(), follower.windows(), follower.window(0), follower.height()]
	check(follower.follow(before) == "", "the flight's own state not followed")
	follower.notification(NOTIFICATION_PROCESS)
	var first: String = follower.trace()
	var rooms: PackedInt32Array = follower.windows()
	var way: Vector3 = follower.window(0)
	var places := [0.0, 0.25, 0.5, 0.75, 1.0].map(at)
	check(places[0][1] == rooms and places[0][2].distance_to(way) < BETWEEN_OFF,
		"none of the way from %s is at %s" % [first, places[0][0]])
	var flown: float = map.velocity().length() * map.drone_scale() / 60.0
	for quarter in [1, 2, 3, 4]:
		var place: Array = places[quarter]
		if places[0][1] == places[4][1]:
			var off: float = place[2].distance_to(places[0][2].lerp(places[4][2], quarter / 4.0))
			check(off < BETWEEN_OFF, "%d quarters from %s to %s: %.4f m off" % [quarter, first, places[4][0], off])
		var nearer: float = absf(place[3] - places[quarter - 1][3])
		check(nearer < flown / 4.0 + BETWEEN_OFF, "%.4f m nearer or farther in a quarter of %.4f m" % [nearer, flown])


func sticks() -> void:
	put(Vector3(1.0, 2.0, -0.5))
	follower = ClassDB.instantiate("ErRooms")
	follower.map_path = map.map_path
	follower.visible = false
	add_child(follower)
	var began := Time.get_ticks_msec()
	var t := 0.0
	var frames := 0
	var last: float = map.height()
	var room := []
	var passed := 0
	var aim := next_window(-1, 0)
	var most_windows := 0
	var low := INF
	var rammed := INF
	var small := INF
	var sudden := 0.0
	var before: String = map.flight_state()
	while t < FLIGHT + RAM and not failed:
		var dt := 1.0 / 60.0
		t += dt
		frames += 1
		if t < FLIGHT:
			map.fly_controls(PackedFloat64Array(), steer(map.window(aim)), dt)
		else:
			var keys := steer(-map.up())
			keys["throttle"] = 1.0
			map.fly_controls(PackedFloat64Array(), keys, dt)
		main.camera.global_transform.basis = map.camera_basis()
		await get_tree().process_frame
		var crossed := Array(map.windows()) != room
		if crossed:
			var now := Array(map.windows())
			passed += 1
			aim = next_window(aim, passed)
			check(absi(now.size() - room.size()) <= 1, "from room %s to %s at once" % [room, now])
			room = now
			most_windows = maxi(most_windows, room.size())
		var height: float = map.height()
		# (it moves its own meters a second, times its size; the core shows it a step late)
		var moved: float = map.velocity().length() * map.drone_scale() * dt
		sudden = maxf(sudden, absf(height - last) - 2.0 * moved)
		last = height
		check(is_finite(height) and height > 0.0, "a beam %s m off at %.2f s" % [height, t])
		check(map.drone_scale() >= 0.000999 and map.drone_scale() <= 1.001, "a drone x%s" % map.drone_scale())
		if t < FLIGHT:
			low = minf(low, height)
		else:
			rammed = minf(rammed, height)
			small = minf(small, map.drone_scale())
		var state: String = map.flight_state()
		# (every two with a window crossed between them, and some without)
		if t < FLIGHT and (crossed or frames % 20 == 10):
			between(before, state)
		before = state
		if frames % 20 == 0:
			var said: String = follower.follow(map.flight_state())
			await get_tree().process_frame
			check(said == "", "following: " + said)
			check(follower.trace() == map.trace() and is_equal_approx(follower.height(), map.height()),
				"the follower's at %s, the flight at %s" % [follower.trace(), map.trace()])
	var fps := 1000.0 * frames / maxf(1.0, Time.get_ticks_msec() - began)
	print("by the sticks: %d rooms in %.0f s, up to %d windows from the first, a beam %.2f m off at the nearest, %.0f fps, %s"
		% [passed, FLIGHT, most_windows, low, fps, map.stats()])
	print("into a beam at full throttle: %.4f m off after %.0f s, the drone x%.4f" % [rammed, RAM, small])
	check(sudden < 0.02, "the nearest beam's distance jumps %.3f m" % sudden)
	check(passed >= ROOMS, "only %d rooms flown through" % passed)
	follower.queue_free()
