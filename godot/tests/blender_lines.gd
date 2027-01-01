extends Node
## The panel's Cavity and Outlines, Blender's Solid view's lines (main.gd's show_lines(), lines.gd), where the map
## starts (main.gd --map=<map> --test=res://tests/blender_lines.gd, in a window: headless Godot draws nothing). Its
## fog off, five pictures: neither, the cavity, the outlines, both, neither again. PASS if
## - neither again is the first picture to the last bit;
## - each of the others has lines, in LEAST of the picture or more;
## - on a map without outlines of its own (a scene's stand aside, so its picture without them isn't to be had): each
##   pixel the outlines change is 1, 2, 3 or 4 quarters of the way to black (Blender's: one for each neighbor of another
##   piece), and each the cavity changes is lighter or darker within Blender's limits (0.28 to 2 times).
## With --rendering-method mobile (the headset's) the map's own materials draw them (main.gd's own_lines()), the map
## made again in place each time they come or go: an outline is any part of a line there, for a pixel a side goes
## through. On a map whose materials don't (a solid fractal's), all five must be the same picture, and with --none on
## one that has none on the screen either (the Cantor cubes and the Sierpinski on the copies' engine). Then what they
## cost: the picture's GPU and CPU time (Godot's own) and the whole frame's, with neither, each and both, taken in turns
## over ROUNDS rounds (--rounds=<n>) as fast as the machine draws, the medians printed. On a Mac the GPU's reads 0
## (Metal gives Godot no such time): the whole frames' tell there, and as they're never shorter than its screen's (8.3
## ms), --scale=2 draws the timed ones twice the size each way (a cost of four times the pixels then). --out=<folder>
## saves the pictures.

const Args := preload("res://args.gd")

## Wait this long for the map's builds before looking (s), and this many frames after each change before a picture
const SETTLE := 8.0
const FRAMES := 12
## The map's to be made again, for its materials to draw the lines or to stop, within this long (s)
const REMADE := 40.0
## The map's builds to have landed within this long after it (s), the picture to stand still within STILL more
const BUILT := 40.0
const STILL := 10.0
## The least share of the picture with lines, for them to count as drawn
const LEAST := 0.002
## How far a line's strength may be off Blender's, for the picture's 8 bits, and the least light that's judged by
## (linear: darker, a step of the 8 bits is too much of it)
const OFF := 0.04
const JUDGED := 0.08
## ... and off it in the headset's renderer, whose picture has 10 bits of light, linear, in place of 16
const OFF_MOBILE := 0.08
## The most of the judged pixels that may be off all the same (a dark color's rounding)
const ALLOWED := 0.005
## Rounds of timing (unless told), and each look's share of one: so many frames, or so long (s) where they're slow; the first few of
## them left out (the time measured is some frames old)
const ROUNDS := 8
const TIMED := 40
const TIMED_MOST := 1.5
const LEFT_OUT := 5

const LOOKS := {"neither": [false, false], "cavity": [true, false], "outlines": [false, true], "both": [true, true]}

var main
var out := ""
var rounds := ROUNDS
var scale := 1.0
var off := OFF
var failed: Array[String] = []


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--out="):
			out = argument.trim_prefix("--out=")
		elif argument.begins_with("--rounds="):
			rounds = int(argument.trim_prefix("--rounds="))
		elif argument.begins_with("--scale="):
			scale = float(argument.trim_prefix("--scale="))
	run.call_deferred()


func frames(n: int) -> void:
	for i in range(n):
		await RenderingServer.frame_post_draw


func look(name: String) -> void:
	main.ui.change("app", "cavity", LOOKS[name][0])
	main.ui.change("app", "outlines", LOOKS[name][1])


func picture(name: String, file: String) -> Image:
	look(name)
	# (the map made again in place, where its materials draw them: reload.gd)
	var waited := 0.0
	while (main.reload.again or main.reload.reading or main.reload.coming != null) and waited < REMADE:
		waited += get_process_delta_time()
		await get_tree().process_frame
	if main.map.get_meta("own_lines", 0) != main.own_lines(main.map_path):
		check("%s: the map's made again in %.0f s" % [file, REMADE], false)
	# (and with it the readouts are shown again)
	main.show_text(false)
	check("%s: the map's builds have landed within %.0f s" % [file, BUILT], await landed())
	var image := shot()
	# (once it stands still: on a machine's first flight of the game shaders are still being compiled behind the first
	# pictures, and on GitHub's Macs, 27 December 2026, one of the five was now and then another than it ended as)
	waited = 0.0
	while true:
		var began := Time.get_ticks_usec()
		var compiled := pipelines()
		await frames(FRAMES)
		var next := shot()
		if next.get_data() == image.get_data():
			break
		waited += (Time.get_ticks_usec() - began) / 1e6
		print("%s: the picture changed yet, %s, %d pipelines made meanwhile" % [file, where(image, next), pipelines() - compiled])
		image = next
		if waited >= STILL:
			check("%s: the picture stands still within %.0f s" % [file, STILL], false)
			break
	if out != "":
		image.save_png(out.path_join("lines_%s.png" % file))
	return image


## Till the map has waited for no build in FRAMES frames (settled()); false: it never came to that. A map made again has
## all its floor and frames to build, and a busy machine's picture stands still between two of them
func landed() -> bool:
	var until := Time.get_ticks_msec() + BUILT * 1000.0
	var rested := 0
	while rested < FRAMES:
		await RenderingServer.frame_post_draw
		rested = rested + 1 if not main.map.has_method("settled") or main.map.settled() else 0
		if Time.get_ticks_msec() > until:
			return false
	return true


func shot() -> Image:
	var image := get_viewport().get_texture().get_image()
	image.convert(Image.FORMAT_RGB8)
	return image


## How many pipelines Godot has compiled since it started
func pipelines() -> int:
	var all := 0
	for kind in [RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_MESH, RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_SURFACE, RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_DRAW, RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_SPECIALIZATION]:
		all += RenderingServer.get_rendering_info(kind)
	return all


## How many pixels two pictures differ in, and in what part of them
func where(one: Image, other: Image) -> String:
	var before := one.get_data()
	var after := other.get_data()
	var count := 0
	var part := Rect2i()
	for i in range(0, before.size(), 3):
		if before[i] != after[i] or before[i + 1] != after[i + 1] or before[i + 2] != after[i + 2]:
			var at := Vector2i(i / 3 % one.get_width(), i / 3 / one.get_width())
			part = part.expand(at) if count > 0 else Rect2i(at, Vector2i.ZERO)
			count += 1
	return "%d pixels from %s to %s" % [count, part.position, part.end]


func check(what: String, held: bool) -> void:
	print("%s: %s" % ["ok" if held else "NOT", what])
	if not held:
		failed.append(what)


## The pixels one picture has other than the plain one, and those of them whose strength (its light over the plain
## picture's) isn't one `right` allows, of those light enough to judge by
func changed(plain: Image, lined: Image, right: Callable) -> Array[int]:
	var before := plain.get_data()
	var after := lined.get_data()
	var light: PackedFloat32Array = []
	for step in range(256):
		light.append(Color8(step, step, step).srgb_to_linear().r)
	var count := 0
	var judged := 0
	var wrong := 0
	for i in range(0, before.size(), 3):
		if before[i] == after[i] and before[i + 1] == after[i + 1] and before[i + 2] == after[i + 2]:
			continue
		count += 1
		# (by its brightest channel; not one that went past the picture's brightest)
		var at := i
		for k in range(i + 1, i + 3):
			if before[k] > before[at]:
				at = k
		if light[before[at]] >= JUDGED and after[at] < 255:
			judged += 1
			if not right.call(light[after[at]] / light[before[at]]):
				wrong += 1
	return [count, judged, wrong]


func quarters(strength: float) -> bool:
	return strength < 0.75 + OFF and absf(strength * 4.0 - roundf(strength * 4.0)) < 4.0 * OFF


func up_to_whole(strength: float) -> bool:
	return strength < 1.0 + off


func limits(strength: float) -> bool:
	return strength > 0.28 - off and strength < 2.0 + off


func median(list: Array) -> float:
	list.sort()
	return list[list.size() / 2] if not list.is_empty() else NAN


func cost() -> void:
	var view := get_viewport().get_viewport_rid()
	RenderingServer.viewport_set_measure_render_time(view, true)
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	Engine.max_fps = 0
	get_viewport().scaling_3d_scale = scale
	var times := {}
	for name in LOOKS:
		times[name] = [[], [], []]
	for turn in range(rounds):
		for name in LOOKS:
			look(name)
			var began := Time.get_ticks_usec()
			var last := began
			var frame := 0
			while frame < LEFT_OUT + 2 or (frame < TIMED and Time.get_ticks_usec() - began < TIMED_MOST * 1e6):
				await RenderingServer.frame_post_draw
				frame += 1
				var now := Time.get_ticks_usec()
				if frame > LEFT_OUT:
					times[name][0].append(RenderingServer.viewport_get_measured_render_time_gpu(view))
					times[name][1].append(RenderingServer.viewport_get_measured_render_time_cpu(view))
					times[name][2].append((now - last) / 1000.0)
				last = now
	print("the picture's time at %s, medians (ms):" % (get_viewport().get_texture().get_size() * scale))
	for name in LOOKS:
		print("  %-9s GPU %.2f  CPU %.2f  the whole frame %.2f  (%d frames)" % [name, median(times[name][0]), median(times[name][1]), median(times[name][2]), times[name][0].size()])


func run() -> void:
	main.camera.autopilot = 0.0
	if RenderingServer.get_current_rendering_method() == "mobile":
		off = OFF_MOBILE
	await get_tree().create_timer(SETTLE).timeout
	while main.load_hold >= 0.0:
		await get_tree().process_frame
	main.show_text(false)
	main.hud.visible = false
	main.ui.visible = false
	main.ui.change("app", "fog", false)
	main.ui.change("app", "cavity_ridge", 1.0)
	main.ui.change("app", "cavity_valley", 1.0)
	var plain := await picture("neither", "neither")
	var cavity := await picture("cavity", "cavity")
	var by_itself: bool = main.map.get_meta("own_lines", 0) > 0
	var outlines := await picture("outlines", "outlines")
	var both := await picture("both", "both")
	var again := await picture("neither", "again")
	check("neither again is the same picture", again.get_data() == plain.get_data())
	if again.get_data() != plain.get_data():
		print("  %s" % where(plain, again))
	if (RenderingServer.get_current_rendering_method() != "forward_plus" and not by_itself) or "--none" in Args.user():
		for lined in [cavity, outlines, both]:
			check("no lines with this renderer", lined.get_data() == plain.get_data())
	else:
		var own: bool = main.map.has_method("set_own_outlines")
		var all := float(plain.get_width() * plain.get_height())
		for row in [["cavity", cavity, limits], ["outlines", outlines, up_to_whole if by_itself else quarters], ["both", both, func(_strength: float) -> bool: return true]]:
			# (a scene's own outlines stay beside its materials', which they cover)
			if by_itself and own and row[0] == "outlines":
				continue
			var found := changed(plain, row[1], row[2])
			check("%s: lines in %.2f%% of the picture" % [row[0], 100.0 * found[0] / all], found[0] >= LEAST * all)
			if by_itself or not own or row[0] == "cavity":
				check("%s: %d of the %d judged not as strong as Blender's" % [row[0], found[2], found[1]], found[2] <= ALLOWED * found[1])
		# (the materials' own are timed by two flights: each look would make the map again)
		if not by_itself:
			await cost()
	print("PASS" if failed.is_empty() else "FAIL: %s" % ", ".join(failed))
	get_tree().quit(0 if failed.is_empty() else 1)
