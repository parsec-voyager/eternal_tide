extends Node
## The map's own surface's push behind the floor's levels seen by two eyes (main.gd --test=res://tests/xr_stereo.gd via user://launch_args, the
## headset worn or held awake): two pairs of quads a meter in front of the head, each a small quad with a bigger one
## behind it at the same place, in the surface's own shader (taken from the map, which is then hidden):
## - left, the surface's way: the big one pushed back by the shader (push PUSHED: in depth alone, at each eye);
## - right, the way it was: the big one scaled in the scene about the head's point, between the eyes, by 1 + PUSHED.
## They stand square to the head and as far from it however it lies: the picture is the same upright and on its side.
## "XR SHOT stereo_pairs": in the picture's two eyes, the small quad sits the same way on the big one in both for the
## left pair; for the right pair it's shifted between the eyes (the levels standing at different depths). Read by
## tools/stereo_pairs.py from the whole picture (tools/quest_test.sh's stereo_pairs.full.png; the quads' colors:
## magenta on green, red on yellow), which has the verdict (tools/regress.sh's @after=). Then XR STEREO DONE.
## In the headset, 2026-12-03: the shader's pair 3 px apart between the eyes (the HUD's text over its corners), the
## scaled pair 20 px (17 by the geometry: quads at 1 m and 1.3 m, the eyes 63 mm apart).
## --out=<folder> (tools/stand_in_headset.sh's): in the made-up headset, of which there's no capture, the test reads the
## two eyes itself (eye_pictures.gd) and leaves that picture there. Its eyes aren't turned against each other, so the
## quads are, about the way to them: stereo_pairs.py wants them as diamonds.

const Args := preload("res://args.gd")
const EyePictures := preload("res://tests/eye_pictures.gd")
const PUSHED := 0.3
const AWAY := 1.0
## The headset's clip start for the test (m): with the panel's own, 1 m, the small quads stood right at it and weren't
## drawn (22 December 2026); the big ones, further back in depth, were
const CLIP_START := 0.1
const SMALL := 0.16
const BIG := 0.3
## In the made-up headset: how far the quads are turned (degrees), and its eyes' pixels, times its own 128
const TURNED := 40.0
const SHARPER := 6.0

var main


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func wait(seconds: float) -> void:
	var until := Time.get_ticks_msec() + seconds * 1000.0
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame


## The surface's shader: a mesh under the map whose material has a push and writes depth (the levels' don't: they're
## ordered by the stencil, and two quads in theirs would be drawn far one first, the near one refused). That's the
## surface's first drawing, for its depth alone (lib.rs's PLAIN_DEPTH: a flat color); what's seen is its second, by the
## stencil, so its vertex() is to be the same: null where it isn't
func level_shader() -> Shader:
	var stack: Array = [main.map]
	while not stack.is_empty():
		var node: Node = stack.pop_back()
		stack.append_array(node.get_children())
		if node is MeshInstance3D and node.material_override is ShaderMaterial:
			var shader: Shader = node.material_override.shader
			if shader != null and shader.code.contains("uniform float push") and not shader.code.contains("stencil_mode"):
				var seen := node.material_override.next_pass as ShaderMaterial
				if seen == null or placing(seen.shader.code) == placing(shader.code):
					return shader
				print("XR STEREO the surface's two drawings are placed apart: %s and %s" % [placing(shader.code), placing(seen.shader.code)])
				return null
	return null


## A shader's vertex(), what places it
func placing(code: String) -> String:
	return code.get_slice("void vertex()", 1).get_slice("\n}", 0)


func quad(shader: Shader, color: Color, size: float, push: float, at: Transform3D) -> void:
	var instance := MeshInstance3D.new()
	var mesh := QuadMesh.new()
	mesh.size = Vector2.ONE * size
	instance.mesh = mesh
	var material := ShaderMaterial.new()
	material.shader = shader
	material.set_shader_parameter("shown", 0.0)
	material.set_shader_parameter("floor_color", color)
	material.set_shader_parameter("push", push)
	instance.material_override = material
	main.add_child(instance)
	instance.global_transform = at


## Nothing left to see but the sky: everything in the scene hidden, and the HUD's and the panel's layers, which lie over
## it all. xr.gd's place() shows the HUD's again each frame, so it's stopped: the head is still tracked, about an origin
## that stands. (The HUD's text lay over the quads' corners; then a stripe of the horizon's, 22 December 2026, over one of
## the red quad's: its pair 9.6 px apart, 12 the least)
func clear() -> void:
	main.map.visible = false
	for node in main.find_children("*", "GeometryInstance3D", true, false):
		node.visible = false
	for node in main.xr.get_children():
		if "work" in node:
			node.set_process(false)
	for layer in main.xr.origin.find_children("*", "OpenXRCompositionLayer", true, false):
		layer.visible = false


## The two eyes side by side, as a capture of the headset's has them
func capture(eyes: EyePictures, path: String) -> void:
	var light := await eyes.take()
	var size := light[0].get_size()
	var both := Image.create(2 * size.x, size.y, false, light[0].get_format())
	for eye in 2:
		both.blit_rect(light[eye], Rect2i(Vector2i.ZERO, size), Vector2i(eye * size.x, 0))
	both.convert(Image.FORMAT_RGB8)
	both.linear_to_srgb()
	both.save_png(path)


func run() -> void:
	var out := ""
	for argument in Args.user():
		if argument.begins_with("--out="):
			out = argument.trim_prefix("--out=")
	# (once the map is seen: it's shown again as its hold ends, and what clear() had hidden before with it; on a slow
	# machine that came after the 6 s, 27 December 2026)
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	await wait(3.0)
	var shader := level_shader()
	if shader == null:
		print("XR STEREO FAIL: no surface with a push in its material, or its two drawings placed apart")
		return
	main.ui.change("app", "clip_start", CLIP_START)
	await wait(0.5)
	if main.xr.head.near > 0.5 * AWAY:
		print("XR STEREO FAIL: the view starts at %.2f m, the quads are at %.2f: they'd be cut" % [main.xr.head.near, AWAY])
		return
	clear()
	var head: Transform3D = main.xr.head.global_transform
	# (turned with the head, not upright in the world, and scaled about its point, not the drone's: the headset on its side
	# and 2.8 m from where it started, 22 December 2026, one eye had the quads level, where stereo_pairs.py takes the
	# middle of a side the lens bends for a corner, 11.3 px apart for 0.7, and a small quad over a big one's corner)
	var facing := head.basis.orthonormalized()
	if out != "":
		facing = facing.rotated(facing.z, deg_to_rad(TURNED))
		XRServer.primary_interface.render_target_size_multiplier = SHARPER
	for pair in [[-0.28, Color(1.0, 0.0, 1.0), Color(0.0, 1.0, 0.0), true], [0.28, Color(1.0, 0.0, 0.0), Color(1.0, 1.0, 0.0), false]]:
		var at: Vector3 = head.origin - head.basis.z * AWAY + head.basis.x * pair[0] + head.basis.y * 0.22
		quad(shader, pair[1], SMALL, 0.0, Transform3D(facing, at))
		if pair[3]:
			quad(shader, pair[2], BIG, PUSHED, Transform3D(facing, at))
		else:
			quad(shader, pair[2], BIG, 0.0, Transform3D(facing.scaled(Vector3.ONE * (1.0 + PUSHED)), head.origin + (at - head.origin) * (1.0 + PUSHED)))
	print("XR STEREO head %s from the camera's point (room m)" % ((head.origin - main.camera.global_transform.origin) / main.render_scale))
	await wait(2.0)
	for layer in main.xr.origin.find_children("*", "OpenXRCompositionLayer", true, false):
		if layer.visible:
			print("XR STEREO FAIL: %s is shown over the quads" % layer)
			return
	if out != "":
		var eyes := EyePictures.new()
		eyes.on(get_viewport())
		await wait(1.0)
		await capture(eyes, out + "/stereo_pairs.full.png")
	print("XR SHOT stereo_pairs")
	await wait(6.0)
	print("XR STEREO DONE")
