extends Node
## A straight dive into a solid fractal, drawn a frame at a time (main.gd --map=<a .march.json>
## --test=res://tests/march_dive.gd --drone --resolution=1 --out=<folder>): from where the map starts the drone to a point
## of its view (--at=<across>,<down>, shares of it; the middle), 10^--decades times nearer (4) in --frames equal shares
## (96), its size in step: what comes nearer only grows, and nothing but that may change. Each frame is kept as
## <folder>/0000.png on; `ffmpeg -i <folder>/%04d.png` makes them a clip.

const Args := preload("res://args.gd")
## Frames waited for a change to be drawn
const SETTLE := 2
## How fine the point dived to is told, a share of how far it is
const FINE := 1.0e-12

var out := ""
var at := Vector2(0.5, 0.5)
var decades := 4.0
var frames := 96


func _ready() -> void:
	for argument in Args.user():
		if argument.begins_with("--out="):
			out = argument.trim_prefix("--out=")
		elif argument.begins_with("--at="):
			var two := argument.trim_prefix("--at=").split_floats(",")
			at = Vector2(two[0], two[1])
		elif argument.begins_with("--decades="):
			decades = float(argument.trim_prefix("--decades="))
		elif argument.begins_with("--frames="):
			frames = int(argument.trim_prefix("--frames="))
	dive.call_deferred()


func dive() -> void:
	var main := get_parent()
	var map: Node = main.map
	map.set_frozen(true)
	main.show_text(false)
	main.ui.visible = false
	if main.hud != null:
		main.hud.visible = false
	main.ui.change("app", "cavity", "--cavity" in Args.user())
	DirAccess.make_dir_recursive_absolute(out)
	for i in SETTLE:
		await RenderingServer.frame_post_draw
	var start: String = map.flight_state()
	var way := get_viewport().get_camera_3d().project_ray_normal(at * get_viewport().get_visible_rect().size)
	var far: float = map.meets(Vector3.ZERO, [way], [FINE])[0]
	if not far > 0.0:
		print("FAIL: nothing to dive to there")
		get_tree().quit(1)
		return
	for i in frames + 1:
		var problem := go(map, start, way * far, pow(10.0, -decades * i / frames))
		if problem != "":
			print("FAIL: %s" % problem)
			get_tree().quit(1)
			return
		for k in SETTLE:
			await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_png("%s/%04d.png" % [out, i])
	print("PASS")
	get_tree().quit()


## The drone put where it's left times as far from the drawn point target as its flight state start has it, and made as
## much smaller (march_still.gd's go()): what's wrong with that, "" for nothing
func go(map: Node, start: String, target: Vector3, left: float) -> String:
	var state: Dictionary = JSON.parse_string(start)
	var drone: Dictionary = state["drone"]
	for k in 3:
		var by: float = [target.x, -target.z, target.y][k] * float(drone["scale"]) * (1.0 - left)
		drone["position"][k] = String.num_scientific(float(drone["position"][k]) + by)
	drone["scale"] = String.num_scientific(float(drone["scale"]) * left)
	for k in 2:
		drone["clip"][k] = String.num_scientific(float(drone["clip"][k]) * left)
	state["v"] = int(state["v"])
	for number in ["bits", "exponent"]:
		state["world"][number] = int(state["world"][number])
	return map.follow(JSON.stringify(state))
