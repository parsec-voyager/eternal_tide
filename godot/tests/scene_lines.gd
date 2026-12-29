extends Node
## The lines at an object's edges that its own material draws, as in the headset (crates/godot/src/edges.rs), are the same
## whether the object is stretched by its own scale or by its corners (Blender's Apply Scale): on a face that's narrow in
## the picture they fade, but went by how wide it is in the object's mesh: one squashed thin had a whole line. Two made-up
## scenes of six boxes, beams and slabs, with and without their scales applied; the pictures of both are held against each
## other, with the lines and without, and with them something has to differ from without. Prints a SCENE LINES line a
## picture, and SCENE LINES PASS or FAIL, then quits. --shots=<folder>: the pictures. Any map to start with.

const Args := preload("res://args.gd")
const MadeScene := preload("res://tests/made_scene.gd")
const MAP := "scene_lines_made"
const FOLDER := "user://scene_lines"
const SIZE := Vector2i(560, 480)
## How big each is, across, up and along the view, in units of the picture's 100: thin ones among them
const SCALES: Array[Vector3] = [Vector3(60.0, 2.0, 60.0), Vector3(3.0, 70.0, 3.0), Vector3(40.0, 30.0, 1.0),
	Vector3(70.0, 4.0, 10.0), Vector3(1.5, 50.0, 40.0), Vector3(-30.0, 30.0, 4.0)]
## By how much of a color a pixel has to differ to count, and how many of a hundred that show an object may
const DIFFER := 10
const DIFFERENT := 0.5
var failed := 0
var shots := ""
var view: SubViewport
var eye: Camera3D


## A box a unit big, its corners under this scale
func box(scale: Vector3) -> ArrayMesh:
	var one := BoxMesh.new()
	one.size = Vector3.ONE
	var arrays := one.get_mesh_arrays()
	arrays[Mesh.ARRAY_VERTEX] = Transform3D(Basis.from_scale(scale), Vector3.ZERO) * (arrays[Mesh.ARRAY_VERTEX] as PackedVector3Array)
	if scale.x * scale.y * scale.z < 0.0:
		var normals: PackedVector3Array = arrays[Mesh.ARRAY_NORMAL]
		for i in normals.size():
			normals[i] = (normals[i] / scale).normalized()
		arrays[Mesh.ARRAY_NORMAL] = normals
		var indices: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
		indices.reverse()
		arrays[Mesh.ARRAY_INDEX] = indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


## The boxes, the eye's first place in the middle and looking along Blender's y; `applied`: their scales are in their
## corners
func made(applied: bool) -> Dictionary:
	var wanted := {}
	for k in SCALES.size():
		var turn := Basis.from_euler(Vector3(0.5, 0.4 + 0.3 * k, 0.1 * k))
		wanted["Box_%d" % k] = [box(SCALES[k] if applied else Vector3.ONE), true,
			Vector3(100.0 * (k % 3) - 100.0, 0.0, 100.0 * (k / 3) - 50.0), Color(0.5, 0.5, 0.5),
			turn if applied else turn * Basis.from_scale(SCALES[k])]
	return wanted


func picture_of(scene: Node3D) -> Image:
	scene.show()
	view.render_target_update_mode = SubViewport.UPDATE_ONCE
	await RenderingServer.frame_post_draw
	scene.hide()
	var picture := view.get_texture().get_image()
	picture.convert(Image.FORMAT_RGBA8)
	return picture


## How many of a hundred of the pixels that show something in the second differ from the first's
func apart(a: PackedByteArray, b: PackedByteArray) -> float:
	var shown := 0
	var differ := 0
	for i in range(0, a.size(), 4):
		shown += 1 if maxi(b[i], maxi(b[i + 1], b[i + 2])) > 0 else 0
		var most := maxi(absi(a[i] - b[i]), maxi(absi(a[i + 1] - b[i + 1]), absi(a[i + 2] - b[i + 2])))
		differ += 1 if most > DIFFER else 0
	return 100.0 * differ / shown if shown > 300 else INF


func check(what: String, right: bool, share: float) -> void:
	failed += 0 if right else 1
	print("SCENE LINES %s: %s: %.2f%% of the pixels differ" % ["ok" if right else "FAIL", what, share])


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	for argument in Args.user():
		if argument.begins_with("--shots="):
			shots = argument.trim_prefix("--shots=")
			DirAccess.make_dir_recursive_absolute(shots)
	run.call_deferred()


func run() -> void:
	var main := get_parent()
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	get_tree().paused = true
	get_viewport().disable_3d = true
	view = SubViewport.new()
	view.own_world_3d = true
	view.size = SIZE
	view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	eye = Camera3D.new()
	eye.near = 0.1
	eye.far = 1e4
	view.add_child(eye)
	var light := DirectionalLight3D.new()
	light.rotation = Vector3(-0.8, 0.5, 0.0)
	light.light_energy = 0.4
	view.add_child(light)
	var around := WorldEnvironment.new()
	around.environment = Environment.new()
	around.environment.background_mode = Environment.BG_COLOR
	around.environment.background_color = Color.BLACK
	view.add_child(around)
	add_child(view)
	eye.make_current()
	# (the lines as they are with nothing set, whatever the profile has)
	RenderingServer.global_shader_parameter_set("er_edge_lines", Vector4(1.0, 1.0, 0.0, 1.0))
	# Each picture of the applied ones, by how far off it's taken and whether it has the lines
	var pictures := {}
	for lines: int in [0, 1]:
		ClassDB.class_call_static("ErSurfaceMap", "set_own_lines", lines)
		for applied: bool in [true, false]:
			var name := "applied" if applied else "scaled"
			var map := "%s_%s" % [MAP, name]
			MadeScene.swept(FOLDER, map)
			MadeScene.of_objects(FOLDER, map, made(applied))
			var scene: Node3D = ClassDB.instantiate("ErScene")
			scene.map_path = "%s/%s.scene.json" % [FOLDER, map]
			view.add_child(scene)
			for k in 3:
				await get_tree().process_frame
			for far: float in [250.0, 600.0]:
				eye.look_at_from_position(Vector3(0.1, 0.3, 1.0) * far, Vector3.ZERO)
				var picture := await picture_of(scene)
				if shots != "":
					picture.save_png(shots.path_join("%s_%d_%d.png" % [name, int(far), lines]))
				if applied:
					pictures[[far, lines]] = picture.get_data()
					if lines > 0:
						var share := apart(picture.get_data(), pictures[[far, 0]])
						check("%d off, with the lines and without" % int(far), share > 1.0, share)
				else:
					var share := apart(picture.get_data(), pictures[[far, lines]])
					var with := "with the lines" if lines > 0 else "without"
					check("%d off, scaled and applied, %s" % [int(far), with], share <= DIFFERENT, share)
			scene.free()
			MadeScene.swept(FOLDER, map)
	view.free()
	print("SCENE LINES %s" % ("PASS" if failed == 0 else "FAIL (%d)" % failed))
	get_tree().quit(0 if failed == 0 else 1)
