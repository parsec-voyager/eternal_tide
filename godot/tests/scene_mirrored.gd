extends Node
## An object of a Blender scene mirrored by its own scale (S X -1, Ctrl+M) looks like its shape mirrored for good: lit from
## the same side, near by and from afar, from outside and from in it. Two made-up scenes of four balls, smooth and
## flat-shaded, mirrored alone and stretched too: one has them so by their nodes' scales, the other by their corners. The
## pictures of both are held against each other, lit by lights and by a MatCap (crates/godot/src/scene.rs's OBJECT and
## looked_object()). Prints a SCENE MIRRORED line a picture, and SCENE MIRRORED PASS or FAIL, then quits.
## --shots=<folder>: both pictures of each. Any map to start with.

const Args := preload("res://args.gd")
const MadeScene := preload("res://tests/made_scene.gd")
const MAP := "scene_mirrored_made"
const FOLDER := "user://scene_mirrored"
const RADIUS := 50.0
const SIZE := Vector2i(560, 480)
## By how much of a color a pixel has to differ to count, and how many of a hundred that show a ball may: those at its edge
## from afar, where one's coarser level of detail isn't quite the other's
const DIFFER := 10
const DIFFERENT := 3.0
const SCALES: Array[Vector3] = [Vector3(-1.0, 1.0, 1.0), Vector3(-0.7, 1.1, 0.9)]
const LOOKS := {"lights": null, "a MatCap": {"matcap": "basic_bright", "specular": false}}
var failed := 0
var shots := ""
var view: SubViewport
var eye: Camera3D


## A ball, its corners and normals under this scale: its triangles turned over if it's mirrored
func ball(scale: Vector3) -> ArrayMesh:
	var round := SphereMesh.new()
	round.radius = RADIUS
	round.height = 2.0 * RADIUS
	round.radial_segments = 64
	round.rings = 80
	var arrays := round.get_mesh_arrays()
	var normals: PackedVector3Array = arrays[Mesh.ARRAY_NORMAL]
	for i in normals.size():
		normals[i] = (normals[i] / scale).normalized()
	var corners: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
	arrays[Mesh.ARRAY_VERTEX] = Transform3D(Basis.from_scale(scale), Vector3.ZERO) * corners
	arrays[Mesh.ARRAY_NORMAL] = normals
	if scale.x * scale.y * scale.z < 0.0:
		var indices: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
		indices.reverse()
		arrays[Mesh.ARRAY_INDEX] = indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


## Four balls, the eye's first place in the middle and looking along Blender's y; `applied`: their scales are in their
## corners
func made(applied: bool) -> Dictionary:
	var wanted := {}
	for k in 4:
		var scale := SCALES[k / 2]
		wanted["Ball_%d" % k] = [ball(scale if applied else Vector3.ONE), k % 2 == 1,
			Vector3(120.0 * (k % 2) - 60.0, 0.0, 120.0 * (k / 2) - 60.0), Color(0.9, 0.6, 0.3),
			Basis.from_scale(Vector3.ONE if applied else scale)]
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
func compared(what: String, scenes: Array[Node3D], at: Vector3, way: Vector3) -> void:
	eye.look_at_from_position(at, at + way)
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
			pictures[k].save_png(shots.path_join("%s_%s.png" % [what.replace(" ", "_"), ["scaled", "applied"][k]]))
	var share := 100.0 * differ / maxi(shown, 1)
	var right := shown > 1000 and share <= DIFFERENT
	failed += 0 if right else 1
	print("SCENE MIRRORED %s: %s: %.2f%% of %d pixels differ" % ["ok" if right else "FAIL", what, share, shown])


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
	for look: String in LOOKS:
		var scenes: Array[Node3D] = []
		for applied: bool in [false, true]:
			var map := "%s_%s" % [MAP, "applied" if applied else "scaled"]
			MadeScene.swept(FOLDER, map)
			MadeScene.of_objects(FOLDER, map, made(applied), LOOKS[look])
			var scene: Node3D = ClassDB.instantiate("ErScene")
			scene.map_path = "%s/%s.scene.json" % [FOLDER, map]
			view.add_child(scene)
			scene.hide()
			scenes.append(scene)
		for k in 3:
			await get_tree().process_frame
		await compared("%s, near by" % look, scenes, Vector3(20.0, 30.0, 200.0), Vector3(-20.0, -30.0, -200.0))
		await compared("%s, from afar" % look, scenes, Vector3(60.0, 90.0, 600.0), Vector3(-60.0, -90.0, -600.0))
		await compared("%s, in a smooth one" % look, scenes, Vector3(-55.0, -55.0, 10.0), Vector3(0.3, 0.2, -1.0))
		await compared("%s, in a flat one" % look, scenes, Vector3(55.0, 55.0, 10.0), Vector3(0.3, 0.2, -1.0))
		scenes.map(func(scene: Node3D) -> void: scene.free())
		for applied: String in ["applied", "scaled"]:
			MadeScene.swept(FOLDER, "%s_%s" % [MAP, applied])
	view.free()
	print("SCENE MIRRORED %s" % ("PASS" if failed == 0 else "FAIL (%d)" % failed))
	get_tree().quit(0 if failed == 0 else 1)
