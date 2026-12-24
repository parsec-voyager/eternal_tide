extends Node
## What the glow round the Earth wrapped onto a shape costs the headset's GPU (main.gd --map=user://<name>.earth.json
## --test=res://tests/xr_shape_sky.gd via user://launch_args; tools/quest_shape.sh does it all): the drone put at VIEWS in
## turn, each settled, then held HOLD s with the sky as it is, with another in its place (--other-sky=<shader file>, the
## way it was, to compare) and with none. Each is an "XR GPU <view>, <sky>" line, so tools/gpu_segments.py tells the
## GPU's time of each from the Quest's own log. A picture of each view ("XR SHOT"). On the plain globe (no shape in the
## map) the two views from outside are the Earth's sky from as far off, the ordinary one, to hold the shape's against.
## "XR GLOW PASS" if every view with the sky as it is came within 2 frames a second of the display's rate, or of
## what it is without a sky (then the sky isn't what's slow); else FAIL and which.

const Args := preload("res://args.gd")
const HOLD := 8.0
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


## Frames a second over the hold, its first two seconds left out
func held(name: String) -> float:
	print("XR GPU %s" % name)
	await wait(2.0)
	var frames := Engine.get_frames_drawn()
	var began := Time.get_ticks_usec()
	await wait(HOLD - 2.0)
	return (Engine.get_frames_drawn() - frames) * 1.0e6 / (Time.get_ticks_usec() - began)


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
	await wait(2.0)
	var until := Time.get_ticks_msec() + PATIENCE * 1000.0
	while Time.get_ticks_msec() < until and not map.settled():
		await get_tree().process_frame


func run() -> void:
	var rate := DisplayServer.screen_get_refresh_rate()
	# The headset's clocks held at their sustained top, so the times are the map's, not the runtime's saving
	var openxr = XRServer.find_interface("OpenXR")
	if openxr != null and openxr.is_initialized():
		openxr.set_cpu_level(OpenXRInterface.PERF_SETTINGS_LEVEL_SUSTAINED_HIGH)
		openxr.set_gpu_level(OpenXRInterface.PERF_SETTINGS_LEVEL_SUSTAINED_HIGH)
		rate = openxr.display_refresh_rate
	while main.map == null or main.earth_sky == null:
		await get_tree().process_frame
	main.camera.drone = true
	var sky: MeshInstance3D = main.earth_sky
	var skies := {"sky": sky.material_override.shader}
	for argument in Args.user():
		if argument.begins_with("--other-sky="):
			var other := Shader.new()
			other.code = FileAccess.get_file_as_string(argument.trim_prefix("--other-sky="))
			skies["other sky"] = other
	skies["no sky"] = null
	var slow := []
	for view in VIEWS:
		await place(view)
		print("XR GPU at: %s, settled %s, %s" % [view["name"], main.map.settled(), main.map.stats()])
		var frames := {}
		for name in skies:
			sky.visible = skies[name] != null
			if sky.visible:
				sky.material_override.shader = skies[name]
			frames[name] = await held("%s, %s" % [view["name"], name])
			if name == "sky":
				print("XR SHOT shape_%s" % view["name"])
				await wait(3.0)
		sky.visible = true
		sky.material_override.shader = skies["sky"]
		print("XR GLOW %s: frames a second %s" % [view["name"], frames])
		if frames["sky"] < minf(rate, frames["no sky"]) - 2.0:
			slow.append("%s %.0f, %.0f without" % [view["name"], frames["sky"], frames["no sky"]])
	print("XR GLOW PASS" if slow.is_empty() else "XR GLOW FAIL: slowed by the sky: %s" % "; ".join(slow))
	if openxr == null or not openxr.is_initialized():
		get_tree().quit()
