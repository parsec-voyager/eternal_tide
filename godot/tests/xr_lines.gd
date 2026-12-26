extends Node
## What Blender's cavity and outlines cost the headset, whose solid things' materials draw them (main.gd's own_lines()):
## off, the cavity, and both, by turns, ROUNDS times and off again, the map made again in place as each comes on
## (reload.gd). The view held where the map starts, or at a moment of a flight (--spectator --no-link
## --replay-state=<flight> --replay-from=<s> --replay-hold=<s>), SEGMENT s each; or with --dive=<heights a second> the
## autopilot's dive from the start, the same each time, DIVE s of it. "XR GPU <segment>" at each start, for
## tools/gpu_segments.py; "XR LINES <segment>: ..." at each end with its means and long frames (its first SKIP s left
## out). --rounds=<n>, --segment=<s>. XR PASS once every look came on, on the map it should have.

const Args := preload("res://args.gd")

const SETTLE := 10.0
const SEGMENT := 10.0
const DIVE := 18.0
const SKIP := 2.0
const ROUNDS := 2
## The map's to be made again within this long (s)
const REMADE := 40.0
const LOOKS := {"off": [false, false], "cavity": [true, false], "cavity and outlines": [true, true]}

var main
var rounds := ROUNDS
var long := SEGMENT
var dive := 0.0
var failed: Array[String] = []


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--dive="):
			dive = float(argument.trim_prefix("--dive="))
			long = maxf(long, DIVE)
	for argument in Args.user():
		if argument.begins_with("--rounds="):
			rounds = int(argument.trim_prefix("--rounds="))
		elif argument.begins_with("--segment="):
			long = float(argument.trim_prefix("--segment="))
	run.call_deferred()


func wait(seconds: float) -> void:
	var until := Time.get_ticks_msec() + seconds * 1000.0
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame


## The panel's switches set as the look has them, and the map drawn so
func look(name: String) -> void:
	main.ui.change("app", "cavity", LOOKS[name][0])
	main.ui.change("app", "outlines", LOOKS[name][1])
	if dive > 0.0:
		main.camera.autopilot = 0.0
		main.load_map(main.map_path)
	var until := Time.get_ticks_msec() + REMADE * 1000.0
	while main.load_hold >= 0.0 or main.reload.again or main.reload.reading or main.reload.coming != null:
		await get_tree().process_frame
		if Time.get_ticks_msec() > until:
			break
	if main.map.get_meta("own_lines", 0) != (2 if LOOKS[name][1] else 1 if LOOKS[name][0] else 0):
		failed.append("%s didn't come on" % name)
	await wait(1.0 if dive > 0.0 else 3.0)


func segment(name: String, turn: String) -> void:
	await look(name)
	name += turn
	if dive > 0.0:
		main.camera.dive = dive
		main.camera.autopilot = 1.0e9
	print("XR GPU %s" % name)
	await wait(SKIP)
	var view := get_viewport().get_viewport_rid()
	var began := Time.get_ticks_usec()
	var last := began
	var frames := 0
	var late := 0
	var worst := 0.0
	var gpu := 0.0
	var cpu := 0.0
	while Time.get_ticks_usec() < began + (long - SKIP) * 1e6:
		await get_tree().process_frame
		var now := Time.get_ticks_usec()
		worst = maxf(worst, 0.001 * (now - last))
		# (longer than one and a half of the display's, at 72 a second)
		late += int(now - last > 20833)
		last = now
		frames += 1
		gpu += RenderingServer.viewport_get_measured_render_time_gpu(view)
		cpu += RenderingServer.viewport_get_measured_render_time_cpu(view) + RenderingServer.get_frame_setup_time_cpu()
	print("XR LINES %s: %.1f frames a second, %d late (the longest %.1f ms), GPU %.2f ms, drawing's CPU %.2f ms" % [
		name, 1e6 * frames / maxf(last - began, 1.0), late, worst, gpu / maxi(frames, 1), cpu / maxi(frames, 1)])
	main.camera.autopilot = 0.0


func run() -> void:
	main.camera.autopilot = 0.0
	var held: float = main.camera.replay_hold
	while held > 0.0 and main.camera.replayed < held:
		await get_tree().process_frame
	while main.load_hold >= 0.0:
		await get_tree().process_frame
	await wait(SETTLE)
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)
	for turn in range(rounds):
		for name in LOOKS:
			await segment(name, " %d" % (turn + 1))
	await segment("off", ", last")
	print("XR PASS" if failed.is_empty() else "XR FAIL: %s" % ", ".join(failed))
