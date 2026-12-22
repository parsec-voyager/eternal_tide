extends Node
## A solid fractal's picture held against the engine's own numbers (main.gd --map=<a .march.json>
## --test=res://tests/march_check.gd --drone --out=<folder>): the drone held where the map starts it, the picture kept
## (<map>.png), then drawn as how far each ray went (the shaders' "show" 2), and at every STEP'th pixel each way where the
## ray met the fractal given to the engine's float64 numbers: how far from the surface do they have that point? The flight
## measures by them, so the two are one surface or the drone flies by another than you see. Printed: how many rays met it
## or missed it in both, how far off the engine's surface the points drawn are, and the steps a ray takes. PASS if AGREE
## of the rays are the same in both and no further off than WITHIN (a ray stops half a pixel off: TOUCH). Those still
## under way at the shader's last step (MOST_STEPS) end short of the surface by design, a strip along the horizon of a
## wall, mostly in the fog: they're counted apart, and may be no more than SHORT of all.

const Args := preload("res://args.gd")
const STEP := 7
const AGREE := 0.995
const SHORT := 0.05
## The shaders' (march_head.gdshaderinc)
const MOST_STEPS := 160
## Pixels
const WITHIN := 1.0
## Frames waited for a change to be drawn
const SETTLE := 3

var out := ""


func _ready() -> void:
	for argument in Args.user():
		if argument.begins_with("--out="):
			out = argument.trim_prefix("--out=")
	check.call_deferred()


func picture(map: Node, what: int) -> Image:
	map.set_show(what)
	for i in SETTLE:
		await RenderingServer.frame_post_draw
	return get_viewport().get_texture().get_image()


## The number a pixel tells (0 to 1): its digits in 32nds (march_main.gdshaderinc)
func told(image: Image, at: Vector2i) -> float:
	var c := image.get_pixelv(at).srgb_to_linear()
	return (floorf(c.r * 32.0) + (floorf(c.g * 32.0) + floorf(c.b * 32.0) / 32.0) / 32.0) / 32.0


func check() -> void:
	var main := get_parent()
	var map = main.map
	map.set_frozen(true)
	main.show_text(false)
	if main.hud != null:
		main.hud.visible = false
	var began := Time.get_ticks_msec()
	var image: Image = await picture(map, 0)
	if out != "":
		DirAccess.make_dir_recursive_absolute(out)
		image.save_png("%s/%s.png" % [out, main.ui.name_of(main.map_path)])
	print("%s: %s" % [main.ui.name_of(main.map_path), map.stats()])
	print("%d ms a frame" % ((Time.get_ticks_msec() - began) / float(SETTLE)))
	var taken: Image = await picture(map, 1)
	var steps := 0.0
	var ended: Array[bool] = []
	for y in range(0, taken.get_height(), STEP):
		for x in range(0, taken.get_width(), STEP):
			var c := roundi(told(taken, Vector2i(x, y)) * 256.0)
			steps += c
			ended.append(c < MOST_STEPS)
	if out != "":
		taken.save_png("%s/%s_steps.png" % [out, main.ui.name_of(main.map_path)])
	var far: Image = await picture(map, 2)
	var camera := get_viewport().get_camera_3d()
	var ways := PackedVector3Array()
	var pixels: Array[Vector2i] = []
	var angles := PackedFloat64Array()
	for y in range(0, far.get_height(), STEP):
		for x in range(0, far.get_width(), STEP):
			var at := Vector2(x + 0.5, y + 0.5)
			var way := camera.project_ray_normal(at)
			ways.append(way)
			# (a pixel's angle there, the bigger of its two: the shader's)
			angles.append(maxf((camera.project_ray_normal(at + Vector2.RIGHT) - way).length(),
				(camera.project_ray_normal(at + Vector2.DOWN) - way).length()))
			pixels.append(Vector2i(x, y))
	var drawn := PackedFloat64Array()
	for at in pixels:
		var share := told(far, at)
		drawn.append(pow(2.0, 16.0 * share) if share > 0.0 else -1.0)
	var met: PackedFloat64Array = map.meets(ways, angles)
	var clear: PackedFloat64Array = map.clears(ways, drawn)
	var agree := 0
	var off: Array[float] = []
	for i in pixels.size():
		if not ended[i]:
			continue
		if drawn[i] < 0.0 or met[i] < 0.0:
			agree += 1 if (drawn[i] < 0.0) == (met[i] < 0.0) else 0
			continue
		off.append(absf(clear[i]) / (angles[i] * drawn[i]))
		agree += 1 if off[-1] < WITHIN else 0
	off.sort()
	print("%d rays, %d meet the fractal in both, %.1f steps a ray, %.2f%% still under way at the last" % [pixels.size(),
		off.size(), steps / pixels.size(), 100.0 * ended.count(false) / pixels.size()])
	if not off.is_empty():
		print("off the engine's surface (pixels): middle %.3f, 99 in 100 under %.3f, most %.1f" % [off[off.size() / 2],
			off[off.size() * 99 / 100], off[-1]])
	var all := ended.count(true)
	var passed := agree >= AGREE * all and all >= (1.0 - SHORT) * pixels.size()
	print("%s: %.2f%% of the rays that ended agree" % ["PASS" if passed else "FAIL", 100.0 * agree / maxi(all, 1)])
	get_tree().quit(0 if passed else 1)
