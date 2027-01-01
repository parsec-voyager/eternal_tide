extends Node
## What a dive's first second costs the headset, and what of (main.gd --test=user://tests/xr_first_why.gd --map=<a map>
## --no-link --profile=<a test's own>): each of --maps=<file without .json>,... (or the map started with) opened and dived
## into as soon as it's shown at --rate=<heights a second, 16>, --span=<s, 1.6>, once for each of --cases=<case>,..., the
## whole list --rounds=<n> times, every other round backwards. Lines: "XR WHY <map> | <case> | <round>": frames, long ones
## (over 20.8 ms), the longest, the GPU's ms in each tenth, the middle one of --from= to --to= (0.2 to 0.8 s), the view's
## size. Then, unless it's the only round, the cases' middles by map. Then XR WHY DONE. Nothing of the settings is kept.
const Args := preload("res://args.gd")
const LONG := 20.8
var main: Node
var rate := 0.0
var counted := false
var frames := []
var openxr
var level := 0


func opt(what: String, otherwise: String) -> String:
	for argument in Args.user():
		if argument.begins_with("--%s=" % what):
			return argument.trim_prefix("--%s=" % what)
	return otherwise


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	process_priority = -5
	run.call_deferred()


func _process(_delta: float) -> void:
	if main.map == null:
		return
	if rate > 0.0:
		main.camera.drone = false
		main.camera.autopilot = 200.0
		main.camera.dive = rate
	if counted and main.frame_took > 0.0:
		frames.append([main.frame_took, RenderingServer.viewport_get_measured_render_time_gpu(get_viewport().get_viewport_rid()),
			main.frame_scripts, main.frame_draw, main.frame_wait, RenderingServer.viewport_get_render_info(get_viewport().get_viewport_rid(),
			RenderingServer.VIEWPORT_RENDER_INFO_TYPE_VISIBLE, RenderingServer.VIEWPORT_RENDER_INFO_PRIMITIVES_IN_FRAME)])


func shown() -> void:
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame


## The map's drawn nodes: the floor's (a material with a floor_color) or the frames', shown or not
func part(node: Node, floor_part: bool, on: bool) -> void:
	for child in node.get_children():
		if child is GeometryInstance3D:
			var coat = child.material_override
			if (coat is ShaderMaterial and coat.get_shader_parameter("floor_color") != null) == floor_part:
				child.layers = 1 if on else 0
		part(child, floor_part, on)


func shade(more: String) -> void:
	var done := {}
	var stack: Array = [main.map]
	while not stack.is_empty():
		var node: Node = stack.pop_back()
		stack.append_array(node.get_children())
		if node is GeometryInstance3D and node.material_override is ShaderMaterial:
			var shader: Shader = node.material_override.shader
			if shader != null and not done.has(shader) and not shader.code.contains(more):
				done[shader] = shader.code
				shader.code = shader.code.replace("render_mode ", "render_mode " + more + ", ")
	undo = func(): for shader: Shader in done: shader.code = done[shader]


var undo := func(): pass
## The case's part hidden each frame (new nodes come as levels do)
var hides := ""


func change(case: String) -> void:
	hides = ""
	match case:
		"as-flown": pass
		"no-frames", "no-floor": hides = case
		"scale-0.7":
			get_viewport().scaling_3d_scale = 0.7
			undo = func(): get_viewport().scaling_3d_scale = 1.0
		"unshaded": shade("unshaded")
		"no-msaa":
			var was := get_viewport().msaa_3d
			get_viewport().msaa_3d = Viewport.MSAA_DISABLED
			undo = func(): get_viewport().msaa_3d = was
		"foveation-high":
			if openxr != null:
				openxr.foveation_level = 3
				undo = func(): openxr.foveation_level = level
		"no-map":
			main.map.visible = false
			undo = func(): pass
		_: print("XR WHY no such case: %s" % case)


func middle(of: Array) -> float:
	if of.is_empty():
		return -1.0
	of.sort()
	return of[of.size() / 2]


func run() -> void:
	await shown()
	openxr = XRServer.find_interface("OpenXR")
	if openxr != null and openxr.is_initialized():
		level = openxr.foveation_level
	else:
		openxr = null
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)
	get_tree().process_frame.connect(func(): if hides != "" and main.map != null: part(main.map, hides == "no-floor", false))
	var speed := float(opt("rate", "16"))
	var span := float(opt("span", "1.6"))
	var from := float(opt("from", "0.2"))
	var to := float(opt("to", "0.8"))
	var rest := float(opt("rest", "0"))
	var cases := Array(opt("cases", "as-flown").split(","))
	var rounds := int(opt("rounds", "1"))
	var maps := [main.map_path]
	if opt("maps", "") != "":
		maps = Array(opt("maps", "").split(",")).map(func(m): return "res://maps/%s.json" % m)
	var sums := {}
	var first := true
	for path in maps:
		var name: String = path.get_file().trim_suffix(".json")
		for k in rounds:
			var order := cases.duplicate()
			if k % 2 == 1:
				order.reverse()
			for case in order:
				if not first or main.map_path != path:
					main.load_map(path)
					await get_tree().process_frame
					await shown()
				first = false
				change(case)
				if rest > 0.0:
					await get_tree().create_timer(rest).timeout
				frames = []
				counted = true
				rate = speed
				await get_tree().create_timer(span).timeout
				counted = false
				rate = 0.0
				main.camera.autopilot = 0.0
				var at := 0.0
				var tenths := []
				var inside := []
				var late := []
				var most := 0
				for f in frames:
					at += f[0] / 1000.0
					while tenths.size() <= int(at * 10.0):
						tenths.append([])
					tenths[-1].append(f[1])
					most = maxi(most, f[5])
					if at >= from and at <= to:
						inside.append(f[1])
					if f[0] > LONG:
						late.append("%.2f:%.0f" % [at, f[0]])
				var found := middle(inside)
				sums.get_or_add(name, {}).get_or_add(case, []).append([found, late.size(), frames.map(func(f): return f[0]).max() if frames else 0.0])
				print("XR WHY %s | %s | %d: %d frames, %d long, longest %.1f ms, GPU %.1f ms in the middle of %.1f to %.1f s, by tenths %s, most triangles %d, view %s x%.2f, long at %s" % [
					name, case, k + 1, frames.size(), late.size(), frames.map(func(f): return f[0]).max() if frames else 0.0, found, from, to,
					" ".join(tenths.map(func(t): return "%.0f" % middle(t))), most, get_viewport().get_visible_rect().size if openxr == null else openxr.get_render_target_size(),
					get_viewport().scaling_3d_scale, " ".join(late.slice(0, 30))])
				hides = ""
				undo.call()
				undo = func(): pass
	for name in sums:
		for case in sums[name]:
			var all: Array = sums[name][case]
			print("XR WHY SUM %s | %s: GPU %.1f ms, %.1f long a dive, longest %.1f, of %d" % [name, case, middle(all.map(func(x): return x[0])),
				all.map(func(x): return x[1]).reduce(func(a, b): return a + b) / float(all.size()), all.map(func(x): return x[2]).max(), all.size()])
	print("XR WHY DONE")
	if Args.user().has("--quit-after"):
		get_tree().quit()
