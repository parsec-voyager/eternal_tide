extends Node
## A recorded flight followed to its end (main.gd --spectator --replay-state=<a flight's log> --flight-log
## --test=res://tests/replay_end.gd: tools/flights.sh replay): nothing is measured here, the run's own flight log is
## (main.gd's, read by tools/flight_report.py); this ends the run once the replay has, prints REPLAY DONE and quits.
## It prints with it what the frame's questions of a smooth chart cost over the run (a surface map's tick_cost(): asked
## again for what the chart's trees lacked, waiting for the supplier's lock, the supplier's giving), and a substitution
## floor's rung cuts by the world's level (REPLAY RUNGS): the log has a tick's parts only for a frame whose scripts ran
## over 20 ms.

var main: Node
var waited := 0.0
## The frame's supplier work summed over the replay: retries, ms waited for the lock, ms given, and the most of a tick
var asked := {"retries": 0, "lock_wait": 0.0, "give": 0.0, "most": 0.0}
## A substitution floor's ticks that cut rungs, by the world's level then: [ticks, ms in all, the longest, ticks over 4 ms]
var rungs := {}


func _ready() -> void:
	main = get_parent()


func _process(_delta: float) -> void:
	var camera = main.camera
	if camera == null or camera.replay_states.is_empty():
		# (no states to follow: the file isn't there, or isn't a flight's)
		waited += _delta
		if waited > 10.0:
			print("REPLAY FAIL: no states to follow")
			print("XR REPLAY FAIL")
			set_process(false)
			get_tree().quit()
		return
	var map = main.map
	if map != null and map.has_method("tick_cost"):
		var cost: Dictionary = map.tick_cost()
		asked["retries"] += int(cost.get("retries", 0))
		asked["lock_wait"] += cost.get("lock_wait", 0.0)
		asked["give"] += cost.get("give", 0.0)
		asked["most"] = maxf(asked["most"], cost.get("lock_wait", 0.0) + cost.get("give", 0.0))
		var cut: float = cost.get("sub_rungs", 0.0)
		if cut > 0.0:
			var n: int = map.trace().get_slice(" ", 1).to_int()
			var at: Array = rungs.get(n, [0, 0.0, 0.0, 0])
			rungs[n] = [at[0] + 1, at[1] + cut, maxf(at[2], cut), at[3] + int(cut > 4.0)]
	if camera.replayed > camera.replay_end() + 1.0:
		print("REPLAY DONE: %d states over %.1f s followed" % [camera.replay_states.size(), camera.replay_end()])
		print("REPLAY ASKED: the frame's questions asked again %d times, %.1f ms waiting for the supplier, %.1f ms giving, the most in a tick %.1f ms" % [asked["retries"], asked["lock_wait"], asked["give"], asked["most"]])
		var by_level := PackedStringArray()
		var levels := rungs.keys()
		levels.sort()
		for n in levels:
			var at: Array = rungs[n]
			by_level.append("n %d %d ticks %.1f ms (longest %.1f, %d over 4)" % [n, at[0], at[1], at[2], at[3]])
		print("REPLAY RUNGS: the ticks that cut rungs, by the world's level: " + ("none" if by_level.is_empty() else "; ".join(by_level)))
		print("XR REPLAY DONE")
		set_process(false)
		get_tree().quit()
