extends Node
## Numbers typed in the settings panel (main.gd --test=res://tests/ui_typed.gd, by the keyboard's own events): each is
## kept as it's typed, not rounded to the steps its arrows and slider go by, with a decimal comma as with a point, the
## system in English or in German. One number of a rotation or a range typed leaves the others as the map has
## them, though their boxes may show them rounded; and a number Blender kept as a float32 (30 degrees come as
## 29.9999987) shows as it was meant. Prints each step and "TYPED PASS" or FAIL, then quits.

const MadeScene := preload("res://tests/made_scene.gd")

const TYPED := [
	["drone_physics", "mass", "0.5", 0.5],
	["drone_physics", "mass", "1", 1.0],
	["drone_physics", "mass", "0,25", 0.25],
	["drone_physics", "reference_area", "0.045", 0.045],
	["drone_physics", "reference_area", "0,004", 0.004],
	["drone_physics", "air_density", "1.3", 1.3],
	["drone_physics", "air_density", "1.225", 1.225],
	["drone_physics", "gravity", "-9,81", -9.81],
	["control_settings", "scale_factor", "7,5", 7.5],
	["control_settings", "max_thrust", "1234.5678", 1234.5678],
]

var main: Node
var ui: Node
var failures := 0


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	run.call_deferred()


func check(what: String, ok: bool, got: Variant = null) -> void:
	print("TYPED %s: %s%s" % ["ok" if ok else "NOT", what, "" if ok or got == null else " (got %s)" % [got]])
	if not ok:
		failures += 1


func frames(n: int) -> void:
	for k in range(n):
		await get_tree().process_frame


func setting(group: String, id: String) -> Variant:
	return ui.current().get(group, {}).get(id)


## A setting's boxes, its tab shown
func boxes(group: String, id: String) -> Array:
	for w in ui.widgets:
		if w["item"]["group"] == group and w["item"]["id"] == id:
			ui.go_to_tab(ui.pages.find(w["page"]), false, true)
			await frames(2)
			return w["row"].find_children("*", "SpinBox", true, false)
	return []


func key(code: Key, letter := 0) -> void:
	for down in [true, false]:
		var event := InputEventKey.new()
		event.keycode = code
		event.physical_keycode = code
		event.unicode = letter if down else 0
		event.pressed = down
		Input.parse_input_event(event)
	await frames(1)


## A box's number typed over, and Enter
func type(box: SpinBox, text: String) -> void:
	var edit := box.get_line_edit()
	edit.grab_focus()
	await frames(1)
	edit.select_all()
	for letter in text:
		await key(KEY_NONE, letter.unicode_at(0))
	await key(KEY_ENTER)
	await frames(1)
	edit.release_focus()
	await frames(1)


func close(a: Variant, b: Variant) -> bool:
	if a is Array:
		return b is Array and a.size() == b.size() and range(a.size()).all(func(k: int) -> bool: return close(a[k], b[k]))
	return absf(float(a) - float(b)) <= 1e-9 * maxf(1.0, absf(float(b)))


func run() -> void:
	ui = main.ui
	await frames(20)
	ui.set_open(true)
	await frames(5)
	for locale in ["en", "de_DE"]:
		TranslationServer.set_locale(locale)
		for row in TYPED:
			await type((await boxes(row[0], row[1]))[0], row[2])
			var now = setting(row[0], row[1])
			check("%s: %s typed %s is kept as it is" % [locale, row[1], row[2]], close(now, row[3]), now)
	TranslationServer.set_locale("en")

	# A box's own steps are still its arrows', and the slider's
	var mass: SpinBox = (await boxes("drone_physics", "mass"))[0]
	await type(mass, "0.5")
	var arrow := mass.get_global_transform_with_canvas() * Vector2(mass.size.x - 4.0, 0.25 * mass.size.y)
	for down in [true, false]:
		var click := InputEventMouseButton.new()
		click.button_index = MOUSE_BUTTON_LEFT
		click.position = arrow
		click.global_position = arrow
		click.pressed = down
		Input.parse_input_event(click)
		await frames(2)
	check("mass: a press of its arrow is still a step of 0.01", close(setting("drone_physics", "mass"), 0.51), setting("drone_physics", "mass"))
	var others: Array = []
	for w in ui.widgets:
		for slider in w["row"].find_children("*", "HSlider", true, false):
			var box: SpinBox = w["row"].find_children("*", "SpinBox", true, false)[0]
			if slider.step != box.custom_arrow_step:
				others.append(w["item"]["id"])
	check("every slider goes by its arrows' steps", others.is_empty(), others)

	# One of a rotation's angles, the map's others odd ones
	var odd := [deg_to_rad(22.5), deg_to_rad(0.4), deg_to_rad(-12.3456789)]
	main.map.set_setting("control_settings", "auto_scale_rotation", JSON.stringify(odd))
	ui.refresh()
	var angles := await boxes("control_settings", "auto_scale_rotation")
	check("a rotation's boxes show its angles", angles.map(func(b: SpinBox) -> String: return b.get_line_edit().text.trim_suffix("°").strip_edges()) == ["22.5", "0.4", "-12.34568"],
		angles.map(func(b: SpinBox) -> String: return b.get_line_edit().text))
	await type(angles[1], "10,5")
	var now: Array = setting("control_settings", "auto_scale_rotation")
	check("one typed: it's kept, and the others are as they were", close(now, [odd[0], deg_to_rad(10.5), odd[2]]), now.map(func(a: float) -> float: return rad_to_deg(a)))
	# As a float32 has it
	main.map.set_setting("control_settings", "auto_scale_rotation", JSON.stringify([PackedFloat32Array([deg_to_rad(30.0)])[0], PackedFloat32Array([deg_to_rad(95.0)])[0], 0.0]))
	ui.refresh()
	angles = await boxes("control_settings", "auto_scale_rotation")
	check("angles of a float32 show as they were meant", angles.map(func(b: SpinBox) -> float: return b.value) == [30.0, 95.0, 0.0], angles.map(func(b: SpinBox) -> String: return b.get_line_edit().text))

	# A range of small numbers (Wrap's, on a scene alone)
	main.load_map(MadeScene.write(main.map_path, "ui_typed"))
	await frames(20)
	main.map.set_setting("control_settings", "wrap_range", "[-0.004, 0.004]")
	ui.refresh()
	var ends := await boxes("control_settings", "wrap_range")
	await type(ends[1], "0.006")
	now = setting("control_settings", "wrap_range")
	check("one end of a small range typed: the other is as it was", close(now, [-0.004, 0.006]), now)

	print("TYPED PASS" if failures == 0 else "TYPED FAIL (%d)" % failures)
	get_tree().quit()
