extends Node
## Whether a solid fractal holds still as the drone nears it (main.gd --map=<a .march.json or a .copies.json>
## --test=res://tests/march_still.gd --drone --resolution=1 --out=<folder> [--drawn]): detail may appear where there was none to
## see, but nothing seen already may move, swell or change color. The fractal is drawn from where the map starts the
## drone, then NEARER times nearer each of a few points of that view in turn (AT), the drone moved and made smaller by
## its own flight state, as a follower's is. Each point of the picture from nearer is looked up in the first: how many
## pixels off the surface drawn then is it, and how far is its color from the one it had there (as hues: the brightest
## of the three made 255)? Printed for each place, and the pictures kept: far, near, and laid, the first one's colors
## where the one from nearer has them. PASS if of all the places' points the middle is no more than MOVED off, and no
## more than RECOLORED from its color.
## --smooth-edges: with the rays that smooth the edges (godot/march_corners.gdshaderinc). A hole a pixel or two across from
## afar then has some of the wall's color beside it, and from nearer all its own: the sponge seen whole fails (41 of 255;
## 3 without), and nowhere else.

const Args := preload("res://args.gd")
const NEARER := 4.0
const AT: Array[Vector2] = [
	Vector2(0.5, 0.5), Vector2(0.3, 0.35), Vector2(0.7, 0.35), Vector2(0.3, 0.65), Vector2(0.7, 0.65)]
## Pixels of the first picture, and of 255
const MOVED := 1.5
const RECOLORED := 15.0
## Every so many'th pixel of the picture from nearer each way is looked up, among so many round its place in the first
const STEP := 5
const ROUND := 3
## A color darker than this is all rounding (of 255)
const DARK := 60
## Frames waited for a change to be drawn
const SETTLE := 3

var out := ""
## The places are the picture's own: a land's flight knows the ground near the drone, and further off only coarsely
var drawn := false
var main: Node
var map: Node
## The way each pixel looks, a pixel's angle, and what the first picture showed there
var ways := PackedVector3Array()
var pixel := 0.0
var before: Image
var points_before: PackedVector3Array
var msaa: Viewport.MSAA
var sky: Environment.BGMode


func _ready() -> void:
	for argument in Args.user():
		if argument.begins_with("--out="):
			out = argument.trim_prefix("--out=")
		elif argument == "--drawn":
			drawn = true
	check.call_deferred()


func picture(what: int) -> Image:
	map.set_show(what)
	# (round a map of copies there's the game's own sky and edges between two pixels' numbers, neither to be read as one)
	get_viewport().msaa_3d = Viewport.MSAA_DISABLED if what != 0 else msaa
	var environment: Environment = main.environment
	environment.background_mode = Environment.BG_COLOR if what != 0 else sky
	environment.background_color = Color.BLACK
	for i in SETTLE:
		await RenderingServer.frame_post_draw
	return get_viewport().get_texture().get_image()


## The point each pixel shows, from the drone's camera (Godot's axes, drawn units; INF: none), by how far its ray went
## (march_check.gd's told())
func points(image: Image, ways: PackedVector3Array) -> PackedVector3Array:
	var all := PackedVector3Array()
	all.resize(ways.size())
	var width := image.get_width()
	for i in ways.size():
		var c := image.get_pixel(i % width, i / width).srgb_to_linear()
		var told := (floorf(c.r * 32.0) + (floorf(c.g * 32.0) + floorf(c.b * 32.0) / 32.0) / 32.0) / 32.0
		all[i] = ways[i] * pow(2.0, 17.0 * told) if told > 0.0 else Vector3.INF
	return all


## A color's hue as three numbers to 255 (none of a dark one)
func hue(color: Color) -> Vector3:
	var most := maxf(color.r, maxf(color.g, color.b))
	return Vector3(color.r, color.g, color.b) * 255.0 / most if most * 255.0 > DARK else Vector3.INF


func middle(numbers: PackedFloat64Array) -> float:
	numbers.sort()
	return numbers[numbers.size() / 2]


func check() -> void:
	main = get_parent()
	map = main.map
	map.set_frozen(true)
	if map.has_method("set_smoothed"):
		map.set_smoothed(Args.user().has("--smooth-edges"))
	main.show_text(false)
	main.ui.visible = false
	if main.hud != null:
		main.hud.visible = false
	main.ui.change("app", "cavity", false)
	main.set_fog("er_fog_in_materials", false)
	msaa = get_viewport().msaa_3d
	sky = main.environment.background_mode
	await picture(0)
	before = await picture(0)
	var size := before.get_size()
	var camera := get_viewport().get_camera_3d()
	for y in size.y:
		for x in size.x:
			ways.append(camera.project_ray_normal(Vector2(x + 0.5, y + 0.5)))
	pixel = (ways[size.y / 2 * size.x + size.x / 2 + 1] - ways[size.y / 2 * size.x + size.x / 2]).length()
	points_before = points(await picture(2), ways)
	var start: String = map.flight_state()
	var targets: Array[Vector3] = []
	for at in AT:
		# (told far finer than it's drawn: where the fractal itself is)
		var which := int(at.y * size.y) * size.x + int(at.x * size.x)
		var way := ways[which]
		var far: float = map.meets(Vector3.ZERO, [way], [pixel / 64.0])[0]
		if drawn:
			far = points_before[which].length() if points_before[which].is_finite() else -1.0
		if far > 0.0:
			targets.append(way * far)
	var off := PackedFloat64Array()
	var recolored := PackedFloat64Array()
	if out != "":
		DirAccess.make_dir_recursive_absolute(out)
		before.save_png("%s/far.png" % out)
	for i in targets.size():
		var problem := go(start, targets[i])
		var after: Image = await picture(0)
		# (the point is on the fractal still, where it was in the picture and as far off, or it's another place)
		var clear: float = map.clears(Vector3.ZERO, [targets[i].normalized()], [targets[i].length()])[0]
		if problem != "" or clear > 2.0 * pixel * targets[i].length():
			print("FAIL: the drone isn't where it was to be %s" % problem)
			get_tree().quit(1)
			return
		var found := looked_up(targets[i], after, points(await picture(2), ways))
		if out != "":
			after.save_png("%s/near_%d.png" % [out, i])
			found[2].save_png("%s/laid_%d.png" % [out, i])
		tell("place %d" % i, found[0], found[1])
		off.append_array(found[0])
		recolored.append_array(found[1])
	if off.is_empty() or recolored.is_empty():
		print("FAIL: no point is seen in both")
		get_tree().quit(1)
		return
	tell("%s, %.0f times nearer" % [main.ui.name_of(main.map_path), NEARER], off, recolored)
	var passed := middle(off) <= MOVED and middle(recolored) <= RECOLORED
	print("PASS" if passed else "FAIL")
	get_tree().quit(0 if passed else 1)


## The drone put NEARER times nearer the drawn point target than its flight state start has it, and made as much smaller
## (what a drawn unit is goes by its size): what's wrong with that, "" for nothing
func go(start: String, target: Vector3) -> String:
	var state: Dictionary = JSON.parse_string(start)
	var drone: Dictionary = state["drone"]
	var by := Vector3(target.x, -target.z, target.y) * float(drone["scale"]) * (1.0 - 1.0 / NEARER)
	for k in 3:
		drone["position"][k] = String.num_scientific(float(drone["position"][k]) + by[k])
	drone["scale"] = String.num_scientific(float(drone["scale"]) / NEARER)
	for k in 2:
		drone["clip"][k] = String.num_scientific(float(drone["clip"][k]) / NEARER)
	# (JSON's numbers all come back as floats)
	state["v"] = int(state["v"])
	for number in ["bits", "exponent"]:
		state["world"][number] = int(state["world"][number])
	if state["world"].get("piece") is Dictionary:
		state["world"]["piece"]["up"] = int(state["world"]["piece"]["up"])
	return map.follow(JSON.stringify(state))


## Every STEP'th point of a picture from nearer target, looked up in the first: how many pixels off the surface drawn
## there it is; how far from its color; and the first picture's colors laid where they are in this one
func looked_up(target: Vector3, after: Image, points_after: PackedVector3Array) -> Array:
	var camera := get_viewport().get_camera_3d()
	var size := after.get_size()
	var laid := Image.create(size.x, size.y, false, Image.FORMAT_RGB8)
	var off := PackedFloat64Array()
	var recolored := PackedFloat64Array()
	for i in points_after.size():
		if points_after[i] == Vector3.INF:
			continue
		var was := target + (points_after[i] - target) / NEARER
		if camera.is_position_behind(camera.global_position + was):
			continue
		var seen := Vector2i(camera.unproject_position(camera.global_position + was))
		if not Rect2i(Vector2i.ONE * ROUND, size - Vector2i.ONE * 2 * ROUND).has_point(seen):
			continue
		var there := pixel * was.length()
		# (behind something then: only seen from nearer)
		if points_before[seen.y * size.x + seen.x].length() < was.length() - 6.0 * there:
			continue
		var at := Vector2i(i % size.x, i / size.x)
		laid.set_pixelv(at, before.get_pixelv(seen))
		if at.x % STEP != 0 or at.y % STEP != 0:
			continue
		var least := INF
		for b in range(-ROUND, ROUND + 1):
			for a in range(-ROUND, ROUND + 1):
				least = minf(least, points_before[(seen.y + b) * size.x + seen.x + a].distance_to(was))
		off.append(least / there)
		var colors: Array[Vector3] = [hue(before.get_pixelv(seen)), hue(after.get_pixelv(at))]
		if least < ROUND * there and colors[0] != Vector3.INF and colors[1] != Vector3.INF:
			var by := (colors[0] - colors[1]).abs()
			recolored.append(maxf(by.x, maxf(by.y, by.z)))
	return [off, recolored, laid]


func tell(what: String, off: PackedFloat64Array, recolored: PackedFloat64Array) -> void:
	if off.is_empty() or recolored.is_empty():
		print("%s: no point is seen in both" % what)
		return
	var kept := 0
	for change in recolored:
		kept += 1 if change < 25.0 else 0
	print("%s: %d points, %.2f pixels off in the middle, %.0f of 255 from their color, %.0f%% within 25" % [what,
		off.size(), middle(off), middle(recolored), 100.0 * kept / recolored.size()])
