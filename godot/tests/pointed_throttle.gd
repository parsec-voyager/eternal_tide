extends Node
## The Quest controllers' pointed throttle on the desktop (main.gd --test=res://tests/pointed_throttle.gd, a surface
## map, a test's own profile): xr.gd's own frame run with stand-in controllers in place of the headset's, turned and
## squeezed by the test. Which hand points and how much it gives (the one squeezed first till it lets go, then the
## other, both giving no more than one; the triggers on top, by Trigger Boost), the brake's grip left out, the Forward
## and back throttle as it was; then flown: the drone goes the way the hand points as the view has it, back and
## sideways too, before and after it has turned. "POINTED THROTTLE PASS", or what's NOT so and FAIL.

const Bindings := preload("res://bindings.gd")

var main
var xr
var failures := 0


## Godot's script errors while it runs
class Errors extends Logger:
	var lock := Mutex.new()
	var found := PackedStringArray()

	func _log_error(function: String, file: String, line: int, code: String, rationale: String, _editor_notify: bool,
			error_type: int, _script_backtraces: Array) -> void:
		if error_type == Logger.ERROR_TYPE_SCRIPT:
			lock.lock()
			found.append("%s %s:%d %s %s" % [function, file, line, code, rationale])
			lock.unlock()

	func _log_message(_message: String, _error: bool) -> void:
		pass


var errors := Errors.new()


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func frames(n: int) -> void:
	for i in range(n):
		await get_tree().process_frame


## Some of the flight's time: its steps are 0.01 s, and a small map's frames without a window shorter than one
func fly(seconds: float) -> void:
	while seconds > 0.0:
		await get_tree().process_frame
		seconds -= get_process_delta_time()


func check(what: String, ok: bool, got = null) -> void:
	print("POINTED THROTTLE %s: %s%s" % ["ok" if ok else "NOT", what, "" if ok else " (got %s)" % [got]])
	if not ok:
		failures += 1


## xr.gd with what its frame needs of start()'s, the headset's session and layers left out
func stand_in() -> Node:
	var made = load("res://xr.gd").new()
	made.main = main
	made.binds = Bindings.new(main, "quest_", made.QUEST_CONTROLS)
	made.process_priority = -10
	made.origin = XROrigin3D.new()
	made.head = XRCamera3D.new()
	made.beam = OpenXRCompositionLayerQuad.new()
	made.origin.add_child(made.head)
	made.origin.add_child(made.beam)
	for side in ["left", "right"]:
		var hand := XRController3D.new()
		made.origin.add_child(hand)
		made.set(side, hand)
	add_child(made.origin)
	add_child(made)
	return made


## The hands' grips and triggers ([left, right] each) for a few frames, and the effects the flight is given
func squeeze(grips: Array, pulls := [0.0, 0.0]) -> Dictionary:
	xr.test_grip = {"left": grips[0], "right": grips[1]}
	xr.test_pull = {"left": pulls[0], "right": pulls[1]}
	await frames(3)
	return main.camera.extra


## A hand turned to point a way (the drone camera's axes: right, up, back)
func point(hand: XRController3D, way: Vector3) -> void:
	hand.transform = Transform3D(Basis.looking_at(way, Vector3.UP if absf(way.normalized().y) < 0.9 else Vector3.RIGHT), Vector3(0.2, -0.3, -0.4))


func way_of(effects: Dictionary) -> Vector3:
	return Vector3(effects.get("thrust_x", 0.0), effects.get("thrust_y", 0.0), effects.get("thrust_z", 0.0))


## Whether the effects are this thrust (newtons) that way
func gives(effects: Dictionary, newtons: float, way: Vector3) -> bool:
	return absf(float(effects.get("thrust", 0.0)) - newtons) < 0.01 and way_of(effects).distance_to(way.normalized()) < 1e-5


func run() -> void:
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	OS.add_logger(errors)
	main.ui.change("app", "fly_with", "quest")
	xr = stand_in()
	main.camera.drone = true
	var third: float = Bindings.THRUST_FULL / 3.0
	var full: float = Bindings.THRUST_FULL
	var up := Vector3(0.1, 1.0, -0.2)
	var aside := Vector3(-1.0, 0.2, 0.3)
	point(xr.left, aside)
	point(xr.right, up)
	check("the throttle is pointed unless set otherwise", main.ui.app("quest_throttle") == "pointed", main.ui.app("quest_throttle"))
	var got := await squeeze([0.0, 1.0])
	check("the right grip squeezed: a third of the full thrust the way the right hand points", gives(got, third, up), got)
	got = await squeeze([0.6, 1.0])
	check("the left squeezed too: no more, the right still points", gives(got, third, up), got)
	got = await squeeze([0.6, 0.5])
	check("the right half let go, softer than the left: it still points, half as much", gives(got, 0.5 * third, up), got)
	got = await squeeze([0.6, 0.0])
	check("the right let go: the left points, as much as it's squeezed", gives(got, 0.6 * third, aside), got)
	got = await squeeze([0.6, 1.0])
	check("the right squeezed again: the left still points", gives(got, 0.6 * third, aside), got)
	got = await squeeze([0.0, 0.0])
	check("both let go: nothing", not got.has("thrust") and not got.has("thrust_x"), got)
	got = await squeeze([0.0, 0.0], [1.0, 1.0])
	check("the triggers with no grip: nothing", not got.has("thrust"), got)
	got = await squeeze([1.0, 0.0], [0.0, 1.0])
	check("a grip and the other hand's trigger: two thirds", gives(got, 2.0 * third, aside), got)
	got = await squeeze([1.0, 0.0], [1.0, 1.0])
	check("a grip and both triggers: all of it", gives(got, full, aside), got)
	got = await squeeze([1.0, 1.0], [1.0, 1.0])
	check("the other grip too: still all of it", gives(got, full, aside), got)
	# Trigger Boost changed as it flies: the same full thrust, shared otherwise
	for share in [[0.0, 1.0, 0.0], [50.0, 0.5, 0.25], [300.0, 1.0 / 7.0, 3.0 / 7.0]]:
		main.ui.change("app", "quest_trigger_boost", share[0])
		var alone: float = (await squeeze([1.0, 0.0])).get("thrust", 0.0)
		var with_one: float = (await squeeze([1.0, 0.0], [1.0, 0.0])).get("thrust", 0.0)
		var with_both: float = (await squeeze([1.0, 0.0], [1.0, 1.0])).get("thrust", 0.0)
		check("Trigger Boost %d%%: the grip %d newtons, each trigger %d more" % [share[0], roundi(full * share[1]), roundi(full * share[2])],
			absf(alone - full * share[1]) < 0.01 and absf(with_one - full * (share[1] + share[2])) < 0.01 and absf(with_both - full) < 0.01, [alone, with_one, with_both])
	main.ui.change("app", "quest_trigger_boost", 100.0)
	# A grip that brakes doesn't throttle
	await squeeze([0.0, 0.0])
	main.ui.change("app", "quest_brake", "left_grip")
	got = await squeeze([1.0, 0.0])
	check("the brake's grip brakes and throttles nothing", got.has("brake") and not got.has("thrust"), got)
	got = await squeeze([1.0, 1.0])
	check("the other still points, the brake held", gives(got, third, up), got)
	main.ui.change("app", "quest_brake", "")
	await squeeze([0.0, 0.0])
	# The Forward and back throttle, as it was
	main.ui.change("app", "quest_throttle", "bound")
	got = await squeeze([0.0, 1.0], [1.0, 0.0])
	check("Forward and back: the right grip and a trigger, two thirds forward, pointed nowhere", absf(got.get("thrust", 0.0) - 2.0 * third) < 0.01 and not got.has("thrust_x"), got)
	got = await squeeze([1.0, 0.0])
	check("the left grip: a third back", absf(got.get("thrust", 0.0) + third) < 0.01 and not got.has("thrust_x"), got)
	await squeeze([0.0, 0.0])
	main.ui.change("app", "quest_throttle", "pointed")
	# Flown, with nothing else to push or turn the drone (no gravity, no air, no tidal lock, which turns it and its
	# velocity with the ground it flies over), in a flight mode that has no reverse thrust and the one that has
	main.ui.change("drone_physics", "gravity", 0.0)
	main.ui.change("drone_physics", "air_density", 0.0)
	main.ui.change("control_settings", "auto_brake", false)
	main.ui.change("control_settings", "tidal_lock", false)
	for mode in ["ACRO", "3D"]:
		main.ui.change("control_settings", "flight_mode", mode)
		for turned in [false, true]:
			if turned:
				var was: Basis = main.camera.global_transform.basis.orthonormalized()
				var turn := 0.0
				xr.test_inputs = {"right_x": 0.8, "right_y": -0.5}
				var left := 10.0
				while left > 0.0:
					await get_tree().process_frame
					left -= get_process_delta_time()
					turn = rad_to_deg((main.camera.global_transform.basis.orthonormalized() * was.inverse()).get_rotation_quaternion().get_angle())
					if turn > 40.0:
						break
				xr.test_inputs = {}
				await frames(3)
				check("the sticks turn it (%d degrees)" % turn, turn > 40.0, turn)
			for way in [Vector3.FORWARD, Vector3.BACK, Vector3.RIGHT, Vector3(0.4, -1.0, 0.3)]:
				point(xr.right, way)
				var before: Vector3 = main.map.velocity()
				await squeeze([0.0, 1.0], [0.3, 0.0])
				await fly(0.1)
				await squeeze([0.0, 0.0])
				var gained: Vector3 = main.map.velocity() - before
				var asked: Vector3 = main.camera.global_transform.basis.orthonormalized() * way.normalized()
				var off := rad_to_deg(gained.angle_to(asked)) if gained.length() > 0.0 else 180.0
				check("%s%s: flown %s of the view (%.2f degrees off)" % [mode, ", turned" if turned else "", way, off], off < 0.5, [gained, asked])
	check("no script errors", errors.found.is_empty(), errors.found)
	print("POINTED THROTTLE %s" % ("PASS" if failures == 0 else "FAIL (%d)" % failures))
	await frames(3)
	get_tree().quit()
