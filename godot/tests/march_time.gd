extends Node
## What the fractals cost a frame (main.gd --map=<a .march.json or .copies.json> --test=res://tests/march_time.gd, with
## --drone and, on a screen, --disable-vsync before the --; in the headset by tools/quest_test.sh): each map of
## --maps=<name>,<name>... (godot/maps/'s: "menger" is menger.march.json, "fork.copies" is fork.copies.json,
## "sierpinski.fractal" is sierpinski.fractal.json; the run's own map alone if none) held still where it starts,
## drawn, then with the fractal not drawn at all: a line each, "XR MARCH <map> <share>: ...", of the mean and the longest
## frame and the renderer's GPU time (0 on a Mac, whose Metal doesn't tell it: there a frame less the one with nothing
## drawn is the fractal's). Then "XR MARCH DONE".
##
## A solid fractal is drawn at each share of the view's pixels across and down in SHARES (a tree, in triangles, only at
## the first). A share under 1 is drawn into a smaller picture first (crates/godot/src/march_low.rs): the GPU time is
## both's, and its first pass's.
##
## --auto: in a headset, automatic resolution instead (crates/godot/src/march_share.rs): each map from each of FROM, a
## line a second ("XR MARCH <map> from <share>, 3 s: ...") till the share has stayed as it is for STILL seconds, or MOST
## of them, then measured as above. The first with a picture of the headset's own before and after ("XR SHOT
## <map>_<share>", "XR SHOT <map>_auto_<share>").
## --open=<times>: only how each map opens, loaded anew so often, a line each: how long it's held unseen, then its first
## OPENED seconds seen: the frames later than main.gd's STEADY_LATE and the longest, the pixels and the share as it's
## shown and after.
## --smooth-edges: with the rays that smooth the edges (godot/march_corners.gdshaderinc), as the panel\'s Smooth Edges; else
## without them, whatever the panel says.
## --fly=<seconds>: nothing held still, each map dived into for so long (fly.gd's autopilot, --dive=<heights a second>),
## a line a second.
##
## A frame of the headset's is 13.9 ms at 72 Hz, both eyes in it. Its system draws a view in fewer pixels as the GPU's
## load goes up (docs/quest.md), and the smaller picture is a share of those: each line tells how many it had in the
## end.

const Args := preload("res://args.gd")
const SHARES := [1.0, 0.7, 0.5]
const FROM := [0.5, 1.0]
const STILL := 4
const MOST := 25
## Seconds for a picture of the headset's own
const SHOT := 3.0
## Seconds a view is left to settle (its shader compiled, the GPU's clock up), then measured
const SETTLE := 2.0
const MEASURE := 4.0
## (under main.gd's THUMBNAIL_AFTER: a map's first picture for the panel has frames of its own)
const OPENED := 1.5

var main
## Seconds of each map's dive (0: the maps are held still)
var dive := 0


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


## (kept so each frame: a headset's start, after this one's, hands the drone to the controllers)
func _process(_delta: float) -> void:
	if dive > 0:
		main.camera.drone = false
		main.camera.autopilot = INF


func wait(seconds: float) -> void:
	var until := Time.get_ticks_msec() + seconds * 1000.0
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame


## The view's pixels: an eye's on a headset
func view_size() -> Vector2i:
	var xr := XRServer.find_interface("OpenXR")
	var on := xr != null and xr.is_initialized()
	return Vector2i(xr.get_render_target_size() if on else get_viewport().get_visible_rect().size)


## The renderer's GPU time of a frame (ms), all the viewports the map is drawn in
func gpu_time(views: Array[RID]) -> float:
	var sum := 0.0
	for view in views:
		sum += RenderingServer.viewport_get_measured_render_time_gpu(view)
	return sum


func measured_views() -> Array[RID]:
	var views: Array[RID] = [get_viewport().get_viewport_rid()]
	var low: SubViewport = main.map.low_view() if main.map.has_method("low_view") else null
	if low != null and low.render_target_update_mode != SubViewport.UPDATE_DISABLED:
		# (and the passes before it, each in the next, and the corners after it, which it's in itself)
		var pass_: Node = main.map.corner_view() if main.map.has_method("corner_view") and main.map.corner_view() != null \
			else low
		while pass_ != null:
			views.append(pass_.get_viewport_rid())
			var before := pass_.get_children().filter(func(child: Node) -> bool: return child is SubViewport)
			pass_ = before[0] if not before.is_empty() else null
	for view in views:
		RenderingServer.viewport_set_measure_render_time(view, true)
	return views


## The frames of so many seconds from now on, and a line of them
func measure(what: String, seconds := MEASURE) -> void:
	var views := measured_views()
	var began := Time.get_ticks_usec()
	var last := began
	var longest := 0
	var frames := 0
	var gpu := 0.0
	while last - began < seconds * 1e6:
		await get_tree().process_frame
		var now := Time.get_ticks_usec()
		longest = maxi(longest, now - last)
		last = now
		frames += 1
		gpu += gpu_time(views)
	var drawn: String = "%s pixels an eye" % main.map.drawn_pixels(view_size()) if main.map.has_method("drawn_pixels") \
		else "%d triangles" % main.map.drawn()["triangles"] if main.map.has_method("drawn") else "triangles not counted"
	print("XR MARCH %s: frame %.2f ms, longest %.1f, GPU %.2f ms (%d frames), %s" % [what,
		(last - began) / 1000.0 / frames, longest / 1000.0, gpu / frames, frames, drawn])


func trace(what: String, seconds: int, till_still: bool) -> void:
	# (what's drawn in triangles has no share)
	var shared: bool = main.map.has_method("resolution")
	var still := 0
	for second in seconds:
		var before: float = main.map.resolution() if shared else 1.0
		await measure("%s, %d s" % [what, second + 1], 1.0)
		if not shared:
			continue
		var share: float = main.map.resolution()
		print("XR MARCH     share %.3f" % share)
		still = still + 1 if share == before else 0
		if till_still and still >= STILL:
			return


func shot(name: String) -> void:
	print("XR SHOT %s_%.2f" % [name, main.map.resolution()])
	await wait(SHOT)


func follow(name: String) -> void:
	for share: float in FROM:
		main.map.set_resolution(share)
		await wait(SETTLE)
		if share == FROM[0]:
			await shot(name)
		main.map.set_auto_resolution(true)
		await trace("%s from %.1f" % [name, share], MOST, true)
		if share == FROM[0]:
			await shot("%s_auto" % name)
		await measure("%s auto from %.1f, at %.3f" % [name, share, main.map.resolution()])


## What a map's drawn in (the same for a map that has no share)
func drawn_in() -> String:
	return "%s pixels an eye at %.3f" % [main.map.drawn_pixels(view_size()), main.map.resolution()] \
		if main.map.has_method("resolution") else "no share"


func open(path: String, which: int) -> void:
	main.load_map(path)
	main.map.set_frozen(true)
	var held := Time.get_ticks_usec()
	while main.load_hold >= 0.0:
		await get_tree().process_frame
	held = Time.get_ticks_usec() - held
	var at_first := drawn_in()
	var last := Time.get_ticks_usec()
	var until := last + OPENED * 1e6
	var longest := 0
	var late := 0
	while last < until:
		await get_tree().process_frame
		var now := Time.get_ticks_usec()
		longest = maxi(longest, now - last)
		late += 1 if (now - last) / 1000.0 > main.STEADY_LATE else 0
		last = now
	print("XR MARCH %s opened, %d: held %.2f s, then %d late frames in %.1f s, longest %.1f ms; %s, then %s" % [
		path.get_file().trim_suffix(".json").trim_suffix(".march"), which, held / 1e6, late, OPENED, longest / 1000.0,
		at_first, drawn_in()])


func run() -> void:
	var times := 0
	var maps: Array[String] = [main.map_path]
	for argument in Args.user():
		if argument.begins_with("--fly="):
			dive = int(argument.trim_prefix("--fly="))
		if argument.begins_with("--open="):
			times = int(argument.trim_prefix("--open="))
		if argument.begins_with("--maps="):
			maps.assign(Array(argument.trim_prefix("--maps=").split(",")).map(
				func(name: String) -> String:
					return "res://maps/%s.json" % (name if name.get_extension() in ["copies", "fractal"] else name + ".march")))
	print("XR MARCH on %s, %s, the view %s" % [OS.get_model_name(), RenderingServer.get_video_adapter_name(),
		view_size()])
	if times > 0:
		# (the run's own start isn't any opening's)
		await wait(SETTLE)
		for path in maps:
			for which in times:
				await open(path, which + 1)
		print("XR MARCH DONE")
		get_tree().quit()
		return
	for path in maps:
		if path != main.map_path:
			main.load_map(path)
		main.map.set_frozen(dive == 0)
		if main.map.has_method("set_smoothed"):
			main.map.set_smoothed(Args.user().has("--smooth-edges"))
		# (a map flown for the first time has its picture taken for the panel, 2 s in or a little more: a frame of an
		# eighth of a second on a Mac, which was counted as the map's)
		while not main.pictured:
			await get_tree().process_frame
		var name := path.get_file().trim_suffix(".json").trim_suffix(".march")
		if dive > 0:
			await trace("%s dive" % name, dive, false)
			print("XR MARCH %s" % main.map.stats())
			continue
		if Args.user().has("--auto") and main.map.has_method("set_auto_resolution"):
			await follow(name)
		else:
			for share in SHARES if main.map.has_method("set_resolution") else [1.0]:
				if main.map.has_method("set_resolution"):
					main.map.set_resolution(share)
				await wait(SETTLE)
				await measure("%s %.1f" % [name, share])
		print("XR MARCH %s" % main.map.stats())
		main.map.visible = false
		await wait(SETTLE)
		await measure("%s not drawn" % name)
		main.map.visible = true
	print("XR MARCH DONE")
	get_tree().quit()
