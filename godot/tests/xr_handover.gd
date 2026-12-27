extends Node
## The Quest controllers and the head as the controls change hands (helm.gd), in the headset or its stand-in (main.gd
## --test=res://tests/xr_handover.gd, a test's own profile), the hands and the head the test's own: the panel opened with the
## throttle's grip and a trigger squeezed and the beam on it, which grabs and clicks nothing till they're let go and
## squeezed anew; a map picked in it, not pushed by the flight before; B shutting it, not the flight's next map; and with
## Head Moves Drone, a pause in which the head moves about in a world that stands still, the drone going to where the
## head is as the flight goes on. Prints each step and "XR HANDOVER PASS" or FAIL.

var main
var xr
var failures := 0


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	run.call_deferred()


func check(what: String, ok: bool, got = null) -> void:
	print("XR HANDOVER %s: %s%s" % ["ok" if ok else "NOT", what, "" if ok else " (got %s)" % [got]])
	if not ok:
		failures += 1


func wait(seconds: float) -> void:
	var until := Time.get_ticks_msec() + seconds * 1000.0
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame


func frames(n: int) -> void:
	for i in range(n):
		await get_tree().process_frame


func squeeze(grip: float, trigger: float) -> void:
	xr.test_grip = {"left": 0.0, "right": grip}
	xr.test_pull = {"left": 0.0, "right": trigger}
	await frames(4)


func press(id: String) -> void:
	xr.test_inputs = {id: true}
	await frames(4)
	xr.test_inputs = {id: false}
	await frames(4)


## A controller of the test's own, held still
func stand_in() -> XRController3D:
	var hand := XRController3D.new()
	hand.tracker = &"none"
	xr.origin.add_child(hand)
	return hand


## Both held beside the head, pointing at the middle of the panel, were it opened now. The made-up headset's head sways,
## and the panel opens in front of it: aimed at where it had opened before, on a slow machine the beam missed it now and
## then, and nothing was grabbed or clicked (25 December 2026)
func aim() -> void:
	xr.place_front()
	for hand: XRController3D in [xr.left, xr.right]:
		var aside := -0.15 if hand == xr.left else 0.15
		var at: Vector3 = xr.head.transform.origin + xr.head.transform.basis * Vector3(aside, -0.35, -0.15)
		hand.transform = Transform3D(Basis.looking_at(xr.panel_place.origin - at, Vector3.UP), at)


func thrust():
	return main.camera.extra.get("thrust")


func run() -> void:
	await wait(6.0)
	xr = main.xr
	var ui = main.ui
	ui.change("app", "controls", "pilot")
	ui.change("app", "fly_with", "quest")
	ui.change("app", "quest_throttle", "pointed")
	ui.change("drone_physics", "gravity", 0.0)
	ui.change("control_settings", "auto_scale", false)
	ui.change("control_settings", "select_nearest", false)
	xr.test_tracked = true
	xr.test_touch = {"left": true, "right": true}
	await squeeze(0.0, 0.0)
	xr.set_panel(true)
	await wait(0.5)
	xr.left = stand_in()
	xr.right = stand_in()
	xr.set_panel(false)
	await frames(4)

	# The panel opened with the throttle's hand squeezed, and pointing at it
	await squeeze(1.0, 1.0)
	var on = thrust()
	check("a grip and a trigger squeezed: the throttle", on != null and on > 60.0, on)
	aim()
	await press("menu")
	check("the panel open, the beam on it", ui.is_open and xr.cursor.visible, [ui.is_open, xr.pointed])
	check("the grip still squeezed doesn't grab it", not xr.grabbing)
	check("the trigger still pulled clicks nothing", not xr.pressing)
	check("and the flight goes on as it was", thrust() == on, [on, thrust()])
	await squeeze(0.0, 0.0)
	check("both let go: the flight goes on all the same", thrust() == on, [on, thrust()])
	await squeeze(1.0, 0.0)
	check("the grip squeezed anew grabs it", xr.grabbing)
	await squeeze(0.0, 0.0)
	check("and lets it go", not xr.grabbing)
	await squeeze(0.0, 1.0)
	check("the trigger pulled anew clicks", xr.pressing)
	await squeeze(0.0, 0.0)
	check("and lets go", not xr.pressing)

	# Another flight picked in it
	main.load_map(main.map_path)
	await frames(4)
	while main.load_hold >= 0.0:
		await get_tree().process_frame
	await frames(8)
	check("a map picked in the panel begins with no throttle on", ui.is_open and thrust() == null, [ui.is_open, main.camera.extra])

	# B shuts the panel, and isn't the next map's press
	var loads: int = main.loads
	xr.test_inputs = {"b": true}
	await frames(10)
	check("B shuts the panel, and held on it flies no other map", not ui.is_open and main.loads == loads, [ui.is_open, main.loads - loads])
	xr.test_inputs = {"b": false}
	await frames(4)

	# Head Moves Drone, paused
	xr.test_follow = Vector3.ZERO
	ui.change("app", "head_moves_drone", true)
	# (where the drone is, is told by the horizon's down)
	ui.change("control_settings", "horizon", true)
	await frames(6)
	ui.set_open(true)
	ui.pause()
	await frames(4)
	var stood: Vector3 = xr.origin.global_transform.origin
	var before: Vector3 = main.map.horizon_down()
	for i in range(8):
		xr.test_follow += Vector3(0.1, 0.0, 0.0)
		await frames(2)
	await frames(4)
	check("paused, the head steps 0.8 m aside: the world stands still", xr.origin.global_transform.origin.distance_to(stood) < 1e-4, xr.origin.global_transform.origin - stood)
	ui.pause_button.button_pressed = false
	get_tree().paused = false
	await frames(8)
	var went: float = (main.map.horizon_down() - before).length() / main.map.drone_scale()
	check("flown on, the drone goes to where the head is", absf(went - 0.8) < 0.05, went)
	check("and the view is as it was", absf(xr.origin.global_transform.origin.distance_to(stood) - 0.8) < 0.01, xr.origin.global_transform.origin - stood)
	xr.test_follow = null
	ui.change("app", "head_moves_drone", false)
	xr.set_panel(false)
	# (the last lines are lost if the app quits as it prints them)
	await wait(1.0)
	print("XR HANDOVER %s" % ("PASS" if failures == 0 else "FAIL (%d)" % failures))
	await wait(1.0)
