extends Node
# scratch: one picture of the map as it starts, and its state
func _ready() -> void:
	run.call_deferred()
func run() -> void:
	var main := get_parent()
	var out := ""
	for a in OS.get_cmdline_user_args():
		if a.begins_with("--out="): out = a.trim_prefix("--out=")
	var map = main.map
	map.set_frozen(true)
	for i in 4: await get_tree().process_frame
	while not map.settled(): await get_tree().process_frame
	for shown in [main.hud, main.readout, main.ui.panel]:
		if shown != null: shown.visible = false
	for i in 3: await RenderingServer.frame_post_draw
	main.get_viewport().get_texture().get_image().save_png(out.replace(".png", "_0.png"))
	if "--whole" in OS.get_cmdline_user_args():
		main.frames_whole = true
		for i in 3: await RenderingServer.frame_post_draw
	print("STATE ", map.flight_state())
	print("STATS ", map.stats())
	main.get_viewport().get_texture().get_image().save_png(out)
	get_tree().quit()
