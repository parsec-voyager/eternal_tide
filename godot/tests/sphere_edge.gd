extends Node
## A Sierpinski globe deep down on the edge of an old cut-out (main.gd --map=<a cube's Sierpinski globe>
## --test=res://tests/sphere_edge.gd --profile=<a test's own> [--shots=<folder>: its pictures], in a window): the same
## camera over the same place, 2^40 map units being a face of the cube, the place the floor is worked out from 2 units to
## the one side of the edge and then to the other. The picture may not go by that, but for a few lines' edges. A pixel a
## hair under the edge was taken for one of the cell past it, which has one cut-out less over it: all over that side of
## the edge bright was dim and dim bright, and it changed at once as the drone crossed the edge (27 December 2026).
## Prints SPHERE EDGE PASS or FAIL.

const Args := preload("res://args.gd")
## The place (ErSphere's: the depth, then where on the cube) and the camera from it (map units), the edge at 2^38 + 2^36
const SIDES := {
	"over": ["40 5000000002 9e3779b97f 10000000000", [-0.5056006110366417, 1.974216200898618, 3.753917472596152]],
	"under": ["40 4ffffffffe 9e3779b97f 10000000000", [2.4032613489414913, 1.7396949570942835, 3.072922765345771]],
}
## Frames till the picture's taken
const WAIT := 20
## A pixel more than LEVELS off (8 bits, any channel) is different, and MOST of the picture may be
const LEVELS := 8
const MOST := 0.005
const COLORS := 100

var main: Node
var folder := ""


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--shots="):
			folder = argument.trim_prefix("--shots=")
	run.call_deferred()


func run() -> void:
	while main.map == null:
		await get_tree().process_frame
	var data: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(main.map_path))
	# (the floor alone, no 3D frames in the way of it)
	data.erase("frames")
	var pictures: Array[Image] = []
	for side: String in SIDES:
		data.merge({"world": SIDES[side][0], "camera": SIDES[side][1], "auto_resolution": false, "resolution": 1.0}, true)
		data["rig"]["camera_rotation"] = [1.0, 0.0, 0.0, 0.0]
		var path := "user://sphere_edge_%s.sphere.json" % side
		FileAccess.open(path, FileAccess.WRITE).store_string(JSON.stringify(data, "", false, true))
		main.load_map(path)
		main.show_text(false)
		main.hud.visible = false
		main.map.set_frozen(true)
		for i in WAIT:
			await RenderingServer.frame_post_draw
		pictures.append(get_viewport().get_texture().get_image())
		if folder != "":
			pictures[-1].save_png(folder.path_join("sphere_edge_%s.png" % side))
	var different := 0
	var colors := {}
	for y in pictures[0].get_height():
		for x in pictures[0].get_width():
			var a := pictures[0].get_pixel(x, y)
			var b := pictures[1].get_pixel(x, y)
			colors[a.to_rgba32()] = true
			different += int(255.0 * maxf(absf(a.r - b.r), maxf(absf(a.g - b.g), absf(a.b - b.b))) > LEVELS)
	var share := float(different) / (pictures[0].get_width() * pictures[0].get_height())
	var passed := share <= MOST and colors.size() >= COLORS
	print("SPHERE EDGE %s: %.2f%% of the pixels another color from the other side, %d colors" % ["PASS" if passed else "FAIL", 100.0 * share, colors.size()])
	get_tree().quit(0 if passed else 1)
