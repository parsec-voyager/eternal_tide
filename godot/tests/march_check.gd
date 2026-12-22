extends Node
## A solid fractal's picture held against the engine's own numbers (main.gd --map=<a .march.json>
## --test=res://tests/march_check.gd --drone --out=<folder>): the drone held where the map starts it, the picture kept
## (<map>.png), then drawn as how far each ray went (the shaders' "show" 2), and at every STEP'th pixel each way where the
## ray met the fractal given to the engine's float64 numbers: how far from the surface do they have that point? The flight
## measures by them, so the two are one surface or the drone flies by another than you see. Printed: how many rays met it
## or missed it in both, how far off the engine's surface the points drawn are, and the steps a ray takes. PASS if AGREE
## of the rays are the same in both and no further off than WITHIN (a ray stops half a pixel off: TOUCH). Those still
## under way at the shader's last step (MOST_STEPS) end short of the surface by design, a strip along the horizon of a
## wall, mostly in the fog: they're counted apart, and may be no more than SHORT of all. With the fractal drawn into a
## smaller picture first (the map's "resolution" or --resolution= under 1), it's that picture's pixels that are held
## against the engine, each eye's of a headset; that the view then shows them where they belong is march_eyes.gd's.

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
	var low: SubViewport = map.low_view()
	return (get_viewport() if low == null else low).get_texture().get_image()


## The number a pixel tells (0 to 1): its digits in 32nds (march_ray.gdshaderinc)
func told(image: Image, at: Vector2i) -> float:
	var c := image.get_pixelv(at)
	# (a smaller picture's is linear light already)
	if image.get_format() < Image.FORMAT_RF:
		c = c.srgb_to_linear()
	return (floorf(c.r * 32.0) + (floorf(c.g * 32.0) + floorf(c.b * 32.0) / 32.0) / 32.0) / 32.0


## A camera's eye as the map tells its own (low_eyes()): what a pixel's x and y (-1 to 1, y up) are times of the way it
## looks, what's added to it, and its place from the drone's camera's
func camera_eye(camera: Camera3D, size: Vector2i) -> PackedVector3Array:
	var middle := camera.project_ray_normal(0.5 * Vector2(size))
	var forward := -camera.get_camera_transform().basis.z
	var right := camera.project_ray_normal(Vector2(size.x, 0.5 * size.y))
	var top := camera.project_ray_normal(Vector2(0.5 * size.x, 0.0))
	middle /= middle.dot(forward)
	return PackedVector3Array([right / right.dot(forward) - middle, top / top.dot(forward) - middle, middle, Vector3.ZERO])


## The way a pixel of an eye's picture looks
func looking(eye: Array[Vector3], size: Vector2i, pixel: Vector2) -> Vector3:
	var at := (pixel + Vector2(0.5, 0.5)) / Vector2(size) * 2.0 - Vector2.ONE
	return (eye[0] * at.x - eye[1] * at.y + eye[2]).normalized()


func check() -> void:
	var main := get_parent()
	var map = main.map
	map.set_frozen(true)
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
	# Each eye's rays: the screen's camera's, or those a smaller picture was drawn along, the eyes side by side in it
	var eyes: PackedVector3Array = map.low_eyes()
	if map.low_view() == null:
		eyes = camera_eye(get_viewport().get_camera_3d(), far.get_size())
	var count := eyes.size() / 4
	var size := Vector2i(far.get_width() / count, far.get_height())
	var steps := 0.0
	var ended: Array[bool] = []
	var angles := PackedFloat64Array()
	var drawn := PackedFloat64Array()
	var met := PackedFloat64Array()
	var clear := PackedFloat64Array()
	for eye in count:
		var e: Array[Vector3] = [eyes[4 * eye], eyes[4 * eye + 1], eyes[4 * eye + 2]]
		var ways := PackedVector3Array()
		var own_angles := PackedFloat64Array()
		var own := PackedFloat64Array()
		for y in range(0, size.y, STEP):
			for x in range(0, size.x, STEP):
				var at := Vector2i(eye * size.x + x, y)
				var c := roundi(told(taken, at) * 256.0)
				steps += c
				ended.append(c < MOST_STEPS)
				var way := looking(e, size, Vector2(x, y))
				ways.append(way)
				# (a pixel's angle there, the bigger of its two: the shader's)
				own_angles.append(maxf((looking(e, size, Vector2(x + 1, y)) - way).length(),
					(looking(e, size, Vector2(x, y + 1)) - way).length()))
				var share := told(far, at)
				own.append(pow(2.0, 16.0 * share) if share > 0.0 else -1.0)
		met.append_array(map.meets(eyes[4 * eye + 3], ways, own_angles))
		clear.append_array(map.clears(eyes[4 * eye + 3], ways, own))
		angles.append_array(own_angles)
		drawn.append_array(own)
	var agree := 0
	var off: Array[float] = []
	for i in drawn.size():
		if not ended[i]:
			continue
		if drawn[i] < 0.0 or met[i] < 0.0:
			agree += 1 if (drawn[i] < 0.0) == (met[i] < 0.0) else 0
			continue
		off.append(absf(clear[i]) / (angles[i] * drawn[i]))
		agree += 1 if off[-1] < WITHIN else 0
	off.sort()
	print("%d rays of %d by %d pixels%s, %d meet the fractal in both, %.1f steps a ray, %.2f%% still under way at the last" % [
		drawn.size(), size.x, size.y, " an eye" if count > 1 else "", off.size(), steps / drawn.size(),
		100.0 * ended.count(false) / drawn.size()])
	if not off.is_empty():
		print("off the engine's surface (pixels): middle %.3f, 99 in 100 under %.3f, most %.1f" % [off[off.size() / 2],
			off[off.size() * 99 / 100], off[-1]])
	var all := ended.count(true)
	var passed := agree >= AGREE * all and all >= (1.0 - SHORT) * drawn.size()
	print("%s: %.2f%% of the rays that ended agree" % ["PASS" if passed else "FAIL", 100.0 * agree / maxi(all, 1)])
	get_tree().quit(0 if passed else 1)
