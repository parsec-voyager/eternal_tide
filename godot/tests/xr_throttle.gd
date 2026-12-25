extends Node
## The Quest controllers' throttle as thirds of the full thrust (main.gd --test=res://tests/xr_throttle.gd via
## user://launch_args, in the headset; a test's own profile): Fly With the Quest controllers, the grips and triggers
## squeezed by the test (xr.gd's test_grip and test_pull). With the throttle Forward and back, the right grip alone is 33
## newtons forward, with a trigger 67, with both 100, whatever the map's Maximum Thrust (set to 10 here); half squeezed,
## half of its third; the left grip, 33 back; a trigger with no grip, nothing. Pointed, either grip is 33 the way its
## controller points as the headset tracks it, and with the panel opened the flight goes on that way (which hand points,
## the triggers' share and the flight itself are tests/pointed_throttle.gd's, on the desktop). And the panel's Throttle
## section (Maximum Thrust) is hidden while the controllers fly, shown for a radio. "XR THROTTLE PASS" or FAIL.

const Bindings := preload("res://bindings.gd")

var main
var failures := 0


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	run.call_deferred()


func wait(seconds: float) -> void:
	var until := Time.get_ticks_msec() + seconds * 1000.0
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame


func check(what: String, ok: bool, got = null) -> void:
	print("XR THROTTLE %s: %s%s" % ["ok" if ok else "NOT", what, "" if ok else " (got %s)" % [got]])
	if not ok:
		failures += 1


func near(value, wanted: float) -> bool:
	return value != null and absf(float(value) - wanted) < 0.01


## The thrust the controllers ask for with these squeezes (newtons; null: none)
func thrust(grips: Dictionary, pulls: Dictionary):
	main.xr.test_grip = {"left": grips.get("left", 0.0), "right": grips.get("right", 0.0)}
	main.xr.test_pull = {"left": pulls.get("left", 0.0), "right": pulls.get("right", 0.0)}
	await wait(0.3)
	return main.camera.extra.get("thrust")


## Whether the thrust is pointed as a controller is now (within 5 degrees: in a hand, it moves between two frames)
func pointed_as(hand: XRController3D) -> bool:
	var extra: Dictionary = main.camera.extra
	var way := Vector3(extra.get("thrust_x", 0.0), extra.get("thrust_y", 0.0), extra.get("thrust_z", 0.0))
	return way != Vector3.ZERO and way.angle_to(-hand.transform.basis.z) < deg_to_rad(5.0)


## Whether the panel's Throttle section (the one hidden for a gamepad and others: not the only section with a "!") is
## shown
func throttle_section() -> bool:
	for pair in main.ui.sometimes:
		if String(pair[1]).begins_with("!gamepad"):
			return pair[0].visible
	return false


func run() -> void:
	await wait(6.0)
	var xr = main.xr
	main.ui.change("app", "fly_with", "quest")
	main.ui.change("app", "quest_throttle", "bound")
	main.ui.change("app", "quest_trigger_boost", 100.0)
	main.ui.change("control_settings", "max_thrust", 10.0)
	await wait(0.5)
	var third: float = Bindings.THRUST_FULL / 3.0
	var got = await thrust({"right": 1.0}, {})
	check("the right grip squeezed: a third of the full thrust forward, whatever Maximum Thrust", near(got, third), got)
	check("no throttle share beside it", not main.camera.extra.has("throttle"), main.camera.extra)
	got = await thrust({"right": 1.0}, {"right": 1.0})
	check("with a trigger: two thirds", near(got, 2.0 * third), got)
	got = await thrust({"right": 1.0}, {"right": 1.0, "left": 1.0})
	check("with both: all of it", near(got, Bindings.THRUST_FULL), got)
	got = await thrust({"right": 0.5}, {})
	check("half squeezed: half of its third", near(got, 0.5 * third), got)
	got = await thrust({"left": 1.0}, {})
	check("the left grip: a third back", near(got, -third), got)
	got = await thrust({}, {"right": 1.0})
	check("a trigger with no grip: nothing", got == null, got)
	got = await thrust({}, {})
	check("all let go: nothing", got == null, got)
	main.ui.change("app", "quest_throttle", "pointed")
	for side in ["left", "right"]:
		got = await thrust({side: 1.0}, {})
		check("pointed, the %s grip: a third" % side, near(got, third), got)
		check("the way the %s controller points" % side, pointed_as(xr.get(side)), main.camera.extra)
	xr.set_panel(true)
	await wait(1.0)
	got = await thrust({}, {})
	check("let go with the panel open: the flight goes on, pointed as it was", near(got, third) and main.camera.extra.has("thrust_x"), main.camera.extra)
	check("the panel's Throttle section is hidden while the Quest controllers fly", not throttle_section(), throttle_section())
	main.ui.change("app", "fly_with", "joypad")
	await wait(0.5)
	check("and shown for a radio", throttle_section(), throttle_section())
	main.ui.change("app", "fly_with", "quest")
	xr.set_panel(false)
	xr.test_grip = {}
	xr.test_pull = {}
	# (the last lines are lost if the app quits as it prints them)
	await wait(1.0)
	print("XR THROTTLE %s" % ("PASS" if failures == 0 else "FAIL (%d)" % failures))
	await wait(1.0)
