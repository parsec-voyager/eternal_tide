extends SceneTree
## A made-up scene for tools/draw_limits.py (godot --headless --script res://tests/draw_scene.gd -- --out=<folder>:
## <folder>/draw_scene.scene.json and its files), as the repo has none that's public: over a million triangles in big
## objects, as the scenes are that were slow in the headset (27 December 2026). Balls about the start, near and far,
## smooth and flat-shaded; more of them behind a wall; and one five times in one place.

const MadeScene := preload("res://tests/made_scene.gd")
const RADIUS := 50.0
const ABOUT := 20
const BEHIND := 9
const COPIES := 5


func _init() -> void:
	var folder := ""
	for argument in OS.get_cmdline_user_args():
		if argument.begins_with("--out="):
			folder = argument.trim_prefix("--out=")
	var round := SphereMesh.new()
	round.radius = RADIUS
	round.height = 2.0 * RADIUS
	round.radial_segments = 128
	round.rings = 160
	var ball := ArrayMesh.new()
	ball.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, round.get_mesh_arrays())
	var box := BoxMesh.new()
	box.size = Vector3(900.0, 900.0, 20.0)
	var wall := ArrayMesh.new()
	wall.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, box.get_mesh_arrays())
	# (Blender's axes: y is ahead, z up)
	var wanted := {"Wall": [wall, true, Vector3(0.0, 400.0, 0.0), Color.GRAY]}
	for k in BEHIND:
		wanted["Behind%d" % k] = [ball, false, Vector3(120.0 * (k % 3 - 1), 600.0, 120.0 * (k / 3 - 1)), Color.ORANGE]
	for k in COPIES:
		wanted["Copy%d" % k] = [ball, false, Vector3(0.0, 180.0, -60.0), Color.TEAL]
	for k in ABOUT:
		var way := Vector3(sin(2.4 * k), cos(2.4 * k), sin(1.7 * k)) * (120.0 + 60.0 * k)
		wanted["About%d" % k] = [ball, k % 2 == 0, way, Color.from_hsv(0.05 * k, 0.6, 0.9)]
	var written := MadeScene.of_objects(folder, "draw_scene", wanted, {"matcap": "basic_bright", "specular": false})
	quit(0 if written else 1)
