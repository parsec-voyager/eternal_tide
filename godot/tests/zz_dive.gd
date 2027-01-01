extends Node
# scratch: a straight dive, a picture a frame: --way=x,y,z (map axes, toward the target) --far=(units) --by=(a frame) --first= --last= --out=folder
var arg := {}
func _ready() -> void:
	for a in OS.get_cmdline_user_args():
		if a.contains("="): arg[a.get_slice("=", 0).trim_prefix("--")] = a.substr(a.find("=") + 1)
	run.call_deferred()
func run() -> void:
	var main := get_parent()
	var map = main.map
	map.set_frozen(true)
	for i in 4: await get_tree().process_frame
	while not map.settled(): await get_tree().process_frame
	main.show_text(false)
	main.ui.visible = false
	if main.hud != null: main.hud.visible = false
	var start: String = map.flight_state()
	var way: PackedFloat64Array = []
	for x in arg["way"].split(","): way.append(float(x))
	var far := float(arg["far"]) * 0.001 / (float(JSON.parse_string(start)["world"]["unit"]) * pow(2.0, float(JSON.parse_string(start)["world"]["exponent"])))
	var by := float(arg["by"])
	DirAccess.make_dir_recursive_absolute(arg["out"])
	for k in range(int(arg["first"]), int(arg["last"])):
		var left := pow(by, k)
		var state: Dictionary = JSON.parse_string(start)
		var drone: Dictionary = state["drone"]
		for i in 3: drone["position"][i] = String.num_scientific(way[i] * far * (1.0 - left))
		drone["scale"] = String.num_scientific(float(drone["scale"]) * left)
		for i in 2: drone["clip"][i] = String.num_scientific(float(drone["clip"][i]) * left)
		state["v"] = int(state["v"])
		for number in ["bits", "exponent"]: state["world"][number] = int(state["world"][number])
		if state["world"].get("piece") is Dictionary: state["world"]["piece"]["up"] = int(state["world"]["piece"]["up"])
		var problem: String = map.follow(JSON.stringify(state))
		if problem != "":
			print("ERROR ", problem)
			break
		map.pick_again()
		await get_tree().process_frame
		while not map.settled(): await get_tree().process_frame
		for i in 2: await RenderingServer.frame_post_draw
		main.get_viewport().get_texture().get_image().save_jpg("%s/%04d.jpg" % [arg["out"], k], 0.95)
		var d: Dictionary = map.drawn()
		print("FRAME %d %d triangles %d solids %s" % [k, d["triangles"], d["solids"], map.stats()])
	get_tree().quit()
