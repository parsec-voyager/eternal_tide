extends Node
## The headset's fog against the screen's (main.gd --test=res://tests/fog_match.gd, in a window: headless Godot draws
## nothing; with --rendering-method mobile, the Quest's renderer). From where the map starts, its things (the pixels
## that aren't the sky) found and the sun put behind them, on their middle and beside it; the fog brought in
## (main.gd's fog_scale) so they're partly, then wholly in it. Each view drawn three ways: the sky alone (the map
## hidden), a screen's fog (tests/fog_screen.gdshader: drawn over the solid things' picture from its depth, as the
## Mac's was till 17 December 2026, and here the last thing drawn: the floor is in it as its own surface's depth and
## plain color, its levels, drawn after the solid things, not at all), the materials' own (fog.gdshaderinc's
## er_material_fog(), the headset's and the screen's alike). Where the screen's fog has left only the sky (within
## SKY_MATCH of it), the headset's should too: a pixel there more than SHOWS off the sky
## is a thing showing through the fog (a silhouette against the sun's glow, then gone at the clip end). But for the map's
## outline (outline()): a floor level's edge may cover a pixel its surface's just misses, so the screen's picture has the
## bare sky there however thin the fog, and the level, in the same fog as the surface beside it, was counted as showing
## through (darb_torus_smooth_frames: the same 4 pixels in 7 views, 207 off the sky at the map's own fog). Prints each
## view's count of those and how far off the worst is, saves the pictures (--out=<folder>: each view's sky, screen and
## headset, and the headset's with those pixels red), then PASS or FAIL and quits.

const Args := preload("res://args.gd")

## Wait this long for the map's builds before looking (s), and this many frames after each change before a picture
const SETTLE := 8.0
const FRAMES := 20
## Within this of the sky (8-bit, any channel): the sky; more than SHOWS off it: something showing
const SKY_MATCH := 1
const SHOWS := 3
## Pixels allowed showing through, a share of each picture: a stray few (1e-4 till the outline's were told apart, and
## 0 counted since on six maps)
const ALLOWED := 1e-5
## The share of the picture the last view's fog (the deepest) must leave as the sky in the screen's picture
const HIDES := 0.98
## The views: the fog's distance times this, the sun turned this many degrees from the things' middle (about the view's
## up), or the map's own sun (NAN)
const VIEWS := [[1.0, NAN], [0.01, 0.0], [0.003, 0.0], [0.003, 6.0], [0.001, 0.0], [0.001, 3.0], [0.001, 15.0], [0.0003, 0.0]]

var main
var out := ""
## The screen's fog: a quad over the whole view (never culled: its vertex shader puts it there), shown for its picture
var screen_fog: MeshInstance3D


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--out="):
			out = argument.trim_prefix("--out=")
	run.call_deferred()


func frames(n: int) -> void:
	for i in range(n):
		await RenderingServer.frame_post_draw


func picture() -> Image:
	await frames(FRAMES)
	var image := get_viewport().get_texture().get_image()
	image.convert(Image.FORMAT_RGB8)
	return image


## How far pixel i (its first byte) of one picture is off the other's (the most of its channels)
func apart(one: PackedByteArray, other: PackedByteArray, i: int) -> int:
	return maxi(absi(one[i] - other[i]), maxi(absi(one[i + 1] - other[i + 1]), absi(one[i + 2] - other[i + 2])))


## Whether pixel i, off the sky by `off` in the headset's picture, is the map's outline: beside one the screen's fog
## leaves at least as far off it (less SHOWS), so no more of it shows than the fog leaves of the map there
func outline(sky: PackedByteArray, screen: PackedByteArray, width: int, i: int, off: int) -> bool:
	var x := (i / 3) % width
	var y := (i / 3) / width
	for beside_y in range(maxi(y - 1, 0), mini(y + 2, sky.size() / 3 / width)):
		for beside_x in range(maxi(x - 1, 0), mini(x + 2, width)):
			if apart(screen, sky, 3 * (beside_y * width + beside_x)) + SHOWS >= off:
				return true
	return false


## The three pictures: the sky alone, the screen's fog, the headset's
func pictures() -> Array:
	main.map.visible = false
	var alone := await picture()
	main.map.visible = true
	RenderingServer.global_shader_parameter_set("er_fog_in_materials", false)
	screen_fog.visible = true
	# (the panel's Cavity is drawn over everything, in the materials' own fog: not over this one, whose sky hides it)
	if main.lines != null:
		main.lines.visible = false
	var screen := await picture()
	screen_fog.visible = false
	if main.lines != null:
		main.lines.visible = true
	main.show_fog()
	var headset := await picture()
	return [alone, screen, headset]


## The sun the way direction is, in the sky and in the fog (fog.gdshaderinc's global uniform)
func sun_toward(direction: Vector3) -> void:
	main.environment.sky.sky_material.set_shader_parameter("sun_direction", direction)
	RenderingServer.global_shader_parameter_set("er_sun_direction", direction)


func run() -> void:
	if DisplayServer.get_name() == "headless":
		print("FOG MATCH FAIL: run it in a window (headless Godot draws nothing)")
		get_tree().quit(1)
		return
	var sky: Dictionary = main.map.sky() if main.map.has_method("sky") else {}
	if not sky.has("fog_extinction") or not sky.has("sun_direction"):
		print("FOG MATCH FAIL: %s has no fog or no sun" % main.map_path)
		get_tree().quit(1)
		return
	var started := Time.get_ticks_msec()
	while Time.get_ticks_msec() - started < SETTLE * 1000.0:
		await get_tree().process_frame
	screen_fog = MeshInstance3D.new()
	var quad := QuadMesh.new()
	quad.size = Vector2(2.0, 2.0)
	screen_fog.mesh = quad
	screen_fog.extra_cull_margin = 16384.0
	screen_fog.material_override = ShaderMaterial.new()
	screen_fog.material_override.shader = load("res://tests/fog_screen.gdshader")
	# (after the floor's levels and its surface's lit pass, lib.rs's 1 to 127, which would be drawn over it unfogged:
	# of the 127s the nearest is drawn last, this quad on the camera. Without this the floor's pixels were never the
	# sky in the screen's picture, and nothing of the floor was compared: the review of 17 December 2026)
	screen_fog.material_override.render_priority = 127
	screen_fog.visible = false
	main.camera.add_child(screen_fog)
	# Held where it is from here
	main.camera.set_process(false)
	main.hud.get_parent().visible = false
	main.ui.panel.visible = false
	# The things' middle: the mean of the pixels that aren't the sky, the way it is from the camera
	var first: Array = await pictures()
	var a: PackedByteArray = first[0].get_data()
	var s: PackedByteArray = first[1].get_data()
	var width: int = first[0].get_width()
	var sum := Vector2.ZERO
	var count := 0
	for i in range(0, a.size(), 3):
		if absi(s[i] - a[i]) + absi(s[i + 1] - a[i + 1]) + absi(s[i + 2] - a[i + 2]) > 6:
			sum += Vector2((i / 3) % width, (i / 3) / width)
			count += 1
	if count == 0:
		print("FOG MATCH FAIL: nothing of the map in view")
		get_tree().quit(1)
		return
	var scale := Vector2(get_viewport().get_visible_rect().size) / Vector2(first[0].get_size())
	var middle: Vector3 = main.camera.project_ray_normal(sum / count * scale)
	var up: Vector3 = main.camera.global_transform.basis.y
	print("the map's things: %d pixels, their middle %s" % [count, sum / count])
	var total := 0
	var worst := 0
	var allowed := int(ALLOWED * a.size() / 3)
	var failed := false
	var last_hidden := 0
	for k in range(VIEWS.size()):
		var fog_scale: float = VIEWS[k][0]
		var turn: float = VIEWS[k][1]
		main.fog_scale = fog_scale
		sun_toward(sky["sun_direction"] if is_nan(turn) else middle.rotated(up, deg_to_rad(turn)))
		var three: Array = await pictures()
		var alone: Image = three[0]
		var screen: Image = three[1]
		var headset: Image = three[2]
		var marked := headset.duplicate()
		a = alone.get_data()
		s = screen.get_data()
		var h := headset.get_data()
		var hidden := 0
		var showing := 0
		var edges := 0
		var off := 0
		var mean := 0.0
		for i in range(0, a.size(), 3):
			for c in range(3):
				mean += absi(s[i + c] - h[i + c])
			if apart(s, a, i) <= SKY_MATCH:
				hidden += 1
				var headset_off := apart(h, a, i)
				if headset_off > SHOWS and outline(a, s, width, i, headset_off):
					edges += 1
				elif headset_off > SHOWS:
					showing += 1
					off = maxi(off, headset_off)
					marked.set_pixel((i / 3) % width, (i / 3) / width, Color.RED)
		mean /= a.size()
		var sun := "the map's sun" if is_nan(turn) else "the sun %+.0f deg from the things' middle" % turn
		print("view %d (fog x%s, %s): %d of the %d pixels the screen's fog leaves as the sky show in the headset's (worst %d off), %d more the map's outline; screen vs headset %.2f a channel on average" % [k, fog_scale, sun, showing, hidden, off, edges, mean])
		total += showing
		last_hidden = hidden
		worst = maxi(worst, off)
		failed = failed or showing > allowed
		if out != "":
			DirAccess.make_dir_recursive_absolute(out)
			alone.save_png("%s/view%d_sky.png" % [out, k])
			screen.save_png("%s/view%d_screen.png" % [out, k])
			headset.save_png("%s/view%d_headset.png" % [out, k])
			marked.save_png("%s/view%d_showing.png" % [out, k])
	# (the deepest fog hides every thing in the screen's picture, or the comparison above was of nothing)
	if last_hidden < HIDES * a.size() / 3:
		print("the screen's fog at its deepest left %d of %d pixels as the sky: under %d%%, too few to compare" % [last_hidden, a.size() / 3, int(HIDES * 100)])
		failed = true
	print("FOG MATCH %s: %d pixels showing through in %d views (allowed %d a view), worst %d off the sky" % ["FAIL" if failed else "PASS", total, VIEWS.size(), allowed, worst])
	get_tree().quit(1 if failed else 0)
