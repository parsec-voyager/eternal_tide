extends Node
## A copies map in a headset, both eyes (main.gd --map=<a .copies.json> --test=res://tests/xr_copies.gd: on a stand-in
## for one by tools/stand_in_headset.sh). Its branches are worked out for each eye by itself (copies.gdshaderinc), so
## each is held against the engine by itself: the drone held still, how far every pixel's place is (the shaders' "show"
## 2) told from the eye it's drawn for as the frame was drawn (the head sways), and the engine asked how far that
## pixel's ray goes from there. PASS if AGREE of either eye's rays meet the map in both or miss it in both (or would
## ASIDE of a pixel to a side), and the places drawn are within WITHIN of a pixel of the surface, or of where the
## engine's own ray ends.
##
## --size=<times>: the eyes' pixels, times the headset's own. --out=<folder>: the eyes' pictures, <map>_<left or
## right>.png.

const Args := preload("res://args.gd")
const EyePictures := preload("res://tests/eye_pictures.gd")
const AGREE := 0.995
const WITHIN := 1.0
## Pixels: an outline may be drawn this much to a side (a view full of leaves is outlines all over), asked so many ways
## round
const ASIDE := 0.25
const ROUND := 8
const SETTLE := 4
const EYES := ["left", "right"]

var main
var eyes: EyePictures


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func argument(name: String, otherwise: String) -> String:
	for text in Args.user():
		if text.begins_with("--%s=" % name):
			return text.trim_prefix("--%s=" % name)
	return otherwise


func drawn(what: int) -> Array[Image]:
	main.map.set_show(what)
	for i in SETTLE:
		await get_tree().process_frame
	return await eyes.take()


## The number a pixel tells (0 to 1): its digits in 32nds (copies.gdshaderinc's er_shown())
func told(c: Color) -> float:
	return (floorf(c.r * 32.0) + (floorf(c.g * 32.0) + floorf(c.b * 32.0) / 32.0) / 32.0) / 32.0


func run() -> void:
	var xr := XRServer.find_interface("OpenXR") as OpenXRInterface
	if xr == null or not xr.is_initialized() or main.map.get_class() != "ErCopies":
		print("XR COPIES FAIL: %s" % ("no headset" if xr == null or not xr.is_initialized() else "another kind of map"))
		get_tree().quit(1)
		return
	xr.render_target_size_multiplier = float(argument("size", "1"))
	var map = main.map
	map.set_frozen(true)
	eyes = EyePictures.new()
	eyes.on(get_viewport())
	var out := argument("out", "")
	var name: String = main.ui.name_of(main.map_path)
	# (the map's first frames may be long ones, its shaders being made)
	await get_tree().create_timer(3.0).timeout
	var light := await drawn(0)
	if out != "":
		DirAccess.make_dir_recursive_absolute(out)
		for eye in light.size():
			var picture: Image = light[eye].duplicate()
			picture.convert(Image.FORMAT_RGBAF)
			for y in picture.get_height():
				for x in picture.get_width():
					picture.set_pixel(x, y, picture.get_pixel(x, y).linear_to_srgb())
			picture.convert(Image.FORMAT_RGB8)
			picture.save_png("%s/%s_%s.png" % [out, name, EYES[eye]])
	# (a triangle's edges aren't to mix two pixels' numbers, nor the sky to be read as one)
	get_viewport().msaa_3d = Viewport.MSAA_DISABLED
	main.environment.background_mode = Environment.BG_COLOR
	main.environment.background_color = Color.BLACK
	var far := await drawn(2)
	print("XR COPIES %s: %s" % [name, map.stats()])
	var passed := far.size() == 2
	for eye in far.size():
		var size := far[eye].get_size()
		var at := PackedVector2Array()
		var own := PackedFloat64Array()
		for y in size.y:
			for x in size.x:
				at.append((Vector2(x, y) + Vector2(0.5, 0.5)) / Vector2(size) * Vector2(2.0, -2.0) + Vector2(-1.0, 1.0))
				var share := told(far[eye].get_pixel(x, y))
				own.append(pow(2.0, 17.0 * share) if share > 0.0 else -1.0)
		var ways := eyes.ways(eye, at)
		var from: Vector3 = eyes.places[eye] - map.global_position
		var met: PackedFloat64Array = map.meets(from, ways, PackedFloat64Array())
		var clear: PackedFloat64Array = map.clears(from, ways, own)
		var pixel := ways[size.x * size.y / 2 + size.x / 2].normalized().distance_to(ways[size.x * size.y / 2 + size.x / 2 + 1].normalized())
		var both := 0
		var agree := 0
		var unlike := PackedInt32Array()
		var beside := PackedVector2Array()
		for i in own.size():
			if own[i] < 0.0 or met[i] < 0.0:
				if (own[i] < 0.0) == (met[i] < 0.0):
					agree += 1
				else:
					unlike.append(i)
					for k in ROUND:
						beside.append(at[i] + Vector2.from_angle(TAU * k / ROUND) * ASIDE * 2.0 / Vector2(size))
				continue
			both += 1
			# (where a speck drawn whole bridges a gap, the engine's ray has to end there: march_check.gd)
			agree += 1 if minf(absf(clear[i]), absf(met[i] - own[i])) < WITHIN * pixel * own[i] else 0
		var there: PackedFloat64Array = map.meets(from, eyes.ways(eye, beside), PackedFloat64Array())
		for i in unlike.size():
			for k in ROUND:
				if (there[ROUND * i + k] < 0.0) == (own[unlike[i]] < 0.0):
					agree += 1
					break
		var right := agree >= AGREE * own.size() and both > 0
		passed = passed and right
		print("XR COPIES %s: %s by %s pixels, %.1f mm off the drone's camera; %d meet the map in both, %d in one, %.2f%% agree%s" % [
			EYES[eye], size.x, size.y, 1000.0 * from.length(), both, unlike.size(), 100.0 * agree / own.size(), "" if right else " (FAIL)"])
	print("XR COPIES %s" % ("PASS" if passed else "FAIL"))
	get_tree().quit(0 if passed else 1)
