extends Node
## The screen's HUD alone at set frames of a flight, to compare before and after a change of how it's drawn (by hand:
## main.gd --map=<a map> --test=res://tests/hud_pictures.gd --out=<folder> --profile=<a test's own> [--fly] [--sticks],
## under Godot's own --fixed-fps 60 so two runs fly alike, and with --set=drone_hud.crosshairs=true and the like for
## the parts a map has off (--set=control_settings.horizon=true: the horizon). Nothing of the map is drawn and the frame
## rate is off the readouts: hud_<frame>.png each, the same to the byte from run to run. --fly: the drone flown by sticks
## that swing (the velocity marker, its X flying backward, the horizon turning); --sticks: the gimbals' dots swung with
## no flight (with --autopilot=<s>).
## Two folders' pictures side by side: `cmp`, or tools/png_diff.py for how far apart.

const Args := preload("res://args.gd")
const SHOTS := [20, 45, 70, 100, 130, 160, 190, 215]

var out := ""
var frame := 0
var main: Node


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--out="):
			out = argument.trim_prefix("--out=")
	main.camera.cull_mask = 0
	main.hud.show_fps = false


func _process(_delta: float) -> void:
	frame += 1
	main.readout.visible = false
	if Args.user().has("--fly"):
		main.camera.drone = true
		main.camera.sticks = [0.6 + 0.4 * sin(frame * 0.05), 0.5 * sin(frame * 0.03), 0.9 * sin(frame * 0.021), 0.3 * cos(frame * 0.04)]
	if Args.user().has("--sticks"):
		main.camera.shown_sticks = [0.8 * sin(frame * 0.11), 0.9 * cos(frame * 0.07), sin(frame * 0.05), -0.6 * cos(frame * 0.13)]
	if frame in SHOTS:
		await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_png(out.path_join("hud_%03d.png" % frame))
	if frame == SHOTS[-1] + 5:
		print("HUD PICTURES DONE")
		get_tree().quit()
