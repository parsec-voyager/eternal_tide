extends Node
## A new map's hold in the headset (main.gd --test=res://tests/xr_load.gd via user://launch_args; main.gd's load_hold:
## hidden over black, not flown, till its first picture is whole, then drawn unseen till its frames come in time). Each
## of MAPS is loaded LOADS times and flown for AFTER s: "XR LOAD <map>" says how long load_map() itself took (no frame
## is drawn in it), how long the map was then made ready off the frame (its loading(): a smooth map's chart), how long
## the hold was after and how long of that it was drawn unseen, the frames drawn in both and the longest, whether the
## map was ever shown or the drone moved in it, whether the view followed a head put aside (xr.gd's test_head: a headset
## on a table doesn't move by itself), and the longest frame of the AFTER s once shown. Then a hold kept on for the
## headset's pictures (one as short as a real one is over before a capture is taken): "XR SHOT load_held" (black, the
## HUD over it), "XR SHOT load_held_panel" (the panel open), "XR SHOT load_shown". XR LOAD PASS if every load_map() was
## under STILL_MOST and every hold ended by the map's surface coming in (not by LOAD_HOLD_MOST), with nothing shown or
## flown in it and the view following.

const MAPS := ["darb_torus_smooth_frames", "knot_smooth", "monkey_penrose_smooth", "plane_penrose_frames", "darb_torus"]
const LOADS := 2
const AFTER := 2.0
## The longest load_map() may stop the frames (ms): in the headset the smooth Darb torus's took 2,540, its chart worked
## out in it, and the others' 200 to 450 (21 December 2026)
const STILL_MOST := 600.0
const ASIDE := Vector3(0.1, 0.0, 0.0)

var main


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


## Whether what's drawn behind the map now is the hold's black
func black() -> bool:
	var drawn: Environment = get_viewport().find_world_3d().environment
	return drawn != null and drawn.background_mode == Environment.BG_COLOR and drawn.background_color == Color.BLACK


## The drone turned so that a headset lying any way (on a table it faces the ceiling) looks where the drone started to
func face() -> void:
	main.camera.basis = main.xr.head.transform.basis.orthonormalized().inverse()


func wait(seconds: float) -> void:
	var until := Time.get_ticks_msec() + seconds * 1000.0
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame


## How far the head is from the drone's camera, in drawn units (drone meters)
func aside() -> float:
	return (main.xr.head.global_position - main.camera.global_position).length()


func run() -> void:
	await wait(3.0)
	var failed := []
	for name in MAPS:
		for i in LOADS:
			if not await one(name):
				failed.append(name)
	if main.xr != null:
		# (the hold's state kept as main.gd made it, its clock stopped: main.gd lets go only while load_hold counts)
		main.load_map("res://maps/%s.json" % MAPS[0])
		main.load_hold = -1.0
		face()
		await wait(3.0)
		print("XR LOAD kept: %s" % ("black" if black() else "NOT black"))
		print("XR SHOT load_held")
		await wait(4.0)
		main.xr.set_panel(true)
		await wait(1.0)
		print("XR SHOT load_held_panel")
		await wait(4.0)
		main.xr.set_panel(false)
		main.hold_load(false)
		await wait(2.0)
		print("XR LOAD let go: %s" % ("black STILL" if black() else "the map's own sky"))
		print("XR SHOT load_shown")
		await wait(4.0)
	print("XR LOAD %s%s" % ["PASS" if failed.is_empty() else "FAIL: ", ", ".join(failed)])
	if main.xr == null:
		get_tree().quit()


func one(name: String) -> bool:
	var asked := Time.get_ticks_usec()
	main.load_map("res://maps/%s.json" % name)
	var loading := (Time.get_ticks_usec() - asked) / 1000.0
	# (the drone's height from the hold's second frame on: before the map's first tick it isn't at its start yet)
	var height := 0.0
	var moved := 0.0
	var frames := 0
	var longest := 0.0
	var held := 0.0
	var shown := false
	var unseen := 0.0
	var dark := true
	var follows := true
	var near := aside() if main.xr != null else 0.0
	var last := Time.get_ticks_usec()
	var readied := 0.0
	var ticked := 0
	while main.load_hold >= 0.0:
		# (drawn unseen in the headset at its end, all black: main.gd's draw_unseen(), held to it by unseen_start.gd)
		if main.unseen < 0.0:
			held = main.load_hold
			shown = shown or main.map.visible
			dark = dark and black()
		else:
			unseen = main.unseen
			dark = dark and main.fog_set["er_fog_distance"] == main.BLACK_FOG["er_fog_distance"] and main.environment.background_energy_multiplier == 0.0
		if ticked == 2:
			height = main.map.height()
		elif ticked > 2:
			moved = maxf(moved, absf(main.map.height() / height - 1.0))
		if main.xr != null:
			main.xr.test_head = ASIDE
		await get_tree().process_frame
		var now := Time.get_ticks_usec()
		longest = maxf(longest, (now - last) / 1000.0)
		last = now
		frames += 1
		# (no tick of the map's while it's still being made ready)
		if main.map.loading():
			readied = (now - asked) / 1.0e6 - loading / 1000.0
		else:
			ticked += 1
		if main.xr != null and frames == 4:
			follows = absf(aside() - near) > 0.01
	var flown := moved > 0.001
	if main.xr != null:
		main.xr.test_head = Vector3.ZERO
	var after := 0.0
	var until := Time.get_ticks_msec() + AFTER * 1000.0
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame
		var now := Time.get_ticks_usec()
		after = maxf(after, (now - last) / 1000.0)
		last = now
	var whole: bool = held < main.LOAD_HOLD_MOST - 0.1
	print("XR LOAD %s: load_map %.0f ms%s, ready in %.2f s more, held %.2f s and drawn unseen %.2f s over %d frames (longest %.0f ms), %s, %s, %s, %s, then longest %.0f ms in %.0f s" % [
		name, loading, "" if loading < STILL_MOST else " (the app STOOD STILL)", readied, held, unseen, frames, longest, "SHOWN in it" if shown else "hidden", "over black" if dark else "NOT over black", "FLOWN in it (height %.2f%% off)" % (moved * 100.0) if flown else "not flown",
		"the view follows" if follows else "the view is STUCK", after, AFTER])
	return loading < STILL_MOST and whole and dark and not shown and not flown and follows
