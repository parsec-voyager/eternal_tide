extends RefCounted
## A scene of objects for the tests (a map of ErScene's: its world repeats and loops as no other kind's does), which this
## repo has none of: one cube, its files as the add-on's tools/export_scene.py writes a scene's.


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
