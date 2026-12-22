extends Node
## The controls under a map's surface with nothing selected (main.gd --map=<a sphere's or the Mandelbrot map>
## --test=res://tests/under_surface.gd --profile=user://test_profile_under.json, headless too with --fixed-fps 60): the
## selection let go (Auto Deselect), the drone put half its height under the surface, then full throttle and yaw for
## FRAMES frames. It must move at least LEAST_MOVED of its lengths and turn at least LEAST_TURNED degrees, as over the
## surface (the height is negative under it, and fly.gd flew the controls only over 0: the hunt of 22 December 2026).
## Prints "UNDER SURFACE PASS", or FAIL and why.

const FRAMES := 20
const LEAST_MOVED := 1.0
const LEAST_TURNED := 20.0

var main: Node


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func wait(frames: int) -> void:
	for i in range(frames):
		await get_tree().process_frame


func drone() -> Dictionary:
	return JSON.parse_string(main.map.flight_state())["drone"]


## The drone's move (its lengths, at the size it started) and turn (degrees) over FRAMES frames of throttle and yaw
func flown() -> Array:
	var a := drone()
	main.camera.extra = {"thrust": 60.0, "yaw": 0.6}
	await wait(FRAMES)
	main.camera.extra = {}
	var b := drone()
	var square := 0.0
	for i in range(3):
		square += pow(float(b["position"][i]) - float(a["position"][i]), 2)
	var same := 0.0
	for i in range(4):
		same += float(a["orientation"][i]) * float(b["orientation"][i])
	return [sqrt(square) / float(a["scale"]), rad_to_deg(2.0 * acos(minf(absf(same), 1.0)))]


func run() -> void:
	while main.map == null or main.load_hold >= 0.0:
		await wait(1)
	await wait(30)
	main.camera.drone = true
	main.map.set_setting("control_settings", "auto_deselect", "true")
	main.map.select_center()
	main.map.click_released()
	await wait(5)
	main.map.fly(-main.map.up() * float(main.map.height()) * 1.5, 0.0)
	await wait(3)
	var problems := PackedStringArray()
	var height: float = main.map.height()
	if main.map.selected_name() != "":
		problems.append("'%s' still selected" % main.map.selected_name())
	if height >= 0.0:
		problems.append("not under the surface: height %s" % height)
	var went: Array = await flown()
	if went[0] < LEAST_MOVED:
		problems.append("moved %.3f of its lengths under the surface" % went[0])
	if went[1] < LEAST_TURNED:
		problems.append("turned %.1f degrees under the surface" % went[1])
	print("under the surface at %.3f: moved %.2f of its lengths, turned %.1f degrees" % [height, went[0], went[1]])
	print("UNDER SURFACE %s" % ("PASS" if problems.is_empty() else "FAIL: " + ", ".join(problems)))
	get_tree().quit()
