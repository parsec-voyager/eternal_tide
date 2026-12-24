extends Node
## A copies map in a headset, both eyes (main.gd --map=<a .copies.json> --test=res://tests/xr_copies.gd: on the Quest by
## tools/quest_test.sh, on a stand-in for one by tools/stand_in_headset.sh). Its branches are worked out for each eye by
## itself (copies.gdshaderinc), so each is held against the engine by itself: the drone held still, how far each of
## PLACES pixels spread over the eye's picture is (the shaders' "show" 2) told from the eye it's drawn for as the frame
## was drawn (the head sways), and the engine asked how far that pixel's ray goes from there. PASS if AGREE of either
## eye's rays meet the map in both or miss it in both (or would ASIDE of a pixel to a side), and the places drawn are
## within WITHIN of a pixel of the surface, or of where the engine's own ray ends. The antialiasing and the foveation are
## off meanwhile (they'd have a number stand for more than its own pixel); the part of the picture that the headset's
## system has the view drawn in is as it is (docs/quest.md, "Dynamic resolution").
##
## --size=<times>: the eyes' pixels, times the headset's own. --region=<share>: the part of the picture drawn in, across
## and down, for a stand-in, whose system asks for none. --out=<folder>: the eyes' pictures, <map>_<left or right>.png.

const Args := preload("res://args.gd")
const EyePictures := preload("res://tests/eye_pictures.gd")
const AGREE := 0.995
const WITHIN := 1.0
## Pixels: an outline may be drawn this much to a side (a view full of leaves is outlines all over), asked so many ways
## round
const ASIDE := 0.25
const ROUND := 8
## How many pixels of an eye are asked about: a whole eye of the Quest's, three million, took over three minutes there
const PLACES := 20000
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


## The eyes' pictures, drawn anew: only the part of them the view's drawn in, the same before and after (it goes by the
## load, a second or two late)
func drawn(what: int) -> Array[Image]:
	main.map.set_show(what)
	var pictures: Array[Image] = []
	for turn in 20:
		for i in SETTLE:
			await get_tree().process_frame
		pictures = await eyes.take()
		var all := Vector2(pictures[0].get_size())
		var part: Vector2 = main.map.drawn_part(all)
		await get_tree().process_frame
		await get_tree().process_frame
		if part == main.map.drawn_part(all):
			var size := Vector2i((part * all).round())
			for eye in pictures.size():
				pictures[eye] = pictures[eye].get_region(Rect2i(Vector2i.ZERO, size))
			return pictures
	print("XR COPIES the part of the picture that's drawn in never held still (FAIL)")
	return []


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
	get_viewport().vrs_mode = Viewport.VRS_DISABLED
	xr.foveation_level = 0
	eyes = EyePictures.new()
	eyes.on(get_viewport())
	var out := argument("out", "")
	var name: String = main.ui.name_of(main.map_path)
	# (the map's first frames may be long ones, its shaders being made)
	await get_tree().create_timer(3.0).timeout
	var region := float(argument("region", "0"))
	if region > 0.0:
		var part := Vector2i(xr.get_render_target_size() * region)
		OpenXRAPIExtension.new().set_render_region(Rect2i(Vector2i.ZERO, part))
	if out != "":
		DirAccess.make_dir_recursive_absolute(out)
		var light := await drawn(0)
		for eye in light.size():
			light[eye].convert(Image.FORMAT_RGB8)
			light[eye].linear_to_srgb()
			light[eye].save_png("%s/%s_%s.png" % [out, name, EYES[eye]])
	# (a triangle's edges aren't to mix two pixels' numbers, nor the sky to be read as one)
	get_viewport().msaa_3d = Viewport.MSAA_DISABLED
	main.environment.background_mode = Environment.BG_COLOR
	main.environment.background_color = Color.BLACK
	var far := await drawn(2)
	print("XR COPIES %s: %s" % [name, map.stats()])
	var passed := far.size() == 2
	for eye in far.size():
		var began := Time.get_ticks_msec()
		var size := far[eye].get_size()
		var at := PackedVector2Array()
		var own := PackedFloat64Array()
		# (every so many pixels, a number that has the rows' start at other places)
		var step := maxi(size.x * size.y / PLACES, 1)
		while step > 1 and posmod(size.x, step) in [0, 1, step - 1]:
			step += 1
		for i in range(0, size.x * size.y, step):
			var x := i % size.x
			var y := i / size.x
			at.append((Vector2(x, y) + Vector2(0.5, 0.5)) / Vector2(size) * Vector2(2.0, -2.0) + Vector2(-1.0, 1.0))
			var share := told(far[eye].get_pixel(x, y))
			own.append(pow(2.0, 17.0 * share) if share > 0.0 else -1.0)
		var ways := eyes.ways(eye, at)
		var from: Vector3 = eyes.places[eye] - map.global_position
		var met: PackedFloat64Array = map.meets(from, ways, PackedFloat64Array())
		var clear: PackedFloat64Array = map.clears(from, ways, own)
		var two := eyes.ways(eye, PackedVector2Array([Vector2.ZERO, Vector2(2.0 / size.x, 0.0)]))
		var pixel := two[0].normalized().distance_to(two[1].normalized())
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
		var line := "XR COPIES %s: %s of %s by %s pixels asked about, %.1f mm off the drone's camera; "
		line += "%d meet the map in both, %d in one, %.2f%% agree%s; %.1f s"
		print(line % [EYES[eye], own.size(), size.x, size.y, 1000.0 * from.length(), both, unlike.size(),
			100.0 * agree / own.size(), "" if right else " (FAIL)", (Time.get_ticks_msec() - began) / 1000.0])
	print("XR COPIES %s" % ("PASS" if passed else "FAIL"))
	get_tree().quit(0 if passed else 1)
