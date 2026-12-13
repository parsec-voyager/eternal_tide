extends Node
const Args := preload("res://args.gd")
## A moment of a recorded flight tried again (main.gd --replay-state=<a flight's log> --replay-from=<s> --replay-fly=<s>
## [--fly-for=<s>] --test=res://tests/replay_fly.gd, with --sticks or --controls held, or none): the flight followed to
## there, then flown on by the map (fly.gd's --replay-fly); each tenth of a second after, the drone's scale, place and
## height printed ("FLY t=..."), and "REPLAY FLY DONE" once --fly-for's seconds (3) are flown, or "REPLAY FLY BROKE" at
## the first drone that isn't finite. What a pilot's runaway does from where it began, on this Mac.

var main: Node
var flying := -1.0
var printed := -1.0
var fly_for := 3.0


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--fly-for="):
			fly_for = float(argument.trim_prefix("--fly-for="))


func _process(delta: float) -> void:
	var camera = main.camera
	if camera == null or main.map == null:
		return
	if flying < 0.0:
		if not camera.spectator and camera.replay_fly >= 0.0 and camera.replay_states.is_empty():
			flying = 0.0
		return
	flying += delta
	if flying - printed >= 0.1:
		printed = flying
		var state = JSON.parse_string(main.map.flight_state())
		var drone: Dictionary = state["drone"] if state is Dictionary and state.has("drone") else {}
		var scale := float(drone.get("scale", "nan"))
		var p: Array = drone.get("position", [])
		var at := p.map(func(x): return String.num_scientific(snappedf(float(x), 0.001)))
		print("FLY t=%.2f scale %s position %s height %s world %s" % [flying, String.num_scientific(scale), at,
			String.num_scientific(main.map.height()), str(state.get("world", "")).substr(0, 8) if state is Dictionary else ""])
		if not is_finite(scale) or p.any(func(x): return not is_finite(float(x))):
			print("REPLAY FLY BROKE at %.2f s: %s" % [flying, main.map.stats()])
			set_process(false)
			get_tree().quit()
			return
	if flying > fly_for:
		print("REPLAY FLY DONE: %s" % main.map.stats())
		set_process(false)
		get_tree().quit()
