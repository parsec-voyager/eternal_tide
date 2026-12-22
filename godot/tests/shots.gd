extends Node
## Pictures of the view at times (main.gd --test=res://tests/shots.gd --out=<folder> --shots=<s>,<s>,...): shot_<s>.png
## each, whatever the map and the flight (--autopilot and the rest are the flight's own). --frozen holds the drone where
## the map starts it (a map with set_frozen()) and hides the text: the view its scene was saved with in Blender, for a
## picture beside Blender's of the same file. --only=floor|frames: only the floor's levels and plain surface drawn, or
## only the rest (as tests/xr_loops.gd's), and no text. A time between seconds is in its picture's name (2.5:
## shot_002.5.png).

const Args := preload("res://args.gd")

var out := ""
var shots: Array = []
var flown := 0.0
var only := ""


func _ready() -> void:
	# (after the map's own tick: a level or a chunk made this frame is sorted into its part before it's drawn)
	process_priority = 1000
	for argument in Args.user():
		if argument.begins_with("--out="):
			out = argument.trim_prefix("--out=")
		elif argument.begins_with("--shots="):
			shots = Array(argument.trim_prefix("--shots=").split(",")).map(func(x): return float(x))
		elif argument.begins_with("--only="):
			only = argument.trim_prefix("--only=")
			get_parent().show_text(false)
	if Args.user().has("--frozen"):
		var main := get_parent()
		if main.map.has_method("set_frozen"):
			main.map.set_frozen(true)
		main.show_text(false)


## Each of the map's drawn nodes on layer 1 if it's of the part kept (see only), else on none
func only_layers(node: Node) -> void:
	for child in node.get_children():
		if child is GeometryInstance3D:
			var material = child.material_override
			var floor_part: bool = material is ShaderMaterial and material.get_shader_parameter("floor_color") != null
			child.layers = 1 if floor_part == (only == "floor") else 0
		only_layers(child)


func _process(delta: float) -> void:
	flown += delta
	if only != "":
		only_layers(get_parent().map)
	if not shots.is_empty() and flown >= shots[0] and out != "":
		var at: float = shots.pop_front()
		DirAccess.make_dir_recursive_absolute(out)
		await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_png("%s/shot_%s.png" % [out, named(at)])
		print("SHOT at %.1f s" % at)


## A time in a picture's name: 003 for a whole second, 002.5 for one between
func named(at: float) -> String:
	return "%03d" % int(at) + String.num(at - int(at)).trim_prefix("0").trim_suffix(".0")
