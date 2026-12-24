extends Node
## The settings panel opened and shut many times (main.gd --map=<any> --test=res://tests/xr_shut.gd --profile=<a test's
## own>, in the headset via tools/quest_test.sh, or in the stand-in for one): a layer shut is drawn no more from that
## frame, and hidden only two frames or more after it, as Godot frees its images while the GPU may still draw them
## (xr.gd's hide_layer()). --at-once: hidden at once instead, as it was till 24 December 2026; a headset came through
## that too. --by-menu: opened by the headset's own menu, over a flight with its throttle on, as in xr_menu.gd: the
## flight pauses, the panel comes as the menu goes, and as it's shut the flight goes on. A headset's app lost its
## graphics device just after such a one (23 December 2026, once, the cause unknown). An app that does is gone with no
## verdict: the last "XR SHUT ... times" says how far it came. --times=<n>. Prints XR SHUT PASS or FAIL.

const Args := preload("res://args.gd")
var times := 300

var main
var failures := 0


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	run.call_deferred()


func frames(count: int) -> void:
	for i in range(count):
		await get_tree().process_frame


func run() -> void:
	var xr = main.xr
	if xr == null:
		print("XR SHUT FAIL: no headset")
		get_tree().quit()
		return
	var at_once := "--at-once" in Args.user()
	var by_menu := "--by-menu" in Args.user()
	for argument in Args.user():
		if argument.begins_with("--times="):
			times = int(argument.trim_prefix("--times="))
	await get_tree().create_timer(5.0).timeout
	while main.load_hold >= 0.0:
		await get_tree().process_frame
	if at_once:
		xr.rest = 0
	if by_menu:
		main.ui.change("app", "fly_with", "quest")
		xr.menu_pauses = true
		xr.test_grip = {"right": 1.0}
		await frames(30)
	var openxr = XRServer.find_interface("OpenXR")
	var draws := RandomNumberGenerator.new()
	draws.seed = 1
	for k in range(times):
		if k % 25 == 0:
			print("XR SHUT %d times%s%s" % [k, ", hidden at once" if at_once else "", ", by the menu" if by_menu else ""])
		if by_menu:
			openxr.session_visible.emit()
			await frames(draws.randi_range(2, 20))
			openxr.session_focussed.emit()
			while xr.away:
				await get_tree().process_frame
		else:
			xr.set_panel(true)
		await frames(draws.randi_range(2, 10))
		var shown: bool = xr.panel_layer.visible and xr.panel_view.render_target_update_mode == SubViewport.UPDATE_ALWAYS \
				and get_tree().paused == by_menu
		xr.set_panel(false)
		var stopped: bool = xr.panel_view.render_target_update_mode == SubViewport.UPDATE_DISABLED
		var late := 0
		while xr.panel_layer.visible and late < 10:
			await get_tree().process_frame
			late += 1
		if not (shown and stopped and (late == 0 if at_once else late >= 2 and late <= 4)):
			failures += 1
			print("XR SHUT WRONG: time %d, shown %s, drawn no more %s, hidden %d frames after" % [k, shown, stopped, late])
		await frames(draws.randi_range(1, 6))
		if by_menu:
			# (the grip taken anew, as it does nothing till it's let go)
			xr.test_grip = {"right": 0.0}
			await frames(2)
			xr.test_grip = {"right": 1.0}
			await frames(draws.randi_range(3, 12))
			if get_tree().paused or not main.camera.extra.has("thrust"):
				failures += 1
				print("XR SHUT WRONG: time %d, no flight after: paused %s, %s" % [k, get_tree().paused, main.camera.extra])
	# (opened again before it's hidden, it stays: shut and opened in one frame, and a frame apart)
	for apart in [0, 1]:
		xr.set_panel(true)
		await frames(5)
		xr.set_panel(false)
		await frames(apart)
		xr.set_panel(true)
		await frames(8)
		if not (xr.panel_layer.visible and xr.panel_view.render_target_update_mode == SubViewport.UPDATE_ALWAYS):
			failures += 1
			print("XR SHUT WRONG: opened again %d frames after, it's gone" % apart)
		xr.set_panel(false)
		await frames(8)
	print("XR SHUT %s: %d times" % ["PASS" if failures == 0 else "FAIL (%d)" % failures, times])
	# (the last lines are lost if the app quits as it prints them)
	await get_tree().create_timer(1.0).timeout
	get_tree().quit()
