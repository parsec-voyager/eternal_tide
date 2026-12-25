extends Node
## A sphere map's lower resolution pass from one share of the pixels to another, as Automatic Resolution steps it
## (main.gd --map=res://maps/sphere_cube.sphere.json --test=res://tests/sphere_steps.gd --window, in a window: headless
## Godot draws nothing): the drone held still, the first frame drawn at each of SHARES against the same view settled
## there. They're the same picture: the step's own frame was drawn with every pixel, a sharp flash, and the dearest frame
## there is just as frames were late (found by a review, 19 December 2026). Prints each step with its frame's time beside
## the settled ones', and SPHERE STEPS PASS or FAIL, then quits.

const Pictures := preload("res://tests/pictures.gd")

## The shares of the pixels across and down, one after another (the first from every pixel, which has no picture of the
## pass's to read yet: not looked at)
const SHARES := [0.5, 0.65, 0.4, 0.8, 0.3]
const SETTLE := 12
## How deep the view is (the world's n at least), where the ground fills it
const DEPTH := 20
## The most pixels of a step's frame another color than the settled view's
const MOST := 0.001

var main: Node


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func frames(n: int) -> void:
	for i in n:
		await RenderingServer.frame_post_draw


func picture() -> Image:
	var image := get_tree().root.get_texture().get_image()
	image.convert(Image.FORMAT_RGB8)
	return image


## The share of the pixels that differ between two pictures of a size
func differing(a: Image, b: Image) -> float:
	var x := a.get_data()
	var y := b.get_data()
	var differ := 0
	var runs := Pictures.different_runs(x, y, 3 * a.get_width())
	for r in range(0, runs.size(), 2):
		for i in range(runs[r], runs[r + 1], 3):
			differ += int(x[i] != y[i] or x[i + 1] != y[i + 1] or x[i + 2] != y[i + 2])
	return 3.0 * differ / x.size()


func run() -> void:
	var map = main.map
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	Engine.max_fps = 0
	main.show_text(false)
	main.hud.visible = false
	# (fly.gd's autopilot, so a controller doesn't fly the drone: its glide does nothing to a held map)
	main.camera.autopilot = 1.0e9
	main.camera.dive = 0.0
	map.set_frozen(true)
	while map.depth() < DEPTH:
		map.descend(12.0)
		await get_tree().process_frame
	main.camera.look = 30.0
	await frames(SETTLE)
	main.camera.set_process(false)
	var passed := DisplayServer.get_name() != "headless"
	for k in SHARES.size() if passed else 0:
		map.set_resolution(SHARES[k], false)
		var began := Time.get_ticks_usec()
		# (the share's set after a frame is drawn: the next one is its first)
		await frames(1)
		var first := (Time.get_ticks_usec() - began) / 1000.0
		var step := picture()
		await frames(SETTLE)
		began = Time.get_ticks_usec()
		await frames(SETTLE)
		var settled := (Time.get_ticks_usec() - began) / 1000.0 / SETTLE
		var off := differing(step, picture())
		var said: String = map.stats()
		var right := (k == 0 or off <= MOST) and said.contains("resolution %.2f" % SHARES[k]) and not said.contains("not read")
		passed = passed and right
		print("SPHERE STEPS to %.2f: %.2f%% of its first frame's pixels aren't the settled view's, %.1f ms for %.1f%s" % [
				SHARES[k], 100.0 * off, first, settled, "" if right else " (FAIL)"])
	print("SPHERE STEPS %s" % ["PASS" if passed else "FAIL"])
	get_tree().quit(0 if passed else 1)
