extends Node
## The headset's very first start (main.gd --test=res://tests/xr_first_start.gd --menu, any map, a new profile of the
## test's own; in the headset via tools/quest_test.sh or in the stand-in for one): the menu asks what to fly with, and what its
## page says answers it does: a trigger pulled (with the beam off its cards; on one, it's that card's) or a stick moved
## says the Quest controllers, a gamepad's or a radio's stick or button says that; a stick still held over from the page
## before says nothing till it's let go; A presses the card that's lit. What says so presses nothing of the list that
## comes. No page of the menu is too wide for the panel. A pilot's flight from the menu begins as the map does. "XR FIRST PASS", or what's NOT so and FAIL.

const Controls := preload("res://tests/easy_controls.gd")
const MenuCheck := preload("res://tests/menu_check.gd")
## The Quest controllers at rest
const REST := {"left_x": 0.0, "left_y": 0.0, "right_x": 0.0, "right_y": 0.0, "left_trigger": 0.0, "right_trigger": 0.0,
	"left_grip": 0.0, "right_grip": 0.0, "a": false, "b": false, "x": false, "y": false, "left_stick": false,
	"right_stick": false, "menu": false}

var main
var xr
var menu
var failures := 0
var errors := Controls.Errors.new()
## Where the right hand is held (null: where it's tracked)
var hand = null


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	# The hand held each frame, after the tracked one is placed and before xr.gd points with it
	process_priority = -20
	get_tree().create_timer(105.0).timeout.connect(func() -> void:
		print("XR FIRST FAIL (stuck)")
		get_tree().quit(1))
	run.call_deferred()


## A script error may leave the test waiting for ever: it ends there
func _process(_delta: float) -> void:
	if hand != null:
		xr.right.transform = hand
	if not errors.found.is_empty():
		print("XR FIRST FAIL (%s)" % ", ".join(errors.found))
		get_tree().quit(1)
		set_process(false)


func frames(n: int) -> void:
	for i in range(n):
		await get_tree().process_frame


func seconds(of: float) -> void:
	await get_tree().create_timer(of).timeout


func check(what: String, ok: bool, got = null) -> void:
	print("XR FIRST %s: %s%s" % ["ok" if ok else "NOT", what, "" if ok else " (got %s)" % [got]])
	if not ok:
		failures += 1


## The page as at the very first start again
func ask() -> void:
	main.ui.change("app", "fly_with", "keyboard")
	main.ui.change("app", "controls", "pilot")
	main.ui.first_start = true
	menu.show_page("devices")
	await frames(3)


func hold(changed: Dictionary) -> void:
	xr.test_inputs = REST.merged(changed, true)
	xr.test_pull = {"left": float(xr.test_inputs["left_trigger"]), "right": float(xr.test_inputs["right_trigger"])}
	await frames(4)


## The right hand held before the head, its beam at that spot of the page (pixels), or past it, at the floor (none)
func aim(at = null) -> void:
	var size: float = maxf(XRServer.world_scale, 1e-300)
	var from: Vector3 = xr.head.transform.origin / size + Vector3(0.2, -0.3, 0.0)
	var to := from + Vector3(0.0, -1.0, -0.2)
	if at != null:
		var share: Vector2 = at / Vector2(xr.PANEL_SIZE) - Vector2(0.5, 0.5)
		to = xr.panel_place * Vector3(share.x * xr.panel_layer.quad_size.x, -share.y * xr.panel_layer.quad_size.y, 0.0)
	hand = Transform3D(Basis.looking_at(to - from, Vector3.FORWARD if at == null else Vector3.UP), from * size)


func card(id: String) -> Vector2:
	for button in menu.buttons():
		if button.text.begins_with(menu.DEVICES[id][0]):
			return button.get_global_transform_with_canvas() * (0.5 * button.size)
	return Vector2.ZERO


func said(what: String, with: String) -> void:
	var got := [menu.is_open, menu.page, main.ui.app("fly_with"), main.ui.app("controls"), main.lesson != null]
	check(what, got == [true, "list", with, "easy", false], got)


func moved(device: int, axis: int, to: float) -> void:
	var event := InputEventJoypadMotion.new()
	event.device = device
	event.axis = axis
	event.axis_value = to
	Input.parse_input_event(event)
	Input.flush_buffered_events()
	await frames(4)


func run() -> void:
	while main.map == null or main.menu == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	xr = main.xr
	menu = main.menu
	if xr == null:
		print("XR FIRST FAIL: no headset")
		get_tree().quit()
		return
	OS.add_logger(errors)
	await seconds(2.0)
	xr.test_tracked = true
	await hold({})
	check("it asks what to fly with", menu.is_open and menu.home and menu.page == "devices", [menu.is_open, menu.home, menu.page])
	aim()
	await hold({"right_trigger": 1.0})
	said("a trigger pulled: the Quest controllers", "quest")
	aim(Vector2(xr.PANEL_SIZE) * 0.5)
	await hold({"right_trigger": 1.0})
	await hold({})
	said("and that pull, the beam brought over the list, presses nothing of it", "quest")
	aim()
	for id in ["left_x", "left_y", "right_x", "right_y"]:
		await ask()
		await hold({id: 0.3})
		check("a stick hardly moved says nothing (%s)" % id, menu.page == "devices", menu.page)
		await hold({id: -0.8})
		said("moved, the Quest controllers (%s)" % id, "quest")
		await hold({})
	await hold({"left_y": -0.8})
	await ask()
	check("one held over from before says nothing", menu.page == "devices", menu.page)
	await hold({})
	check("nor let go", menu.page == "devices", menu.page)
	await ask()
	aim(card("joypad"))
	await frames(3)
	await hold({"right_trigger": 1.0})
	check("a trigger on a card presses that card", menu.page == "devices", menu.page)
	await hold({})
	said("once it's let go", "joypad")
	aim()
	await ask()
	await moved(6, JOY_AXIS_LEFT_X, 0.0)
	await moved(6, JOY_AXIS_LEFT_X, 0.8)
	said("a radio's stick moved: a radio", "joypad")
	await moved(6, JOY_AXIS_LEFT_X, 0.0)
	await ask()
	(menu.first() as Button).grab_focus()
	var lit: String = (menu.first() as Button).text
	await hold({"a": true})
	await hold({})
	check("A presses the card that's lit (%s)" % lit, menu.page == "list" and main.ui.app("controls") == "easy", [menu.page, main.ui.app("controls")])
	var wide: Array = await MenuCheck.too_wide(menu)
	check("no page of the menu is too wide for the panel", wide.is_empty(), wide)
	# A pilot's flight from the menu
	main.ui.change("app", "controls", "pilot")
	for path in [main.map_path] + ([main.Lesson.MAP] if FileAccess.file_exists(main.Lesson.MAP) else []):
		menu.leave()
		main.load_map(path)
		await frames(1)
		while main.load_hold >= 0.0:
			await get_tree().process_frame
		await frames(3)
		var view: Basis = main.map.camera_basis()
		menu.go_home()
		await seconds(1.0)
		menu.fly()
		await frames(5)
		var turned := rad_to_deg(view.get_rotation_quaternion().angle_to(main.map.camera_basis().get_rotation_quaternion()))
		check("a pilot's flight begins looking as the map does (%s, %.2f degrees off)" % [path.get_file(), turned], turned < 0.2, turned)
	check("no errors or warnings", errors.found.is_empty(), errors.found)
	print("XR FIRST %s" % ("PASS" if failures == 0 else "FAIL (%d)" % failures))
	# (the last lines are lost if the app quits as it prints them)
	await seconds(1.0)
	get_tree().quit()
