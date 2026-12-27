extends SceneTree
## A scene map of over a million triangles draws its big objects in parts from near by, each part with its own level of
## detail and left out alone when it's out of the view, and whole from farther off (scene.rs's Cut)
## (godot --headless --path godot --script res://tests/scene_parts.gd): a made-up one, balls of one shape in a row, a
## little one too, the camera in the first ball and then flown to the last. Wherever it is, an object is drawn once,
## whole or in parts, and its parts are all of it: its triangles, no more and no fewer, where the whole has them. The map
## is loaded from its glTF, then again from the meshes kept of it.
## Prints a SCENE PARTS line a check, and SCENE PARTS PASS or FAIL.

const MAP := "scene_parts_made"
const FOLDER := "user://scene_parts"
const RADIUS := 50.0
const APART := 400.0
const BALLS := 34
## (scene.rs's)
const PART_MOST := 8192
var failed := 0


func check(right: bool, what: String) -> void:
	print("SCENE PARTS %s: %s" % ["ok" if right else "FAIL", what])
	failed += 0 if right else 1


## Blender's axes to Godot's
func to_godot(v: Vector3) -> Vector3:
	return Vector3(v.x, v.z, -v.y)


## The map as the exporter writes one: balls 400 apart along Blender's y, and a cube over the first
func write() -> void:
	var ball := ArrayMesh.new()
	var round := SphereMesh.new()
	round.radius = RADIUS
	round.height = 2.0 * RADIUS
	round.radial_segments = 120
	round.rings = 128
	ball.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, round.get_mesh_arrays())
	var cube := ArrayMesh.new()
	cube.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, BoxMesh.new().get_mesh_arrays())
	var all := Node3D.new()
	var objects := {}
	var file := FileAccess.open("%s/%s.triangles" % [FOLDER, MAP], FileAccess.WRITE)
	for k in BALLS + 1:
		var node := MeshInstance3D.new()
		node.name = "Ball_%d" % k if k < BALLS else "Cube"
		node.mesh = ball if k < BALLS else cube
		var at := Vector3(0.0, APART * k, 0.0) if k < BALLS else Vector3(0.0, 0.0, 20.0)
		node.position = to_godot(at)
		all.add_child(node)
		var arrays: Array = node.mesh.surface_get_arrays(0)
		var places: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
		var corners := PackedVector3Array()
		for i: int in arrays[Mesh.ARRAY_INDEX]:
			corners.append(places[i])
		corners = Transform3D(Basis(Vector3.RIGHT, 0.5 * PI), at) * corners
		file.store_buffer(PackedFloat64Array(Array(corners.to_byte_array().to_float32_array())).to_byte_array())
		objects[String(node.name)] = {"location": [at.x, at.y, at.z], "rotation": [1.0, 0.0, 0.0, 0.0], "size": 1.0,
			"color": [1.0, 0.5, 0.25, 1.0], "triangles": corners.size() / 3, "flat": false, "config": null,
			"target": null}
	file.close()
	var data := {"format": 1, "kind": "scene", "name": MAP, "glb": MAP + ".glb", "triangles": MAP + ".triangles",
		"objects": objects, "order": objects.keys(), "camera": [0.0, 0.0, 0.0], "selected": null,
		"colors": {"outline": [0.0, 0.0, 0.0, 1.0], "background": [0.0, 0.0, 0.0, 1.0]}}
	var document := GLTFDocument.new()
	var state := GLTFState.new()
	check(document.append_from_scene(all, state) == OK
		and document.write_to_filesystem(state, "%s/%s.glb" % [FOLDER, MAP]) == OK, "the map written")
	file = FileAccess.open("%s/%s.scene.json" % [FOLDER, MAP], FileAccess.WRITE)
	file.store_string(JSON.stringify(data, "", false, true))
	file.close()
	all.free()


## A mesh's triangles (their corners' places, to a thousandth), sorted: the same of a whole and of its parts together
func triangles(meshes: Array) -> PackedStringArray:
	var found := PackedStringArray()
	for mesh: ArrayMesh in meshes:
		var arrays := mesh.surface_get_arrays(0)
		var places: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
		var indices: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
		for i in range(0, indices.size(), 3):
			found.append("%.3v %.3v %.3v" % [places[indices[i]], places[indices[i + 1]], places[indices[i + 2]]])
	found.sort()
	return found


## What's drawn of each object with the camera there: "whole", "parts", or something else (a fault)
func shown(scene: Node3D) -> Dictionary:
	var found := {}
	for k in BALLS + 1:
		var node: MeshInstance3D = scene.find_child("Ball_%d" % k if k < BALLS else "Cube", true, false)
		var parts := node.get_children()
		var out := parts.filter(func(part: MeshInstance3D) -> bool: return part.is_visible_in_tree()).size()
		var whole := node.layers != 0 and node.is_visible_in_tree()
		found[String(node.name)] = "whole" if whole and out == 0 else "parts" if not whole and out == parts.size() \
			and out > 1 else "%s, %d parts of %d" % [whole, out, parts.size()]
	return found


func fly(time: String) -> void:
	var scene: Node3D = ClassDB.instantiate("ErScene")
	scene.map_path = "%s/%s.scene.json" % [FOLDER, MAP]
	root.add_child(scene)
	await process_frame
	var ball: MeshInstance3D = scene.find_child("Ball_0", true, false)
	check(ball != null, "%s: opened" % time)
	if ball == null:
		return
	var parts := ball.get_children().map(func(part: MeshInstance3D) -> ArrayMesh: return part.mesh)
	check(triangles(parts) == triangles([ball.mesh]), "%s: %d parts are the whole ball" % [time, parts.size()])
	check(parts.all(func(part: ArrayMesh) -> bool: return part.surface_get_array_index_len(0) <= 3 * PART_MOST),
		"%s: none of more than %d triangles" % [time, PART_MOST])
	check(ball.get_children().all(func(part: MeshInstance3D) -> bool:
		return part.material_override == ball.material_override and part.transform == Transform3D.IDENTITY),
		"%s: drawn with its material, where it is" % time)
	# (a ball's box reaches sqrt(3) of its radius, and it's in parts within twice that: 173)
	for step: Array in [[0.0, ["Ball_0"]], [200.0, []], [30.0, ["Ball_1"]], [APART * (BALLS - 2) - 100.0, ["Ball_32"]],
			[70.0, []], [40.0 - APART * (BALLS - 1.5), ["Ball_0"]]]:
		scene.fly(to_godot(Vector3(0.0, step[0], 0.0)), 1.0 / 60.0)
		await process_frame
		await process_frame
		var found := shown(scene)
		var wrong := []
		for name: String in found:
			if found[name] != ("parts" if name in step[1] else "whole"):
				wrong.append("%s %s" % [name, found[name]])
		check(wrong.is_empty(), "%s: %.0f on, in parts: %s%s" % [time, step[0], step[1],
			"" if wrong.is_empty() else "; not so: " + "; ".join(wrong)])
	scene.free()


func swept() -> void:
	for folder: String in [FOLDER, "user://map_meshes"]:
		if DirAccess.dir_exists_absolute(folder):
			for file in DirAccess.get_files_at(folder):
				if file.begins_with(MAP):
					DirAccess.remove_absolute(folder.path_join(file))
	DirAccess.remove_absolute(FOLDER)


func _initialize() -> void:
	swept()
	DirAccess.make_dir_recursive_absolute(FOLDER)
	write()
	for time: String in ["read", "kept"]:
		await fly(time)
	swept()
	print("SCENE PARTS %s" % ("PASS" if failed == 0 else "FAIL (%d)" % failed))
	quit(0 if failed == 0 else 1)
