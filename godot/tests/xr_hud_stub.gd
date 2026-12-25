extends Node
## The headset's screen HUD drawn on the desktop from a made-up flight (main.gd --test=res://tests/xr_hud_stub.gd, in a
## window; OUT=<folder> in the environment): every thing it can show at once (the ring, crosshairs, gimbals with their
## values and deadzones, the readouts, the top left's text, a map's credit line after Google's logo, what keeps the game
## from flying), with the sticks at --sticks (four numbers, default 0.3,-0.5,0.8,-0.2), saved as <OUT>/screen_whole.png
## (to look at, and to hold against another version's). And when it's drawn: once, not again while nothing changes, at
## once when a stick moves, and for a changed text alone only after xr_screen.gd's TEXT_EVERY. Then a text as long as
## the Engine Stats in a dive: laid out a piece a frame, the last one shown till it's whole, the picture then the same
## as laid out at once (screen_long.png); and with its numbers changing every frame, how often a second the picture
## takes them.


const Main := preload("res://main.gd")


class StubMap extends Node:
	func hud() -> Dictionary:
		return {"ring": true, "crosshairs": true, "gimbals": true, "gimbal_values": true, "deadzones": true, "velocity": false}
	func horizon_down() -> Vector3:
		return Vector3.DOWN
	func velocity() -> Vector3:
		return Vector3.ZERO
	var told := "Altitude: 12.3 m"
	func readouts() -> String:
		return told + "\nSpeed: 4.56 m/s\nScale: 1.00\nScale Speed: 1.00x/s"
	func attribution() -> String:
		return "Map data: a credit line long enough to cross the middle of the view, as the Earth's is"


class StubHud extends Node:
	var horizon_parts := {"line": true, "dots": true, "rings": true}
	var readouts_shown := true
	var show_fps := false


class StubNotice extends Node:
	func now() -> Array:
		return ["No radio connected", "Connect it, or press the menu button to fly with something else.", ""]


class StubMain extends Node:
	var map: Node
	var notice := StubNotice.new()
	var camera: Node3D
	var hud: Node
	var readout: Label
	var ui: Node
	var render_scale := 1.0
	var text_shown := true
	const LOGO_HIGH := Main.LOGO_HIGH
	func engine_stats() -> String:
		return readout.text
	func googles() -> bool:
		return true
	func google_logo(times: float) -> Texture2D:
		return Main.google_logo(times)


## Whether a frame of the HUD has its picture drawn, and it drawn
func drawn(xr: Node) -> bool:
	var view := xr.screen_canvas.get_viewport() as SubViewport
	view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	xr.drawn_now.clear()
	xr.draw_hud()
	var now := view.render_target_update_mode == SubViewport.UPDATE_ALWAYS
	await RenderingServer.frame_post_draw
	return now


## The picture as it stands
func picture_of(view: SubViewport) -> Image:
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	await RenderingServer.frame_post_draw
	return view.get_texture().get_image()


## Lines like the Engine Stats' in a dive, their numbers going by k
func long_text(k: int) -> String:
	var out := "a_map   (N: next map, F1: hide these lines)\nno controller\n"
	for i in range(60):
		out += "part %d of it %.2f ms, " % [i, 0.37 * ((k * 7 + i * 13) % 101)]
	return out


func _ready() -> void:
	run.call_deferred()


func run() -> void:
	var real = get_parent()
	for i in range(60):
		await get_tree().process_frame
	var main := StubMain.new()
	main.map = StubMap.new()
	main.camera = real.camera
	main.hud = StubHud.new()
	main.readout = Label.new()
	main.readout.text = "torus_strapwork\nA text at the top left, two lines of it"
	main.ui = real.ui
	var xr = load("res://xr.gd").new()
	add_child(xr)
	xr.set_process(false)
	xr.main = main
	xr.origin = XROrigin3D.new()
	add_child(xr.origin)
	xr.head = XRCamera3D.new()
	xr.origin.add_child(xr.head)
	xr.horizon_layer = OpenXRCompositionLayerEquirect.new()
	xr.screen_layer = OpenXRCompositionLayerEquirect.new()
	xr.horizon_layer.layer_viewport = xr.viewport(Vector2i(8, 8))
	xr.horizon_drawn = main.hud.horizon_parts.duplicate()
	xr.velocity_layer = OpenXRCompositionLayerQuad.new()
	# (the marks' own layers: the crosshairs', orbit's pivot's, the horizon's two dots')
	for layer in ["cross_layer", "pivot_layer", "home_layer"]:
		var made := OpenXRCompositionLayerQuad.new()
		made.layer_viewport = xr.viewport(Vector2i(8, 8))
		xr.set(layer, made)
	for k in range(2):
		var dot := OpenXRCompositionLayerQuad.new()
		dot.layer_viewport = xr.viewport(Vector2i(8, 8))
		xr.dot_layers.append(dot)
	xr.sticks = [0.3, -0.5, 0.8, -0.2]
	for argument in OS.get_cmdline_user_args():
		if argument.begins_with("--sticks="):
			xr.sticks = Array(argument.trim_prefix("--sticks=").split(",")).map(func(x): return float(x))
	# (the run's own folder, godot_test.sh's --out=, where OUT isn't set: from the regression suite, with neither, the
	# picture was saved into the project's folder, 16 December 2026)
	var out := OS.get_environment("OUT")
	for argument in OS.get_cmdline_user_args():
		if out == "" and argument.begins_with("--out="):
			out = argument.trim_prefix("--out=")
	if out == "":
		out = OS.get_user_data_dir()
	xr.screen_canvas = xr.Screen.new()
	var size := Vector2i(xr.screen_canvas.size)
	var whole := Image.create(size.x, size.y, false, Image.FORMAT_RGBA8)
	whole.fill(Color.BLACK)
	var view: SubViewport = xr.viewport(size)
	view.add_child(xr.screen_canvas)
	# A second frame of the same: nothing is drawn again. A stick moved: drawn at once. The text alone changed: not
	# till TEXT_EVERY has passed.
	var first := int(await drawn(xr))
	var same := int(await drawn(xr))
	xr.sticks[0] += 0.1
	var moved := int(await drawn(xr))
	# (the text told as just now asked for: a slow frame alone takes longer than TEXT_EVERY, and it's then rightly drawn)
	xr.screen_canvas.text_at = Time.get_ticks_msec() / 1000.0
	main.map.told = "Altitude: 12.4 m"
	var soon := int(await drawn(xr))
	await get_tree().create_timer(2.0 * xr.Screen.TEXT_EVERY).timeout
	var later := int(await drawn(xr))
	print("HUD PICTURE drawn: first %d, the same again %d, a stick moved %d, the text changed %d at once and %d after a wait: %s" % [
		first, same, moved, soon, later, "PASS" if [first, same, moved, soon, later] == [1, 0, 1, 0, 1] else "FAIL"])
	xr.sticks[0] -= 0.1
	main.map.told = "Altitude: 12.3 m"
	while not xr.screen_canvas.due():
		await get_tree().process_frame
	xr.draw_hud()
	var picture: Image = await picture_of(view)
	picture.convert(Image.FORMAT_RGBA8)
	whole.blend_rect(picture, Rect2i(Vector2i.ZERO, size), Vector2i.ZERO)
	whole.save_png(out.path_join("screen_whole.png"))
	# A long text, whole at once, and after another one in pieces (the last ones told as quick to lay out, so a frame's
	# piece is a word or a line), the picture drawn part of the way through as for a stick moved
	var screen: Control = xr.screen_canvas
	var pictures := []
	var frames := []
	var partway: Image
	for k in [1, 2, 1]:
		main.readout.text = long_text(k)
		# (a timer's wait can be over early, the slow frame before it counted too: the second text was never laid out then,
		# and the test failed on GitHub's Mac, 25 December 2026)
		while not screen.due():
			await get_tree().process_frame
		screen.takes = INF if pictures.size() < 2 else 1.0
		xr.draw_hud()
		frames.append(1)
		while screen.laying and frames[-1] < 1000:
			if frames[-1] == 100:
				partway = await picture_of(view)
			xr.draw_hud()
			frames[-1] += 1
		pictures.append(await picture_of(view))
	pictures[2].save_png(out.path_join("screen_long.png"))
	var good := {"laid out in one frame, then in many": frames[0] == 1 and frames[2] > 100,
		"the same whole and in pieces": pictures[0].get_data() == pictures[2].get_data(),
		"part of the way the last text's": partway != null and partway.get_data() == pictures[1].get_data(),
		"another text's another": pictures[1].get_data() != pictures[2].get_data()}
	print("HUD PICTURE a long text in %s frames, its pictures %s: %s" % [frames, good, "FAIL" if false in good.values() else "PASS"])
	# Its numbers changing every frame: on the picture ten times a second at the most, and no fewer than half that (or
	# than half the frames, where they're slow)
	screen.takes = 3000.0
	# (the map not drawn, for as many frames as can be; no more than the headset's)
	get_tree().root.disable_3d = true
	Engine.max_fps = 72
	var from := Time.get_ticks_msec()
	var count := 0
	var taken := 0
	while Time.get_ticks_msec() - from < 2000:
		count += 1
		main.readout.text = long_text(count)
		taken += int(await drawn(xr))
	var seconds := (Time.get_ticks_msec() - from) / 1000.0
	print("HUD PICTURE a long text changing: %d frames in %.1f s, %d of them with its picture drawn: %s" % [count, seconds, taken,
		"PASS" if taken <= seconds / xr.Screen.TEXT_EVERY + 1.0 and taken >= 0.5 * minf(count, seconds / xr.Screen.TEXT_EVERY) else "FAIL"])
	print("HUD PICTURE DONE")
	get_tree().quit()
