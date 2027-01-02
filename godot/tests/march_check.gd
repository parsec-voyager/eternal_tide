extends Node
## A solid fractal's picture held against the engine's own numbers (main.gd --map=<a .march.json or a .copies.json>
## --test=res://tests/march_check.gd --drone --out=<folder>): the drone held where the map starts it (or where it was
## in a state of a flight there, a file: --state=), the picture kept (<map>.png), then drawn as how far each ray went
## (the shaders' "show" 2), and at every STEP'th pixel each way where the ray met the fractal given to the engine's
## float64 numbers: how far from the surface do they have that point (or from where the engine's own ray ends)? The
## flight measures by them, so the two are one surface or the drone flies by another than you see. Printed: how many
## rays met it or missed it in both, how far off the engine's surface the points drawn are, and the steps a ray takes.
## PASS if AGREE of the rays are the same in both and no further off than WITHIN (a ray stops half a pixel off: TOUCH),
## and no more than PAST of them end beyond where the engine's own do at pixels an eighth the size, by over a hundredth
## of the way: slipped by an edge, not by a hair's breadth (--past= and --agree= for a view that's nearly all edges, as a
## flower's a thousand petals or a rose window's bars are: each ray by one may fall to either side of it; --past= and
## --within= for a land, whose far ground the engine has coarser than it's drawn, march::land: march_land.gd holds its
## points against the engine's). Those still under way at the shader's last step (MOST_STEPS) end short of the surface by
## design, a strip along the horizon of a wall, mostly in the fog: they're counted apart, and may be no more than SHORT
## of all. With the fractal drawn into a smaller picture first (the map's "resolution" or --resolution= under 1), it's
## that picture's pixels that are held against the engine, each eye's of a headset; that the view then shows them where
## they belong is xr_march.gd's. A Mandelbox's rays take the sort of steps that the view has (ErMarch's try_ray()), or
## --by=0 those by balls, --by=1 those by arcs.

const Args := preload("res://args.gd")
const STEP := 7
const AGREE := 0.995
const SHORT := 0.05
const PAST := 0.002
## The shaders' (march_head.gdshaderinc)
const MOST_STEPS := 160
## Pixels
const WITHIN := 1.0
## Frames waited for a change to be drawn
const SETTLE := 3

var out := ""
var state := ""
var most_past := PAST
var least_agree := AGREE
var within := WITHIN
var by := -1
var msaa: Viewport.MSAA


func _ready() -> void:
	for argument in Args.user():
		if argument.begins_with("--out="):
			out = argument.trim_prefix("--out=")
		elif argument.begins_with("--state="):
			state = argument.trim_prefix("--state=")
		elif argument.begins_with("--past="):
			most_past = argument.trim_prefix("--past=").to_float()
		elif argument.begins_with("--agree="):
			least_agree = argument.trim_prefix("--agree=").to_float()
		elif argument.begins_with("--within="):
			within = argument.trim_prefix("--within=").to_float()
		elif argument.begins_with("--by="):
			by = argument.trim_prefix("--by=").to_int()
	check.call_deferred()


## The smaller picture's viewport, null of a map that has none
func low_view(map: Node) -> SubViewport:
	return map.low_view() if map.has_method("low_view") else null


func picture(map: Node, what: int) -> Image:
	map.set_show(what)
	# (a triangle's edges aren't to mix two pixels' numbers, nor the sky to be read as one)
	get_viewport().msaa_3d = Viewport.MSAA_DISABLED if what != 0 else msaa
	var environment: Environment = get_parent().environment
	if what != 0:
		# (nor a line on the screen to change one: the screen's renderer draws the cavity on whatever has a normal)
		get_parent().ui.change("app", "cavity", false)
		get_parent().ui.change("app", "outlines", false)
		environment.background_mode = Environment.BG_COLOR
		environment.background_color = Color.BLACK
	for i in SETTLE:
		await RenderingServer.frame_post_draw
	var low := low_view(map)
	return (get_viewport() if low == null else low).get_texture().get_image()


## The number a pixel tells (0 to 1): its digits in 32nds (march_ray.gdshaderinc)
func told(image: Image, at: Vector2i) -> float:
	var c := image.get_pixelv(at)
	# (a smaller picture's is linear light already)
	if image.get_format() < Image.FORMAT_RF:
		c = c.srgb_to_linear()
	return (floorf(c.r * 32.0) + (floorf(c.g * 32.0) + floorf(c.b * 32.0) / 32.0) / 32.0) / 32.0


## The ways an eye's pixels look, and last its place from the drone's camera's (Godot's axes): the smaller picture's as
## the map tells them (low_ways()), else the camera's; none of an eye there isn't
func looking(map: Node, eye: int, size: Vector2i, pixels: PackedVector2Array) -> PackedVector3Array:
	if low_view(map) != null:
		var at := PackedVector2Array()
		for pixel in pixels:
			at.append(((pixel + Vector2(0.5, 0.5)) / Vector2(size) * 2.0 - Vector2.ONE) * Vector2(1.0, -1.0))
		return map.low_ways(eye, at)
	var ways := PackedVector3Array()
	if eye == 0:
		for pixel in pixels:
			ways.append(get_viewport().get_camera_3d().project_ray_normal(pixel + Vector2(0.5, 0.5)))
		ways.append(Vector3.ZERO)
	return ways


func check() -> void:
	var main := get_parent()
	var map = main.map
	if state != "":
		var problem: String = map.follow(FileAccess.get_file_as_string(state))
		if problem != "":
			print("FAIL: %s not followed: %s" % [state, problem])
			return get_tree().quit(1)
	map.set_frozen(true)
	if by >= 0:
		map.set_by(by)
	msaa = get_viewport().msaa_3d
	main.show_text(false)
	if main.hud != null:
		main.hud.visible = false
	var began := Time.get_ticks_msec()
	await picture(map, 0)
	if out != "":
		DirAccess.make_dir_recursive_absolute(out)
		get_viewport().get_texture().get_image().save_png("%s/%s.png" % [out, main.ui.name_of(main.map_path)])
	print("%s: %s" % [main.ui.name_of(main.map_path), map.stats()])
	print("%d ms a frame" % ((Time.get_ticks_msec() - began) / float(SETTLE)))
	var taken: Image = await picture(map, 1)
	var far: Image = await picture(map, 2)
	if out != "":
		taken.save_png("%s/%s_steps.png" % [out, main.ui.name_of(main.map_path)])
	# (the eyes of a smaller picture are side by side in it)
	var size: Vector2i = map.drawn_pixels(far.get_size()) if map.has_method("drawn_pixels") else far.get_size()
	var count := 0
	var steps := 0.0
	var ended: Array[bool] = []
	var angles := PackedFloat64Array()
	var drawn := PackedFloat64Array()
	var met := PackedFloat64Array()
	var clear := PackedFloat64Array()
	var close := PackedFloat64Array()
	var pixels := PackedVector2Array()
	for y in range(0, size.y, STEP):
		for x in range(0, size.x, STEP):
			pixels.append_array([Vector2(x, y), Vector2(x + 1, y), Vector2(x, y + 1)])
	while true:
		var looks := looking(map, count, size, pixels)
		if looks.is_empty():
			break
		var ways := PackedVector3Array()
		var own_angles := PackedFloat64Array()
		var own := PackedFloat64Array()
		for i in range(0, pixels.size(), 3):
			var at := Vector2i(pixels[i]) + Vector2i(count * size.x, 0)
			var c := roundi(told(taken, at) * 256.0)
			steps += c
			ended.append(c < MOST_STEPS)
			ways.append(looks[i])
			# (a pixel's angle there, the bigger of its two: the shader's)
			own_angles.append(maxf((looks[i + 1] - looks[i]).length(), (looks[i + 2] - looks[i]).length()))
			var share := told(far, at)
			var gone := pow(2.0, 17.0 * share) if share > 0.0 else -1.0
			# (what a tree has past the view's far end is drawn where one of its solids begins nearer: all fog there)
			own.append(gone if gone < main.camera.far else -1.0)
		count += 1
		met.append_array(map.meets(looks[-1], ways, own_angles))
		clear.append_array(map.clears(looks[-1], ways, own))
		var fine := own_angles.duplicate()
		for i in fine.size():
			fine[i] /= 8.0
		close.append_array(map.meets(looks[-1], ways, fine))
		angles.append_array(own_angles)
		drawn.append_array(own)
	var agree := 0
	var astray := 0
	var past := 0
	var off: Array[float] = []
	for i in drawn.size():
		if not ended[i]:
			continue
		if drawn[i] < 0.0 or met[i] < 0.0:
			var same := (drawn[i] < 0.0) == (met[i] < 0.0)
			agree += 1 if same else 0
			astray += 0 if same else 1
			continue
		past += 1 if close[i] > 0.0 and drawn[i] > 1.01 * close[i] else 0
		# (a speck of a kind drawn whole bridges gaps some pixels wide: there it's the engine's ray, which goes by the same
		# rule, that has to end where the pixel's did)
		off.append(minf(absf(clear[i]), absf(met[i] - drawn[i])) / (angles[i] * drawn[i]))
		agree += 1 if off[-1] < within else 0
	off.sort()
	print("%d rays of %d by %d pixels%s, %d meet the fractal in both, %.1f steps a ray, %.2f%% still under way at the last" % [
		drawn.size(), size.x, size.y, " an eye" if count > 1 else "", off.size(), steps / drawn.size(),
		100.0 * ended.count(false) / drawn.size()])
	if not off.is_empty():
		print("off the engine's surface (pixels): middle %.3f, 99 in 100 under %.3f, most %.1f" % [off[off.size() / 2],
			off[off.size() * 99 / 100], off[-1]])
	print("%d rays meet it in one of the two only" % astray)
	var all := ended.count(true)
	var passed := agree >= least_agree * all and past <= most_past * all and all >= (1.0 - SHORT) * drawn.size()
	print("%s: %.2f%% of the rays that ended agree, %.2f%% went past an edge" % ["PASS" if passed else "FAIL",
		100.0 * agree / maxi(all, 1), 100.0 * past / maxi(all, 1)])
	get_tree().quit(0 if passed else 1)
