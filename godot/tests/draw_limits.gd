extends Node
## What a map gives a graphics chip to draw in a set dive, for tools/draw_limits.py, which flies it, counts and judges:
## main.gd --test=res://tests/draw_limits.gd --dive=<heights a second> with draw_count.c's layer under Godot, its count
## read from the file DRAW_COUNT names. STOPS + 1 moments from the start on, STEP s of the dive apart (--step=<s>):
## prints a DRAWN line for each, the triangles in the view that face the eye and the draw calls, then DRAWN ALL, and
## quits.
##
## The same dive every time, however slow the machine: the drone waits after each frame of it till every build asked for
## has landed (settled()), so it's the whole picture that's counted, which a flight has only where its builds keep up.
## Seen as by the headset's eyes, both at once: as wide, and each far mesh as coarse as with that many pixels.

const Args := preload("res://args.gd")
const STOPS := 8
## Pictures drawn at each stop, the last of them read: what's outside the view is blanked a few looks after it was last
## in it (floor_view.rs's LAG), and the first has what was sent on the way in it
const PICTURES := 6
## The frames in a row that nothing's waited for: by the way, and at a stop
const RESTED := 10
## How long that's waited for at the most (s)
const PATIENCE := 60.0
## The headset's eyes together, up and down (degrees), the window as wide as they are; and the pixels of one, a radian
## (frames.rs's PIXELS_A_RADIAN)
const HIGH := 97.0
const PIXELS_A_RADIAN := 1146.0


## The eyes' lens in place of the map's own, after main.gd's work each frame (10) and before the map is told the view
class Lens extends Node:
	var camera: Camera3D

	func _process(_delta: float) -> void:
		camera.keep_aspect = Camera3D.KEEP_HEIGHT
		camera.fov = HIGH


var main: Node
var step := 0.5


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--step="):
			step = float(argument.trim_prefix("--step="))
	var lens := Lens.new()
	lens.camera = main.camera
	lens.process_priority = 20
	add_child(lens)
	run.call_deferred()


## The map drawn, or not: on the way it isn't. (The loop let go isn't enough: Godot draws all the same whenever there's
## a mesh to send on)
func draws(on: bool) -> void:
	RenderingServer.render_loop_enabled = on
	get_viewport().disable_3d = not on


## Till nothing's been waited for in so many frames; false: it never came
func rest(frames: int) -> bool:
	var until := Time.get_ticks_msec() + PATIENCE * 1000.0
	var rested := 0
	while true:
		rested = rested + 1 if not main.map.has_method("settled") or main.map.settled() else 0
		if rested >= frames:
			return true
		if Time.get_ticks_msec() > until:
			return false
		await get_tree().process_frame
		if rested == 0:
			OS.delay_msec(1)
	return false


func run() -> void:
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	main.show_text(false)
	main.hud.visible = false
	var view := get_viewport()
	view.mesh_lod_threshold = 0.5 * view.get_visible_rect().size.y / tan(deg_to_rad(0.5 * HIGH)) / PIXELS_A_RADIAN
	draws(false)
	# (a triangle blanked as no eye sees it, one corner three times over, is counted where its object is drawn from both
	# sides: three sides without a length in the view. All of them sent, what's in the view and faces the eye is as many)
	if main.map.has_method("set_seen_groups"):
		main.map.set_seen_groups(false)
	var camera: Camera3D = main.camera
	for stop in range(STOPS + 1):
		var whole := true
		while whole and camera.flown < stop * step - 0.001:
			camera.autopilot = INF
			await get_tree().process_frame
			camera.autopilot = 0.0
			whole = await rest(1)
		if not (whole and await rest(RESTED)):
			print("DRAWN FAIL: builds still under way after %.0f s" % PATIENCE)
			get_tree().quit(1)
			return
		draws(true)
		for k in range(PICTURES):
			await RenderingServer.frame_post_draw
		var calls := RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_DRAW_CALLS_IN_FRAME)
		var sent := RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_PRIMITIVES_IN_FRAME)
		draws(false)
		var counts := FileAccess.get_file_as_string(OS.get_environment("DRAW_COUNT")).split("\n", false)
		if counts.is_empty():
			print("DRAWN FAIL: nothing counted: no DRAW_COUNT, or no layer under Godot (tools/draw_limits.py)")
			get_tree().quit(1)
			return
		print("DRAWN %.2f s, height %s: %s triangles, %d draw calls, %d triangles sent" % [camera.flown, String.num_scientific(main.map.height()), counts[-1], calls, sent])
	print("DRAWN ALL")
	get_tree().quit()
