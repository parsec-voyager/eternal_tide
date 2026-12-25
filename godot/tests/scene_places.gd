extends SceneTree
## A scene map's objects are drawn where they are (godot --headless --path godot --script res://tests/scene_places.gd):
## a small one made up here, each object a box, flown from place to place, each box as it's drawn held against its
## triangles, which the drone flies into and clicks. Objects parented to turned, scaled and mirrored ones and to an empty
## (as the add-on's tools/export_scene.py wrote them until 25 December 2026, each node in its parent's), one parented to
## an unevenly scaled one, which leans; and two whose names are one in Godot, each node named in the map's file, as it
## writes them since. Each map is loaded from its glTF, then again from the meshes kept of it.
## (Until 25 December 2026 a parented object was drawn far from where it's hit, and moved with each new place the
## objects were drawn about.)
## Prints a SCENE PLACES line a check, and SCENE PLACES PASS or FAIL.

const FOLDER := "user://scene_places"
const START := Vector3(3.0, -20.0, 4.0)
## The moves flown (Blender's axes): a little, and further than the objects' places are kept about one point
const MOVES: Array[Vector3] = [Vector3.ZERO, Vector3(0.5, 0.25, -0.125), Vector3(4096.0, -512.0, 64.0)]
var failed := 0


func check(right: bool, what: String) -> void:
	print("SCENE PLACES %s: %s" % ["ok" if right else "FAIL", what])
	failed += 0 if right else 1


## Blender's axes to Godot's, and back
func to_godot(v: Vector3) -> Vector3:
	return Vector3(v.x, v.z, -v.y)


func to_blender(v: Vector3) -> Vector3:
	return Vector3(v.x, -v.z, v.y)


func box(name: String, parent: Node3D, at: Vector3, basis := Basis.IDENTITY) -> MeshInstance3D:
	var node := MeshInstance3D.new()
	node.name = name
	node.mesh = ArrayMesh.new()
	node.mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, BoxMesh.new().get_mesh_arrays())
	node.transform = Transform3D(basis, to_godot(at))
	parent.add_child(node)
	return node


## The scene in root written as the exporter writes one: every box an object, named (by its node: the object's name)
## where that isn't the node's own, their nodes written too then
func write(map: String, root: Node3D, named := {}) -> void:
	var objects := {}
	var triangles := PackedFloat64Array()
	for node: MeshInstance3D in root.find_children("*", "MeshInstance3D", true, false):
		var place := Transform3D.IDENTITY
		var at: Node = node
		while at != root:
			place = at.transform * place
			at = at.get_parent()
		var arrays: Array = node.mesh.surface_get_arrays(0)
		for i: int in arrays[Mesh.ARRAY_INDEX]:
			var v := to_blender(place * arrays[Mesh.ARRAY_VERTEX][i])
			triangles.append_array([v.x, v.y, v.z])
		var origin := to_blender(place.origin)
		var entry := {"location": [origin.x, origin.y, origin.z], "rotation": [1.0, 0.0, 0.0, 0.0], "size": 1.0,
			"color": [1.0, 0.5, 0.25, 1.0], "triangles": 12, "flat": true, "config": null, "target": null}
		if named:
			entry["node"] = String(node.name)
		objects[named.get(String(node.name), String(node.name))] = entry
	var data := {"format": 1, "kind": "scene", "name": map, "glb": map + ".glb", "triangles": map + ".triangles",
		"objects": objects, "order": objects.keys(), "camera": [START.x, START.y, START.z], "selected": null,
		"colors": {"outline": [0.0, 0.0, 0.0, 1.0], "background": [0.0, 0.0, 0.0, 1.0]}}
	var document := GLTFDocument.new()
	var state := GLTFState.new()
	check(document.append_from_scene(root, state) == OK
		and document.write_to_filesystem(state, "%s/%s.glb" % [FOLDER, map]) == OK, map + " written")
	var file := FileAccess.open("%s/%s.triangles" % [FOLDER, map], FileAccess.WRITE)
	file.store_buffer(triangles.to_byte_array())
	file.close()
	file = FileAccess.open("%s/%s.scene.json" % [FOLDER, map], FileAccess.WRITE)
	file.store_string(JSON.stringify(data, "", false, true))
	file.close()
	root.free()


## Where the map's boxes are drawn from a camera (their middles and their corners' reach, Blender's axes)
func drawn(scene: Node3D, camera: Vector3) -> Array:
	var found := []
	for node: MeshInstance3D in scene.find_children("*", "MeshInstance3D", true, false):
		var reach := AABB(camera + to_blender(node.global_transform * node.get_aabb().get_endpoint(0)), Vector3.ZERO)
		for i in range(1, 8):
			reach = reach.expand(camera + to_blender(node.global_transform * node.get_aabb().get_endpoint(i)))
		found.append([reach, node.material_override != null])
	return found


## (float32 at the furthest camera: some thousands of units, to 5e-4)
func same(one: AABB, other: AABB) -> bool:
	return one.position.distance_to(other.position) < 0.002 and one.end.distance_to(other.end) < 0.002


## The map flown: each object's triangles have a box of their own drawn round them, wherever the camera is
func fly(map: String, time: String) -> void:
	var data: Dictionary = JSON.parse_string(FileAccess.get_file_as_string("%s/%s.scene.json" % [FOLDER, map]))
	var corners := FileAccess.get_file_as_bytes("%s/%s.triangles" % [FOLDER, map]).to_float64_array()
	var scene: Node3D = ClassDB.instantiate("ErScene")
	scene.map_path = "%s/%s.scene.json" % [FOLDER, map]
	root.add_child(scene)
	var camera := START
	for move in MOVES:
		scene.fly(to_godot(move), 1.0 / 60.0)
		camera += move
		await process_frame
		await process_frame
		var boxes := drawn(scene, camera)
		var wrong := PackedStringArray()
		for k: int in data["order"].size():
			var reach := AABB(Vector3(corners[k * 108], corners[k * 108 + 1], corners[k * 108 + 2]), Vector3.ZERO)
			for i in range(k * 108, k * 108 + 108, 3):
				reach = reach.expand(Vector3(corners[i], corners[i + 1], corners[i + 2]))
			if not boxes.any(func(b: Array) -> bool: return b[1] and same(b[0], reach)):
				wrong.append(data["order"][k])
		check(wrong.is_empty() and boxes.size() == data["order"].size(), "%s, %s, from %s: %d drawn%s" % [map, time,
			camera, boxes.size(), "" if wrong.is_empty() else ", not where they are: " + ", ".join(wrong)])
	scene.free()


func parented() -> Node3D:
	var all := Node3D.new()
	var turned := Basis(Vector3.UP, 0.5 * PI)
	var base := box("Base", all, Vector3(10.0, 0.0, 0.0), turned.scaled_local(Vector3(2.0, 2.0, 2.0)))
	var child := box("Child", base, Vector3(5.0, 0.0, 0.0))
	box("Grand", child, Vector3(0.0, 0.0, 3.0), Basis.from_scale(Vector3(0.5, 0.5, 0.5)))
	var empty := Node3D.new()
	empty.name = "Empty"
	empty.position = to_godot(Vector3(0.0, 20.0, 0.0))
	all.add_child(empty)
	box("On an empty", empty, Vector3(0.0, 0.0, 5.0))
	var mirrored := box("Mirrored", all, Vector3(0.0, 30.0, 0.0), Basis.from_scale(Vector3(-1.0, 2.0, 1.0)))
	box("On a mirrored one", mirrored, Vector3(3.0, 1.0, 0.0), turned)
	var long := box("Long", all, Vector3(0.0, 40.0, 0.0), Basis.from_scale(Vector3(4.0, 1.0, 1.0)))
	box("Leaning", long, Vector3(1.0, 0.0, 0.0), Basis(Vector3.UP, 0.25 * PI))
	return all


func names_alike() -> Node3D:
	var all := Node3D.new()
	box("Cube_001", all, Vector3(0.0, 20.0, 0.0))
	box("Cube_001_2", all, Vector3(0.0, 30.0, 0.0))
	box("Plain", all, Vector3(0.0, 40.0, 0.0))
	return all


func swept() -> void:
	for folder: String in [FOLDER, "user://map_meshes"]:
		if DirAccess.dir_exists_absolute(folder):
			for file in DirAccess.get_files_at(folder):
				if file.begins_with("scene_places_"):
					DirAccess.remove_absolute(folder.path_join(file))
	DirAccess.remove_absolute(FOLDER)


func _initialize() -> void:
	swept()
	DirAccess.make_dir_recursive_absolute(FOLDER)
	write("scene_places_parented", parented())
	write("scene_places_alike", names_alike(), {"Cube_001": "Cube.001", "Cube_001_2": "Cube_001", "Plain": "Plain"})
	for map: String in ["scene_places_parented", "scene_places_alike"]:
		for time: String in ["read", "kept"]:
			await fly(map, time)
	swept()
	print("SCENE PLACES %s" % ("PASS" if failed == 0 else "FAIL (%d)" % failed))
	quit(0 if failed == 0 else 1)
