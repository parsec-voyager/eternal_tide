extends Node
## A recorded flight made into a movie, as evenly as it was flown (tools/flights.sh movie runs it: main.gd --spectator
## --no-link --replay-state=<a flight's log> --replay-smooth --replay-speed=0 --map=<its map>
## --test=res://tests/replay_movie.gd --movie=<out.mp4> --ffmpeg=<the program> [--size=<w>x<h>] [--fps=<n>]
## [--replay-from=<s>] [--replay-to=<s>] [--hud]).
## The flight's clock is set here, a picture's time at a step, however long each takes to draw: the drone on the curve
## through the log's states (fly.gd's --replay-smooth), held there until the map has all its view takes (settled(), at
## most SETTLE_MOST), so nothing is seen being built. No HUD and no text are drawn but a map's credit (Google's terms),
## with --hud the crosshairs and the velocity marker too (an audience's HUD: docs/design.md, "The spectator view").
## The pictures go to ffmpeg as they're drawn. Prints a MOVIE line every PROGRESS seconds, then MOVIE DONE with how many
## pictures were drawn with builds still to come, or MOVIE FAIL, and quits.

const Args := preload("res://args.gd")

## The longest a picture waits for its builds (s), and the first, whose view has none of them yet
const SETTLE_MOST := 5.0
const FIRST_MOST := 60.0
const PROGRESS := 5.0

var main: Node
var movie := ""
var ffmpeg := "ffmpeg"
var size := Vector2i(1920, 1080)
var fps := 60
var waited := 0.0


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--movie="):
			movie = argument.trim_prefix("--movie=")
		elif argument.begins_with("--ffmpeg="):
			ffmpeg = argument.trim_prefix("--ffmpeg=")
		elif argument.begins_with("--size="):
			var sides := argument.trim_prefix("--size=").split("x")
			size = Vector2i(int(sides[0]), int(sides[1]) if sides.size() > 1 else 0)
		elif argument.begins_with("--fps="):
			fps = int(argument.trim_prefix("--fps="))


func fail(why: String) -> void:
	print("MOVIE FAIL: %s" % why)
	set_process(false)
	get_tree().quit(1)


func _process(delta: float) -> void:
	var camera = main.camera
	if camera == null or camera.replay_states.is_empty() or main.map == null:
		waited += delta
		if waited > 10.0:
			fail("no states to follow, or no map")
		return
	# (a new map held over black till its first picture is whole)
	if main.load_hold >= 0.0:
		return
	set_process(false)
	if size.x < 2 or size.y < 2 or size.x % 2 != 0 or size.y % 2 != 0 or fps < 1:
		return fail("a movie's sides are even numbers of pixels, and its pictures at least one a second: not %s at %d" % [size, fps])
	film()


func film() -> void:
	var camera = main.camera
	var map = main.map
	# Its size whatever the window's (spectator.gd's way), every pixel worked out, as fast as they're drawn
	var window := get_window()
	window.content_scale_mode = Window.CONTENT_SCALE_MODE_VIEWPORT
	window.content_scale_aspect = Window.CONTENT_SCALE_ASPECT_KEEP
	window.content_scale_size = size
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	Engine.max_fps = 0
	# (its edges smoothed as the headset's are at their smoothest: xr.gd's antialias())
	get_viewport().msaa_3d = Viewport.MSAA_4X
	# (and the Cavity's lines a point wide by the movie's size, not this screen's: a point is 1/1440 of a MacBook's width)
	if main.lines != null:
		main.lines.reach = maxi(1, roundi(size.x / 1440.0))
	main.show_text(false)
	main.hud.visible = "--hud" in Args.user()
	if main.hud.visible:
		# (set on the map itself: changed in the panel, they'd be saved)
		main.hud.readouts_shown = false
		for part in main.hud.horizon_parts:
			main.hud.horizon_parts[part] = false
		for part in ["ring", "gimbals", "orbit_pivot"]:
			map.set_setting("drone_hud", part, "false")
		map.set_setting("drone_hud", "crosshairs", "true")
		map.set_setting("control_settings", "velocity", "true")
	if map.has_method("set_auto_resolution"):
		map.set_resolution(1.0) # (a solid fractal's: held there)
	elif map.has_method("set_resolution"):
		map.set_resolution(1.0, false)
	# (the pictures' colors are the screen's, sRGB, and said to be)
	var pipe := OS.execute_with_pipe(ffmpeg, ["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24",
		"-video_size", "%dx%d" % [size.x, size.y], "-framerate", str(fps), "-i", "-",
		"-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p", "-c:v", "libx264", "-crf", "16",
		"-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "iec61966-2-1", "-movflags", "+faststart", movie])
	if pipe.is_empty():
		return fail("%s didn't start" % ffmpeg)
	var pictures: FileAccess = pipe["stdio"]
	var from: float = camera.replayed
	var frames := floori((camera.replay_end() - from) * fps) + 1
	var began := Time.get_ticks_msec()
	var told := began
	var unsettled := 0
	for frame in range(frames):
		camera.replayed = from + float(frame) / fps
		var until := Time.get_ticks_msec() + 1000.0 * (FIRST_MOST if frame == 0 else SETTLE_MOST)
		await RenderingServer.frame_post_draw
		while map.has_method("settled") and not map.settled():
			if Time.get_ticks_msec() > until:
				unsettled += 1
				break
			await RenderingServer.frame_post_draw
		if camera.follow_problem != "":
			return fail("%.2f s into the flight: %s" % [camera.replayed, camera.follow_problem])
		var picture := get_viewport().get_texture().get_image()
		if picture.get_size() != size:
			return fail("a picture of %s, not %s" % [picture.get_size(), size])
		picture.convert(Image.FORMAT_RGB8)
		if not pictures.store_buffer(picture.get_data()):
			return fail("ffmpeg stopped: %s" % pipe["stderr"].get_as_text())
		var now := Time.get_ticks_msec()
		if now - told > 1000.0 * PROGRESS:
			told = now
			var spent := (now - began) / 1000.0
			print("MOVIE %.1f of %.1f s of flight, about %d s to go" % [float(frame + 1) / fps, float(frames) / fps,
				ceili(spent * (frames - frame - 1) / (frame + 1))])
	pictures.close()
	while OS.is_process_running(pipe["pid"]):
		await get_tree().process_frame
	if OS.get_process_exit_code(pipe["pid"]) != 0:
		return fail("ffmpeg: %s" % pipe["stderr"].get_as_text())
	print("MOVIE DONE: %d pictures, %.1f s at %d a second, %dx%d, made in %.0f s; %d of them with builds still to come" % [
		frames, float(frames) / fps, fps, size.x, size.y, (Time.get_ticks_msec() - began) / 1000.0, unsettled])
	get_tree().quit()
