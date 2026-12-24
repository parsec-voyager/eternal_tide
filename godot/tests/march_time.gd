extends Node
## What the fractals cost a frame (main.gd --map=<a .march.json or .copies.json> --test=res://tests/march_time.gd, with
## --drone and, on a screen, --disable-vsync before the --; in the headset by tools/quest_test.sh): each map of
## --maps=<name>,<name>... (godot/maps/'s: "menger" is menger.march.json, "fork.copies" is fork.copies.json,
## "sierpinski.fractal" a digit fractal's, the old kind; the run's own map alone if none) held still where it starts,
## drawn, then with the fractal not drawn at all: a line each, "XR MARCH <map> <share>: ...", of the mean and the longest
## frame and the renderer's GPU time (0 on a Mac, whose Metal doesn't tell it: there a frame less the one with nothing
## drawn is the fractal's). Then "XR MARCH DONE".
##
## A solid fractal is drawn at each share of the view's pixels across and down in SHARES (a tree, in triangles, only at
## the first). A share under 1 is drawn into a smaller picture first (crates/godot/src/march_low.rs): the GPU time is
## both's, and its first pass's.
##
## A frame of the headset's is 13.9 ms at 72 Hz, both eyes in it. Its system draws a view in fewer pixels as the GPU's
## load goes up (docs/quest.md), and the smaller picture is a share of those: each line tells how many it had in the
## end.

const Args := preload("res://args.gd")
const SHARES := [1.0, 0.7, 0.5]
## Seconds a view is left to settle (its shader compiled, the GPU's clock up), then measured
const SETTLE := 2.0
const MEASURE := 4.0

var main


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func wait(seconds: float) -> void:
	var until := Time.get_ticks_msec() + seconds * 1000.0
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame


## The view's pixels: an eye's on a headset
func view_size() -> Vector2i:
	var xr := XRServer.find_interface("OpenXR")
	var on := xr != null and xr.is_initialized()
	return Vector2i(xr.get_render_target_size() if on else get_viewport().get_visible_rect().size)


func measure(what: String) -> void:
	await wait(SETTLE)
	var views: Array[RID] = [get_viewport().get_viewport_rid()]
	var low: SubViewport = main.map.low_view() if main.map.has_method("low_view") else null
	if low != null and low.render_target_update_mode != SubViewport.UPDATE_DISABLED:
		views.append(low.get_viewport_rid())
		# (and its first pass)
		for child in low.get_children():
			if child is SubViewport:
				views.append(child.get_viewport_rid())
	for view in views:
		RenderingServer.viewport_set_measure_render_time(view, true)
	var began := Time.get_ticks_usec()
	var last := began
	var longest := 0
	var frames := 0
	var gpu := 0.0
	while last - began < MEASURE * 1e6:
		await get_tree().process_frame
		var now := Time.get_ticks_usec()
		longest = maxi(longest, now - last)
		last = now
		frames += 1
		for view in views:
			gpu += RenderingServer.viewport_get_measured_render_time_gpu(view)
	var drawn: String = "%s pixels an eye" % main.map.drawn_pixels(view_size()) if main.map.has_method("drawn_pixels") \
		else "%d triangles" % main.map.drawn()["triangles"] if main.map.has_method("drawn") else "triangles not counted"
	print("XR MARCH %s: frame %.2f ms, longest %.1f, GPU %.2f ms (%d frames), %s" % [what,
		(last - began) / 1000.0 / frames, longest / 1000.0, gpu / frames, frames, drawn])


func run() -> void:
	var maps: Array[String] = [main.map_path]
	for argument in Args.user():
		if argument.begins_with("--maps="):
			maps.assign(Array(argument.trim_prefix("--maps=").split(",")).map(
				func(name: String) -> String:
					return "res://maps/%s.json" % (name if name.get_extension() in ["copies", "fractal"] else name + ".march")))
	print("XR MARCH on %s, %s, the view %s" % [OS.get_model_name(), RenderingServer.get_video_adapter_name(),
		view_size()])
	for path in maps:
		if path != main.map_path:
			main.load_map(path)
		main.map.set_frozen(true)
		# (a map flown for the first time has its picture taken for the panel, 2 s in or a little more: a frame of an
		# eighth of a second on a Mac, which was counted as the map's)
		while not main.pictured:
			await get_tree().process_frame
		var name := path.get_file().trim_suffix(".json").trim_suffix(".march")
		for share in SHARES if main.map.has_method("set_resolution") else [1.0]:
			if main.map.has_method("set_resolution"):
				main.map.set_resolution(share)
			await measure("%s %.1f" % [name, share])
		print("XR MARCH %s" % main.map.stats())
		main.map.visible = false
		await measure("%s not drawn" % name)
		main.map.visible = true
	print("XR MARCH DONE")
	get_tree().quit()
