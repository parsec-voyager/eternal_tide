extends Node
## The Earth's node over a made-up tileset (main.gd --map=res://maps/google_earth.earth.json --tiles=synthetic
## --test=res://tests/earth_synthetic.gd --profile=<a test's own>; no network, no Google): a mountain where the map
## starts, a plain around it (eternal_return_earth::synthetic). The drone put 2 km over the plain: the view settles,
## the ground is 2 km away; a coarser Tile Error set in the panel shows fewer tiles, and the finer one more
## again; then a dive at full throttle into the ground: the drone shrinks in step with its distance all the way down, till
## the floor holds it 1 m off (never under, never nearer), grown twenty times as big there too; and from a meter over
## the plain the mountain 50 km away still shows, far past the drone's clip end, with the lens clip pulled in too; then
## the next map flown and the Earth again: a new node, its tiles streamed again (over the web they'd be in the run's
## first session: the earth crate's tests/stream.rs a_session_a_run). Prints each step and EARTH PASS or FAIL, then
## quits. Windowed (a headless run draws no view to select tiles for).

var main
var failures := 0


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func check(what: String, ok: bool, detail := "") -> void:
	print("EARTH %s: %s%s" % ["ok" if ok else "FAILED", what, "" if detail == "" else " (%s)" % detail])
	if not ok:
		failures += 1


func wait(seconds: float) -> void:
	var until := Time.get_ticks_msec() + seconds * 1000.0
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame


## Waited until the view has settled (at most seconds); whether it did
func settle(seconds: float) -> bool:
	await wait(0.5)
	var until := Time.get_ticks_msec() + seconds * 1000.0
	while Time.get_ticks_msec() < until and not main.map.settled():
		await get_tree().process_frame
	return main.map.settled()


func shown() -> int:
	var found := RegEx.create_from_string("(\\d+) shown").search(String(main.map.stats()))
	return int(found.get_string(1)) if found != null else -1


## How far the mountain's color is from the sky's over it, the view 20 degrees down
func mountain_from_sky() -> float:
	await RenderingServer.frame_post_draw
	var picture := get_viewport().get_texture().get_image()
	var focal: float = 0.5 * picture.get_width() / tan(deg_to_rad(0.5 * main.map.fov()))
	var at_height := func(degrees: float) -> Color:
		var up := focal * tan(deg_to_rad(20.0 + degrees))
		return picture.get_pixel(picture.get_width() / 2, int(0.5 * picture.get_height() - up))
	var mountain: Color = at_height.call(1.0)
	var sky: Color = at_height.call(6.0)
	return absf(mountain.r - sky.r) + absf(mountain.g - sky.g) + absf(mountain.b - sky.b)


func run() -> void:
	await wait(1.0)
	var map = main.map
	check("the map is the Earth", map.has_method("look_from"), main.map_path)
	if failures > 0:
		print("EARTH FAIL")
		get_tree().quit(1)
		return
	# 0.3 degrees north of the mountain (the map's start), 2500 m over the ellipsoid: the plain is at 500 m
	var start := RegEx.create_from_string("at (-?[\\d.]+), (-?[\\d.]+),").search(String(map.stats()))
	var latitude := float(start.get_string(1))
	var longitude := float(start.get_string(2))
	map.look_from(latitude + 0.3, longitude, 2500.0, 180.0, -30.0)
	check("the view settles", await settle(20.0), String(map.stats()))
	var ground: float = map.ground_distance()
	check("the ground is 2 km under the drone", absf(ground - 2000.0) < 40.0, "%.1f m" % ground)
	var fine := shown()
	check("tiles are shown", fine > 4, "%d" % fine)
	check("the Earth's settings are the panel's", main.ui.current().has("earth"), str(main.ui.current().keys()))
	main.ui.change("earth", "tiles_error", 64.0)
	await wait(0.3)
	await settle(10.0)
	var coarse := shown()
	check("a coarser Tile Error shows fewer tiles", coarse < fine, "%d then %d" % [fine, coarse])
	main.ui.change("earth", "tiles_error", 16.0)
	await wait(0.3)
	await settle(10.0)
	# (about as many: the drone has drifted a little meanwhile)
	check("and the finer one more again", shown() > coarse, "%d, %d at first" % [shown(), fine])
	# Into the ground at full throttle (the camera looks along the thrust): held off it by the floor
	map.look_from(latitude + 0.3, longitude, 700.0, 180.0, -60.0)
	await settle(10.0)
	main.camera.sticks = [1.0, 0.0, 0.0, 0.0]
	main.camera.drone = true
	var least := INF
	# The drone's distance over its size, the last 100 m down
	var step := [INF, 0.0]
	var until := Time.get_ticks_msec() + 12000.0
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame
		var d: float = map.ground_distance()
		if not is_nan(d):
			least = minf(least, d)
			if d < 100.0:
				step = [minf(step[0], d / map.drone_scale()), maxf(step[1], d / map.drone_scale())]
	var final_distance: float = map.ground_distance()
	print("EARTH after the dive: %s" % map.stats())
	check("the drone never went under the ground", least > 0.0, "nearest %.3f m" % least)
	check("it came down to 1 m", absf(final_distance - 1.0) < 0.03, "%.3f m from the ground" % final_distance)
	check("and no nearer", least > 0.97, "nearest %.3f m" % least)
	# (it stopped shrinking 10 m up and flew the rest at one size: the user, 25 December 2026)
	check("in step with its distance all the way", step[1] < 1.1 * step[0], "%.2f to %.2f times its size away" % step)
	# As close whatever its size: zoomed until it's twenty times as big for its distance
	main.camera.sticks = []
	var size: float = map.drone_scale()
	for k in 2000:
		if map.drone_scale() > 20.0 * size:
			break
		map.fly_controls(PackedFloat64Array(), {"scale": 1.0}, 1.0 / 60.0)
	await wait(0.5)
	check("a big drone stays as near", map.drone_scale() > 15.0 * size and absf(map.ground_distance() - 1.0) < 0.03,
		"%.3f m from the ground, %.1f times as big" % [map.ground_distance(), map.drone_scale() / size])
	# The view reaches as far as the ground shows, not as far as the drone's clip end, which cut it off sharp: the
	# mountain 50 km south stands out from the sky over it (the air's color, all of one)
	map.look_from(latitude + 0.45, longitude, 501.5, 180.0, -20.0)
	for k in 6000:
		if map.drone_scale() < map.ground_distance() / 14.0:
			break
		map.fly_controls(PackedFloat64Array(), {"scale": -1.0}, 1.0 / 60.0)
	await settle(10.0)
	var apart := await mountain_from_sky()
	check("the mountain past the clip end shows", map.clip_end() < 4.0e4 and apart > 0.02,
		"%.3f from the sky's color, clip end %.1f km" % [apart, map.clip_end() / 1000.0])
	# The lens clip pulled in, for things close by, cut it off again (the user, 27 December 2026: "the lens end length
	# gets shorter than the fog and becomes visible")
	var clip_end: float = map.clip_end()
	for k in 2000:
		if map.clip_end() < 0.01 * clip_end:
			break
		map.fly_controls(PackedFloat64Array(), {"lens_clip": -1.0}, 1.0 / 60.0)
	await settle(10.0)
	apart = await mountain_from_sky()
	check("and with the lens clip pulled in", map.clip_end() < 0.02 * clip_end and apart > 0.02,
		"%.3f from the sky's color, clip end %.3f km" % [apart, map.clip_end() / 1000.0])
	# Maps cycled on (N) and back onto the Earth (its card in the Maps tab): a new node, which takes the run's
	# --tiles= as the first did (args.gd's, as the headset's file gives them) and streams its tiles again
	main.camera.sticks = []
	main.camera.drone = false
	var earth: String = main.map_path
	var first_node: int = map.get_instance_id()
	var next: String = main.maps[(main.maps.find(earth) + 1) % main.maps.size()]
	main.load_map(next)
	await wait(1.0)
	check("another map flown", main.map_path == next and not main.map.has_method("look_from"), next)
	main.load_map(earth)
	await wait(1.0)
	map = main.map
	check("back on the Earth, a new node", map.has_method("look_from") and map.get_instance_id() != first_node,
		main.map_path)
	map.look_from(latitude + 0.3, longitude, 2500.0, 180.0, -30.0)
	check("its view settles", await settle(20.0), String(map.stats()))
	check("over the made-up tiles again", String(map.attribution()).begins_with("3D Tiles"), String(map.attribution()))
	check("its tiles shown", shown() > 4, "%d" % shown())
	ground = map.ground_distance()
	check("the ground 2 km under the drone again", absf(ground - 2000.0) < 40.0, "%.1f m" % ground)
	print("EARTH PASS" if failures == 0 else "EARTH FAIL (%d)" % failures)
	get_tree().quit(0 if failures == 0 else 1)
