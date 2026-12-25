extends CanvasLayer
## The game's start: whether this computer can draw it, looked at before anything of it is made. If it can, the scene's
## root, this node's parent, becomes the game (main.gd) in the same frame, and this goes. If not, a plain message says
## what's missing and what may help, in place of the black window there was till 24 December 2026:
## - The game's own extension isn't there (a zip not unpacked, a file an antivirus took away): main.gd names its classes,
##   and without them wouldn't even load.
## - Neither Vulkan nor Direct3D 12 starts, and Godot fell back on OpenGL: the panel and the HUD are drawn there, and
##   next to nothing of a map. (With no OpenGL 3.3 either, Godot says so itself and never gets here.)
## - The processor draws, for want of a graphics driver: the game runs, at a frame or two a second. That one's only shown
##   where a player opens the game (nothing asked of it: menu.gd's at_start()), and any key plays on.

const Args := preload("res://args.gd")
const NEEDS := "It needs a graphics card or chip that does Vulkan, or Direct3D 12 on Windows. Most made since about 2016 do."
const DRIVER := "What may help:
•  Install the newest graphics driver from the website of whoever made it (Intel, AMD or NVIDIA), then restart the computer.
•  In a laptop with two graphics chips, set the faster one for this game: on Windows in Settings, System, Display, Graphics."

## Whether a message is up, whose keys these then are; whether any key plays on, and whether one was pressed (it outlives
## this node: the scene's then made anew)
var saying := false
var goes_on := false
static var plays_on := false


func _enter_tree() -> void:
	# (what's missing, and a test's --start-as=<extension|opengl|processor>: as if it were)
	var said := ""
	for argument in Args.user():
		if argument.begins_with("--start-as="):
			said = argument.trim_prefix("--start-as=")
	var found := RenderingServer.get_video_adapter_name()
	if plays_on:
		play()
	elif said == "extension" or not ClassDB.class_exists("ErSurfaceMap"):
		say("A part of the game is missing", "The file %s has to be in the same folder as the game, and it isn't there or doesn't open." % library(),
			"What may help:\n•  Unpack the whole zip first, then start the game from the folder that makes.\n•  If an antivirus took the file away, allow it there, and unpack the zip again.")
	elif said == "opengl" or RenderingServer.get_current_rendering_method() == "gl_compatibility":
		say("This computer's graphics can't draw the game", "%s This computer has: %s." % [NEEDS, found], DRIVER)
	elif said == "processor" or (RenderingServer.get_video_adapter_type() == RenderingDevice.DEVICE_TYPE_CPU and played()):
		goes_on = true
		say("The game will be very slow here", "No graphics card was found that can draw it, so the processor does (%s). %s" % [found, NEEDS], DRIVER)
	else:
		play()


## Whether a player opened the game, not a test or a tool
func played() -> bool:
	return Args.user().is_empty() and DisplayServer.get_name() != "headless"


## The game itself (the root's own _ready() is still to come)
func play() -> void:
	get_parent().set_script(load("res://main.gd"))
	queue_free()


## The game's extension, as this system names it
func library() -> String:
	return {"Windows": "eternal_return_godot.dll", "macOS": "libeternal_return_godot.dylib"}.get(OS.get_name(), "libeternal_return_godot.so")


func say(title: String, what: String, help: String) -> void:
	saying = true
	print("START: %s. %s" % [title, what])
	var back := ColorRect.new()
	back.color = Color(0.05, 0.06, 0.09)
	back.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(back)
	var middle := CenterContainer.new()
	middle.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(middle)
	var lines := VBoxContainer.new()
	lines.add_theme_constant_override("separation", 22)
	middle.add_child(lines)
	var unit := clampf(DisplayServer.screen_get_size().y / 1080.0, 1.0, 3.0)
	var last := "Press any key to play all the same, or Esc to close the game." if goes_on else "Press any key to close the game."
	for part in [[title, 30, Color.WHITE], [what, 18, Color(0.86, 0.89, 0.95)], [help, 18, Color(0.86, 0.89, 0.95)], [last, 18, Color(0.55, 0.78, 1.0)]]:
		var label := Label.new()
		label.text = part[0]
		label.add_theme_font_size_override("font_size", roundi(part[1] * unit))
		label.add_theme_color_override("font_color", part[2])
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		label.custom_minimum_size.x = minf(760.0 * unit, get_viewport().get_visible_rect().size.x - 40.0)
		lines.add_child(label)


func _input(event: InputEvent) -> void:
	# (with nothing to say this node goes at the end of the game's first frame, not before: what was pressed as the game
	# loaded comes to it in that frame, and it closed the game, from 24 to 25 December 2026)
	if not saying:
		return
	if not (event is InputEventKey or event is InputEventMouseButton or event is InputEventJoypadButton) or not event.is_pressed():
		return
	get_viewport().set_input_as_handled()
	if goes_on and not (event is InputEventKey and event.keycode == KEY_ESCAPE):
		plays_on = true
		get_tree().reload_current_scene()
	else:
		get_tree().quit()
