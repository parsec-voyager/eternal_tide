extends Node
## The flight paused and the view turned, as a head turns in the headset (xr.gd goes on through a pause): what's in the
## view is drawn, the frames' pieces and the floor's (main.gd --test=res://tests/paused_view.gd --map=<a map with
## frames>; a flight before it as frames_view.gd's: --autopilot=<longer than FLIES> --dive=<heights a second>). FLIES s
## in, paused, the view is turned through TURNS (degrees about the camera's own up, then its right): in each the frames
## and the floor's levels were told of the view and no piece an eye's view reaches is left out, and in a window the
## picture is the same as with everything drawn (main.frames_whole). (Till 23 December 2026 the view was told only
## while flying, and the frames were missing where the head turned to.) Prints PAUSED VIEW lines, then PASS or FAIL,
## and quits. --out=<folder>: the pictures that differ.

const Args := preload("res://args.gd")
const FLIES := 15.0
const TURNS := [[0, 0], [40, 0], [90, 0], [150, 0], [180, 20], [240, -30], [300, 40], [0, -60], [0, 60], [0, 0]]

var main: Node
var out := ""
var from: Basis
var turn := Basis.IDENTITY
var turning := false
var problems: Array[String] = []


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	# (before the headset's origin is put at the camera, and before the map is told of the view: frames_view.gd's)
	process_priority = 999
	for argument in Args.user():
		if argument.begins_with("--out="):
			out = argument.trim_prefix("--out=")
	run.call_deferred()


func _process(_delta: float) -> void:
	if turning:
		main.camera.global_transform.basis = from * turn


func frames(n: int) -> void:
	for i in range(n):
		await get_tree().process_frame


func picture() -> Image:
	await RenderingServer.frame_post_draw
	return get_viewport().get_texture().get_image()


func run() -> void:
	var until := Time.get_ticks_msec() + FLIES * 1000.0
	while Time.get_ticks_msec() < until or main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	if not main.map.has_method("frames_view_stats") or main.map.frames_view_stats().is_empty():
		print("PAUSED VIEW FAIL: a map without frames")
		get_tree().quit()
		return
	var pictures: bool = DisplayServer.get_name() != "headless" and main.xr == null
	from = main.camera.global_transform.basis.orthonormalized()
	get_tree().paused = true
	turning = true
	main.map.set_frames_view_check(true)
	# (every face from both sides, both times: frames_view.gd's run() says why)
	main.map.set_frames_both(true)
	# (the text over the picture isn't the map's)
	for shown in [main.hud, main.readout, main.ui.panel]:
		if shown != null:
			shown.visible = false
	# (a level built out ahead, View Reach's, is drawn out to where its edge was when it was last sent, up to a cell
	# further than now: with everything drawn once, each ends where it does for the drone as it stands)
	if pictures:
		main.frames_whole = true
		await frames(3)
		main.frames_whole = false
	var left_out := false
	for i in range(TURNS.size()):
		turn = Basis(Vector3.UP, deg_to_rad(TURNS[i][0])) * Basis(Vector3.RIGHT, deg_to_rad(TURNS[i][1]))
		var before: PackedFloat64Array = main.map.frames_view_stats()
		var floor_before: PackedFloat64Array = main.map.floor_view_stats()
		await frames(5)
		var after: PackedFloat64Array = main.map.frames_view_stats()
		var floor: PackedFloat64Array = main.map.floor_view_stats()
		var name := "turned %d and %d degrees" % TURNS[i]
		var line := "PAUSED VIEW %s: %d looks, %d of %d frames pieces and %d of %d floor pieces drawn" % [name, after[0] - before[0], after[9], after[8], floor[4], floor[3]]
		left_out = left_out or after[9] < after[8]
		if after[0] - before[0] < 3 or floor[0] - floor_before[0] < 3:
			problems.append("%s: the map wasn't told of the view" % name)
		var missed: float = after[13] + after[15] - before[13] - before[15]
		var floor_missed: float = floor[11] + floor[13] - floor_before[11] - floor_before[13]
		# (NAN before the first look with the check on)
		if i > 0 and not (missed == 0.0 and floor_missed == 0.0):
			problems.append("%s: %d frames pieces and %d floor pieces in an eye's view weren't drawn" % [name, missed, floor_missed])
		if pictures:
			var as_drawn := await picture()
			main.frames_whole = true
			await frames(3)
			var whole := await picture()
			main.frames_whole = false
			var same := as_drawn.get_data() == whole.get_data()
			line += ", the picture %s" % ("the same as with everything drawn" if same else "DIFFERENT with everything drawn")
			if not same:
				problems.append("%s: the picture differs with everything drawn" % name)
				if out != "":
					DirAccess.make_dir_recursive_absolute(out)
					as_drawn.save_png("%s/%d_drawn.png" % [out, i])
					whole.save_png("%s/%d_whole.png" % [out, i])
		print(line)
	if not left_out:
		problems.append("nothing was ever left out")
	print("PAUSED VIEW %s: %d views in a pause%s" % ["PASS" if problems.is_empty() else "FAIL", TURNS.size(), "" if problems.is_empty() else ": " + "; ".join(problems)])
	get_tree().quit()
