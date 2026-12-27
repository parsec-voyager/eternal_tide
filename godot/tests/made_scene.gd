extends RefCounted
## A scene of objects for the tests (a map of ErScene's: its world repeats and loops as no other kind's does), which this
## repo has none of: one cube to fly at (write()), or any objects (of_objects()), its files as the add-on's
## tools/export_scene.py writes a scene's.


## The scene's files written, and its path: its flight is that of the map at `from`, its name the test's own (two tests at
## once don't write the same files)
static func write(from: String, name: String) -> String:
	var folder := "user://".path_join(name)
	DirAccess.make_dir_recursive_absolute(folder)
	var cube := MeshInstance3D.new()
	cube.name = "Cube"
	cube.mesh = BoxMesh.new()
	cube.mesh.size = Vector3.ONE * 10.0
	var root := Node3D.new()
	root.add_child(cube)
	cube.owner = root
	var state := GLTFState.new()
	var document := GLTFDocument.new()
	document.append_from_scene(root, state)
	document.write_to_filesystem(state, folder.path_join("cube.glb"))
	# (its corners as the map files have them, up along z)
	var corners: PackedFloat64Array = []
	for corner in cube.mesh.get_faces():
		corners.append_array([corner.x, -corner.z, corner.y])
	FileAccess.open(folder.path_join("cube.triangles"), FileAccess.WRITE).store_buffer(corners.to_byte_array())
	root.free()
	var map: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(from))
	var scene := {"format": 1, "kind": "scene", "name": name, "glb": "cube.glb", "triangles": "cube.triangles", "order": ["Cube"], "selected": "Cube",
		"objects": {"Cube": {"location": [0, 0, 0], "rotation": [1, 0, 0, 0], "size": 10.0, "color": [1, 1, 1, 1], "triangles": corners.size() / 9}},
		"colors": {"outline": [0, 0, 0, 1], "background": [0, 0, 0, 1]}, "camera": [0, -40, 0]}
	for part in ["scene", "rig", "configs"]:
		scene[part] = map.get(part)
	var path := folder.path_join("cube.scene.json")
	FileAccess.open(path, FileAccess.WRITE).store_string(JSON.stringify(scene))
	return path


## Blender's axes to Godot's
static func to_godot(v: Vector3) -> Vector3:
	return Vector3(v.x, v.z, -v.y)


## A scene of these objects written, `map`.scene.json in this folder, with nothing to fly by: a name to its mesh, whether
## it's flat-shaded, its place (Blender's axes) and its color; and, for some, its own turn and scale (a Basis, Godot's
## axes), or the place of a node that it's in as a map exported until 25 December 2026 has it (a Transform3D). `look`: how
## they're lit (tools/export_scene.py's scene_look()), all in their plain colors without one. Whether it could be
static func of_objects(folder: String, map: String, wanted: Dictionary, look: Variant = null) -> bool:
	DirAccess.make_dir_recursive_absolute(folder)
	var all := Node3D.new()
	var objects := {}
	var file := FileAccess.open("%s/%s.triangles" % [folder, map], FileAccess.WRITE)
	for name: String in wanted:
		var node := MeshInstance3D.new()
		node.name = name
		node.mesh = wanted[name][0]
		var at: Vector3 = wanted[name][2]
		node.position = to_godot(at)
		var more: Variant = wanted[name][4] if wanted[name].size() > 4 else null
		var own: Basis = more if more is Basis else Basis.IDENTITY
		node.basis = own
		var over := Node3D.new() if more is Transform3D else all
		if over != all:
			over.transform = more
			node.transform = over.transform.affine_inverse() * node.transform
			all.add_child(over)
		over.add_child(node)
		var arrays: Array = node.mesh.surface_get_arrays(0)
		var places: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
		var indices: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
		# (counterclockwise seen from in front, as Blender has them: Godot's go the other way round, but a mirrored one's)
		if own.determinant() > 0.0:
			indices.reverse()
		var corners := PackedVector3Array()
		for i: int in indices:
			corners.append(places[i])
		corners = Transform3D(Basis(Vector3.RIGHT, 0.5 * PI) * own, at) * corners
		file.store_buffer(PackedFloat64Array(Array(corners.to_byte_array().to_float32_array())).to_byte_array())
		var color: Color = wanted[name][3]
		objects[name] = {"location": [at.x, at.y, at.z], "rotation": [1.0, 0.0, 0.0, 0.0], "size": 1.0,
			"color": [color.r, color.g, color.b, 1.0], "triangles": corners.size() / 3, "flat": wanted[name][1],
			"config": null, "target": null}
	file.close()
	var data := {"format": 1, "kind": "scene", "name": map, "glb": map + ".glb", "triangles": map + ".triangles",
		"objects": objects, "order": objects.keys(), "camera": [0.0, 0.0, 0.0], "selected": null, "look": look,
		"colors": {"outline": [0.0, 0.0, 0.0, 1.0], "background": [0.0, 0.0, 0.0, 1.0]}}
	var document := GLTFDocument.new()
	var state := GLTFState.new()
	var written := document.append_from_scene(all, state) == OK \
		and document.write_to_filesystem(state, "%s/%s.glb" % [folder, map]) == OK
	file = FileAccess.open("%s/%s.scene.json" % [folder, map], FileAccess.WRITE)
	file.store_string(JSON.stringify(data, "", false, true))
	file.close()
	all.free()
	return written


## The files of a scene of of_objects() removed, and the meshes the game kept of it
static func swept(folder: String, map: String) -> void:
	for from: String in [folder, "user://map_meshes"]:
		if DirAccess.dir_exists_absolute(from):
			for file in DirAccess.get_files_at(from):
				if file.begins_with(map):
					DirAccess.remove_absolute(from.path_join(file))
	DirAccess.remove_absolute(folder)
