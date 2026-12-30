extends Node
## An object of a Blender scene modeled tiny, a trillionth of a unit big, and scaled up by its object looks like one
## modeled as big as it's seen: near by, from afar, and with the lines at its edges drawn by its own material, as in the
## headset (crates/godot/src/edges.rs: it wasn't drawn at all with them). Two made-up scenes of a box and three balls,
## tiny ones and big ones; the pictures of both are held against each other. Prints a SCENE TINY line a picture, and SCENE
## TINY PASS or FAIL, then quits. --shots=<folder>: both pictures of each. Any map to start with.

const Args := preload("res://args.gd")
const MadeScene := preload("res://tests/made_scene.gd")
const MAP := "scene_tiny_made"
const FOLDER := "user://scene_tiny"
const TINY := 1e-13
const RADIUS := 50.0
const SIZE := Vector2i(560, 480)
## By how much of a color a pixel has to differ to count, and how many of a hundred that show an object may; more from
## afar, where Godot draws a tiny one by finer levels of detail than it has to
const DIFFER := 10
const DIFFERENT := 1.0
const DIFFERENT_AFAR := 8.0
var failed := 0
var shots := ""
var view: SubViewport
var eye: Camera3D


## A box or a ball of this size
func shape(k: int, size: float) -> ArrayMesh:
	var one: PrimitiveMesh
	if k == 0:
		one = BoxMesh.new()
		one.size = Vector3(1.6, 1.2, 0.8) * RADIUS
	else:
		one = SphereMesh.new()
		one.radius = RADIUS
		one.height = 2.0 * RADIUS
		one.radial_segments = [0, 64, 64, 12][k]
		one.rings = [0, 80, 80, 7][k]
	var arrays := one.get_mesh_arrays()
	var corners: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
	for i in corners.size():
		corners[i] *= size
	arrays[Mesh.ARRAY_VERTEX] = corners
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


## A box, a smooth ball, a flat-shaded one and one of few faces, the eye's first place in the middle and looking along
## Blender's y; `size`: how big they're modeled, scaled by as much less
func made(size: float) -> Dictionary:
	var wanted := {}
	for k in 4:
		wanted["Shape_%d" % k] = [shape(k, size), k != 1, Vector3(120.0 * (k % 2) - 60.0, 0.0, 120.0 * (k / 2) - 60.0),
			Color(0.9, 0.6, 0.3), Basis.from_euler(Vector3(0.4, 0.6, 0.0)).scaled(Vector3.ONE / size)]
	return wanted


func picture_of(scene: Node3D) -> Image:
	scene.show()
	view.render_target_update_mode = SubViewport.UPDATE_ONCE
	await RenderingServer.frame_post_draw
	scene.hide()
	var picture := view.get_texture().get_image()
	picture.convert(Image.FORMAT_RGBA8)
	return picture


## The two scenes' pictures from there: how many of the pixels that show something differ
func compared(what: String, scenes: Array[Node3D], at: Vector3, different: float) -> void:
	eye.look_at_from_position(at, Vector3.ZERO)
	var pictures: Array[Image] = [await picture_of(scenes[0]), await picture_of(scenes[1])]
	var a := pictures[0].get_data()
	var b := pictures[1].get_data()
	var shown := 0
	var differ := 0
	for i in range(0, a.size(), 4):
		shown += 1 if maxi(b[i], maxi(b[i + 1], b[i + 2])) > 0 else 0
		var most := maxi(absi(a[i] - b[i]), maxi(absi(a[i + 1] - b[i + 1]), absi(a[i + 2] - b[i + 2])))
		differ += 1 if most > DIFFER else 0
	if shots != "":
		for k in 2:
			pictures[k].save_png(shots.path_join("%s_%s.png" % [what.replace(" ", "_"), ["tiny", "big"][k]]))
	var share := 100.0 * differ / maxi(shown, 1)
	var right := shown > 1000 and share <= different
	failed += 0 if right else 1
	print("SCENE TINY %s: %s: %.2f%% of %d pixels differ" % ["ok" if right else "FAIL", what, share, shown])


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
	view.add_child(light)
	var around := WorldEnvironment.new()
	around.environment = Environment.new()
	around.environment.background_mode = Environment.BG_COLOR
	around.environment.background_color = Color.BLACK
	view.add_child(around)
	add_child(view)
	eye.make_current()
	for lines: int in [0, 1]:
		ClassDB.class_call_static("ErSurfaceMap", "set_own_lines", lines)
		var scenes: Array[Node3D] = []
		for size: float in [TINY, 1.0]:
			var map := "%s_%s" % [MAP, "tiny" if size < 1.0 else "big"]
			MadeScene.swept(FOLDER, map)
			MadeScene.of_objects(FOLDER, map, made(size))
			var scene: Node3D = ClassDB.instantiate("ErScene")
			scene.map_path = "%s/%s.scene.json" % [FOLDER, map]
			view.add_child(scene)
			scene.hide()
			scenes.append(scene)
		for k in 3:
			await get_tree().process_frame
		var with := "with its lines" if lines > 0 else "without"
		await compared("near by, %s" % with, scenes, Vector3(20.0, 30.0, 200.0), DIFFERENT)
		await compared("from afar, %s" % with, scenes, Vector3(100.0, 150.0, 1000.0), DIFFERENT_AFAR)
		scenes.map(func(scene: Node3D) -> void: scene.free())
		for size: String in ["tiny", "big"]:
			MadeScene.swept(FOLDER, "%s_%s" % [MAP, size])
	view.free()
	print("SCENE TINY %s" % ("PASS" if failed == 0 else "FAIL (%d)" % failed))
	get_tree().quit(0 if failed == 0 else 1)
