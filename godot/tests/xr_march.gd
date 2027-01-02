extends Node
## A solid fractal in a headset, both eyes (main.gd --map=<a .march.json> --test=res://tests/xr_march.gd: on the Quest by
## tools/quest_test.sh, on a stand-in for one by tools/stand_in_headset.sh). Each map of --maps=<name>,<name>...
## (godot/maps/'s, without .march.json; the run's own alone if none) as it opens ("XR SHOT <map>_opened": a picture of the
## headset's own), then at each of SHARES of the view's pixels: is it drawn at all, and does every pixel of either eye
## show what lies along its own ray? The drone's held still, the head isn't.
##
## Under a share of 1 the fractal is drawn into a smaller picture first (crates/godot/src/march_low.rs), aimed before the
## headset says where the eyes are this frame; so what's measured is how far that picture's ray is from the pixel's own,
## and its eye from the pixel's (march_picture.gdshader's "show" 3 and 4). PASS if 99 pixels in 100 are within WITHIN of
## the view's pixels, the eyes within APART, and neither eye's picture is one color all over at any share.
##
## --region=<share>: the part of the picture the view is drawn in, across and down, as a headset's system asks for it
## (docs/quest.md, "Dynamic resolution"; the Quest's does by itself). --size=<times>: the eyes' pixels, times the
## headset's own. --out=<folder>: the eyes' pictures, <map>_<share>_<left or right>.png. --smooth-edges: with the panel's
## Smooth Edges, whose rays between the pixels (march_corners.gdshaderinc) are measured as the picture's own are; and as
## it's switched in view, on and off, the fractal is there in every frame (it's drawn another way, in a picture anew).

const Args := preload("res://args.gd")
const EyePictures := preload("res://tests/eye_pictures.gd")
const SHARES := [1.0, 0.7, 0.5]
## The view's pixels; the drawn world's units (the room's meters)
const WITHIN := 1.0
const APART := 0.01
## Frames waited for a change to be drawn, and seconds for a picture of the headset's own
const SETTLE := 4
const SHOT := 3.0
const EYES := ["left", "right"]
## How much the light may change as Smooth Edges is switched
const STEADY := 0.05

var main
var eyes: EyePictures
var passed := true
## An eye's pixels, all of them
var eyes_size := Vector2.ZERO


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func argument(name: String, otherwise: String) -> String:
	for text in Args.user():
		if text.begins_with("--%s=" % name):
			return text.trim_prefix("--%s=" % name)
	return otherwise


func frames(count: int) -> void:
	for i in count:
		await get_tree().process_frame


func drawn(what: int) -> Array[Image]:
	main.map.set_show(what)
	await frames(SETTLE)
	return await eyes.take()


func said(what: String, right: bool) -> void:
	print("XR EYES %s" % what)
	passed = passed and right


## Whether anything's drawn: a picture with nothing is one color all over, or two with the part of it that's left out
func anything(picture: Image) -> bool:
	var few: Image = picture.duplicate()
	few.resize(32, 32, Image.INTERPOLATE_NEAREST)
	var colors := {}
	for i in 1024:
		colors[few.get_pixel(i % 32, i / 32)] = true
	return colors.size() > 2


## The measure a picture tells in its red, times most, of the pixels marked as drawn so (its blue 1), sorted; and how far
## across and down they go
func told(picture: Image, most: float) -> Array:
	var values := PackedFloat32Array()
	var reach := Vector2i.ZERO
	for y in range(0, picture.get_height(), 3):
		for x in range(0, picture.get_width(), 3):
			var c := picture.get_pixel(x, y)
			if c.b > 0.999 and c.g < 0.001:
				values.append(c.r * most)
				reach = Vector2i(maxi(reach.x, x + 1), maxi(reach.y, y + 1))
	values.sort()
	return [values, reach]


func keep(picture: Image, path: String) -> void:
	var shown: Image = picture.duplicate()
	shown.convert(Image.FORMAT_RGBAF)
	for y in shown.get_height():
		for x in shown.get_width():
			shown.set_pixel(x, y, shown.get_pixel(x, y).linear_to_srgb())
	shown.convert(Image.FORMAT_RGB8)
	shown.save_png(path)


func check(name: String, out: String) -> void:
	main.map.set_frozen(true)
	if main.map.has_method("set_smoothed"):
		main.map.set_smoothed(Args.user().has("--smooth-edges"))
	# (a map's first frames may be long ones, its shaders being made: its picture's taken once they're over)
	await frames(SETTLE)
	await get_tree().create_timer(SHOT).timeout
	print("XR SHOT %s_opened" % name)
	await get_tree().create_timer(SHOT).timeout
	for share: float in [main.map.resolution()] + SHARES:
		main.map.set_resolution(share)
		var light := await drawn(0)
		for eye in light.size():
			var any := anything(light[eye])
			said("%s %.1f %s: %s" % [name, share, EYES[eye], "drawn" if any else "NOTHING DRAWN"], any)
			if out != "":
				keep(light[eye], "%s/%s_%.1f_%s.png" % [out, name, share, EYES[eye]])
		if share == 1.0:
			continue
		var rays := await drawn(3)
		var places := await drawn(4)
		for eye in rays.size():
			var off := told(rays[eye], 16.0)
			var apart := told(places[eye], 0.1)
			var count: int = off[0].size()
			if count == 0 or apart[0].is_empty():
				said("%s %.1f %s: the smaller picture ISN'T SHOWN" % [name, share, EYES[eye]], false)
				continue
			var most: float = off[0][count * 99 / 100]
			said(("%s %.1f %s: %s pixels shown in %s, rays off by %.2f pixels (middle), 99 in 100 under %.2f, most %.2f;"
				+ " eyes %.1f mm apart") % [name, share, EYES[eye], main.map.drawn_pixels(Vector2i(eyes_size)), off[1],
				off[0][count / 2], most, off[0][-1], 1000.0 * apart[0][-1]], most < WITHIN and apart[0][-1] < APART)
	main.map.set_show(0)
	if Args.user().has("--smooth-edges"):
		await switched(name)


## The light of an eye's picture, its pixels' mean (every 5th each way)
func mean(picture: Image) -> float:
	var sum := 0.0
	var count := 0
	for y in range(0, picture.get_height(), 5):
		for x in range(0, picture.get_width(), 5):
			sum += picture.get_pixel(x, y).get_luminance()
			count += 1
	return sum / count


## Smooth Edges off and on again in view: each frame's light is as the one's before, but for a hair (the head sways)
func switched(name: String) -> void:
	for on in [false, true]:
		await frames(SETTLE)
		var before := await eyes.take()
		main.map.set_smoothed(on)
		var most := 0.0
		for k in SETTLE:
			var after := await eyes.take()
			for eye in after.size():
				most = maxf(most, absf(mean(after[eye]) / mean(before[eye]) - 1.0))
		said("%s: Smooth Edges switched %s, the light %.1f%% off at the most" % [name, "on" if on else "off", 100.0 * most], most < STEADY)


func run() -> void:
	var xr := XRServer.find_interface("OpenXR") as OpenXRInterface
	if xr == null or not xr.is_initialized():
		print("XR EYES FAIL: no headset")
		get_tree().quit(1)
		return
	xr.render_target_size_multiplier = float(argument("size", "1"))
	await frames(SETTLE)
	eyes_size = xr.get_render_target_size()
	var region := float(argument("region", "0"))
	if region > 0.0:
		OpenXRAPIExtension.new().set_render_region(Rect2i(Vector2i.ZERO, Vector2i(eyes_size * region)))
	eyes = EyePictures.new()
	eyes.on(get_viewport())
	var out := argument("out", "")
	if out != "":
		DirAccess.make_dir_recursive_absolute(out)
	print("XR EYES on %s, an eye %s" % [xr.get_system_info().get("XRRuntimeName", ""), eyes_size])
	var own: String = main.map_path.get_file().trim_suffix(".march.json")
	for name in argument("maps", own).split(","):
		if name != own:
			main.load_map("res://maps/%s.march.json" % name)
		await check(name, out)
	print("XR EYES %s" % ("PASS" if passed else "FAIL"))
	get_tree().quit(0 if passed else 1)
