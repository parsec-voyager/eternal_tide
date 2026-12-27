extends SceneTree
## A scene map's meshes as they're drawn (crates/godot/src/scene/), of made-up scenes, no window
## (godot --headless --path godot --script res://tests/scene_parts.gd):
## - In one of over a million triangles, balls of one shape in a row, the big objects are drawn in parts from near by,
##   each part with its own level of detail and left out alone when it's out of the view, and whole from farther off
##   (scene.rs's Cut). The camera is in the first ball and then flown to the last: wherever it is, an object is drawn
##   once, whole or in parts, and its parts are all of it, its corners where the glTF has them to the last bit.
## - A flat-shaded object has coarser levels too. Its glTF has one corner a place (export_scene.py's shared_corners());
##   boxes' outlines, which go by the way each face looks, are then a surface of their own, seen or not by
##   set_own_outlines(). A coarser level is shaded from corner to corner (black corners) and drawn from no nearer than
##   where a face is two pixels; the full mesh is not. In a small scene the same, with the lines at its edges drawn by
##   itself (edges.rs) or not.
## - One squashed to nothing draws nothing.
## Each map is loaded from its glTF, then again from the meshes kept of it.
## Prints a SCENE PARTS line a check, and SCENE PARTS PASS or FAIL.

const BIG := "scene_parts_made"
const SMALL := "scene_parts_small"
const FOLDER := "user://scene_parts"
const RADIUS := 50.0
const APART := 400.0
const BALLS := 25
const BOXES := Vector3i(16, 16, 14)
## (scene/shapes.rs's)
const PART_MOST := 8192
const SMOOTHED := 2.0
var failed := 0
var ball := round_mesh(128, 160)
var coarse_ball := round_mesh(64, 32)
var wanted_big := {}


func check(right: bool, what: String) -> void:
	print("SCENE PARTS %s: %s" % ["ok" if right else "FAIL", what])
	failed += 0 if right else 1


## Blender's axes to Godot's
func to_godot(v: Vector3) -> Vector3:
	return Vector3(v.x, v.z, -v.y)


func round_mesh(segments: int, rings: int) -> ArrayMesh:
	var round := SphereMesh.new()
	round.radius = RADIUS
	round.height = 2.0 * RADIUS
	round.radial_segments = segments
	round.rings = rings
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, round.get_mesh_arrays())
	return mesh


## Triangles of these corners, all with one normal: a flat-shaded object's are its faces', whatever its corners' say
func mesh_of(corners: PackedVector3Array, indices: PackedInt32Array) -> ArrayMesh:
	var normals := PackedVector3Array()
	normals.resize(corners.size())
	normals.fill(Vector3.UP)
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = corners
	arrays[Mesh.ARRAY_NORMAL] = normals
	arrays[Mesh.ARRAY_INDEX] = indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


## Boxes a third of a unit wide, one a unit, eight corners each
func boxes() -> ArrayMesh:
	var box: Array = BoxMesh.new().get_mesh_arrays()
	var corners := PackedVector3Array()
	var indices := PackedInt32Array()
	for k in BOXES.x * BOXES.y * BOXES.z:
		var at := Vector3(k % BOXES.x, k / BOXES.x % BOXES.y, k / (BOXES.x * BOXES.y))
		var first := corners.size()
		for corner in 8:
			corners.append(at + Vector3(corner & 1, corner >> 1 & 1, corner >> 2) / 3.0)
		for i: int in box[Mesh.ARRAY_INDEX]:
			var corner: Vector3 = box[Mesh.ARRAY_VERTEX][i]
			indices.append(first + int(corner.x > 0.0) + 2 * int(corner.y > 0.0) + 4 * int(corner.z > 0.0))
	return mesh_of(corners, indices)


## A map as the exporter writes one, of these objects: a name to its mesh, whether it's flat-shaded, and its place
func write(map: String, wanted: Dictionary) -> void:
	var all := Node3D.new()
	var objects := {}
	var file := FileAccess.open("%s/%s.triangles" % [FOLDER, map], FileAccess.WRITE)
	for name: String in wanted:
		var node := MeshInstance3D.new()
		node.name = name
		node.mesh = wanted[name][0]
		var at: Vector3 = wanted[name][2]
		node.position = to_godot(at)
		all.add_child(node)
		var arrays: Array = node.mesh.surface_get_arrays(0)
		var places: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
		var corners := PackedVector3Array()
		for i: int in arrays[Mesh.ARRAY_INDEX]:
			corners.append(places[i])
		corners = Transform3D(Basis(Vector3.RIGHT, 0.5 * PI), at) * corners
		file.store_buffer(PackedFloat64Array(Array(corners.to_byte_array().to_float32_array())).to_byte_array())
		objects[name] = {"location": [at.x, at.y, at.z], "rotation": [1.0, 0.0, 0.0, 0.0], "size": 1.0,
			"color": [1.0, 0.5, 0.25, 1.0], "triangles": corners.size() / 3, "flat": wanted[name][1], "config": null,
			"target": null}
	file.close()
	var data := {"format": 1, "kind": "scene", "name": map, "glb": map + ".glb", "triangles": map + ".triangles",
		"objects": objects, "order": objects.keys(), "camera": [0.0, 0.0, 0.0], "selected": null,
		"colors": {"outline": [0.0, 0.0, 0.0, 1.0], "background": [0.0, 0.0, 0.0, 1.0]}}
	var document := GLTFDocument.new()
	var state := GLTFState.new()
	check(document.append_from_scene(all, state) == OK
		and document.write_to_filesystem(state, "%s/%s.glb" % [FOLDER, map]) == OK, "%s written" % map)
	file = FileAccess.open("%s/%s.scene.json" % [FOLDER, map], FileAccess.WRITE)
	file.store_string(JSON.stringify(data, "", false, true))
	file.close()
	all.free()


## The triangles of a surface of these meshes (their corners' places, to the last bit, the first in its order first),
## sorted; those that are next to nothing left out, as a ball's at its poles
func triangles(meshes: Array, surface := 0) -> PackedStringArray:
	var found := PackedStringArray()
	for mesh: ArrayMesh in meshes:
		var arrays := mesh.surface_get_arrays(surface)
		var places: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
		var indices: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
		for i in range(0, indices.size(), 3):
			# (-0 and 0 the same)
			var corners := range(i, i + 3).map(func(k: int) -> Vector3: return places[indices[k]] + Vector3.ZERO)
			if (corners[1] - corners[0]).cross(corners[2] - corners[0]).length() > 1e-4:
				var first := corners.find(corners.min())
				corners = [corners[first], corners[(first + 1) % 3], corners[(first + 2) % 3]]
				found.append(PackedVector3Array(corners).to_byte_array().hex_encode())
	found.sort()
	return found


## A surface's coarser levels: how far off each is to its triangles, finest first
func levels(mesh: ArrayMesh, surface := 0) -> Dictionary:
	var kept := RenderingServer.mesh_get_surface(mesh.get_rid(), surface)
	var found := {}
	for level: Dictionary in kept.get("lods", []):
		var data: PackedByteArray = level["index_data"]
		var small := mesh.surface_get_array_len(surface) <= 65536
		var wide := 2 if small else 4
		var indices := PackedInt32Array()
		for i in data.size() / wide:
			indices.append(data.decode_u16(2 * i) if small else data.decode_u32(4 * i))
		found[level["edge_length"]] = indices
	return found


## What's drawn of each ball with the camera there: "whole", "parts", or something else (a fault)
func shown(scene: Node3D) -> Dictionary:
	var found := {}
	for k in BALLS:
		var node: MeshInstance3D = scene.find_child("Ball_%d" % k, true, false)
		var parts := node.get_children()
		var out := parts.filter(func(part: MeshInstance3D) -> bool: return part.is_visible_in_tree()).size()
		var whole := node.layers != 0 and node.is_visible_in_tree()
		found[String(node.name)] = "whole" if whole and out == 0 else "parts" if not whole and out == parts.size() \
			and out > 1 else "%s, %d parts of %d" % [whole, out, parts.size()]
	return found


func opened(map: String) -> Node3D:
	var scene: Node3D = ClassDB.instantiate("ErScene")
	scene.map_path = "%s/%s.scene.json" % [FOLDER, map]
	root.add_child(scene)
	return scene


func meshes_under(node: Node) -> Array:
	return node.get_children().map(func(part: MeshInstance3D) -> ArrayMesh: return part.mesh)


## Whether a flat-shaded ball's coarser levels are there, shaded from corner to corner, and none is taken where its faces
## (this long) can be told apart; and its full mesh by its faces
func check_levels(meshes: Array, side: float, what: String) -> void:
	var count := {0.0: 0}
	var wrong := []
	for mesh: ArrayMesh in meshes:
		var arrays := mesh.surface_get_arrays(0)
		var colors: PackedColorArray = arrays[Mesh.ARRAY_COLOR]
		var all := levels(mesh)
		all[0.0] = arrays[Mesh.ARRAY_INDEX]
		for off: float in all:
			if off > 0.0 and off < 0.45 * side * 2.0 / SMOOTHED:
				wrong.append("one %.2f off" % off)
			for i: int in all[off]:
				if (colors[i].r > 0.5) != (off == 0.0):
					wrong.append("one %.2f off with a corner of the other kind" % off)
					break
		count[0.0] += all[0.0].size()
		count["least"] = count.get("least", 0) + all[all.keys().max()].size()
	check(wrong.is_empty() and 8 * count["least"] < count[0.0], "%s: %d triangles, %d at the coarsest%s" % [what,
		count[0.0] / 3, count["least"] / 3, "" if wrong.is_empty() else "; " + ", ".join(wrong)])


func fly_big(time: String) -> void:
	var scene := opened(BIG)
	await process_frame
	var first: MeshInstance3D = scene.find_child("Ball_0", true, false)
	check(first != null, "%s: opened" % time)
	if first == null:
		return
	var parts := meshes_under(first)
	check(triangles(parts) == triangles([ball]), "%s: %d parts are the whole ball" % [time, parts.size()])
	check(parts.all(func(part: ArrayMesh) -> bool: return part.surface_get_array_index_len(0) <= 3 * PART_MOST),
		"%s: none of more than %d triangles" % [time, PART_MOST])
	check(first.get_children().all(func(part: MeshInstance3D) -> bool:
		return part.material_override == first.material_override and part.transform == Transform3D.IDENTITY),
		"%s: drawn with its material, where it is" % time)
	var whole := levels(first.mesh)
	var least: int = whole[whole.keys().max()].size() / 3
	check(least < 200, "%s: whole from afar, %d triangles at the least" % [time, least])
	# (a ball's box reaches sqrt(3) of its radius, and it's in parts within twice that: 173)
	for step: Array in [[0.0, ["Ball_0"]], [200.0, []], [30.0, ["Ball_1"]], [APART * (BALLS - 2) - 100.0,
			["Ball_%d" % (BALLS - 2)]], [70.0, []], [40.0 - APART * (BALLS - 1.5), ["Ball_0"]]]:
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
	check_boxes(scene, time)
	var faceted: MeshInstance3D = scene.find_child("Faceted", true, false)
	check(triangles([faceted.mesh]) == triangles([coarse_ball]), "%s: a flat-shaded ball is all there" % time)
	check_levels([faceted.mesh], PI * RADIUS / 32.0, "%s: a flat-shaded ball" % time)
	check((scene.find_child("Nothing", true, false) as MeshInstance3D).mesh == null, "%s: a line draws nothing" % time)
	scene.free()


## The boxes: eight corners each to draw them by, and twenty-four, each looking its face's way, for their outlines
func check_boxes(scene: Node3D, time: String) -> void:
	var node: MeshInstance3D = scene.find_child("Boxes", true, false)
	var parts := meshes_under(node)
	var apart := parts.all(func(part: ArrayMesh) -> bool: return part.get_surface_count() == 2)
	check(apart, "%s: the boxes' outlines are a surface of their own" % time)
	if not apart:
		return
	var there := triangles([wanted_big["Boxes"][0]])
	check(triangles(parts) == there and triangles(parts, 1) == there, "%s: both are all the boxes" % time)
	var corners := [0, 0]
	var square := true
	for part: ArrayMesh in parts:
		for surface in 2:
			corners[surface] += part.surface_get_array_len(surface)
		for normal: Vector3 in part.surface_get_arrays(1)[Mesh.ARRAY_NORMAL]:
			square = square and is_equal_approx(normal.abs()[normal.abs().max_axis_index()], 1.0)
	var count := BOXES.x * BOXES.y * BOXES.z
	check(corners == [8 * count, 24 * count] and square, "%s: %d corners and %d" % [time, corners[0], corners[1]])
	var drawn := func() -> Array:
		var part: MeshInstance3D = node.get_child(0)
		return [part.get_surface_override_material(0), part.get_surface_override_material(1)]
	var on: Array = drawn.call()
	scene.set_own_outlines(false)
	var off: Array = drawn.call()
	scene.set_own_outlines(true)
	check(on[0].next_pass == null and off[0] == on[0] and off[1] != on[1] and drawn.call() == on,
		"%s: their outlines drawn, not drawn, and drawn again" % time)


func fly_small(time: String) -> void:
	for lines in 2:
		ClassDB.class_call_static("ErSurfaceMap", "set_own_lines", lines)
		var scene := opened(SMALL)
		await process_frame
		var node: MeshInstance3D = scene.find_child("Faceted", true, false)
		var what := "%s: a small scene's, %s" % [time, "with lines" if lines else "without lines"]
		check(node.get_child_count() == 0 and node.mesh.get_surface_count() == 1
			and triangles([node.mesh]) == triangles([coarse_ball]), "%s, is all there" % what)
		check_levels([node.mesh], PI * RADIUS / 32.0, what)
		scene.free()
	ClassDB.class_call_static("ErSurfaceMap", "set_own_lines", 0)


func swept() -> void:
	for folder: String in [FOLDER, "user://map_meshes"]:
		if DirAccess.dir_exists_absolute(folder):
			for file in DirAccess.get_files_at(folder):
				if file.begins_with(BIG) or file.begins_with(SMALL):
					DirAccess.remove_absolute(folder.path_join(file))
	DirAccess.remove_absolute(FOLDER)


func _initialize() -> void:
	swept()
	DirAccess.make_dir_recursive_absolute(FOLDER)
	for k in BALLS:
		wanted_big["Ball_%d" % k] = [ball, false, Vector3(0.0, APART * k, 0.0)]
	wanted_big["Boxes"] = [boxes(), true, Vector3(1000.0, 0.0, 0.0)]
	wanted_big["Faceted"] = [coarse_ball, true, Vector3(-1000.0, 0.0, 0.0)]
	wanted_big["Nothing"] = [mesh_of(PackedVector3Array([Vector3.ZERO, Vector3.RIGHT, 2.0 * Vector3.RIGHT]),
		PackedInt32Array([0, 1, 2])), true, Vector3(0.0, 0.0, 1000.0)]
	write(BIG, wanted_big)
	write(SMALL, {"Faceted": wanted_big["Faceted"]})
	for time: String in ["read", "kept"]:
		await fly_big(time)
		await fly_small(time)
	swept()
	print("SCENE PARTS %s" % ("PASS" if failed == 0 else "FAIL (%d)" % failed))
	quit(0 if failed == 0 else 1)
