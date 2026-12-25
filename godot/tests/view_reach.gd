extends Node
## View Reach on and off in flight (main.gd --map=<a map with frames> --test=res://tests/view_reach.gd --profile=<a
## test's own>, at a headset's settings: --pieces-most=, --reach-most=, --pieces-ahead=): the drone taken down LOWER
## halvings of its height and held still, then the panel's switch set off, on and off again, each held till the frames
## have built what it wants (none asked for and the pieces the same for a second, at most SETTLE_MOST s). On, every
## level but those kept whole stands FURTHER times as far out as off or more, and the pieces stay under what's built
## ahead's own ceiling (within OVER of it), while the share the budget leaves the frames round the drone is what it was:
## they're not given up for those far off, as they were with one ceiling for both (a headset's levels then stood no
## further with the switch on, and each was first built out to 4 cells for 9: 25 December 2026). Off again, the reach and
## the pieces it had. VIEW REACH PASS, or FAIL.

const Args := preload("res://args.gd")
const LOWER := 8
const SETTLE_MOST := 30.0
const FURTHER := 1.25
const OVER := 1.1
## A step of the budget's cut (frames.rs's CUT_STEP): the shares may be one apart
const STEP := 1.1

var main: Node
var ahead_most := 0.0


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--pieces-ahead="):
			ahead_most = 1000.0 * float(argument.trim_prefix("--pieces-ahead="))
	run.call_deferred()


## The frames once they've settled: the pieces, the levels' least reach (cells, of those not kept whole), the budget's
## share, and whether they did
func settled() -> Dictionary:
	var began := Time.get_ticks_msec()
	var steady := began
	var pieces := -1
	while true:
		await get_tree().process_frame
		var drawn: Dictionary = JSON.parse_string(String(main.map.frames_drawn()))
		var now := Time.get_ticks_msec()
		if int(drawn["pieces"]) != pieces or int(drawn["asked"]) > 0:
			steady = now
		pieces = int(drawn["pieces"])
		if now - steady >= 1000 or now - began > SETTLE_MOST * 1000.0:
			var reach := INF
			for level in drawn["shown"]:
				if level["radius"] != null:
					reach = minf(reach, level["radius"])
			return {"pieces": pieces, "reach": reach, "share": float(drawn["reach_share"]), "settled": now - steady >= 1000}
	return {}


func run() -> void:
	main.camera.set_process(false)
	main.gamepad.set_process(false)
	var map: Node = main.map
	for i in range(LOWER):
		map.fly(-map.up() * 0.5 * map.height(), 1.0 / 60.0)
		for frame in range(10):
			await get_tree().process_frame
	var had := []
	for on in [false, true, false]:
		main.ui.change("app", "view_reach", on)
		var now: Dictionary = await settled()
		print("VIEW REACH %s: %d pieces, levels %.1f cells out or more, the budget's share %.2f%s" % ["on" if on else "off",
				now["pieces"], now["reach"], now["share"], "" if now["settled"] else ", NOT SETTLED"])
		had.append(now)
	var off: Dictionary = had[0]
	var on: Dictionary = had[1]
	var again: Dictionary = had[2]
	var checks := {
		"settled": had.all(func(now): return now["settled"]),
		"further out": is_finite(on["reach"]) and on["reach"] >= FURTHER * off["reach"],
		"under its ceiling": ahead_most <= 0.0 or on["pieces"] <= OVER * ahead_most,
		"nothing taken from the near ones": on["share"] >= off["share"] / STEP,
		"off as it was": again["reach"] <= STEP * off["reach"] and again["pieces"] <= STEP * STEP * off["pieces"],
	}
	var failed := checks.keys().filter(func(check): return not checks[check])
	print("VIEW REACH PASS" if failed.is_empty() else "VIEW REACH FAIL: not %s" % ", ".join(failed))
	get_tree().quit()
