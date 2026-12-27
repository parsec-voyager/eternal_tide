extends Node
## The Mandelbrot floor by a small copy of the set, deep down (main.gd --map=<a .mandelbrot.json>
## --test=res://tests/mandelbrot_copies.gd --profile=<a test's own> [--shots=<folder>: its pictures], in a window): the
## map's own file with another center, a copy of the set 10^-47.6 of its size, looked at from over it at each of FAR its
## size. The copy must be there from near by, the sea round it, and from afar the pattern round it. There an
## orbit comes back to within 10^-24 of 0 once a period, and the next offset from the reference's is some 10^-48: under
## a float32's least it was 0 from then on, and the floor all land, one flat color (27 December 2026). Prints
## MANDELBROT COPIES PASS or FAIL.

const Args := preload("res://args.gd")
const CENTER := ["-0.00000000000000000000000036941597714206862464333141709869069923671",
	"0.99999999999999999999999615619371184015782794557128345380207067134"]
const SIZE := 2.5e-48
## How many of the copy's sizes the camera is over it, and the least and most of the picture that's land (its green well
## over its blue, which the shoals' is not)
const FAR := {3: [0.05, 0.6], 10000: [0.0, 0.05]}
const HEIGHT := 2000.0
## The least colors in a picture (the land with its fog alone has some 40)
const COLORS := 500
## The least and the longest wait for the floor's reference orbit (seconds)
const WAIT := [1.0, 60.0]

var main: Node
var folder := ""


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--shots="):
			folder = argument.trim_prefix("--shots=")
	run.call_deferred()


func run() -> void:
	while main.map == null:
		await get_tree().process_frame
	var data: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(main.map_path))
	var problems := []
	for far: int in FAR:
		var path := "user://mandelbrot_copies_%d.mandelbrot.json" % far
		data.merge({"center": CENTER, "units": far * SIZE / HEIGHT, "camera": [0.0, 0.0, HEIGHT],
			"auto_resolution": false, "resolution": 0.5}, true)
		data["rig"]["camera_rotation"] = [1.0, 0.0, 0.0, 0.0]
		FileAccess.open(path, FileAccess.WRITE).store_string(JSON.stringify(data, "", false, true))
		main.load_map(path)
		var picture := await drawn()
		if folder != "":
			picture.save_png(folder.path_join("mandelbrot_copies_%d.png" % far))
		var colors := {}
		var land := 0
		for y in picture.get_height():
			for x in picture.get_width():
				var color := picture.get_pixel(x, y)
				colors[color.to_rgba32()] = true
				land += int(color.g > 1.3 * color.b)
		var share := float(land) / (picture.get_width() * picture.get_height())
		print("MANDELBROT COPIES at %d of its size: %d colors, %.1f%% land; %s" % [far, colors.size(), 100.0 * share, main.map.stats()])
		if colors.size() < COLORS or share < FAR[far][0] or share > FAR[far][1]:
			problems.append("at %d of its size %d colors and %.1f%% land" % [far, colors.size(), 100.0 * share])
	print("MANDELBROT COPIES " + ("PASS" if problems.is_empty() else "FAIL: " + "; ".join(problems)))
	get_tree().quit(0 if problems.is_empty() else 1)


## The floor alone, held where it is, by the reference orbit it settles on
func drawn() -> Image:
	main.show_text(false)
	main.hud.show_fps = false
	main.hud.readouts_shown = false
	main.map.set_frozen(true)
	# (nothing's drawn till then: on a machine without a graphics chip each frame takes half a second)
	RenderingServer.render_loop_enabled = false
	var began := Time.get_ticks_msec()
	var state: Dictionary = {}
	while state.is_empty() or state.searching or state.job or state.making or Time.get_ticks_msec() - began < 1000.0 * WAIT[0]:
		if Time.get_ticks_msec() - began > 1000.0 * WAIT[1]:
			break
		await get_tree().process_frame
		state = main.map.reference_state()
	RenderingServer.render_loop_enabled = true
	for i in 5:
		await RenderingServer.frame_post_draw
	return get_viewport().get_texture().get_image()
