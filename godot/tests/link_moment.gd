extends SceneTree
## A spectator is shown the pilot's flight, its head's turn and the view it asks for as they were at one moment (godot
## --headless --path godot --script res://tests/link_moment.gd): four packets a tenth of a second apart, the head turned a
## bit more in each and another view asked for in the third, looked at from before the first to after the last. Prints a
## LINK MOMENT line a check, and LINK MOMENT PASS or FAIL. (Till 28 December 2026 the head and the view were a packet ahead
## of the drone, and by as many as had come where they came all at once.)

const GAP := 0.1
const TURNS := [0.0, 0.4, 0.8, 1.2]
const VIEWS := [0, 0, 2, 2]

var failed := 0
var link: Node


func check(passed: bool, text: String) -> void:
	failed += 0 if passed else 1
	print("LINK MOMENT %s: %s" % ["ok" if passed else "NOT", text])


## The four packets come, in an instant, and what's shown so long (s) after the first was sent
func shown_at(at: float) -> String:
	link.history.clear()
	link.offsets = PackedFloat64Array([0.0])
	link.update = 0.0
	for k in 4:
		var turn := Quaternion(Vector3.UP, TURNS[k])
		link.history.append([100.0 + GAP * k, "state %d" % k, {"view": VIEWS[k], "head": [turn.x, turn.y, turn.z, turn.w]}])
	link.state = "state 3"
	link.started = 100.0
	link.clock = at
	return link.shown()


## The head's turn shown (radians), and the view asked for
func own() -> Array:
	var head: Array = link.extras["head"]
	return [Quaternion(head[0], head[1], head[2], head[3]).get_angle(), link.extras["view"]]


func so(at: float, turn: float, view: int, text: String) -> void:
	var now := own()
	check(is_equal_approx(now[0], turn) and now[1] == view, "%s (at %.2f s): the head turned %.2f for %.2f, the view asked for %s for %d" % [text, at, now[0], turn, now[1], view])


func _init() -> void:
	link = load("res://link.gd").new()
	check(shown_at(-0.05) == "state 0", "all newer than the moment: the first state")
	so(-0.05, TURNS[0], VIEWS[0], "and its own line")
	shown_at(0.05)
	so(0.05, 0.2, 0, "halfway to the second")
	shown_at(0.175)
	so(0.175, 0.7, 0, "three quarters to the third, which asks for another view")
	shown_at(0.201)
	so(0.201, 0.804, 2, "the third come to")
	check(shown_at(0.5) == "state 3", "past the last: its state")
	so(0.5, TURNS[3], VIEWS[3], "and its own line")
	link.raw = true
	check(shown_at(0.05) == "state 3", "--link-raw: the newest as it comes")
	so(0.05, TURNS[3], VIEWS[3], "and its own line")
	link.free()
	print("LINK MOMENT %s" % ("PASS" if failed == 0 else "FAIL (%d)" % failed))
	quit(0 if failed == 0 else 1)
