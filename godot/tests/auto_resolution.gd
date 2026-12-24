extends Node
## The view's resolution on a screen (main.gd --map=<any map> --test=res://tests/auto_resolution.gd --auto-resolution, in a
## window of 600 lines or more): resolution.gd in the game, with a made-up graphics card's times in the real one's place,
## so it goes the same on any computer. Off, or on with a card that keeps up, the picture is the same to the pixel. With
## a card two and a half times too slow it's drawn in as many pixels as that card can, and never fewer than the least;
## the HUD over it is the same to the pixel; and once the card keeps up again so is the picture. A processor too slow
## changes nothing, nor does a slow card with the setting off, or a map that sizes its own costly picture.
## With --real the computer's own times instead: a line a second of what it comes to (for a computer too slow for the
## map; the cloud's software drawing is one). "AUTO RES PASS", or what's NOT so and FAIL.

const Args := preload("res://args.gd")
const Controls := preload("res://tests/easy_controls.gd")

var main
var resolution
var failures := 0
var errors := Controls.Errors.new()
## The made-up card: how long it takes over the view at all its pixels, and the processor over a frame (ms)
var whole := 8.0
var processor := 4.0


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	get_tree().create_timer(200.0).timeout.connect(func() -> void:
		print("AUTO RES FAIL (stuck)")
		get_tree().quit(1))
	run.call_deferred()


func check(what: String, ok: bool, got = null) -> void:
	print("AUTO RES %s: %s%s" % ["ok" if ok else "NOT", what, "" if ok else " (got %s)" % [got]])
	if not ok:
		failures += 1


func frames(n: int) -> void:
	for k in range(n):
		await get_tree().process_frame


## The view as it's drawn now (its new buffers drawn into first)
func picture() -> Image:
	await frames(3)
	await RenderingServer.frame_post_draw
	return get_viewport().get_texture().get_image()


## How many of two pictures' pixels differ
func differ(a: Image, b: Image) -> int:
	if a.get_size() != b.get_size():
		return -1
	var one := a.get_data()
	var other := b.get_data()
	if one == other:
		return 0
	var size := one.size() / (a.get_width() * a.get_height())
	var count := 0
	for k in range(0, one.size(), size):
		if one.slice(k, k + size) != other.slice(k, k + size):
			count += 1
	return count


## So many frames of the made-up card (told, not drawn: a computer slow at drawing would be minutes over them)
func card(ms: float, n: int, processor_ms := 4.0) -> void:
	whole = ms
	processor = processor_ms
	for k in range(n):
		resolution._process(0.0)
	await frames(1)


func run() -> void:
	resolution = main.resolution
	while main.load_hold >= 0.0 or main.since_load < 3.0:
		await get_tree().process_frame
	if "--real" in Args.user():
		await real()
		return
	resolution.made_up = func(share: float) -> Array:
		var on_card := 1.0 + whole * share * share
		return [maxf(maxf(on_card, processor), 1000.0 * resolution.may), on_card, processor]
	main.ui.change("app", "auto_resolution", false)
	# (a still view: the flight paused, the panel's own notes and the frame rate's number gone)
	get_tree().paused = true
	main.ui.change("app", "fps", false)
	main.ui.change("app", "text", false)
	await frames(10)
	var before := await picture()
	var again := differ(before, await picture())
	check("a still view", again == 0, again)
	var view := get_viewport()
	var least := ceilf(resolution.least_lines / before.get_height() * 20.0 - 0.001) / 20.0
	check("a window high enough to draw in fewer lines", least < 0.95, before.get_size())
	await card(40.0, 200)
	check("off, a slow card changes nothing", view.scaling_3d_scale == 1.0, view.scaling_3d_scale)
	main.ui.change("app", "auto_resolution", true)
	await card(12.0, 400)
	check("a card that keeps up: every pixel drawn", view.scaling_3d_scale == 1.0, view.scaling_3d_scale)
	var differs := differ(before, await picture())
	check("the picture is the one without it, to the pixel", differs == 0, differs)
	await card(6.0, 400, 30.0)
	check("a processor too slow: every pixel drawn", view.scaling_3d_scale == 1.0, view.scaling_3d_scale)
	# (the most that fits a card is 0.8 of a frame's time, give or take a step)
	resolution.least_lines = 0.3 * before.get_height()
	await card(40.0, 400)
	var fits := sqrt((0.8 * 1000.0 * resolution.may - 1.0) / 40.0)
	check("a card two and a half times too slow: drawn in what it can", absf(view.scaling_3d_scale - fits) < 0.06, [view.scaling_3d_scale, fits])
	differs = differ(before, await picture())
	check("another picture then", differs > 1000, differs)
	resolution.least_lines = resolution.LEAST_LINES
	await card(400.0, 400)
	check("a card twenty times too slow: at the least", is_equal_approx(view.scaling_3d_scale, least), [view.scaling_3d_scale, least])
	# The HUD alone, over black
	main.map.visible = false
	main.world_environment.environment = Environment.new()
	var coarse := await picture()
	await card(5.0, 2000)
	check("a card that keeps up again: every pixel drawn", view.scaling_3d_scale == 1.0, view.scaling_3d_scale)
	differs = differ(coarse, await picture())
	check("the HUD is as sharp at the least", differs == 0, differs)
	main.map.visible = true
	main.world_environment.environment = main.environment
	differs = differ(before, await picture())
	check("the picture is the first one again, to the pixel", differs == 0, differs)
	await card(400.0, 400)
	main.ui.change("app", "auto_resolution", false)
	await frames(2)
	check("off in the middle of it: every pixel at once", view.scaling_3d_scale == 1.0, view.scaling_3d_scale)
	main.ui.change("app", "auto_resolution", true)
	get_tree().paused = false
	if ResourceLoader.exists("res://maps/mandelbrot.mandelbrot.json") or FileAccess.file_exists("res://maps/mandelbrot.mandelbrot.json"):
		main.load_map("res://maps/mandelbrot.mandelbrot.json")
		await frames(3)
		await card(400.0, 200)
		check("the Mandelbrot floor sizes its own", view.scaling_3d_scale == 1.0, view.scaling_3d_scale)
		main.ui.change("mandelbrot", "auto_resolution", false)
		await frames(2)
		await card(400.0, 200)
		check("held there, the view's goes down", is_equal_approx(view.scaling_3d_scale, least), view.scaling_3d_scale)
	done()


## The computer's own times, a line a second
func real() -> void:
	var began := Time.get_ticks_msec()
	var last := began
	var count := 0
	while last - began < 20000:
		await get_tree().process_frame
		var now := Time.get_ticks_msec()
		count += 1
		if now - last >= 1000:
			var told: Array = resolution.took()
			print("AUTO RES %.0f s: %.1f frames a second, resolution %.2f, the card %.1f ms, the processor %.1f ms" % [
				(now - began) / 1000.0, 1000.0 * count / (now - last), resolution.share, told[1], told[2]])
			last = now
			count = 0
	done()


func done() -> void:
	if not errors.found.is_empty():
		failures += 1
		print("AUTO RES NOT: errors: %s" % ", ".join(errors.found))
	print("AUTO RES %s" % ("PASS" if failures == 0 else "FAIL"))
	get_tree().quit(0 if failures == 0 else 1)
