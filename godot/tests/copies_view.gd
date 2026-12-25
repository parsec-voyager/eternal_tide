extends Node
## What a copies map has outside the view left out of what's drawn (copies/view.rs), and the picture the same (main.gd
## --map=<a .copies.json> --test=res://tests/copies_view.gd --drone, in a window): the drone held where the map starts,
## the camera turned, by little and by much at once, any way at all, its lens wider and narrower and the eye a little
## off, and each view's picture taken by what was picked for the view before (keep_picked()), then with all of that drawn
## (main.frames_whole). COPIES VIEW FAIL if any two differ at a pixel, if a view turned by little doesn't leave
## out a share (LEAST) of the triangles on average, or if a held view isn't picked for anew. --out=<folder>: the first
## pictures that differ.

const Args := preload("res://args.gd")
const LEAST := 0.15
const VIEWS := 60
const FOV := 80.0

var main: Node
var facing: Basis
var from: Vector3
var turn := Basis.IDENTITY
var aside := Vector3.ZERO
var fov := FOV
var turning := false
var out := ""


func _ready() -> void:
	main = get_parent()
	# (after the camera's own frame, before main's last word on where the picture is drawn from: frames_look())
	process_priority = 1998
	for argument in Args.user():
		if argument.begins_with("--out="):
			out = argument.trim_prefix("--out=")
	run.call_deferred()


func _process(_delta: float) -> void:
	if not turning:
		return
	# (the text and the lines over the picture change with what's drawn)
	for shown in [main.hud, main.readout, main.ui.panel]:
		if shown != null:
			shown.visible = false
	var camera: Camera3D = main.camera
	camera.fov = fov
	camera.global_transform = Transform3D(facing * turn, from + aside)
	RenderingServer.global_shader_parameter_set("er_look_view", camera.global_transform.basis.orthonormalized().inverse())


func picture() -> Image:
	await get_tree().process_frame
	await RenderingServer.frame_post_draw
	return get_viewport().get_texture().get_image()


func triangles() -> float:
	return float(main.map.drawn()["triangles"])


## A held view's batch picked for it
func settled() -> void:
	for i in 3:
		await get_tree().process_frame
	while not main.map.settled():
		await get_tree().process_frame
	for i in 2:
		await get_tree().process_frame


func run() -> void:
	for i in 30:
		await get_tree().process_frame
	var camera: Camera3D = main.camera
	facing = camera.global_transform.basis.orthonormalized()
	from = camera.global_transform.origin
	turning = true
	var random := RandomNumberGenerator.new()
	random.seed = 5
	var problems: Array[String] = []
	var little := [0.0, 0.0]
	var much := [0.0, 0.0]
	var differing := 0
	for view in VIEWS:
		await settled()
		var held := triangles()
		main.map.keep_picked(true)
		# (every other one by little: a head's or a drone's turn in a few frames)
		var small := view % 2 == 0
		var way := Vector3(random.randf() - 0.5, random.randf() - 0.5, random.randf() - 0.5).normalized()
		turn = (turn * Basis(way, deg_to_rad(random.randf_range(0.0, 9.0) if small else random.randf_range(9.0, 180.0)))).orthonormalized()
		fov = FOV + random.randf_range(-6.0, 6.0)
		aside = 0.02 * Vector3(random.randf() - 0.5, random.randf() - 0.5, random.randf() - 0.5)
		var cut := await picture()
		var drawn := triangles()
		main.frames_whole = true
		var whole := await picture()
		var all := triangles()
		main.frames_whole = false
		main.map.keep_picked(false)
		var sums: Array = little if small else much
		sums[0] += drawn
		sums[1] += all
		if cut.get_data() != whole.get_data():
			differing += 1
			if out != "" and differing <= 3:
				DirAccess.make_dir_recursive_absolute(out)
				cut.save_png("%s/%d_cut.png" % [out, view])
				whole.save_png("%s/%d_whole.png" % [out, view])
			print("COPIES VIEW view %d differs: %d of %d triangles drawn (%d for the view before)" % [view, drawn, all, held])
	var told := "COPIES VIEW %d views: of the triangles there are, %.0f%% drawn where the view has turned by little, %.0f%% by much"
	print(told % [VIEWS, 100.0 * little[0] / little[1], 100.0 * much[0] / much[1]])
	if differing > 0:
		problems.append("%d views aren't as they are with everything drawn" % differing)
	if little[0] > (1.0 - LEAST) * little[1]:
		problems.append("next to nothing left out")
	# A view turned round and held: picked for anew, though the drone hasn't moved
	var batches: int = main.map.drawn()["batches"]
	turn = turn * Basis(Vector3.UP, PI)
	await settled()
	if int(main.map.drawn()["batches"]) == batches:
		problems.append("a view turned round wasn't picked for")
	print("COPIES VIEW %s" % ("PASS" if problems.is_empty() else "FAIL: " + "; ".join(problems)))
	get_tree().quit()
