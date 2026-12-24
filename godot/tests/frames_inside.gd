extends Node
## Whether the frames look the same with the faces turned away left out (frames/inside.rs), along a flight: a replay
## (--spectator --no-link --replay-state=<flight> --replay-from=<s>, in a window) stopped --moments=<n> times (4), as
## the drone goes into a piece of the frames, or after --every=<s> (6) without. At each, ahead, behind and to both
## sides, a picture as the game draws it, one with both sides of every face, one with those turned away left out
## everywhere, and the first again (one that differs is a moment when something still moved: not counted). FRAMES
## INSIDE PASS if the first two differ nowhere by a patch of more than PATCH pixels (pixels along edges differ, one
## wide: where two faces meet, or lie in one place, which is drawn goes by a rounding). Its line says at how many the
## third did: from inside a piece, or with a post's open bottom in view. None there: another part of the flight says
## more. Under the surface nothing is left out, and nothing compared: no verdict from a flight all there.
## --out=<folder> for the pictures that differ.

## Between one stop and the next at least (s of the flight)
const APART := 1.0
## (more than inside.rs's HELD looks: a level is drawn from both sides for a while after an eye was in it)
const LOOKS := 45
const PATCH := 12
## A pixel counts for a patch from this many levels of 255 apart (two faces in one place are often a level or two apart)
const SEEN := 8

var main: Node
var moments := 4
var every := 6.0
var out := ""
## The pieces' shader without the faces turned away
var code := ""
var forcing := false
var facing := Basis.IDENTITY
var turn := Basis.IDENTITY


func _ready() -> void:
	main = get_parent()
	process_priority = 999
	for argument in preload("res://args.gd").user():
		if argument.begins_with("--moments="):
			moments = int(argument.trim_prefix("--moments="))
		elif argument.begins_with("--every="):
			every = float(argument.trim_prefix("--every="))
		elif argument.begins_with("--out="):
			out = argument.trim_prefix("--out=")
	run.call_deferred()


func _process(_delta: float) -> void:
	for shown in [main.hud, main.readout, main.ui.panel]:
		if shown != null:
			shown.visible = false
	var camera: Camera3D = main.camera
	camera.keep_aspect = Camera3D.KEEP_HEIGHT
	camera.fov = 104.0
	if forcing:
		camera.global_transform.basis = facing * turn


## The frames' pieces' objects (the floor of some maps is instanced too: another shader)
func chunks() -> Array:
	var made := []
	var stack: Array = [main.map]
	while not stack.is_empty():
		var node: Node = stack.pop_back()
		stack.append_array(node.get_children())
		if node is MultiMeshInstance3D and node.multimesh != null and node.multimesh.use_custom_data:
			var material: ShaderMaterial = node.material_override
			if code == "" and material != null and "cull_front" in material.shader.code:
				code = material.shader.code
			if material != null and code != "" and material.shader.code.replace("cull_disabled", "cull_front") == code:
				made.append(node)
	return made


func picture(material: ShaderMaterial) -> Image:
	var had := {}
	for node in chunks():
		if material != null:
			had[node] = node.material_override
			node.material_override = material
	for i in range(2):
		await RenderingServer.frame_post_draw
	var image := get_viewport().get_texture().get_image()
	image.convert(Image.FORMAT_RGB8)
	for node in had:
		node.material_override = had[node]
	return image


## The pixels that differ, and the most of them that touch each other, those SEEN and in a square of 2 x 2 such pixels
## (named by its first: a line one pixel wide has none)
func differ(a: Image, b: Image) -> Vector2i:
	var one := a.get_data()
	var other := b.get_data()
	if one == other:
		return Vector2i.ZERO
	var wide := a.get_width()
	var seen := {}
	var all := 0
	for i in range(0, one.size(), 3):
		var apart := maxi(maxi(absi(one[i] - other[i]), absi(one[i + 1] - other[i + 1])), absi(one[i + 2] - other[i + 2]))
		all += int(apart > 0)
		if apart >= SEEN:
			seen[i / 3] = true
	var left := {}
	for at in seen:
		if seen.has(at + 1) and seen.has(at + wide) and seen.has(at + wide + 1):
			left[at] = true
	var most := 0
	if left.size() > 5000:
		# (whole faces: no need to go over every one)
		return Vector2i(all, left.size())
	while not left.is_empty():
		var stack: Array = [left.keys()[0]]
		left.erase(stack[0])
		var n := 0
		while not stack.is_empty():
			var at: int = stack.pop_back()
			n += 1
			for step in [-wide - 1, -wide, -wide + 1, -1, 1, wide - 1, wide, wide + 1]:
				if left.erase(at + step):
					stack.append(at + step)
		most = maxi(most, n)
	return Vector2i(all, most)


func run() -> void:
	var camera = main.camera
	while main.map == null or main.map.frames_view_stats().is_empty() or main.load_hold >= 0.0:
		await get_tree().process_frame
	for i in range(30):
		await get_tree().process_frame
	var materials := [ShaderMaterial.new(), ShaderMaterial.new()]
	for material in materials:
		material.shader = Shader.new()
	var counts := {"from inside a piece": 0, "of them wrong": 0, "from outside": 0, "wrong": 0, "moving": 0, "under the surface": 0}
	var most := Vector2i.ZERO
	var stops := 0
	while stops < moments and camera.replayed < camera.replay_end():
		stops += 1
		var from: float = camera.replayed
		var levels: float = main.map.frames_view_stats()[16]
		while camera.replayed < from + every and camera.replayed < camera.replay_end():
			await get_tree().process_frame
			var now: float = main.map.frames_view_stats()[16]
			if camera.replayed > from + APART and now > levels:
				break
			levels = now
		camera.replay_hold = camera.replayed
		for i in range(LOOKS):
			await get_tree().process_frame
		if main.map.under():
			counts["under the surface"] += 1
			camera.replay_hold = 0.0
			continue
		if code == "":
			chunks()
			materials[0].shader.code = code.replace("cull_front", "cull_disabled")
			materials[1].shader.code = code
			# (their first draws are Godot's stand-ins)
			for material in materials:
				for i in range(4):
					await picture(material)
		facing = camera.global_transform.basis.orthonormalized()
		forcing = true
		for way in [Basis.IDENTITY, Basis(Vector3.UP, PI / 2.0), Basis(Vector3.UP, PI), Basis(Vector3.UP, -PI / 2.0)]:
			turn = way
			await get_tree().process_frame
			var own := await picture(null)
			var both := await picture(materials[0])
			var outside := await picture(materials[1])
			if (await picture(null)).get_data() != own.get_data():
				counts["moving"] += 1
				continue
			var needed := differ(both, outside)
			var pixels := differ(both, own)
			most = Vector2i(maxi(most.x, pixels.x), maxi(most.y, pixels.y))
			var inside := needed.y > PATCH
			counts["from inside a piece" if inside else "from outside"] += 1
			if pixels.y > PATCH:
				counts["of them wrong" if inside else "wrong"] += 1
				print("FRAMES INSIDE differs: %.2f s, %d pixels, a patch of %d (with none drawn from both sides %d, %d)" % [camera.replayed, pixels.x, pixels.y, needed.x, needed.y])
				if out != "":
					for pair in [["game", own], ["both", both], ["left_out", outside]]:
						pair[1].save_png("%s/%.2f_%s.png" % [out, camera.replayed, pair[0]])
		forcing = false
		camera.replay_hold = 0.0
	var compared: int = counts["from inside a piece"] + counts["from outside"]
	var verdict := "PASS" if counts["of them wrong"] == 0 and counts["wrong"] == 0 else "FAIL"
	if compared == 0:
		# (neither: a flight with nothing to compare says nothing of the frames)
		verdict = "compared nothing, take another part of the flight"
	elif counts["from inside a piece"] == 0:
		verdict += " (but never from inside a piece)"
	print("FRAMES INSIDE %s: %d moments, pictures %s; the most pixels that differ %d, the largest patch %d" % [verdict, stops, counts, most.x, most.y])
	get_tree().quit()
