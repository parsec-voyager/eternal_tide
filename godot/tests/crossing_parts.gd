extends Node
## Where two parts of a map's mesh cross, or one is folded back over itself, the floor's pattern is on both, however
## deep (main.gd --map=<a cells map of flat faces: torus_strapwork> --test=res://tests/crossing_parts.gd --profile=<a
## test's own> [--out=<folder>: its pictures], in a window). A second part is put through the middle of one of the map's
## faces, a face of its own standing on it, and the drone in the crease between them, at each of DEPTHS halvings. The
## view is along the crease and down, one part to the left of the picture's middle, the other to the right, and the
## floor's bars must be on the ground of both. From some 20 halvings down, where the floor's levels are drawn with no
## builds, they were on the part under the drone alone, the other bare: the smooth monkey's head and its eyes (25
## December 2026). Then the same between two walls of one part, a few of the finest cells apart and joined only at their
## foot, thousands of cells and more below: the far one was bare. Prints CROSSING PASS or FAIL.

const DEPTHS := [30, 60]
## The least of each part's ground the bars are on
const LEAST := 0.25
## How far the drone is from the crease, or from each of the two walls (map units), and the view down from along them (its
## slope)
const HEIGHT := 6.0
const DOWN := 0.45
## How high and how long the two walls are (the mesh's units)
const WALL := 16.0
## A place told in whole parts of this many a unit is exact in a map's file
const EXACT := 67108864.0
## Two pixels differ when their channels are this far apart in all
const DIFFERS := 0.06

var main: Node
var folder := ""


func _ready() -> void:
	main = get_parent()
	for argument in preload("res://args.gd").user():
		if argument.begins_with("--out="):
			folder = argument.trim_prefix("--out=")
	run.call_deferred()


func frames(n: int) -> void:
	for i in range(n):
		await get_tree().process_frame


## Blender's axes as Godot has them
func turned(v: Vector3) -> Vector3:
	return Vector3(v.x, v.z, -v.y)


## A map's file's data as it was: JSON has no whole numbers here, and the map wants its corners and counts so
static func whole(data: Variant) -> Variant:
	if data is Array:
		return data.map(whole)
	if data is Dictionary:
		var out := {}
		for key in data:
			out[key] = whole(data[key])
		return out
	return int(data) if data is float and data == floorf(data) and absf(data) < 1e9 else data


## The map with a second part, one flat face, through the middle of a face of its first, the world `halvings` deep there
## and the drone in the crease: its file, the way up between the two and the way along the crease. In floats of 64 bits
## all along (a Vector3's are of 32): deep down the two cross in the drone's sight only if both have the place exactly.
func crossed(data: Dictionary, halvings: int) -> Array:
	var made: Dictionary = data.duplicate(true)
	var mesh: Dictionary = made["mesh"]
	var places: Array = mesh["positions"]
	var ends: Array = []
	var middle: Array = []
	var face := -1
	while face < 0 or not middle.all(func(x): return x * EXACT == floorf(x * EXACT)):
		face += 1
		ends = mesh["corners"][face].map(func(c): return places.slice(3 * c, 3 * c + 3))
		middle = range(3).map(func(k): return (ends[0][k] + ends[1][k] + ends[2][k] + ends[3][k]) / 4.0)
	var way := func(from: Array, to: Array) -> Vector3: return Vector3(to[0] - from[0], to[1] - from[1], to[2] - from[2])
	var out: Vector3 = way.call(ends[0], ends[2]).cross(way.call(ends[1], ends[3])).normalized()
	var side: Vector3 = way.call(ends[0], ends[1])
	# (whole 1024ths, so that its corners are exact, and with them its middle)
	var along := (0.6 * side * 1024.0).round() / 1024.0
	var over := (0.6 * side.length() * out * 1024.0).round() / 1024.0
	var first := places.size() / 3
	mesh["corners"].append([first, first + 1, first + 2, first + 3])
	for corner in [-along - over, along - over, along + over, over - along]:
		places.append_array(range(3).map(func(k): return middle[k] + corner[k]))
	# (its measures: a parallelogram's (u, v) are its two sides, here square to each other within a thousandth)
	measured(made, middle, [2.0 * along.length(), 2.0 * over.length()])
	var up := (out + along.cross(over).normalized()).normalized()
	return stored(made, face, halvings, HEIGHT * up, up, along)


## The map with a part of two flat walls, joined at their foot, the drone halfway down between them and midway: as
## crossed(). They stand by x = 0, where a float has the places for a gap however narrow.
func folded(data: Dictionary, halvings: int) -> Array:
	var made: Dictionary = data.duplicate(true)
	var mesh: Dictionary = made["mesh"]
	var first: int = mesh["positions"].size() / 3
	var gap: float = 4.0 * HEIGHT / float(made["world"]["rho"]) * pow(0.5, halvings)
	for corner in [[0.0, 0.0], [0.0, WALL], [gap, WALL]]:
		for y in [-0.5 * WALL, 0.5 * WALL]:
			mesh["positions"].append_array([corner[0], y, corner[1]])
	# (each wall's face up toward the other)
	var face: int = mesh["corners"].size()
	mesh["corners"].append_array([[first, first + 1, first + 3, first + 2], [first, first + 4, first + 5, first + 1]])
	for x in [0.0, 0.5 * gap]:
		measured(made, [x, 0.0, 0.5 * WALL], [WALL, WALL])
	return stored(made, face, halvings, Vector3(HEIGHT, 0.0, 0.0), Vector3(0.0, 0.0, 1.0), Vector3(0.0, 1.0, 0.0))


## A face's measures put with the map's others, the one whose corners were put there last: its middle and its sides' lengths
func measured(made: Dictionary, middle: Array, sides: Array) -> void:
	var mesh: Dictionary = made["mesh"]
	mesh["sigma_lo"].append(0.99 * sides.min())
	mesh["sigma_hi"].append(1.01 * sides.max())
	mesh["bend"].append(0.0)
	mesh["middle"].append_array(middle)
	mesh["radius"].append(0.505 * (sides[0] + sides[1]))
	made["faces"]["sigma"].append(0.99 * sides.min())
	made["faces"]["sigma_hi"].append(1.01 * sides.max())
	for corner in range(4):
		made["corner_edges"].append(sides.max())


## The map's file, its world `halvings` deep at the middle of a face with the drone `off` from there, and the ways up and on
func stored(made: Dictionary, face: int, halvings: int, off: Vector3, up: Vector3, along: Vector3) -> Array:
	# (the floor alone, no 3D frames in the way of it)
	made.erase("frames")
	made["world"]["text"] = "%d 2 %x %x %x" % [halvings, face, 1 << (halvings - 1), 1 << (halvings - 1)]
	made["camera"] = [off.x, off.y, off.z]
	var path := "user://crossing_parts_%d.json" % halvings
	FileAccess.open(path, FileAccess.WRITE).store_string(JSON.stringify(made, "", false, true))
	return [path, turned(up), turned(along.normalized())]


## The map's own surface shown or not, and its floor's levels (each node by the camera's layers)
func show_map(node: Node, surface: bool, levels: bool) -> void:
	for child in node.get_children():
		if child is VisualInstance3D:
			child.layers = 1 if (surface if child.name in ["PlainWhole", "PlainNear"] else levels) else 0
		show_map(child, surface, levels)


func picture(surface: bool, levels: bool, called: String) -> Image:
	show_map(main.map, surface, levels)
	await frames(2)
	await RenderingServer.frame_post_draw
	var image: Image = get_viewport().get_texture().get_image()
	if folder != "":
		image.save_png(folder.path_join("crossing_%s.png" % called))
	return image


func differ(a: Color, b: Color) -> bool:
	return absf(a.r - b.r) + absf(a.g - b.g) + absf(a.b - b.b) > DIFFERS


func run() -> void:
	var data: Dictionary = whole(JSON.parse_string(FileAccess.get_file_as_string(main.map_path)))
	main.gamepad.set_process(false)
	var passed := true
	for each in range(2 * DEPTHS.size()):
		var halvings: int = DEPTHS[each % DEPTHS.size()]
		var fold := each >= DEPTHS.size()
		var called := "%s%d" % ["fold_" if fold else "", halvings]
		var made := folded(data, halvings) if fold else crossed(data, halvings)
		main.load_map(made[0])
		main.hud.visible = false
		main.readout.visible = false
		main.camera.set_process(false)
		var up: Vector3 = made[1]
		main.camera.global_transform.basis = Basis.looking_at((made[2] - DOWN * up).normalized(), up)
		# (its first picture whole, then what the camera's turn changes)
		while main.load_hold >= 0.0:
			await get_tree().process_frame
		await frames(60)
		var nothing := await picture(false, false, called + "_nothing")
		var ground := await picture(true, false, called + "_ground")
		var whole_view := await picture(true, true, called)
		var size := nothing.get_size()
		var shares := []
		for half in range(2):
			var seen := 0
			var drawn := 0
			for y in range(size.y / 2, size.y, 4):
				for x in range(half * size.x / 2, (half + 1) * size.x / 2, 4):
					if differ(nothing.get_pixel(x, y), ground.get_pixel(x, y)):
						seen += 1
						drawn += int(differ(ground.get_pixel(x, y), whole_view.get_pixel(x, y)))
			shares.append(float(drawn) / maxf(seen, 1.0))
			passed = passed and seen > 100 and shares[half] > LEAST
		print("CROSSING %s, %d halvings: bars on %.2f of the ground to the left, %.2f to the right" % (
				["two walls" if fold else "two parts", halvings] + shares))
		print("  ", main.map.stats())
		DirAccess.remove_absolute(made[0])
	print("CROSSING %s" % ["PASS" if passed else "FAIL"])
	get_tree().quit()
