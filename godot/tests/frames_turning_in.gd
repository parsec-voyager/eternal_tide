extends Node
## The 3D frames are there as the drone turns back in near a map's top (main.gd --map=<a map with frames>
## --test=res://tests/frames_turning_in.gd --profile=<a test's own>): ROUNDS times it climbs away to HIGH map
## units and comes back at a slant, DOWN heights a second down and ALONG along the surface, for TURN s. The user's headset
## flight of 1 January 2027 over the smooth Darb torus: each build of the level nearest the drone looked through most of
## the torus and landed where the drone had been, and the frames were missing until it slowed down. The frames' own count
## of it (pieces_text(): "behind for ... s"). "TURNING IN PASS", or how long they were behind and FAIL.

const ROUNDS := 5
const HIGH := 200.0
const TURN := 1.5
const DOWN := 1.5
const ALONG := 1.5
## The most of the turns in they may be behind, a share of them (in the cloud 0.03 to 0.1, and 0.33 before it was mended)
const MOST := 0.2

var main: Node


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


## How long the frames have been behind since the map began (s)
func behind() -> float:
	var found := RegEx.create_from_string("behind for ([\\d.]+) s").search(String(main.map.stats()))
	return found.get_string(1).to_float() if found else 0.0


## Flown for so long (s), so many heights a second up and along the surface, or until it's as high as `high`
func fly(time: float, up: float, along: float, high := INF) -> void:
	var map: Node = main.map
	var ahead := Vector3.RIGHT
	var last := Time.get_ticks_usec()
	var left := time
	while left > 0.0 and map.height() < high:
		await get_tree().process_frame
		var now := Time.get_ticks_usec()
		var delta := minf((now - last) / 1e6, 0.05)
		last = now
		left -= delta
		var out: Vector3 = map.up()
		ahead = (ahead - out * ahead.dot(out)).normalized()
		map.fly((out * up + ahead * along) * map.height() * delta, delta)


func run() -> void:
	Engine.max_fps = 72
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	main.camera.set_process(false)
	main.gamepad.set_process(false)
	var late := 0.0
	for turn in range(ROUNDS):
		await fly(10.0, 2.0, 0.0, HIGH)
		await fly(1.0, 0.0, 0.0)
		var before := behind()
		var from: float = main.map.height()
		await fly(TURN, -DOWN, ALONG)
		print("TURNING IN %d: %.0f to %.0f map units high, behind for %.1f s of %.1f | %s" % [turn, from, main.map.height(), behind() - before,
				TURN, String(main.map.stats()).get_slice("frames ", 1).left(200)])
		late += behind() - before
	var passed := late < MOST * ROUNDS * TURN
	print("TURNING IN %s: behind for %.1f s of %.1f" % ["PASS" if passed else "FAIL", late, ROUNDS * TURN])
	get_tree().quit(0 if passed else 1)
