extends Node
## Where the renderer's turn goes on the frame's thread (main.gd --map=<a surface map> --test=res://tests/xr_turn.gd
## --profile=<a test's own> [--down=<levels, default 8>] [--frames=<held frames, default 300>]; in a window, or in the
## headset via tools/quest_test.sh; by hand: it prints, it doesn't judge). The drone dives DOWN levels and holds
## there, and over the held frames the renderer's turn (main.gd's frame_draw) is cut in three by the viewport's own
## two marks (the renderer's timestamps "vp_begin_<id>" and "vp_end_<id>", by the thread's clock, kept for a viewport
## whose time is measured), and their means printed with the frame's other stretches:
##   before   from the turn's start to the viewport's: the headset's frame begun (xrBeginFrame) and the scene's update
##            (the renderer's "setup", told apart), then the headset's picture taken to draw into
##            (xrAcquireSwapchainImage, xrWaitSwapchainImage);
##   viewport the viewport's own: its culling and its draws listed;
##   after    from the viewport's end to the turn's: the frame handed to the GPU (and the renderer's wait for the
##            frame before it to be done, its fence), then to the headset (xrEndFrame).
## Made on 19 December 2026: in the headset's dive and climb the turn took as long as the GPU took to draw the frame
## (the GPU's 28 ms: a turn of 28), as if the scripts and the GPU ran one after the other. They don't: held at a light
## view (the triangles monkey's n 0, 72 frames a second) the turn is 3.0 ms with the GPU's 11.3 beside it (2 frames in
## the renderer's queue), and where the GPU takes over a display's period the turn's "after" waits for the frame
## before (n 3: a turn of 22.3, 21.3 of it after the viewport, the GPU's 25.8): the GPU's own time, not a call's.

const Args := preload("res://args.gd")

var main: Node
var down := 8
var held := 300


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--down="):
			down = int(argument.trim_prefix("--down="))
		elif argument.begins_with("--frames="):
			held = int(argument.trim_prefix("--frames="))
	run.call_deferred()


func depth() -> int:
	return int(String(main.map.stats()).split(" ")[1])


func run() -> void:
	main.camera.set_process(false)
	main.gamepad.set_process(false)
	var map = main.map
	for i in range(120):
		map.fly(Vector3.ZERO, 1.0 / 60.0)
		await get_tree().process_frame
	var frames := 0
	while depth() < down and frames < 2000:
		map.fly(-map.up() * 0.08 * map.height(), 1.0 / 60.0)
		await get_tree().process_frame
		frames += 1
	# (the builds of the dive in, the view as it stays)
	for i in range(120):
		map.fly(Vector3.ZERO, 1.0 / 60.0)
		await get_tree().process_frame
	var view: RID = get_viewport().get_viewport_rid()
	RenderingServer.viewport_set_measure_render_time(view, true)
	var device := RenderingServer.get_rendering_device()
	var begin_mark := "vp_begin_%d" % view.get_id()
	var end_mark := "vp_end_%d" % view.get_id()
	# The last frames' turns ([start, end] by the thread's clock, usec, and the renderer's setup, ms): the marks the
	# renderer hands back are a frame's of a few frames ago, found here by its clock
	var turns: Array = []
	var seen := -1
	# (summed: the frame whole, its scripts, the stretch to the turn, the turn, the wait, the GPU; then the turn's
	# three parts and the setup)
	var sums := [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
	var cut := [0.0, 0.0, 0.0, 0.0]
	var counted := 0
	var cuts := 0
	for i in range(held):
		map.fly(Vector3.ZERO, 1.0 / 60.0)
		await get_tree().process_frame
		if main.frame_took <= 0.0:
			continue
		counted += 1
		var parts := [main.frame_took, main.frame_scripts, main.frame_between, main.frame_draw, main.frame_wait,
			RenderingServer.viewport_get_measured_render_time_gpu(view)]
		for part in range(parts.size()):
			sums[part] += parts[part]
		turns.append([main.frame_drawing, main.frame_drawn, RenderingServer.get_frame_setup_time_cpu()])
		if turns.size() > 16:
			turns.pop_front()
		if device == null or device.get_captured_timestamps_frame() == seen:
			continue
		seen = device.get_captured_timestamps_frame()
		var began := -1
		var ended := -1
		for at in range(device.get_captured_timestamps_count()):
			var mark := device.get_captured_timestamp_name(at)
			if mark == begin_mark:
				began = device.get_captured_timestamp_cpu_time(at)
			elif mark == end_mark:
				ended = device.get_captured_timestamp_cpu_time(at)
		for turn in turns:
			if began >= turn[0] and ended >= began and ended <= turn[1]:
				cuts += 1
				cut[0] += (began - turn[0]) / 1000.0
				cut[1] += (ended - began) / 1000.0
				cut[2] += (turn[1] - ended) / 1000.0
				cut[3] += turn[2]
				break
	if counted == 0 or cuts == 0:
		print("XR TURN FAIL: %d frames counted, %d with the viewport's marks" % [counted, cuts])
	else:
		print("TURN at n %d over %d frames, a frame's means: %.1f ms whole: its scripts %.1f, then %.1f to the renderer's turn of %.1f, a wait of %.1f; the GPU %.1f ms" % [
			depth(), counted, sums[0] / counted, sums[1] / counted, sums[2] / counted, sums[3] / counted, sums[4] / counted, sums[5] / counted])
		print("TURN cut (%d frames' marks): %.2f ms before the viewport (the renderer's setup %.2f of it), %.2f the viewport, %.2f after it" % [
			cuts, cut[0] / cuts, cut[3] / cuts, cut[1] / cuts, cut[2] / cuts])
		# (the frames the renderer keeps under way at once: with one, each frame waits for its own GPU work)
		print("TURN the renderer's frames in its queue: %d" % device.get_frame_delay())
		print("XR TURN DONE")
	if Args.user().has("--quit-after") or main.xr == null:
		get_tree().quit()
