extends Node
## The free camera flown extremely far out and back (main.gd --map=<a map> --test=res://tests/far_out.gd
## --profile=user://test_profile_far.json, headless too with --fixed-fps 60): up at 8 heights a second for OUT s, past
## where its move, a Vector3, held no more (1e37 map units: the drone's place was no number from then on, and only Back
## to Start helped: the hunt of 23 December 2026), then down again. Its height must be a number all the way, get past
## LEAST_OUT, and come back under BACK. Prints "FAR OUT PASS", or FAIL and why.

const OUT := 16.0
const LEAST_OUT := 1e30
const BACK := 1e10

var main: Node


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


## A dive at rate heights a second (less than 0: a climb) for so many seconds, until the height is under to: whether it
## was a number all along
func fly(rate: float, seconds: float, to: float) -> bool:
	main.camera.dive = rate
	var t := 0.0
	while t < seconds:
		await get_tree().process_frame
		t += main.camera.get_process_delta_time()
		if not is_finite(main.map.height()) or main.map.up() == Vector3.ZERO:
			print("lost %.1f s in: height %s, up %s" % [t, main.map.height(), main.map.up()])
			return false
		if main.map.height() < to:
			break
	return true


func run() -> void:
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	main.camera.drone = false
	main.camera.autopilot = 1e9
	var problems := PackedStringArray()
	if not await fly(-8.0, OUT, 0.0):
		problems.append("the drone's place was lost on the way out")
	else:
		var out: float = main.map.height()
		print("far out: %s map units" % String.num_scientific(out))
		if out < LEAST_OUT:
			problems.append("only %s map units out" % String.num_scientific(out))
		if not await fly(8.0, 2.0 * OUT, BACK):
			problems.append("the drone's place was lost on the way back")
		elif main.map.height() > BACK:
			problems.append("back only to %s map units" % String.num_scientific(main.map.height()))
		else:
			print("back: %s map units" % String.num_scientific(main.map.height()))
	print("FAR OUT ", "PASS" if problems.is_empty() else "FAIL: " + "; ".join(problems))
	get_tree().quit()
