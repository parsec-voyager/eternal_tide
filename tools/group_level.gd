extends Node
## Fast level flight, timed (main.gd --test=<this file's full path> --map=<a surface map> --window --disable-vsync before
## the --, a test's own --profile): ROUNDS times a dive of DIVE s at 3 heights a second, then LEVEL s along the surface at
## 15, in a slow turn: where a level built again once the drone is far aside of it (Levels::due()) builds the most. Every
## frame after the first SKIP s is timed (--rounds=<n>: fewer). Prints "LEVEL SPEED <mean> <99 in 100 under> <longest> ms, tick <mean>, <n> frames".

const Args := preload("res://args.gd")
const ROUNDS := 3
const DIVE := 2.5
const LEVEL := 8.0
const SKIP := 3.0
const DOWN := 20.0

var main: Node
var times := PackedFloat32Array()
var ticks := 0.0
var flown := 0.0
var ahead := Vector3.ZERO
var last := 0


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


## One frame flown: down and along, in heights a second, the view on the way ahead
func fly(down: float, along: float) -> void:
	var delta := minf(get_process_delta_time(), 0.03)
	var map = main.map
	var up: Vector3 = map.up()
	if up == Vector3.ZERO:
		await get_tree().process_frame
		return
	if ahead == Vector3.ZERO:
		ahead = -main.camera.global_transform.basis.z
	ahead = ahead - up * ahead.dot(up)
	if ahead.length() < 0.001:
		ahead = up.cross(Vector3.RIGHT if absf(up.x) < 0.9 else Vector3.UP)
	ahead = ahead.normalized().rotated(up, 0.15 * delta)
	var tilt := deg_to_rad(DOWN)
	main.camera.global_transform.basis = Basis.looking_at(ahead * cos(tilt) - up * sin(tilt), up)
	# (small steps, as a real frame's: the height is asked for again at each)
	map.fly((ahead * along - up * down) * map.height() * delta, delta)
	await get_tree().process_frame
	# (by the clock: Godot's own frame time stops at 150 ms)
	var now := Time.get_ticks_usec()
	var took := (now - last) / 1000.0
	last = now
	flown += delta
	if flown > SKIP:
		times.append(took)
		ticks += float(map.tick_cost().get("total", 0.0))


func run() -> void:
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	main.camera.set_process(false)
	main.gamepad.set_process(false)
	var rounds := ROUNDS
	for argument in Args.user():
		if argument.begins_with("--rounds="):
			rounds = int(argument.trim_prefix("--rounds="))
	for r in range(rounds):
		var until := flown + DIVE
		while flown < until:
			await fly(3.0, 1.0)
		until = flown + LEVEL
		while flown < until:
			await fly(0.0, 15.0)
		print("round %d: %s" % [r + 1, main.map.stats()])
	var sum := 0.0
	for time in times:
		sum += time
	var sorted := times.duplicate()
	sorted.sort()
	var n := times.size()
	print("LEVEL SPEED %.2f %.1f %.1f ms, tick %.2f, %d frames" % [sum / n, sorted[int(0.99 * n)], sorted[-1], ticks / n, n])
	get_tree().quit()
