extends Node
## A pilot followed (the spectator view) who has gone many levels straight down, or up, between two of the states that
## came (some lost, or late): main.gd --test=res://tests/follow_jump.gd --map=<a flat surface map> --built-floor, its
## floor drawn by its built levels, headless. The drone stands still on either side of it, so every level drawn after it
## is to be built round the point below the drone. Its meters being the bigger of the two states', such a jump was taken
## for flown, over a part of its bigger self's height: a flight of thousands of its new heights a second, that far ahead
## of which the levels were built, till it had died down: no floor below the drone for some half a second.
## The states are the map's own as it starts, nearer the floor by DEEPER, as is the drone's size, and ASIDE along it.
## Prints "JUMPED PASS" or what's NOT so and FAIL.

const DEEPER := pow(2.0, -40.0)
const ASIDE := 0.5
## Low enough for a jump of its own height to be under 10 of its meters (it starts at just that)
const BIGGER := 1.25
const LONGEST := 60.0
## The farthest from below the drone a level's middle may be (of the drone's height)
const OFF := 0.01
## 2^63, a float's sign among its bits: its tens and its ones
const SIGN_TENS := 922337203685477580
const SIGN_ONES := 8

var main: Node
var failures := 0


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func check(what: String, ok: bool, got = null) -> void:
	print("JUMPED %s: %s%s" % ["ok" if ok else "NOT", what, "" if ok else " (got %s)" % [got]])
	if not ok:
		failures += 1


## A state as JSON gives it back, its whole numbers whole again (they're refused as 1.0)
func whole(value):
	if value is Dictionary:
		for key in value:
			value[key] = whole(value[key])
	elif value is Array:
		return value.map(whole)
	elif value is float:
		return int(value)
	return value


## The state with the drone k times as high and as big, and aside
func at(state: Dictionary, k: float, aside: float) -> Dictionary:
	var out := state.duplicate(true)
	var drone: Dictionary = out["drone"]
	var times := func(text: String, by: float) -> String: return String.num_scientific(by * float(text))
	drone["position"][0] = String.num(float(drone["position"][0]) + aside)
	drone["position"][2] = times.call(drone["position"][2], k)
	drone["scale"] = times.call(drone["scale"], BIGGER * k)
	drone["clip"] = drone["clip"].map(times.bind(k))
	return out


## A float from its 64 bits, a text of their number. (A number in JSON is a float to Godot: its last digits went, and a
## negative float's, more than an int holds, was no number on an ARM chip and 0 on an Intel one, till 1 January 2027)
func from_bits(bits: String) -> float:
	# (the sign is the highest bit, 2^63, taken off by tens and ones: whole it's too big)
	var tens := bits.left(-1).to_int()
	var ones := bits.right(1).to_int()
	var negative := tens > SIGN_TENS or (tens == SIGN_TENS and ones >= SIGN_ONES)
	var bytes := PackedByteArray()
	bytes.resize(8)
	bytes.encode_s64(0, (tens - SIGN_TENS) * 10 + ones - SIGN_ONES if negative else tens * 10 + ones)
	return -bytes.decode_double(0) if negative else bytes.decode_double(0)


## How far the middle of the level drawn that's farthest off is from below the drone (of its height), and how many are
## drawn
func farthest() -> Array:
	# (the numbers in its lists, each a float's 64 bits, as texts: from_bits())
	var listed := RegEx.create_from_string("(?<=[\\[,])(\\d+)(?=[,\\]])")
	var drawn: Dictionary = JSON.parse_string(listed.sub(main.map.levels_drawn(), "\"$1\"", true))
	var below: Array = drawn["camera"].map(from_bits)
	var most := 0.0
	var count := 0
	for level in drawn["drawn"]:
		if level.has("built"):
			count += 1
			var middle: Array = level["built"]["center"].map(from_bits)
			# (taken apart as float64s: a Vector2 holds float32s)
			most = maxf(most, Vector2(middle[0] - below[0], middle[1] - below[1]).length() / main.map.height())
	return [most, count]


## The state followed frame by frame till all that's to be drawn is: how far off the levels drawn were at most from
## its second frame on (the first still draws the last state's), and how many were drawn at the end
func follow(state: Dictionary) -> Array:
	var text := JSON.stringify(state)
	var end := Time.get_ticks_msec() + int(1000.0 * LONGEST)
	var most := 0.0
	var frame := 0
	while Time.get_ticks_msec() < end:
		var error: String = main.map.follow(text)
		if error != "":
			check("the state is followed", false, error)
			return [INF, 0]
		main.map.fly_controls(PackedFloat64Array(), {}, 1.0 / 72.0)
		frame += 1
		if frame > 2:
			var now := farthest()
			most = maxf(most, now[0])
			if now[1] > 0 and main.map.caught_up():
				return [most, now[1]]
		await get_tree().process_frame
	return [most, -1]


func run() -> void:
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	var state: Dictionary = whole(JSON.parse_string(main.map.flight_state()))
	# (the states are this test's to give)
	main.set_process(false)
	main.camera.set_process(false)
	var high := at(state, 1.0, 0.0)
	var low := at(state, DEEPER, ASIDE)
	for step in [["as it starts", high], ["40 levels straight down", low], ["40 levels straight up", high]]:
		var seen: Array = await follow(step[1])
		check("%s: all of its levels are drawn" % step[0], seen[1] > 0, seen[1])
		check("%s: each is built round the point below the drone" % step[0], seen[0] < OFF, "%s heights off" % seen[0])
	print("JUMPED %s" % ("PASS" if failures == 0 else "FAIL"))
	get_tree().quit(0 if failures == 0 else 1)
