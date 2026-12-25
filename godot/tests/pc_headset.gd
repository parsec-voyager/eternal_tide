extends Node
## The game in a PC's headset (main.gd --vr --menu --test=res://tests/pc_headset.gd, any map, by
## `HANDS=1 tools/stand_in_headset.sh`): its own defaults and names, and its own file of settings; the wearer set where
## the drone is and looks, however they sit in the room, as the game starts, as they ask their headset for it and as a
## flight begins; every control of a Valve Index's by the map of buttons a PC's controllers have, a hand that only lies
## round a grip squeezing nothing; the first start answered by a trigger, Fly pressed with the beam, a flight pushed by
## a grip, the menu by its button and shut by it; and the game over when the headset's program ends it. "PC HEADSET
## PASS", or what's NOT so and FAIL.

const Remote := preload("res://tests/remote_hands.gd")
const Controls := preload("res://tests/easy_controls.gd")
## Where the stand-in's runtime has the room's middle (OpenXR's local space, where poses are told from)
const MIDDLE := Transform3D(Basis(), Vector3(0.0, 1.6, 0.0))

var main
var xr
var menu
var openxr
var hands := Remote.new()
var failures := 0
var errors := Controls.Errors.new()
## How the way a controller points lies in the hand (where it's held to where it points, OpenXR's grip and aim)
var aim := Transform3D()


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	process_priority = -3000
	get_tree().create_timer(200.0).timeout.connect(func() -> void: ended("stuck"))
	run.call_deferred()


func _process(_delta: float) -> void:
	if hands.there():
		hands.send()
	if not errors.found.is_empty():
		ended(", ".join(errors.found))


func ended(why := "") -> void:
	print("PC HEADSET %s" % ("PASS" if why == "" else "FAIL (%s)" % why))
	get_tree().quit(0 if why == "" else 1)
	set_process(false)


func check(what: String, ok: bool, got = null) -> void:
	print("PC HEADSET %s: %s%s" % ["ok" if ok else "NOT", what, "" if ok else " (got %s)" % [got]])
	if not ok:
		failures += 1


## Frames enough for what's held to have gone to the stand-in, come back by OpenXR and been worked by the game
func settle(n := 6) -> void:
	for i in range(n):
		await get_tree().process_frame


## Waited for, up to so many seconds
func until(what: Callable, most := 8.0) -> bool:
	var began := Time.get_ticks_msec()
	while not what.call():
		if Time.get_ticks_msec() - began > most * 1000.0:
			return false
		await get_tree().process_frame
	return true


## How far the head is from where the drone's camera is and looks (meters, degrees round)
func off() -> Vector2:
	var at: Transform3D = xr.head.transform
	return Vector2(at.origin.length(), absf(rad_to_deg(atan2(at.basis.z.x, at.basis.z.z))))


func centered() -> bool:
	return off().x < 0.01 and off().y < 1.0


func sit(at: Vector3, turned: float, tipped := 0.0) -> void:
	hands.head = Transform3D(Basis(Vector3.UP, deg_to_rad(turned)) * Basis(Vector3.RIGHT, deg_to_rad(tipped)), at)


## The right hand held so that its beam meets the menu there (pixels of its page), or the floor
func point(at = null) -> void:
	var from: Vector3 = xr.head.transform.origin + Vector3(0.2, -0.3, -0.1)
	var to := from + Vector3(0.0, -1.0, -0.2)
	if at != null:
		var share: Vector2 = at / Vector2(xr.PANEL_SIZE) - Vector2(0.5, 0.5)
		to = xr.panel_place * Vector3(share.x * xr.panel_layer.quad_size.x, -share.y * xr.panel_layer.quad_size.y, 0.0)
	aim_right(Transform3D(Basis.looking_at(to - from, Vector3.FORWARD if at == null else Vector3.UP), from))


## The right hand held so that it points as that does (the origin's space)
func aim_right(wanted: Transform3D) -> void:
	hands.right.place = MIDDLE * XRServer.get_reference_frame().affine_inverse() * wanted * aim.affine_inverse()


func item(text: String) -> Button:
	for button in menu.buttons():
		if button.text.begins_with(text):
			return button
	return null


func press(text: String) -> void:
	var button := item(text)
	if button == null:
		check("there is a %s" % text, false)
		return
	point(button.get_global_transform_with_canvas() * (0.5 * button.size))
	await settle()
	hands.right.trigger = 1.0
	await settle()
	hands.right.trigger = 0.0
	await settle()


func run() -> void:
	while main.map == null or main.menu == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	xr = main.xr
	menu = main.menu
	openxr = XRServer.find_interface("OpenXR")
	if xr == null:
		ended("no headset")
		return
	if not await until(hands.there):
		ended("the stand-in has no hands: HANDS=1")
		return
	OS.add_logger(errors)
	settings()
	await seats()
	await controls()
	await first_start()
	await flight()
	if failures > 0:
		ended("%d not so" % failures)
		return
	# (the game quits by itself now, with nothing said against it)
	print("PC HEADSET PASS")
	OS.remove_logger(errors)
	openxr.instance_exiting.emit()
	await get_tree().create_timer(3.0).timeout
	ended("the headset's program ended the game, which goes on")


func settings() -> void:
	check("a PC's headset", main.ui.pc and xr.pc and main.ui.headset, [main.ui.pc, xr.pc, main.ui.headset])
	check("its own settings' file", main.ui.profile_path == "user://profile_vr.json", main.ui.profile_path)
	check("the screen's pictures of the maps", main.ui.thumbnails_dir() == "user://profile_thumbnails", main.ui.thumbnails_dir())
	var has := [main.ui.app("detail"), main.ui.app("clip_start"), main.ui.app("quest_antialiasing"), main.ui.app("fly_with")]
	check("the computer's share of the maps, the headset's near", has == [100.0, 1.0, "4x", "quest"], has)
	var words := JSON.stringify(main.ui.layout)
	check("no controller called a Quest's", not words.contains("Quest") and words.contains("VR controllers"))


## Wherever they sit and however they're turned, the wearer is where the drone is
func seats() -> void:
	check("centered at the start", await until(centered), off())
	sit(Vector3(0.6, 1.1, 0.4), 70.0, -20.0)
	check("a wearer who moves isn't followed", await until(func() -> bool: return off().x > 0.5 and off().y > 60.0), off())
	openxr.pose_recentered.emit()
	check("centered as they ask their headset for it", await until(centered), off())
	var tipped := rad_to_deg(asin(-xr.head.transform.basis.z.y))
	check("still looking down as they do", absf(tipped + 20.0) < 1.0, tipped)
	await settle()
	var before: Vector3 = xr.panel_place.origin
	check("the menu before them", before.length() < 0.8 and before.z < -0.6 and absf(before.x) < 0.02, before)


## What the game takes each control of an Index for, by quest_inputs()' names
func controls() -> void:
	# The hands held level and ahead: where they point from there is how a hand holds a controller
	for hand in [hands.left, hands.right]:
		hand.place = MIDDLE
	await settle()
	aim = XRServer.get_tracker(&"right_hand").get_pose(&"default").transform
	check("a hand points about where it's held", aim.origin.length() < 0.2 and aim.basis.z.z > 0.5, aim)
	var rest: Dictionary = xr.quest_inputs()
	check("nothing at rest, hands round the grips", rest.values().all(func(v) -> bool: return not v), rest)
	# (the first page asks for a trigger or a stick)
	menu.show_page("list")
	var said := {
		"trigger": {"left": {"left_trigger": 1.0}, "right": {"right_trigger": 1.0}},
		"force": {"left": {"left_grip": 1.0}, "right": {"right_grip": 1.0}},
		"stick": {"left": {"left_x": 0.0, "left_y": 1.0}, "right": {"right_x": 0.0, "right_y": 1.0}},
		"a": {"left": {"x": true}, "right": {"a": true}},
		"b": {"left": {}, "right": {"b": true}},
		"stick_click": {"left": {"left_stick": true}, "right": {"right_stick": true}},
		"pad_force": {"left": {}, "right": {}}}
	var holds := {"trigger": 1.0, "force": 0.5, "stick": Vector2(0.0, 1.0), "a": true, "b": true, "stick_click": true, "pad_force": 1.0}
	for side in ["left", "right"]:
		var hand = hands.left if side == "left" else hands.right
		for control in holds:
			var was = hand.get(control)
			# (looked at as it's down, not after the menu has done something by it)
			hand.set(control, holds[control])
			var wanted: Dictionary = said[control][side]
			var opens: bool = side == "left" and control in ["b", "pad_force"]
			await until(func() -> bool:
				var now: Dictionary = xr.quest_inputs()
				return xr.left.is_button_pressed("menu_button") if opens else wanted.keys().all(func(k) -> bool: return is_equal_approx(float(now[k]), float(wanted[k]))), 2.0)
			var got: Dictionary = xr.quest_inputs()
			var on := {}
			for id in got:
				if float(got[id]) != 0.0:
					on[id] = got[id]
			for id in wanted:
				if float(wanted[id]) == 0.0:
					on[id] = got[id]
			check("the %s hand's %s" % [side, control], on.size() == wanted.size() and wanted.keys().all(func(k) -> bool: return is_equal_approx(float(on.get(k, -1.0)), float(wanted[k])))
				and xr.left.is_button_pressed("menu_button") == opens, [on, xr.left.is_button_pressed("menu_button")])
			hand.set(control, was)
			await settle(4)
	hands.right.force = 0.2
	await until(func() -> bool: return xr.quest_inputs()["right_grip"] > 0.0, 2.0)
	check("a grip by how hard it's squeezed", is_equal_approx(xr.quest_inputs()["right_grip"], 0.4), xr.quest_inputs()["right_grip"])
	hands.right.force = 0.0
	await settle()


func first_start() -> void:
	main.ui.first_start = true
	main.ui.change("app", "controls", "pilot")
	menu.set_home(true)
	menu.open("devices")
	point()
	await settle()
	check("asked about the VR controllers", item("VR controllers") != null)
	hands.right.trigger = 1.0
	check("a trigger says them", await until(func() -> bool: return menu.page == "list") and main.ui.app("fly_with") == "quest", [menu.page, main.ui.app("fly_with")])
	hands.right.trigger = 0.0
	await settle()
	check("the first time by the Easy controls", main.easy.on())
	check("a way to quit", item("Quit") != null)
	# Turned to something else in the room since, they ask for a flight
	sit(Vector3(0.2, 1.3, 0.2), 20.0)
	await until(func() -> bool: return off().y > 40.0)
	await press("Fly")
	check("Fly pressed with the beam", not menu.is_open and not menu.home, [menu.page, menu.home])
	check("the flight begins the way they look", await until(centered), off())


func flight() -> void:
	var ahead: Vector3 = -main.camera.global_transform.basis.z.normalized()
	aim_right(Transform3D(Basis(), Vector3(0.2, -0.3, -0.3)))
	await settle()
	hands.right.force = 0.5
	var on := func() -> bool: return main.map.velocity().length() > 0.0 and main.map.velocity().normalized().dot(ahead) > 0.95
	check("a grip pushes the way the hand points", await until(on), main.map.velocity())
	hands.right.force = 0.0
	await settle()
	hands.left.b = true
	check("the left hand's B opens the menu", await until(func() -> bool: return menu.is_open), menu.is_open)
	check("the flight waits under it", get_tree().paused)
	hands.left.b = false
	await settle()
	hands.left.b = true
	check("and shuts it", await until(func() -> bool: return not menu.is_open) and not get_tree().paused, menu.is_open)
	hands.left.b = false
	await settle()
