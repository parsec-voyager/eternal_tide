extends Node
## What a copies map's cells cost a frame with one shader or another (tools/cells_try.sh; a trial's, not the game's):
## each of --ab=<name>[@<pixels>],... drawn --turns=<n> times from where the map starts, in a view of --view=<w>x<h>
const Args := preload("res://args.gd")
var main

func _ready() -> void:
	main = get_parent()
	run.call_deferred()

func arg(name: String, otherwise: String) -> String:
	for text in Args.user():
		if text.begins_with("--%s=" % name):
			return text.trim_prefix("--%s=" % name)
	return otherwise

func find(node: Node, out: Array) -> void:
	if node is MultiMeshInstance3D and str(node.name).begins_with("cells"):
		out.append(node)
	for child in node.get_children(true):
		find(child, out)

func wait(seconds: float) -> void:
	var until := Time.get_ticks_msec() + seconds * 1000.0
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame

func measured(seconds: float) -> Array:
	var times := PackedFloat64Array()
	var last := Time.get_ticks_usec()
	var until := last + seconds * 1e6
	while last < until:
		await get_tree().process_frame
		var now := Time.get_ticks_usec()
		times.append((now - last) / 1000.0)
		last = now
	var sum := 0.0
	for time in times:
		sum += time
	times.sort()
	return [sum / times.size(), times[times.size() / 2], times[times.size() / 10], times[-1]]

func run() -> void:
	var here := arg("here", "/tmp/ab")
	var size := arg("view", "").split("x")
	if size.size() == 2:
		get_window().borderless = true
		get_window().size = Vector2i(int(size[0]), int(size[1]))
	print("TRY on %s, %s, view %s, window %s" % [OS.get_model_name(), RenderingServer.get_video_adapter_name(), get_viewport().get_visible_rect().size, get_window().size])
	for second in 8:
		var told: Array = await measured(1.0)
		print("TRY as loaded, second %d: mean %.2f, middle %.2f, longest %.1f" % [second + 1, told[0], told[1], told[3]])
	main.map.set_frozen(true)
	await wait(1.0)
	print("TRY %s, view %s, window %s" % [main.map.stats(), get_viewport().get_texture().get_size(), get_window().size])
	var nodes := []
	find(get_tree().root, nodes)
	var shape := arg("shape", "cube")
	var made := {}
	for turn in int(arg("turns", "2")):
		for wanted in arg("ab", "old").split(","):
			var name: String = wanted.get_slice("@", 0)
			var pixels := float(wanted.get_slice("@", 1)) if "@" in wanted else 6.0
			for node in nodes:
				node.visible = name != "none"
			if name != "none":
				if not made.has(name):
					made[name] = Shader.new()
					made[name].code = FileAccess.get_file_as_string("%s/%s_%s.gdshader" % [here, shape, name])
				for node in nodes:
					var material: ShaderMaterial = node.material_override if node.material_override else node.multimesh.mesh.surface_get_material(0)
					material.shader = made[name]
					material.set_shader_parameter("whole_pixels", pixels)
			await wait(1.5)
			var told: Array = await measured(float(arg("seconds", "2.5")))
			print("TRY %s %-10s mean %.2f, middle %.2f, tenth %.2f, longest %.1f" % [shape, wanted, told[0], told[1], told[2], told[3]])
	print("TRY DONE")
	get_tree().quit()
