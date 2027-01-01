extends Node
## View Reach on and off in flight (main.gd --map=<a map with frames> --test=res://tests/view_reach.gd --profile=<a
## test's own>, at a headset's settings: --pieces-most=, --reach-most=, --pieces-ahead=): the drone taken down LOWER
## halvings of its height and held still, then the panel's switch set off, on and off again, each held till the frames
## have built what it wants (none asked for and the pieces the same for a second, at most SETTLE_MOST s). On, every
## level but those kept whole stands FURTHER times as far out as off or more, and the pieces stay under what's built
## ahead's own ceiling (within OVER of it), while the share the budget leaves the frames round the drone is what it was:
## they're not given up for those far off, as they were with one ceiling for both (a headset's levels then stood no
## further with the switch on, and each was first built out to 4 cells for 9: 25 December 2026). Off again, the reach and
## the pieces it had.
##
## Then the drone flies GLIDE seconds along the surface with it off, and as long with it on, looking where it flies: how
## far ahead each level goes on (frames_drawn()'s "stands"), frame by frame. On, a level is nearer than off's mean at
## NEARER of its frames at the most, and what comes at its far edge at once is BATCH cells or less on average: built out
## ahead and drawn whole, up to 12 cells came at once, and just before that it stood nearer than with the switch off (seen
## by the user in the headset, 25 December 2026).
##
## With --opened, at a screen's settings (none of the above), in place of all that: the map opened with the switch off,
## then on, and left alone. Once its frames have settled each level stands as far out as with it off, SHORT cells aside. A
## level built out ahead while the budget still held a fresh map's first builds short, and not wanted ahead any more once
## they had landed, stayed at the edge of the one before till the drone moved: 9 cells of its 32 (1 January 2027, seen by
## pictures of one view that weren't the same). VIEW REACH PASS, or FAIL.

const Args := preload("res://args.gd")
const LOWER := 8
const SETTLE_MOST := 30.0
const FURTHER := 1.25
const OVER := 1.1
## A step of the budget's cut (frames.rs's CUT_STEP): the shares may be one apart
const STEP := 1.1
const GLIDE := 5.0
const SPEED := 1.0
const NEARER := 0.05
const BATCH := 2.0
## An edge that has come this much further between two frames (cells) has had a batch
const CAME := 0.25
const SHORT := 3.0

var main: Node
var ahead_most := 0.0


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--pieces-ahead="):
			ahead_most = 1000.0 * float(argument.trim_prefix("--pieces-ahead="))
	(just_opened if Args.user().has("--opened") else run).call_deferred()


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


## How far out each level stands once the map's opened again, with the switch on or off, and settled (cells)
func opened(on: bool) -> Dictionary:
	main.ui.change("app", "view_reach", on)
	main.load_map(main.map_path)
	await get_tree().process_frame
	while main.load_hold >= 0.0:
		await get_tree().process_frame
	await settled()
	var edges := {}
	var drawn: Dictionary = JSON.parse_string(String(main.map.frames_drawn()))
	for level in drawn["shown"]:
		if level["stands"][0] != null:
			edges[int(level["level"])] = float(level["stands"][0])
	return edges


func just_opened() -> void:
	main.camera.set_process(false)
	main.gamepad.set_process(false)
	var without := await opened(false)
	var with := await opened(true)
	print("VIEW REACH just opened: levels %s cells out, %s with it on" % [without, with])
	var short := without.keys().filter(func(level): return with.get(level, 0.0) < without[level] - SHORT)
	print("VIEW REACH PASS" if short.is_empty() and not without.is_empty() else "VIEW REACH FAIL: levels %s stand short" % [short])
	get_tree().quit()


## GLIDE seconds along the surface: each level's far edge ahead, frame by frame (cells)
func glide() -> Dictionary:
	var map: Node = main.map
	var ahead := Vector3.ZERO
	var edges := {}
	var flown := 0.0
	while flown < GLIDE:
		var up: Vector3 = map.up()
		if ahead == Vector3.ZERO:
			ahead = up.cross(Vector3.RIGHT if absf(up.x) < 0.9 else Vector3.UP)
		ahead = (ahead - up * ahead.dot(up)).normalized()
		main.camera.global_transform.basis = Basis.looking_at((ahead - 0.35 * up).normalized(), up)
		var step := minf(get_process_delta_time(), 0.05)
		map.fly(ahead * SPEED * map.height() * step, step)
		await get_tree().process_frame
		flown += step
		var drawn: Dictionary = JSON.parse_string(String(map.frames_drawn()))
		for level in drawn["shown"]:
			if level["stands"][0] != null:
				edges.get_or_add(int(level["level"]), []).append(float(level["stands"][0]))
	return edges


func mean(of: Array) -> float:
	return of.reduce(func(sum, x): return sum + x, 0.0) / maxf(1.0, of.size())


## What came at once at the levels' far edges, on average (cells)
func batch(edges: Dictionary) -> float:
	var came := []
	for level in edges:
		var edge: Array = edges[level]
		for i in range(1, edge.size()):
			if edge[i] - edge[i - 1] > CAME:
				came.append(edge[i] - edge[i - 1])
	return mean(came)


## The share of the frames at which a level's far edge was nearer than off's was on average
func nearer(off: Dictionary, on: Dictionary) -> float:
	var frames := 0
	var under := 0
	for level in off:
		var usual := mean(off[level])
		for edge in on.get(level, []):
			frames += 1
			under += int(edge < usual)
	return under / maxf(1.0, frames)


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
	var flown := []
	for on in [false, true]:
		main.ui.change("app", "view_reach", on)
		had.append(await settled())
		var edges := await glide()
		print("VIEW REACH %s, flying: %.1f cells came at once, levels %.1f cells ahead" % ["on" if on else "off",
				batch(edges), mean(edges.values().map(mean))])
		flown.append(edges)
	var off: Dictionary = had[0]
	var on: Dictionary = had[1]
	var again: Dictionary = had[2]
	var checks := {
		"settled": had.all(func(now): return now["settled"]),
		"further out": is_finite(on["reach"]) and on["reach"] >= FURTHER * off["reach"],
		"under its ceiling": ahead_most <= 0.0 or on["pieces"] <= OVER * ahead_most,
		"nothing taken from the near ones": on["share"] >= off["share"] / STEP,
		"never nearer, flying": nearer(flown[0], flown[1]) <= NEARER,
		"in small steps": batch(flown[1]) <= BATCH,
		"off as it was": again["reach"] <= STEP * off["reach"] and again["pieces"] <= STEP * STEP * off["pieces"],
	}
	var failed := checks.keys().filter(func(check): return not checks[check])
	print("VIEW REACH PASS" if failed.is_empty() else "VIEW REACH FAIL: not %s" % ", ".join(failed))
	get_tree().quit()
