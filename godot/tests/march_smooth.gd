extends Node
## The panel's Smooth Edges on a solid fractal (main.gd --map=<a .march.json> --test=res://tests/march_smooth.gd --drone
## --profile=<a test's own>): switched on as the panel does it, rays are marched at the corners of the picture's edges
## (godot/march_corners.gdshaderinc), the view comes nearer to one drawn in all its pixels (were the corners' picture laid
## a pixel aside, it would go further off), and a map loaded then has it from the start; switched off, the passes it needs
## are gone and the view is as it was to the pixel. By itself it's on for the sponge alone. On a list of steps (the
## Mandelbox) it does nothing. Prints MARCH SMOOTH PASS, or FAIL and why.

## Frames waited for a change to be drawn
const WAIT := 6
## The share of the picture's pixels with a ray of their own, the least and the most of a view with edges
const RAYS := [0.002, 0.7]
## The share of the view's pixels the map is drawn in
const SHARE := 0.5

var main: Node
var problems := PackedStringArray()


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func check(right: bool, what: String) -> void:
	print("MARCH SMOOTH %s: %s" % ["ok" if right else "NOT", what])
	if not right:
		problems.append(what)


func drawn() -> Image:
	for k in WAIT:
		await RenderingServer.frame_post_draw
	var image := get_viewport().get_texture().get_image()
	image.convert(Image.FORMAT_RGB8)
	return image


## How far apart two pictures are, the root of their pixels' mean square (of 255)
func apart(one: Image, other: Image) -> float:
	return one.compute_image_metrics(other, false)["root_mean_squared"]


## The pictures the map is drawn into before the view
func passes(node: Node) -> int:
	var count := 0
	for child in node.get_children():
		if child is SubViewport:
			count += 1 + passes(child)
	return count


## The map held still, with nothing of the game's over it
func hold() -> void:
	main.show_text(false)
	main.ui.visible = false
	if main.hud != null:
		main.hud.visible = false
	main.map.set_frozen(true)
	main.map.set_resolution(SHARE)


func run() -> void:
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	hold()
	var sponge: bool = main.map_path.get_file().begins_with("menger")
	await drawn()
	check((main.map.corner_view() != null) == sponge, "on by itself on the sponge alone")
	main.ui.change("app", "smooth_edges", "off")
	main.map.set_resolution(1.0)
	var whole: Image = await drawn()
	main.map.set_resolution(SHARE)
	var before: Image = await drawn()
	var few := passes(main.map)
	check(main.map.corner_view() == null and few == 2, "off, two passes (%d)" % few)
	main.ui.change("app", "smooth_edges", "sponge" if sponge else "both")
	var smooth: Image = await drawn()
	if main.map_path.contains("mandelbox"):
		check(main.map.corner_view() == null and apart(before, smooth) == 0.0, "nothing of it on a list of steps")
	else:
		check(main.map.corner_view() != null and passes(main.map) == 4, "on, four passes (%d)" % passes(main.map))
		var far := [apart(before, whole), apart(smooth, whole)]
		check(far[1] < far[0], "the view %.2f of 255 from one in all its pixels, %.2f without" % [far[1], far[0]])
		await rays()
		main.load_map(main.map_path)
		while main.load_hold >= 0.0:
			await get_tree().process_frame
		hold()
		var again: Image = await drawn()
		check(main.map.corner_view() != null and apart(smooth, again) == 0.0, "a map loaded with it on is drawn with it (%.3f apart)" % apart(smooth, again))
	main.ui.change("app", "smooth_edges", "off")
	var after: Image = await drawn()
	check(passes(main.map) == few, "off again, the passes as before (%d)" % passes(main.map))
	check(apart(before, after) == 0.0, "and the view too, to the pixel (%.3f apart)" % apart(before, after))
	print("MARCH SMOOTH ", "PASS" if problems.is_empty() else "FAIL: " + "; ".join(problems))
	get_tree().quit(0 if problems.is_empty() else 1)


## Where a ray was marched for a corner: the corners' "show" 5, white there
func rays() -> void:
	main.map.set_show(5)
	await drawn()
	var image: Image = main.map.corner_view().get_texture().get_image()
	main.map.set_show(0)
	var size: Vector2i = main.map.drawn_pixels(Vector2i(get_viewport().get_visible_rect().size))
	var marched := 0
	for y in range(0, size.y, 2):
		for x in range(0, size.x, 2):
			marched += 1 if image.get_pixel(x, y).g > 0.5 else 0
	var share := marched / (size.x * size.y / 4.0)
	check(share > RAYS[0] and share < RAYS[1], "a ray more in %.1f%% of the picture's pixels" % (100.0 * share))
