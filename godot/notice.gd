extends CanvasLayer
## What keeps the game from flying, said over the view for as long as it's so, with the way out: a map that can't be
## opened (an empty sky with no word of why till 25 December 2026), a map's changed file that can't be (reload.gd: the
## one from before is flown on), and a radio or gamepad to fly with that isn't connected. (No pilot found to follow is
## the menu's to say: menu.gd's watch_for_pilot().) On the screen a sheet of the menu's look, in the headset a text on
## its screen layer (xr.gd's screen_texts()). Under the menu and the panel, and gone while either is open.

## What the sheet's laid out in, this many units high (the menu's), how wide it is and how far down it stands
const HEIGHT := 720.0
const WIDE := 700.0
const DOWN := 100.0
## A controller's looked for this long (s) before it's said to be missing: Godot finds one some frames in, and one whose
## cable is moved is back in a second or two
const FIND_FOR := 3.0
const CONTROLLERS := {"joypad": "No radio connected", "gamepad": "No gamepad connected"}

var main
var sheet: PanelContainer
var column: VBoxContainer
## What the sheet shows ([what's wrong, what to do about it, why]), and the view's size it was laid out for
var laid := []
var laid_for := Vector2.ZERO
## How long the controller has been missing with nothing open over the view (s), and whether that has been said and the
## menu or the panel opened since: whoever has seen it and flies the free camera on isn't told again
var missed := 0.0
var told := false
## Whether a missing controller is looked for: not in a test, which seldom has one (its own to turn on)
var looks := true


func start(owner_main) -> void:
	main = owner_main
	# (under the lesson, the panel and the menu)
	layer = 8
	process_mode = Node.PROCESS_MODE_ALWAYS
	looks = not main.testing
	sheet = PanelContainer.new()
	sheet.add_theme_stylebox_override("panel", main.ui.glass(main.menu.GLASS, 14.0, Color(1.0, 1.0, 1.0, 0.14)))
	sheet.mouse_filter = Control.MOUSE_FILTER_IGNORE
	sheet.visible = false
	column = VBoxContainer.new()
	column.add_theme_constant_override("separation", 6)
	column.mouse_filter = Control.MOUSE_FILTER_IGNORE
	sheet.add_child(column)
	add_child(sheet)


## Whether the controller that's to fly isn't there: a radio, or a gamepad where the mouse and the keys don't fly beside
## it (easy.gd's, on the screen); nor on a map with nothing to fly, for a pilot followed, or in a flight that flies itself
func missing() -> bool:
	var camera = main.camera
	if not looks or not CONTROLLERS.has(main.ui.app("fly_with")) or (main.easy.on() and main.xr == null) or not main.map.has_flight():
		return false
	# (--drone's is flown from the keys; the headset's camera is always a drone's, xr.gd)
	if camera.spectator or camera.adrift or (camera.drone and main.xr == null) or camera.autopilot > 0.0 or not camera.sticks.is_empty() or not camera.held.is_empty():
		return false
	return main.gamepad.device() < 0


## What's wrong now ([what, what to do about it, why]), empty with nothing wrong or something open over the view
func now() -> Array:
	if main.busy() or main.load_hold >= 0.0:
		return []
	var opens := "Esc" if main.xr == null else "the menu button"
	var problem: String = main.map.problem()
	if problem != "":
		var next := ", or N for the next one" if main.xr == null and main.maps.size() > 1 else ""
		return ["%s can't be opened" % main.map_path.get_file(), "Press %s to pick another world%s." % [opens, next], reason(problem, main.map_path)]
	if main.reload.problem != "":
		return ["%s has changed, and can't be opened" % main.map_path.get_file(), "You're flying it as it was before.", reason(main.reload.problem, main.map_path)]
	if missed >= FIND_FOR and not told:
		return [CONTROLLERS[main.ui.app("fly_with")], "Connect it, or press %s to fly with something else." % opens, ""]
	return []


## Why, in the engine's words, without the file's place before them (the file's named above)
static func reason(problem: String, path: String) -> String:
	return problem.trim_prefix(path + ": ")


func _process(delta: float) -> void:
	if main.map == null or main.menu == null:
		return
	if not missing():
		missed = 0.0
		told = false
	elif main.busy():
		told = told or missed >= FIND_FOR
	else:
		missed += delta
	var says := now()
	sheet.visible = main.xr == null and not says.is_empty()
	var view := get_viewport().get_visible_rect().size
	if sheet.visible and (says != laid or view != laid_for):
		laid = says
		laid_for = view
		lay(view)
	# (as high as its lines: wrapped at the sheet's width a frame after they're put there, and as high as with one word
	# a line till then, and a sheet grows to fit what it holds and never shrinks back)
	if sheet.visible and sheet.size.y > sheet.get_combined_minimum_size().y:
		sheet.reset_size()


func lay(view: Vector2) -> void:
	for child in column.get_children():
		column.remove_child(child)
		child.queue_free()
	for k in range(laid.size()):
		if laid[k] != "":
			var line: Label = main.menu.words(laid[k], [28, 21, 17][k], main.menu.DIM if k == 2 else main.menu.PAPER, true)
			line.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
			column.add_child(line)
	var units := view.y / HEIGHT
	sheet.scale = Vector2(units, units)
	sheet.custom_minimum_size.x = minf(WIDE, view.x / units - 40.0)
	sheet.reset_size()
	sheet.position = Vector2((view.x - units * sheet.custom_minimum_size.x) / 2.0, units * DOWN)
