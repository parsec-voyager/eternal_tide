extends Node
## What each part of the Earth wrapped onto a shape costs the headset's GPU (main.gd --map=user://<name>.earth.json
## --test=res://tests/xr_shape_sky.gd via user://launch_args; tools/quest_shape.sh does it all): the drone put at VIEWS in
## turn, each settled, then held HOLD s as it is, and so long again with one thing changed at a time: the ground with no
## air on it, no sky (the glow, and the stars), no ground; on a shape, the tiles its inside hides drawn too; and another
## ground's or sky's shader, the way it was, to compare (--other-ground=<shader file>, --other-sky=). Each is an
## "XR GPU <view>, <what>" line, so tools/gpu_segments.py tells the GPU's time of each from the Quest's own log. A
## picture of each view ("XR SHOT"). On the plain globe (no shape in the map) the two views from outside are the Earth
## from as far off, to hold the shape's against.
## "XR SHAPE PASS" if every view as it is came within 2 frames a second of the display's rate then (the higher of its
## hold's start and end); else FAIL and which, with the most any change gave there.

const Args := preload("res://args.gd")
const HOLD := 8.0
## The ground with no air: its photograph
const BARE := "shader_type spatial;
render_mode unshaded, cull_disabled;
uniform sampler2D tile_color : source_color, filter_linear_mipmap_anisotropic, repeat_disable;
void fragment() {
	ALBEDO = texture(tile_color, UV).rgb;
}
"
## Seconds a view is given to have its tiles
const PATIENCE := 40.0
## name, then from and to (km, the map's axes), or a place as ErEarth.look_from() has it
const VIEWS := [
	{"name": "outside", "from": Vector3(-2000, -13000, 2500), "to": Vector3.ZERO},
	{"name": "by_an_ear", "from": Vector3(6000, -5000, 2500), "to": Vector3(6500, 0, 0)},
	{"name": "high", "place": [42.5858, 13.5, 200000.0, 87.8, -20.0]},
	{"name": "low", "place": [42.5858, 13.5, 14000.0, 87.8, -10.0]},
]

var main


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func wait(seconds: float) -> void:
	var until := Time.get_ticks_msec() + seconds * 1000.0
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame


## The display's rate now (Hz). Never kept from the test's start: the headset can start an app at 90 and go down to 72
## half a second later (24 December: four views at 72 told slow)
func rate() -> float:
	var openxr = XRServer.find_interface("OpenXR")
	if openxr != null and openxr.is_initialized():
		return openxr.display_refresh_rate
	return DisplayServer.screen_get_refresh_rate()


## Frames a second over the hold, its first two seconds left out
func held(name: String) -> float:
	print("XR GPU %s" % name)
	await wait(2.0)
	var frames := Engine.get_frames_drawn()
	var began := Time.get_ticks_usec()
	await wait(HOLD - 2.0)
	return (Engine.get_frames_drawn() - frames) * 1.0e6 / (Time.get_ticks_usec() - began)


func settle() -> void:
	await wait(1.0)
	var until := Time.get_ticks_msec() + PATIENCE * 1000.0
	while Time.get_ticks_msec() < until and not main.map.settled():
		await get_tree().process_frame


## The shader the tiles share (their materials', none standing in for others once a view is settled)
func ground_shader() -> Shader:
	for tile: MeshInstance3D in main.map.find_children("*", "MeshInstance3D", true, false):
		if tile.is_visible_in_tree() and tile.mesh != null:
			for part in tile.mesh.get_surface_count():
				var material := tile.get_active_material(part) as ShaderMaterial
				if material != null and "tile_color" in material.shader.code:
					return material.shader
	return null


func place(view: Dictionary) -> void:
	var map = main.map
	if view.has("place"):
		var p: Array = view["place"]
		map.look_from(p[0], p[1], p[2], p[3], p[4])
	else:
		var from: Vector3 = view["from"]
		var way: Vector3 = (view["to"] - from).normalized()
		map.stand(PackedFloat64Array([from.x * 1000.0, from.y * 1000.0, from.z * 1000.0]),
				PackedFloat64Array([way.x, way.y, way.z]), PackedFloat64Array([0.0, 0.0, 1.0]))
	main.camera.global_transform.basis = map.camera_basis()
	await wait(1.0)
	await settle()


func run() -> void:
	# The headset's clocks held at their sustained top, so the times are the map's, not the runtime's saving
	var openxr = XRServer.find_interface("OpenXR")
	if openxr != null and openxr.is_initialized():
		openxr.set_cpu_level(OpenXRInterface.PERF_SETTINGS_LEVEL_SUSTAINED_HIGH)
		openxr.set_gpu_level(OpenXRInterface.PERF_SETTINGS_LEVEL_SUSTAINED_HIGH)
	print("XR SHAPE at the start: the display at %.0f Hz" % rate())
	while main.map == null or main.earth_sky == null:
		await get_tree().process_frame
	main.camera.drone = true
	var sky: MeshInstance3D = main.earth_sky
	var others := {}
	for argument in Args.user():
		for kind in ["ground", "sky"]:
			if argument.begins_with("--other-%s=" % kind):
				others[kind] = FileAccess.get_file_as_string(argument.get_slice("=", 1))
	var parts := ["as it is", "no air on the ground", "no sky", "no ground"]
	if main.map.sky().has("shape"):
		parts += ["hidden tiles too"] + others.keys().map(func(kind): return "other " + kind)
	var slow := []
	for view in VIEWS:
		await place(view)
		var frames := {}
		var wanted := 0.0
		for part in parts:
			var ground := ground_shader()
			var was := {"ground": ground.code if ground != null else "", "sky": sky.material_override.shader.code}
			match part:
				"no air on the ground" when ground != null:
					ground.code = BARE
				"other ground" when ground != null:
					ground.code = others["ground"]
				"other sky":
					sky.material_override.shader.code = others["sky"]
				"hidden tiles too":
					main.map.draw_hidden(true)
					await settle()
			sky.visible = part != "no sky"
			main.map.visible = part != "no ground"
			print("XR GPU at: %s, %s, settled %s, %s" % [view["name"], part, main.map.settled(), main.map.stats()])
			var before := rate()
			frames[part] = await held("%s, %s" % [view["name"], part])
			if part == "as it is":
				wanted = maxf(before, rate())
				print("XR SHOT shape_%s" % view["name"])
				await wait(3.0)
			sky.visible = true
			main.map.visible = true
			if ground != null and ground.code != was["ground"]:
				ground.code = was["ground"]
			if sky.material_override.shader.code != was["sky"]:
				sky.material_override.shader.code = was["sky"]
			if part == "hidden tiles too":
				main.map.draw_hidden(false)
				await settle()
		print("XR SHAPE %s: frames a second %s, the display at %.0f Hz" % [view["name"], frames, wanted])
		if frames["as it is"] < wanted - 2.0:
			slow.append("%s %.0f of %.0f, at most %.0f with a part changed" % [view["name"], frames["as it is"], wanted,
					frames.values().max()])
	print("XR SHAPE PASS" if slow.is_empty() else "XR SHAPE FAIL: slow: %s" % "; ".join(slow))
	if openxr == null or not openxr.is_initialized():
		get_tree().quit()
