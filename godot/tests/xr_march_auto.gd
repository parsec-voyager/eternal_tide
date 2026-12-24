extends Node
## A solid fractal's automatic resolution in a headset (main.gd --map=<a .march.json> --test=res://tests/xr_march_auto.gd,
## on a stand-in for one: tools/stand_in_headset.sh): is its picture there in both eyes all along, each pixel's along its
## own ray, while the share of the view it's drawn in changes (crates/godot/src/march_share.rs)?
##
## The headset's own system is made up here, as the Quest's does it (docs/quest.md): it has the view drawn in the part of
## its pixels, across and down, that gives the fractal's picture as many as the GPU can take, FITS of all of them one
## after another, PHASE seconds each: a middling view, one as heavy as near the Mandelbox, a light one. PASS if every
## picture is there and right (march_picture.gdshader's "show" 3, as xr_march.gd has it), and the share ends where the
## view is drawn over LOW in the middling view, at LEAST in the heavy one and higher again in the light one. (A stand-in
## draws by the processor, so how high depends on that.)

const EyePictures := preload("res://tests/eye_pictures.gd")
const FITS := [0.4, 0.15, 1.2]
const PHASE := 14.0
const LATE := 0.7
const LOW := 0.8
const LEAST := 0.2
## The view's pixels a ray may be off by, and every how manieth of them is looked at
const WITHIN := 1.5
const EVERY := 7
## Frames from one picture read back to the next (with each frame's read, the GPU's time is told as seconds more and more)
const APART := 4

var main
var fits: float = FITS[0]
var part := 1.0
## An eye's pixels, all of them
var size := Vector2.ZERO


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func _process(delta: float) -> void:
	if size != Vector2.ZERO:
		part = clampf(part + (fits / main.map.resolution() - part) * minf(1.0, delta / LATE), 0.5, 1.0)
		OpenXRAPIExtension.new().set_render_region(Rect2i(Vector2i.ZERO, Vector2i(size * part)))


## Whether an eye's picture is the fractal's all over (but for the edge of the part that's drawn, which moves), its rays right
func right(picture: Image) -> bool:
	var edge := int(minf(size.x, size.y) * part * 0.9)
	for y in range(EVERY, edge, EVERY):
		for x in range(EVERY, edge, EVERY):
			var c := picture.get_pixel(x, y)
			if c.b < 0.999 or c.g > 0.001 or c.r * 16.0 > WITHIN:
				return false
	return true


func run() -> void:
	var xr := XRServer.find_interface("OpenXR") as OpenXRInterface
	if xr == null or not xr.is_initialized():
		print("XR AUTO FAIL: no headset")
		get_tree().quit(1)
		return
	xr.render_target_size_multiplier = 1.5
	await get_tree().create_timer(1.0).timeout
	size = xr.get_render_target_size()
	main.map.set_frozen(true)
	var eyes := EyePictures.new()
	eyes.on(get_viewport())
	await get_tree().create_timer(2.0).timeout
	main.map.set_show(3)
	await get_tree().create_timer(0.5).timeout
	var ends: Array[float] = []
	var passed := true
	for fit: float in FITS:
		fits = fit
		var wrong := 0
		var pictures := 0
		var shares := {}
		var until := Time.get_ticks_msec() + PHASE * 1000.0
		while Time.get_ticks_msec() < until:
			for picture in await eyes.take():
				pictures += 1
				wrong += 0 if right(picture) else 1
			for i in APART - 1:
				await get_tree().process_frame
			shares[main.map.resolution()] = true
		print("XR AUTO %.2f of the view fits: share %.3f of %.2f, %d shares on the way, %d of %d pictures wrong" % [fit,
			main.map.resolution(), part, shares.size(), wrong, pictures])
		passed = passed and wrong == 0 and pictures > 20
		ends.append(main.map.resolution())
		if fit == FITS[0]:
			passed = passed and part > LOW - 0.02
	passed = passed and ends[1] == LEAST and ends[2] > ends[1]
	print("XR AUTO %s" % ("PASS" if passed else "FAIL"))
	get_tree().quit(0 if passed else 1)
