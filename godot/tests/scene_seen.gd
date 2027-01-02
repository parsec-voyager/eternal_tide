extends Node
## What nobody can see of a scene of many triangles is left out of what's drawn (crates/godot/src/scene/seen.rs), and the
## picture stays the same: a made-up one of over a million triangles, seen from many places and drawn as the game draws
## it, then whole, and the two held against each other. In it a row of balls behind a wall; a ball drawn in parts with a
## copy lying exactly on it; one with a small hole that its inside shows through; half a ball, open; two mirrored ones;
## and three objects of two boxes, one box of each in one place, whose faces are as near as each other to the last bit:
## with the eye in one's other box, so that it's drawn from both sides and the others aren't, the same one of them has to
## win. And a thousand small ones, more than Godot has priorities to draw them in turn by.
## And what draws it all is ready with its first picture: a pipeline made later, as an object is first turned to be drawn
## from the front only or from both sides, holds that frame (first_draws.rs).
## The places: ones that show each of these, and then some right at a surface, in it or before it (--places=), any way
## round. And on ways past them, the eye looking about, a picture now and then: what of the big meshes is sent
## (crates/godot/src/scene/sheet.rs) is found out bit by bit as it goes, and has to hold at every step. Prints a SCENE SEEN line a check, and SCENE SEEN PASS or FAIL, then quits. --shots=<folder>: both pictures of
## each place where they differ. Any map to start with.

const Args := preload("res://args.gd")
const MadeScene := preload("res://tests/made_scene.gd")
const MAP := "scene_seen_made"
const FOLDER := "user://scene_seen"
const RADIUS := 50.0
const BALLS := 25
const SPECKS := 1000
const PLANES: Array[Color] = [Color(1.0, 0.1, 0.1), Color(0.1, 1.0, 0.1), Color(0.1, 0.1, 1.0)]
const SIZE := Vector2i(560, 480)
const NEAR := 0.1
## How many pixels may differ, by more than this much of a color: two faces as good as one behind the other are told
## apart by the last digits of how far they are, and one of them may be a far side
const DIFFER := 8
const DIFFERENT := 100
## The looks of a way, and how many there are to a picture
const STEPS := 90
const TO_A_PICTURE := 5
## How many looks an object is drawn from both sides after an eye was in it, and some (seen.rs's HELD)
const LOOKS := 50
var failed := 0
var places := 60
var shots := ""
var scene: Node3D
var view: SubViewport
var eye: Camera3D


func check(right: bool, what: String) -> void:
	print("SCENE SEEN %s: %s" % ["ok" if right else "FAIL", what])
	failed += 0 if right else 1


func mesh_of(arrays: Array) -> ArrayMesh:
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


## A shape's arrays, those of its triangles left out whose middle this is true of
func without(arrays: Array, left_out: Callable) -> Array:
	var corners: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
	var all: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
	var kept := PackedInt32Array()
	for i in range(0, all.size(), 3):
		if not left_out.call((corners[all[i]] + corners[all[i + 1]] + corners[all[i + 2]]) / 3.0):
			kept.append_array(all.slice(i, i + 3))
	arrays[Mesh.ARRAY_INDEX] = kept
	return arrays


func ball() -> Array:
	var round := SphereMesh.new()
	round.radius = RADIUS
	round.height = 2.0 * RADIUS
	round.radial_segments = 128
	round.rings = 160
	return round.get_mesh_arrays()


## A box as big as a ball, each side of many squares (enough for it to be drawn in parts), 25 left out in the middle of
## one
func holed() -> ArrayMesh:
	var box := BoxMesh.new()
	box.size = 2.0 * RADIUS * Vector3.ONE
	box.subdivide_width = 60
	box.subdivide_height = 60
	box.subdivide_depth = 60
	var arrays := box.get_mesh_arrays()
	# (a side's corners and the next one's where they meet, at one place to the last bit)
	var corners: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
	for i in corners.size():
		corners[i] = corners[i].snappedf(1e-3)
	arrays[Mesh.ARRAY_VERTEX] = corners
	return mesh_of(without(arrays, func(middle: Vector3) -> bool:
		return middle.z > 0.99 * RADIUS and maxf(absf(middle.x), absf(middle.y)) < 0.08 * RADIUS))


## Boxes, each a middle and a size (Godot's axes), as one mesh
func boxes(of: Array[AABB]) -> ArrayMesh:
	var tool := SurfaceTool.new()
	for one in of:
		var box := BoxMesh.new()
		box.size = one.size
		tool.append_from(box, 0, Transform3D(Basis.IDENTITY, one.position))
	return tool.commit()


## What there is, the eye's first place in the middle and looking along Blender's y
func made() -> Dictionary:
	var whole := mesh_of(ball())
	var wanted := {}
	for k in BALLS:
		wanted["Ball_%d" % k] = [whole, false, Vector3(130.0 * (k % 5 - 2), 900.0, 130.0 * (k / 5 - 2)),
			Color.from_hsv(float(k) / BALLS, 0.8, 1.0)]
	var side := Vector3(1000.0, 1000.0, 40.0)
	wanted["Wall"] = [boxes([AABB(Vector3.ZERO, side)]), true, Vector3(0.0, 600.0, 0.0), Color(0.5, 0.5, 0.5)]
	wanted["Near"] = [whole, false, Vector3(0.0, 140.0, 0.0), Color(1.0, 0.6, 0.2)]
	wanted["Copy"] = wanted["Near"]
	wanted["Other"] = [whole, false, Vector3(0.0, 140.0, 0.0), Color(0.2, 0.6, 1.0)]
	# (in a node that's turned and bigger, as an object's parent was)
	wanted["Hole"] = [holed(), true, Vector3(0.0, -160.0, 0.0), Color(0.9, 0.9, 0.3),
		Transform3D(Basis(Vector3.UP, 1.0).scaled(2.0 * Vector3.ONE), Vector3(30.0, 20.0, 10.0))]
	wanted["Half"] = [mesh_of(without(ball(), func(middle: Vector3) -> bool: return middle.x > 0.0)), false, Vector3(-200.0, 0.0, 0.0), Color(0.4, 0.9, 0.5)]
	# (mirrored, smooth and flat: Godot turns the normals of such a one's faces)
	for flat: bool in [false, true]:
		wanted["Mirrored_flat" if flat else "Mirrored"] = [whole, flat, Vector3(-250.0, -300.0, -60.0 + 120.0 * int(flat)),
			Color(0.8, 0.7, 0.9), Basis.from_scale(Vector3(-0.8, 0.8, 0.8))]
	# (each has the same box at the right, and each one off by itself that an eye can be in. Faces of other corners in one
	# plane won't do: how far each is comes out a last digit apart, and on a Mac each was in front here and there)
	for k in PLANES.size():
		var across := AABB(Vector3(150.0, 0.0, 0.0), Vector3(20.0, 60.0, 200.0))
		var apart := AABB(Vector3(0.0, 0.0, 150.0 * (k - 1)), Vector3(20.0, 20.0, 20.0))
		wanted["Plane_%d" % k] = [boxes([across, apart]), true, Vector3(100.0, 0.0, 0.0), PLANES[k]]
	var speck := boxes([AABB(Vector3.ZERO, 4.0 * Vector3.ONE)])
	# (in the wall: they're there to be counted)
	for k in SPECKS:
		wanted["Speck_%d" % k] = [speck, true, Vector3(20.0 * (k % 40) - 390.0, 600.0, 20.0 * (k / 40) - 240.0),
			Color(0.7, 0.7, 0.7)]
	return wanted


## The scene's eye put there, looking that way (Godot's axes)
func put(at: Vector3, way: Vector3) -> void:
	eye.look_at_from_position(at, at + way, Vector3.UP if absf(way.normalized().y) < 0.99 else Vector3.RIGHT)


func look(whole: bool) -> void:
	var eyes: Array[Transform3D] = []
	var lenses: Array[Projection] = []
	if not whole:
		eyes.append(eye.global_transform)
		lenses.append(eye.get_camera_projection())
	scene.frames_look(eyes, lenses, 0.0)


## The picture, and how many triangles were sent for it
func drawn() -> Array:
	view.render_target_update_mode = SubViewport.UPDATE_ONCE
	await RenderingServer.frame_post_draw
	var sent := view.get_render_info(Viewport.RENDER_INFO_TYPE_VISIBLE, Viewport.RENDER_INFO_PRIMITIVES_IN_FRAME)
	var picture := view.get_texture().get_image()
	picture.convert(Image.FORMAT_RGBA8)
	return [picture, sent]


## The two pictures from where the eye is: how many pixels differ, the triangles sent for each, what was left out
## (seen_stats()), and the colors of the picture's middle
func compared(what: String) -> Dictionary:
	for k in LOOKS:
		look(false)
	var told: PackedInt32Array = scene.seen_stats()
	var seen: Array = await drawn()
	look(true)
	var whole: Array = await drawn()
	return {"differ": differing(what, seen[0], whole[0]), "sent": seen[1], "whole": whole[1], "told": told,
		"middle": seen[0].get_pixelv(SIZE / 2)}


## How many pixels of two pictures differ
func differing(what: String, seen: Image, whole: Image) -> int:
	var a := seen.get_data()
	var b := whole.get_data()
	var differ := 0
	if a != b:
		for i in range(0, a.size(), 4):
			var most := maxi(absi(a[i] - b[i]), maxi(absi(a[i + 1] - b[i + 1]), absi(a[i + 2] - b[i + 2])))
			differ += 1 if most > DIFFER else 0
	if shots != "" and differ > 0:
		seen.save_png(shots.path_join("%s_seen.png" % what))
		whole.save_png(shots.path_join("%s_whole.png" % what))
	return differ


## From a place that shows something: the same picture
func from(what: String, at: Vector3, way: Vector3) -> Dictionary:
	put(at, way)
	var found: Dictionary = await compared(what)
	check(found["differ"] <= DIFFERENT, "%s: %d pixels differ; %d triangles of %d sent; %d walls, %d meshes behind them, %d "
		% [what, found["differ"], found["sent"], found["whole"], found["told"][0], found["told"][1], found["told"][2]]
		+ "drawn from the front only")
	return found


## The renderer's pipelines so far, by what each was made for: a mesh or its surface as it was added, a draw, and the
## special versions
func made_ready() -> Array:
	return [RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_MESH, RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_SURFACE,
		RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_DRAW, RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_SPECIALIZATION
		].map(func(of: int) -> int: return RenderingServer.get_rendering_info(of))


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	for argument in Args.user():
		if argument.begins_with("--places="):
			places = int(argument.trim_prefix("--places="))
		elif argument.begins_with("--shots="):
			shots = argument.trim_prefix("--shots=")
			DirAccess.make_dir_recursive_absolute(shots)
	run.call_deferred()


func run() -> void:
	var main := get_parent()
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	get_tree().paused = true
	get_viewport().disable_3d = true
	MadeScene.swept(FOLDER, MAP)
	check(MadeScene.of_objects(FOLDER, MAP, made(), {"matcap": "basic_bright", "specular": false}), "the scene written")
	view = SubViewport.new()
	view.own_world_3d = true
	view.size = SIZE
	view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	eye = Camera3D.new()
	eye.fov = 90.0
	eye.near = NEAR
	eye.far = 1e4
	view.add_child(eye)
	scene = ClassDB.instantiate("ErScene")
	scene.map_path = "%s/%s.scene.json" % [FOLDER, MAP]
	view.add_child(scene)
	add_child(view)
	eye.make_current()
	# (some frames without a picture first, as the map the app starts on has them in the headset)
	for k in 5:
		await get_tree().process_frame
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	for k in 4:
		await RenderingServer.frame_post_draw
	view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	await get_tree().process_frame
	check(scene.find_child("FirstDraw*", true, false) == null, "what's drawn for that only is let go of")
	var first := made_ready()
	await seen_from_places()
	await seen_from_anywhere()
	await seen_on_ways()
	check(made_ready() == first, "what draws it was all ready with the first picture: %s pipelines then, %s at the end"
		% [first, made_ready()])
	await seen_without_outlines()
	view.free()
	MadeScene.swept(FOLDER, MAP)
	print("SCENE SEEN %s" % ("PASS" if failed == 0 else "FAIL (%d)" % failed))
	get_tree().quit(0 if failed == 0 else 1)


func mesh_named(what: String) -> Mesh:
	return (scene.find_child(what, true, false) as MeshInstance3D).mesh


func seen_from_places() -> void:
	check(mesh_named("Near") != null and mesh_named("Copy") == null and mesh_named("Other") != null,
		"of three balls lying in one place, the one of another's color is drawn once")
	var hole: Node = scene.find_child("Hole", true, false)
	var closed := hole.get_children().filter(func(part: Node) -> bool: return part.has_meta("closed")).size()
	check(hole.has_meta("hole") and closed > 0 and closed < hole.get_child_count()
		and not scene.find_child("Half", true, false).has_meta("closed"),
		"the box is taken for a closed one with a hole, in %d of its %d parts, half a ball for an open one"
		% [hole.get_child_count() - closed, hole.get_child_count()])
	# (Godot's axes from here on: Blender's y is its -z)
	var ahead: Dictionary = await from("the wall before the balls", Vector3(0.0, 0.0, -250.0), Vector3.FORWARD)
	check(ahead["told"][1] >= BALLS and ahead["sent"] < 0.01 * ahead["whole"], "the balls are behind the wall")
	await from("the balls from past the wall", Vector3(0.0, 0.0, -700.0), Vector3.FORWARD)
	await from("past the wall's side", Vector3(900.0, 0.0, -300.0), Vector3(-0.8, 0.0, -0.6))
	await from("a ball in parts", Vector3.ZERO, Vector3.FORWARD)
	await from("in that ball", Vector3(0.0, 0.0, -120.0), Vector3(0.3, -1.0, -0.2))
	# (to parts of it that aren't at the hole, and to one that is)
	await from("through a hole", Vector3(15.0, 8.0, 270.0), Vector3(-15.0, -8.0, -60.0))
	await from("through a hole, aslant", Vector3(70.0, 30.0, 270.0), Vector3(-70.0, -30.0, -60.0))
	await from("the hole's far side", Vector3(0.0, 0.0, 20.0), Vector3.BACK)
	await from("through a hole, right at it", Vector3(1.0, 1.0, 211.0), Vector3(0.02, 0.0, -1.0))
	await from("half a ball", Vector3(-80.0, 0.0, 0.0), Vector3.LEFT)
	await from("mirrored balls", Vector3(-250.0, 0.0, 150.0), Vector3.BACK)
	# Those with a box in one place: which of them is seen there, from outside them and from in each.
	# (Right before a side of the box that it's in, which its view's start cuts: it sees out there)
	var to := Vector3(240.0, 10.0, 0.0)
	var found: Array[Dictionary] = [await from("boxes in one place", Vector3(100.0, 0.0, 60.0), to - Vector3(100.0, 0.0, 60.0))]
	for k in PLANES.size():
		var at := Vector3(110.0 - 0.4 * NEAR, 0.0, 150.0 * (k - 1))
		found.append(await from("the same from in the %s one" % ["red", "green", "blue"][k], at, to - at))
	var front := found.map(func(one: Dictionary) -> int:
		return Vector3(one["middle"].r, one["middle"].g, one["middle"].b).max_axis_index())
	check(front.count(front[0]) == front.size(), "the same one's in front from everywhere (red 0, green 1, blue 2): %s" % [front])


## Right at a surface, in it, or before it, any way round
func seen_from_anywhere() -> void:
	seed(1)
	var all: Array = scene.find_children("*", "MeshInstance3D", true, false)
	all = all.filter(func(node: MeshInstance3D) -> bool:
		return node.mesh != null and not node.has_meta("part") and not node.name.begins_with("Speck"))
	var worst := 0
	var sum := 0
	var sent := [0, 0]
	for k in places:
		# (half of them at the balls in a row, or it'd be nearly all)
		var some := all.filter(func(node: Node) -> bool: return node.name.begins_with("Ball") == (k % 2 == 0))
		var node: MeshInstance3D = some[randi() % some.size()]
		var arrays := node.mesh.surface_get_arrays(0)
		var i: int = randi() % arrays[Mesh.ARRAY_VERTEX].size()
		var normal: Vector3 = (node.global_basis * arrays[Mesh.ARRAY_NORMAL][i]).normalized()
		eye.global_position = node.global_transform * arrays[Mesh.ARRAY_VERTEX][i] + normal * NEAR * randf_range(-3.0, 1.5)
		eye.global_basis = Basis(Vector3(randfn(0, 1), randfn(0, 1), randfn(0, 1)).normalized(), randf() * TAU)
		var found: Dictionary = await compared("place_%d" % k)
		worst = maxi(worst, found["differ"])
		sum += found["differ"]
		sent[0] += found["sent"]
		sent[1] += found["whole"]
		if found["differ"] > DIFFERENT:
			check(false, "place %d, at %s: %d pixels differ" % [k, node.name, found["differ"]])
	check(worst <= DIFFERENT, "from %d places at surfaces %d pixels differ in all, %d at the most; "
		% [places, sum, worst] + "%d triangles of %d sent" % sent)


## A way from one place to another, always half as far from that one after as many looks, the eye turning up to `turn`
## a look about where it's going
func step(k: int, from_there: Vector3, to: Vector3, turn: float) -> void:
	var at := to + (from_there - to) * pow(0.5, 6.0 * k / STEPS) + 0.05 * (from_there - to) * (1.0 - float(k) / STEPS)
	put(at, to - at)
	eye.global_basis = (eye.global_basis * Basis(Vector3.UP, 5.0 * turn * sin(k / 5.0))
		* Basis(Vector3.BACK, 3.0 * turn * sin(k / 3.0)))


## The pictures of a way with a look each step and no more, and then the same ones with everything drawn. It starts as
## after a while at its first place
func along(what: String, from_there: Vector3, to: Vector3, turn: float) -> Dictionary:
	var seen: Array = []
	var left := [0, 0]
	var told: PackedInt32Array = scene.seen_stats()
	step(0, from_there, to, turn)
	for k in LOOKS:
		look(false)
	for k in STEPS:
		step(k, from_there, to, turn)
		look(false)
		if k % TO_A_PICTURE == 0:
			seen.append((await drawn())[0])
			var now: PackedInt32Array = scene.seen_stats()
			left[0] += now[4] - now[5]
			left[1] += now[4]
	var writes: int = scene.seen_stats()[6] - told[6]
	look(true)
	var worst := 0
	for k in range(0, STEPS, TO_A_PICTURE):
		step(k, from_there, to, turn)
		worst = maxi(worst, differing("%s_%d" % [what, k], seen[k / TO_A_PICTURE], (await drawn())[0]))
	check(worst <= DIFFERENT, "on a way %s %d pixels differ at the most; %d triangles of %d left out of the meshes drawn, %d writes"
		% [what, worst, left[0], left[1], writes])
	return {"left": left[0], "all": left[1]}


func seen_on_ways() -> void:
	var left := 0
	var all := 0
	for way: Array in [["to a ball in parts", Vector3(150.0, 90.0, 60.0), Vector3(20.0, 30.0, -100.0)],
			["past the wall to the balls", Vector3(700.0, 300.0, -400.0), Vector3(100.0, 40.0, -820.0)],
			["into the box with a hole", Vector3(-200.0, 80.0, 400.0), Vector3(10.0, 0.0, 150.0)],
			["to the mirrored ones", Vector3(-100.0, -200.0, 500.0), Vector3(-250.0, -50.0, 345.0)]]:
		for turn: float in [0.0, 0.1]:
			var found: Dictionary = await along(way[0] + (", looking about" if turn > 0.0 else ""), way[1], way[2], turn)
			left += found["left"]
			all += found["all"]
	check(left > 0.25 * all, "%d triangles of the %d in the meshes drawn on those ways were left out" % [left, all])


## The outlines not drawn, as while the host draws Blender's: none of their triangles are sent, and they come back
func seen_without_outlines() -> void:
	var at := [Vector3(150.0, 90.0, 60.0), Vector3(-0.6, -0.3, -0.7)]
	var with: Dictionary = await from("a ball in parts, with its outlines", at[0], at[1])
	scene.set_own_outlines(false)
	var without: Dictionary = await from("and without", at[0], at[1])
	check(without["told"][5] < 0.7 * with["told"][5], "%d triangles of the big meshes sent with them, %d without"
		% [with["told"][5], without["told"][5]])
	scene.set_own_outlines(true)
	await from("and with them again", at[0], at[1])
