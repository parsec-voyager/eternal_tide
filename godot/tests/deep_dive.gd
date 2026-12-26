extends Node
## The autopilot's dive goes on however far down it is (main.gd --map=<a map made of copies, or a solid fractal>
## --test=res://tests/deep_dive.gd --autopilot=<longer than it takes> --dive=8 --down=<decades> --profile=<a test's own>,
## --headless too): down it goes --down= decades, the way to the nearest surface a number all along, and never slower than
## LEAST. The trees and the forest stopped at 160 decades by a leaf's edge, and at 309, where the smallest float ends,
## for good (26 December 2026). Prints DEEP DIVE PASS or FAIL.

const Args := preload("res://args.gd")
## The least it dives in so many seconds (decades)
const LEAST := 1.0
const SECONDS := 2.0

var main: Node
var down := 330.0


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--down="):
			down = float(argument.trim_prefix("--down="))
	run.call_deferred()


func run() -> void:
	while main.map == null or main.load_hold >= 0.0 or main.map.height() <= 0.0:
		await get_tree().process_frame
	var began: float = main.map.zoom()
	var deepest := 0.0
	var before := 0.0
	var flown := 0.0
	var since := 0.0
	var problem := ""
	while deepest < down and problem == "":
		await get_tree().process_frame
		var delta := get_process_delta_time()
		flown += delta
		since += delta
		var height: float = main.map.height()
		var at: float = absf(main.map.zoom() - began)
		if not is_finite(height) or height <= 0.0 or not is_finite(at):
			problem = "the nearest surface is %s off" % height
		deepest = maxf(deepest, at) if is_finite(at) else deepest
		if since > SECONDS:
			if deepest - before < LEAST:
				problem = "only %.2f decades in the last %.1f s" % [deepest - before, since]
			before = deepest
			since = 0.0
	print("DEEP DIVE %s: %.1f decades down of %.0f in %.1f s%s" % ["PASS" if problem == "" else "FAIL", deepest, down, flown, "" if problem == "" else ": " + problem])
	get_tree().quit(0 if problem == "" else 1)
