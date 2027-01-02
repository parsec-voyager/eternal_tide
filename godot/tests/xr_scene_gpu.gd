extends Node
## What the graphics chip's time goes to in a big scene map: each of --maps=<name>:<s>:<s>, held still that long into the
## test's dive (0: where it opens), with one thing changed at a time, SETTLE s and then MEASURED s each. A line a segment:
## XR SCENE GPU <the time> <map> | <where> | <what>: the GPU's ms a frame (Godot's own reading), frames a second, what was
## sent to be drawn, what was left out; the view's size is in the headset's own VrApi lines (SF=), by the time. And a line
## each half second of the dives. In the headset or without one. Some 4 s a segment; --segments=<what>,<what>: those alone.
## "every group": what no eye can see of the big meshes sent too (scene/groups.rs). "turning": round and round, as quick as
## a drone's flip, where what comes into the view has to be written in time.
const Args := preload("res://args.gd")
const SETTLE := 2.0
const MEASURED := 2.0
## A flip: 9 degrees a frame at 72
const FLIP := 11.3
const BETWEEN := "res://maps/plane_penrose_frames.json"
var main: Node
var turned := {}
var ringed := {}
var turns := 0.0


func _process(delta: float) -> void:
	if turns != 0.0:
		main.camera.rotate_object_local(Vector3.RIGHT, turns * delta)


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	run.call_deferred()


func opt(what: String, otherwise: String) -> String:
	for argument in Args.user():
		if argument.begins_with("--%s=" % what):
			return argument.trim_prefix("--%s=" % what)
	return otherwise


func shown() -> void:
	while main.map == null or main.load_hold >= 0.0 or main.since_load <= 0.3:
		await get_tree().process_frame


func view() -> RID:
	return get_viewport().get_viewport_rid()


func info(what: int) -> int:
	return RenderingServer.viewport_get_render_info(view(), RenderingServer.VIEWPORT_RENDER_INFO_TYPE_VISIBLE, what)


func say(name: String, seconds: float) -> void:
	var gpu := 0.0
	var cpu := 0.0
	var frames := 0
	var worst := 0.0
	var began := Time.get_ticks_usec()
	var last := began
	while last - began < seconds * 1e6:
		await get_tree().process_frame
		var now := Time.get_ticks_usec()
		worst = maxf(worst, (now - last) / 1e3)
		last = now
		gpu += RenderingServer.viewport_get_measured_render_time_gpu(view())
		cpu += RenderingServer.viewport_get_measured_render_time_cpu(view())
		frames += 1
	var turn := Vector3.ZERO
	if main.xr != null:
		turn = (main.camera.global_basis.orthonormalized().inverse() * main.xr.head.global_basis.orthonormalized()).get_euler() * 180.0 / PI
	print("XR SCENE GPU %s %s: gpu %.2f ms, cpu %.2f, %.1f fps, longest %.0f, triangles %d, draws %d, seen %s, head turned %.0f %.0f %.0f, %s" % [
		Time.get_time_string_from_system(), name, gpu / frames, cpu / frames, frames * 1e6 / (last - began), worst, info(RenderingServer.VIEWPORT_RENDER_INFO_PRIMITIVES_IN_FRAME),
		info(RenderingServer.VIEWPORT_RENDER_INFO_DRAW_CALLS_IN_FRAME), main.map.seen_stats() if main.map.has_method("seen_stats") else null,
		turn.x, turn.y, turn.z, str(main.map.trace()).left(100)])


## Every material the scene's objects are drawn with, by its mesh; and the outlines'
func coats() -> Array:
	var all := []
	for node: MeshInstance3D in main.map.find_children("*", "MeshInstance3D", true, false):
		if node.mesh == null:
			continue
		var coat: Material = node.material_override if node.material_override != null else node.get_surface_override_material(0)
		if coat is ShaderMaterial:
			all.append([node, coat])
	return all


func outlines() -> Material:
	for pair in coats():
		if pair[1].next_pass != null:
			return pair[1].next_pass
		if pair[0].mesh.get_surface_count() > 1 and pair[0].get_surface_override_material(1) != null:
			return pair[0].get_surface_override_material(1)
	return null


## The nearest objects first, or as they were
func near_first(on: bool) -> void:
	if not on:
		for coat: Material in turned:
			coat.render_priority = turned[coat]
		turned.clear()
		return
	var at: Vector3 = main.camera.global_position
	var far := {}
	for pair in coats():
		var box: AABB = pair[0].global_transform * pair[0].get_aabb()
		var off := maxf((box.position - at).abs().length(), (box.end - at).abs().length()) + (at.clamp(box.position, box.end) - at).length()
		far[pair[1]] = minf(far.get(pair[1], INF), off)
	var order := far.keys()
	order.sort_custom(func(a: Material, b: Material) -> bool: return far[a] < far[b])
	for k in order.size():
		turned[order[k]] = order[k].render_priority
		order[k].render_priority = clampi(-127 + k * 254 / maxi(order.size(), 1), -127, 126)


## The smallest objects first, their outlines too, all of those before the objects as they are now; or as they were
func smallest_first(on: bool) -> void:
	if not on:
		for coat: Material in turned:
			coat.render_priority = turned[coat][0]
			coat.next_pass = turned[coat][1]
		for node: MeshInstance3D in ringed:
			node.set_surface_override_material(1, ringed[node])
		turned.clear()
		ringed.clear()
		return
	var size := {}
	for pair in coats():
		size[pair[1]] = maxf(size.get(pair[1], 0.0), (pair[0].global_transform * pair[0].get_aabb()).size.length())
	var order := size.keys()
	order.sort_custom(func(a: Material, b: Material) -> bool: return size[a] < size[b])
	var rings := {}
	for k in order.size():
		var coat: Material = order[k]
		turned[coat] = [coat.render_priority, coat.next_pass]
		coat.render_priority = clampi(k * 126 / maxi(order.size(), 1), 0, 126)
		rings[coat] = coat.render_priority - 127
	var made := {}
	var ring := func(line: Material, priority: int) -> Material:
		if not made.has(priority):
			made[priority] = line.duplicate()
			made[priority].render_priority = priority
		return made[priority]
	for coat: Material in turned:
		if coat.next_pass != null:
			coat.next_pass = ring.call(coat.next_pass, rings[coat])
	for pair in coats():
		if pair[0].mesh.get_surface_count() > 1 and pair[0].get_surface_override_material(1) != null:
			ringed[pair[0]] = pair[0].get_surface_override_material(1)
			pair[0].set_surface_override_material(1, ring.call(ringed[pair[0]], rings[pair[1]]))


## What the objects' shaders do a pixel, or a color only
func plain(on: bool) -> void:
	for pair in coats():
		var shader: Shader = pair[1].shader
		if on and not turned.has(shader):
			turned[shader] = shader.code
			var end := shader.code.find("ALBEDO =")
			var line := shader.code.find("\n", end)
			shader.code = shader.code.replace(shader.code.substr(end, line - end), "ALBEDO = object_color.rgb;").replace("vec3 face = normalize(cross(dFdx(VERTEX), dFdy(VERTEX)));", "vec3 face = NORMAL;")
	if not on:
		for shader: Shader in turned:
			shader.code = turned[shader]
		turned.clear()


func segments(where: String) -> void:
	var scene: Node = main.map
	var line := outlines()
	var first: int = line.render_priority if line != null else 0
	var threshold: float = get_viewport().mesh_lod_threshold
	var smooth: int = get_viewport().msaa_3d
	var level: Basis = main.camera.global_transform.basis
	var turn := func(on: bool) -> void:
		turns = FLIP if on else 0.0
		main.camera.global_transform.basis = level
	var all := [
		["as it is", func(): pass, func(): pass],
		["every group", func(): scene.set_seen_groups(false), func(): scene.set_seen_groups(true)],
		["turning", func(): turn.call(true), func(): turn.call(false)],
		["turning with every group", func(): turn.call(true); scene.set_seen_groups(false), func(): turn.call(false); scene.set_seen_groups(true)],
		["outlines last", func(): line.render_priority = 127, func(): line.render_priority = first],
		["nearest first, outlines last", func(): near_first(true); line.render_priority = 127, func(): near_first(false); line.render_priority = first],
		["smallest first, outlines too", func(): smallest_first(true), func(): smallest_first(false)],
		["no outlines", func(): scene.set_own_outlines(false), func(): scene.set_own_outlines(true)],
		["a color only", func(): plain(true), func(): plain(false)],
		["far fewer triangles", func(): get_viewport().mesh_lod_threshold = 16.0, func(): get_viewport().mesh_lod_threshold = threshold],
		["no antialiasing", func(): get_viewport().msaa_3d = Viewport.MSAA_DISABLED, func(): get_viewport().msaa_3d = smooth],
		["whole", func(): main.frames_whole = true, func(): main.frames_whole = false],
		["nothing", func(): scene.visible = false, func(): scene.visible = true],
		["as it is again", func(): pass, func(): pass],
	]
	var wanted := opt("segments", "").split(",", false)
	for segment in all:
		if not wanted.is_empty() and not segment[0] in wanted:
			continue
		segment[1].call()
		await get_tree().create_timer(SETTLE).timeout
		await say("%s | %s | %s" % [main.map_path.get_file().trim_suffix(".scene.json"), where, segment[0]], MEASURED)
		segment[2].call()


func dive(seconds: float) -> void:
	main.camera.drone = false
	# (a dive goes ahead the way the view looked before, and that was how the map flown before this one left it: one scene was
	# held at two places so, one with twice the triangles of the other, 1 January 2027)
	main.camera.global_transform.basis = Basis.IDENTITY
	main.camera.dive = 2.0
	main.camera.autopilot = 1e9
	var name: String = main.map_path.get_file().trim_suffix(".scene.json")
	for k in roundi(seconds * 2.0):
		await say("%s | dive %.1f s" % [name, 0.5 * k], 0.5)
	main.camera.autopilot = 0.0


func run() -> void:
	await shown()
	RenderingServer.viewport_set_measure_render_time(view(), true)
	for asked in opt("maps", main.map_path.get_file().trim_suffix(".scene.json") + ":5").split(","):
		var parts := asked.split(":")
		var path := "res://maps/%s.scene.json" % parts[0]
		for held in Array(parts.slice(1)).map(func(part: String) -> float: return float(part)):
			main.load_map(BETWEEN if ResourceLoader.exists(BETWEEN) or FileAccess.file_exists(BETWEEN) else "res://maps/torus_cells.json")
			await shown()
			main.load_map(path)
			await shown()
			await get_tree().create_timer(1.0).timeout
			await dive(held)
			await segments("%.1f s into the dive" % held)
	print("XR SCENE GPU PASS")
	print("XR SCENE DONE")
	if main.xr == null:
		get_tree().quit()
