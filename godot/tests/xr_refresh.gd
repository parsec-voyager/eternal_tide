extends SceneTree
## When the headset is asked for its refresh rate (godot --headless --path godot --script res://tests/xr_refresh.gd): as
## its session begins, the view still black, and not again in flight while the display has that rate, since the asking
## seems to cost a long frame. xr.gd's own two functions run with a made-up OpenXR in place of the headset's, which
## counts what it's asked: a flight of five minutes at 72 Hz; one whose display is at 90 at its first look, asked once
## more; one it goes up to 90 in, hot, which asking doesn't help; a headset that tells no rate; and
## a PC's.
## (Until 26 December 2026 every flight asked at its first second.)
## Prints a REFRESH line a check, and REFRESH PASS or FAIL.

var failed := 0


## OpenXR as xr.gd sees it: the display's rate, and how often another was asked for. A deaf one keeps its own
class Headset:
	var hz := 72.0
	var deaf := false
	var asked := 0
	var display_refresh_rate: float:
		get:
			return hz
		set(value):
			asked += 1
			if not deaf:
				hz = value


func check(right: bool, what: String) -> void:
	print("REFRESH %s: %s" % ["ok" if right else "FAIL", what])
	failed += 0 if right else 1


## xr.gd flown for so many seconds with that headset, at 72 frames a second
func fly(xr: Node, headset: Headset, seconds: float) -> void:
	for k in range(roundi(seconds * 72.0)):
		xr.watch_refresh(1.0 / 72.0, headset)


func _init() -> void:
	var made: GDScript = load("res://xr.gd")

	var xr: Node = made.new()
	xr.pc = false
	var headset := Headset.new()
	xr.ask_refresh(headset)
	check(headset.asked == 1, "asked for its rate as the session begins")
	fly(xr, headset, 300.0)
	check(headset.asked == 1, "a flight at 72 Hz: not asked again (asked %d times in it)" % (headset.asked - 1))
	headset.hz = 90.0
	fly(xr, headset, 60.0)
	check(headset.asked == 1 and xr.refresh == 90.0, "gone up to 90 Hz in flight: seen, not asked")
	xr.free()

	xr = made.new()
	xr.pc = false
	headset = Headset.new()
	headset.hz = 90.0
	headset.deaf = true
	xr.ask_refresh(headset)
	headset.deaf = false
	fly(xr, headset, 60.0)
	check(headset.asked == 2 and xr.refresh == 72.0, "still at 90 Hz at the first look: asked once more (%d in all), and back at 72" % headset.asked)
	xr.free()

	xr = made.new()
	xr.pc = false
	headset = Headset.new()
	headset.hz = 0.0
	xr.ask_refresh(headset)
	fly(xr, headset, 60.0)
	check(headset.asked == 0, "a headset that tells no rate: asked for none")
	xr.free()

	xr = made.new()
	xr.pc = true
	headset = Headset.new()
	headset.hz = 90.0
	fly(xr, headset, 60.0)
	check(headset.asked == 0, "a PC's headset keeps the rate its wearer chose")
	xr.free()

	print("REFRESH %s" % ("PASS" if failed == 0 else "FAIL"))
	quit(0 if failed == 0 else 1)
