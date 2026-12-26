extends Node
## The clip planes as the drone scales, in the headset (main.gd --test=res://tests/xr_clip.gd via user://launch_args):
## after SETTLE s, the scale effect held down, let go, held up, let go (as the triggers would, before fly.gd reads them),
## and every EVERY s a line: the drone's scale, the camera's clip planes, the head's, the world scale, the fog distance,
## and the clip planes and the eyes' offset from the camera in the drone's own meters (constant, as the screen's are,
## unless the lens clip itself is changed). "XR SHOT <n>" at each phase's end for the headset's picture. Then XR CLIP
## PASS if the head's planes (the camera's with no headset) stayed within SAME of what they were as it began while the scale changed by SCALED or more, else
## XR CLIP FAIL and why. The camera's own planes aren't judged in the headset: nothing is drawn with them there, and they're
## set before the frame's render_scale is, so a frame's scaling off while the drone scales (2.6% on 22 December 2026).

const SETTLE := 6.0
const EVERY := 0.25
## The phases: the scale effect's value and how long (s)
const PHASES := [[-1.0, 3.0], [0.0, 2.0], [1.0, 5.0], [0.0, 2.0], [-1.0, 2.0], [0.0, 2.0]]
## The most a plane may stray, a share of itself, and the least the scale is to change (times)
const SAME := 0.01
const SCALED := 3.0
## How much longer than its time a phase is held for the scale to change by that (s): a flight goes on by 0.13 s a frame
## at most, however long the frame took, so on a slow machine (GitHub's, a frame a second while it scales) 5 s of it
## were six frames, and 2.9 times
const HELD_ON := 10.0

var main
var effect := 0.0
## The planes as the first phase began, the most each strayed, and the drone's scale at its least and most
var first := []
var strayed := [0.0, 0.0]
var least := INF
var most := 0.0


func _ready() -> void:
	main = get_parent()
	# After xr.gd's controls (-10), before fly.gd reads them (0)
	process_priority = -5
	run.call_deferred()


func _process(_delta: float) -> void:
	if effect != 0.0:
		main.camera.extra["scale"] = effect


func drone_scale() -> float:
	return main.map.drone_scale() if main.map.has_method("drone_scale") else 1.0


## So many seconds, or longer (HELD_ON) till the drone's scale has changed so many times over since
func wait(seconds: float, times := 1.0) -> void:
	var until := Time.get_ticks_msec() + seconds * 1000.0
	var next := 0.0
	var from := drone_scale()
	var changed := func() -> float: return maxf(drone_scale() / from, from / drone_scale())
	while Time.get_ticks_msec() < until or (changed.call() < times and Time.get_ticks_msec() < until + HELD_ON * 1000.0):
		if Time.get_ticks_msec() >= next:
			next = Time.get_ticks_msec() + EVERY * 1000.0
			report()
		await get_tree().process_frame


## The planes the picture is drawn with: the head's, as xr.gd's place() left them for the last frame
func planes() -> Array:
	var drawing: Camera3D = main.xr.head if main.xr != null else main.camera
	return [drawing.near, drawing.far]


func report() -> void:
	var e := func(x: float) -> String: return String.num_scientific(snappedf(x, 10.0 ** (floor(log(absf(x) + 1e-300) / log(10.0)) - 3)))
	var size := drone_scale()
	var cam: Camera3D = main.camera
	var line := "XR CLIP scale %s | camera %s..%s" % [e.call(size), e.call(cam.near), e.call(cam.far)]
	if main.xr != null:
		var head: XRCamera3D = main.xr.head
		var eyes: Vector3 = head.global_transform.origin - cam.global_transform.origin
		# (The map drawn at render_scale: every plane and the eyes' offset are in drone meters already)
		line += " | head %s..%s drone m | world %s | render %s | eyes off %.3f drone m" % [e.call(head.near), e.call(head.far), e.call(XRServer.world_scale), e.call(main.render_scale), eyes.length()]
	line += " | in drone m %.4f..%.1f | fog %.1f drone m" % [cam.near, cam.far, main.map.fog_distance() * main.render_scale]
	print(line)
	if first.is_empty():
		return
	least = minf(least, size)
	most = maxf(most, size)
	var now := planes()
	for k in range(2):
		strayed[k] = maxf(strayed[k], absf(now[k] / first[k] - 1.0))


func run() -> void:
	# (auto scale off: it holds the drone at its distance's scale, and the effect did nothing)
	main.camera.drone = true
	main.ui.change("control_settings", "auto_scale", false)
	await wait(SETTLE)
	first = planes()
	for k in range(PHASES.size()):
		effect = PHASES[k][0]
		print("XR CLIP phase %d: scale effect %+.0f for %.0f s" % [k, effect, PHASES[k][1]])
		await wait(PHASES[k][1], SCALED if effect != 0.0 else 1.0)
		print("XR SHOT %d" % k)
	effect = 0.0
	var wrong := []
	if most < SCALED * least:
		wrong.append("the scale hardly changed")
	if maxf(strayed[0], strayed[1]) > SAME:
		wrong.append("the planes strayed")
	print("XR CLIP %s: the scale changed %.1f times over, the clip start by %.2f%% at most, the end by %.2f%%" % [
		"PASS" if wrong.is_empty() else "FAIL (%s)" % " and ".join(wrong), most / least, 100.0 * strayed[0], 100.0 * strayed[1]])
	print("XR CLIP DONE")
