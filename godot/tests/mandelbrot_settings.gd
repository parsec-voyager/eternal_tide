extends Node
## The panel's Mandelbrot section on a Mandelbrot map (main.gd --map=<a .mandelbrot.json>
## --test=res://tests/mandelbrot_settings.gd --profile=user://test_profile_mandelbrot.json, so nothing of yours is
## saved over): each of the floor's own settings has its widget, a change made as the panel makes it (ui.change())
## reaches the floor (its stats() say the palette, the filaments, the resolution and skip-ahead), a setting it hasn't
## is refused, and the changes are kept for the map in the profile; the Resolution slider starts at 20%, the least the
## floor draws at, and 10% asked of the floor is taken as 20% (the user's call, 21 December 2026: under it a map or
## the panel asked for what was never drawn). Prints "MANDELBROT SETTINGS PASS", or FAIL and why.

const IDS := ["palette", "color_density", "color_speed", "filament_glow", "smooth_filaments", "resolution", "auto_resolution", "skip_ahead"]

## Frames from the changes to the look at the floor's stats (the resolution drawn is the next frame's)
const WAIT := 10

var main: Node
var frames := 0
var problems: Array = []
var before := ""


func _ready() -> void:
	main = get_parent()


func _process(_delta: float) -> void:
	var map = main.map
	if map == null:
		return
	frames += 1
	var ui = main.ui
	if frames == 30 + WAIT:
		check_changes(map, ui)
		# (under the least drawn: asked of the floor as a map's own setting would be, not through the panel's slider)
		map.set_setting("mandelbrot", "resolution", "10")
	if frames == 30 + 2 * WAIT:
		check_least(map, ui)
	if frames != 30:
		return
	var settings: Dictionary = ui.current()
	if not settings.has("mandelbrot"):
		problems.append("the map's settings have no mandelbrot group")
	for id in IDS:
		if not ui.items.has("mandelbrot.%s" % id):
			problems.append("no widget for %s" % id)
		if not settings.get("mandelbrot", {}).has(id):
			problems.append("the group has no %s" % id)
	before = map.stats()
	ui.change("mandelbrot", "palette", "rainbow")
	ui.change("mandelbrot", "smooth_filaments", true)
	ui.change("mandelbrot", "resolution", 25.0)
	ui.change("mandelbrot", "auto_resolution", false)
	ui.change("mandelbrot", "skip_ahead", false)
	ui.change("mandelbrot", "color_speed", 0.5)


func check_changes(map, ui) -> void:
	var after: String = map.stats()
	for want in ["rainbow smooth", "resolution 0.25", "skip-ahead off"]:
		if not after.contains(want):
			problems.append("after the changes the floor's stats lack \"%s\": %s" % [want, after])
	if map.set_setting("mandelbrot", "no_such_setting", "1") == "":
		problems.append("a setting the floor hasn't was taken")
	var kept: Dictionary = ui.profile["maps"].get(ui.map_name, {}).get("mandelbrot", {})
	if kept.get("palette", "") != "rainbow" or kept.get("resolution", 0.0) != 25.0:
		problems.append("the changes weren't kept for the map: %s" % [kept])
	print("MANDELBROT SETTINGS before: ", before)
	print("MANDELBROT SETTINGS after: ", after)


func check_least(map, ui) -> void:
	var least: String = map.stats()
	if not least.contains("resolution 0.20"):
		problems.append("10%% asked of the floor wasn't taken as 20%%: %s" % least)
	var slider: HSlider = null
	for w in ui.widgets:
		if w["item"].get("group", "") == "mandelbrot" and w["item"].get("id", "") == "resolution":
			slider = find(w["row"], HSlider) as HSlider
	if slider == null or slider.min_value != 20.0:
		problems.append("the Resolution slider doesn't start at 20%%: %s" % ["none" if slider == null else slider.min_value])
	print("MANDELBROT SETTINGS at 10%: ", least)
	if problems.is_empty():
		print("MANDELBROT SETTINGS PASS")
	else:
		for problem in problems:
			print("MANDELBROT SETTINGS FAIL: ", problem)
	get_tree().quit()


func find(row: Node, kind) -> Node:
	var stack: Array = [row]
	while not stack.is_empty():
		var node: Node = stack.pop_back()
		if is_instance_of(node, kind):
			return node
		stack.append_array(node.get_children())
	return null
