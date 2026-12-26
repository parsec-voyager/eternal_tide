extends Node
## A map just loaded is drawn unseen first in the headset, till its frames come in time (main.gd's draw_unseen()): here
## without one, asked for by the test (main.gd --test=res://tests/unseen_start.gd --map=<a surface map>, drawn). Each of
## --maps= (or the map flown) is loaded as ever and left to settle, then again unseen, with the fog on and off and
## Blender's cavity and outlines drawn. While it's unseen it must be drawn (LEAST of the triangles seen before: how far
## out the 3D frames reach goes by how busy the computer is, without them it's every one), black to the last pixel, and
## not flown; then seen, with the fog and the picture of the first load again (no more than MOST of the pixels other, by
## OTHER). And it lasts as it should by a made-up headset's frames: STEADY_FRAMES of them in time; some late all the
## while, STEADY_MOST s. (--out=<folder>: the two pictures kept.)
## UNSEEN START PASS, or FAIL and why.

const Args := preload("res://args.gd")
const LEAST := 0.5
const MOST := 0.01
const OTHER := 8
const SETTLED := 60

var main: Node
var problems := PackedStringArray()


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	run.call_deferred()


func check(right: bool, what: String) -> void:
	print("UNSEEN START %s: %s" % ["ok" if right else "NOT", what])
	if not right:
		problems.append(what)


## The next picture, without what isn't the map's: the HUD and the text
func picture() -> Image:
	main.hud.visible = false
	main.readout.visible = false
	main.attribution.visible = false
	await RenderingServer.frame_post_draw
	var image := get_viewport().get_texture().get_image()
	image.convert(Image.FORMAT_RGB8)
	return image


func brightest(image: Image) -> int:
	var most := 0
	for byte in image.get_data():
		most = maxi(most, byte)
	return most


## The share of the pixels that differ by more than OTHER in a channel
func other(a: Image, b: Image) -> float:
	var one := a.get_data()
	var two := b.get_data()
	var count := 0
	for i in range(0, one.size(), 3):
		if maxi(maxi(absi(one[i] - two[i]), absi(one[i + 1] - two[i + 1])), absi(one[i + 2] - two[i + 2])) > OTHER:
			count += 1
	return count / (one.size() / 3.0)


func drawn() -> int:
	return RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_PRIMITIVES_IN_FRAME)


func settled() -> void:
	while main.map == null or main.load_hold >= 0.0 or not main.map.settled():
		await get_tree().process_frame
	for k in SETTLED:
		await get_tree().process_frame


func flown(path: String) -> void:
	var name := path.get_file().get_basename()
	main.unseen_always = false
	main.load_map(path)
	await settled()
	var fog: Dictionary = main.fog_set.duplicate()
	var before := await picture()
	var whole := drawn()
	main.unseen_always = true
	main.load_map(path)
	while main.unseen < 0.0:
		await get_tree().process_frame
	# (held there till it's all in: as long as the test looks)
	var state: String = main.map.flight_state()
	var most := 0
	var rested := 0
	var last: Image
	while rested < SETTLED:
		rested = rested + 1 if main.map.settled() else 0
		main.steady = 0
		main.unseen = 0.0
		last = await picture()
		most = maxi(most, brightest(last))
	for argument in Args.user():
		if argument.begins_with("--out="):
			before.save_png(argument.trim_prefix("--out=").path_join("%s_seen.png" % name))
			last.save_png(argument.trim_prefix("--out=").path_join("%s_unseen.png" % name))
	var there := drawn()
	check(main.unseen >= 0.0 and main.map.is_visible_in_tree() and there >= LEAST * whole,
			"%s: drawn while it's unseen, %d triangles of %d" % [name, there, whole])
	check(most == 0, "%s: black meanwhile (its brightest %d of 255)" % [name, most])
	check(state == main.map.flight_state(), "%s: not flown meanwhile" % name)
	await settled()
	check(fog == main.fog_set, "%s: its own fog again" % name)
	var share := other(before, await picture())
	check(share <= MOST, "%s: then the picture it has as ever (%.3f%% of it other)" % [name, 100.0 * share])


func run() -> void:
	await settled()
	# How long it lasts, by frames 14 ms long and by late ones, at 72 Hz
	main.draw_unseen(true)
	var count := 1
	while not main.unseen_done(0.0139, 14.2):
		count += 1
	check(count == main.STEADY_FRAMES, "seen after %d frames in time (%d)" % [count, main.STEADY_FRAMES])
	main.draw_unseen(false)
	main.draw_unseen(true)
	count = 1
	while not main.unseen_done(0.0278, 14.2 if count % main.STEADY_FRAMES else 27.8):
		count += 1
	check(absf(count * 0.0278 - main.STEADY_MOST) < 0.03, "late now and then: seen after %.2f s" % (count * 0.0278))
	main.draw_unseen(false)
	check(main.fog_set == main.fog_own and main.environment.background_energy_multiplier == 1.0, "its light as it was")
	var maps := Array(Args.user()).filter(func(a): return a.begins_with("--maps="))
	var paths: Array = [main.map_path] if maps.is_empty() else Array(maps[0].trim_prefix("--maps=").split(",")).map(
			func(m): return "res://maps/%s.json" % m)
	for lines in [false, true]:
		main.ui.change("app", "cavity", lines)
		main.ui.change("app", "outlines", lines)
		main.ui.change("app", "fog", not lines)
		for path in paths:
			await flown(path)
	print("UNSEEN START %s" % ("PASS" if problems.is_empty() else "FAIL: %s" % "; ".join(problems)))
	get_tree().quit(0 if problems.is_empty() else 1)
