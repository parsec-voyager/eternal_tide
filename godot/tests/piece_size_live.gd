extends Node
## Piece Size changed in flight (main.gd --map=<a map with frames> --test=res://tests/piece_size_live.gd --profile=<a
## test's own> [--descend=<frames>], in a window): the drone held still (or first taken down toward the surface for
## --descend frames: see below), then Piece Size set as the panel sets it (ui.change(): main.gd's app_changed, the
## map's set_piece_px()) to 36, 72, 36 and 18 pixels, each held till the frames have built what it wants (the
## builder's queue empty and the pieces steady for a second, at most SETTLE_MOST s). What a size wants is the pieces
## there'd be without the device's ceiling (frames_drawn()'s "unbudgeted": the ceiling binds on a big map, and what's
## drawn then stays at it while the reach shrinks): twice the size about a quarter of them (each level built out half
## as far; at most FEWER_MOST), half the size about four times (at least MORE_LEAST); back at 36, the pieces drawn it
## had (within BACK_SHARE). PIECESIZE PASS if so and each size settled, else FAIL. The code review's test gap (16
## December 2026): the setting was only ever flown at its default.
##
## (--descend: held still after a dive. On a girih map a build's reach was in its nearest corner's steps, and one
## built round another corner than a still start's had some 30% fewer pieces at the same spot (the smooth Darb
## torus: 6,815 against 9,660), found by this test, 17 December 2026; measured in the mean edge since, 10,291 against
## 10,272.)

const Args := preload("res://args.gd")
const SIZES := [36, 72, 36, 18]
## The longest a size may take to settle (s)
const SETTLE_MOST := 30.0
## Twice the size: at most this share of the pieces wanted (a quarter but for the whole levels, the same at any size:
## after a dive on the smooth Darb torus 0.40)
const FEWER_MOST := 0.5
## Half the size: at least this many times the pieces wanted
const MORE_LEAST := 2.5
## Back at a size it had: the pieces drawn within this share of what they were
const BACK_SHARE := 0.15

var main: Node
var descend := 0


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--descend="):
			descend = int(argument.trim_prefix("--descend="))
	run.call_deferred()


## The frames now: pieces drawn, pieces wanted without the ceiling, the builds asked and not yet taken in (frames_drawn())
func frames_now() -> Array:
	var drawn = JSON.parse_string(String(main.map.frames_drawn()))
	if not drawn is Dictionary:
		return [-1, -1.0, 0]
	return [int(drawn.get("pieces", -1)), float(drawn.get("unbudgeted", -1.0)), int(drawn.get("asked", 0))]


func run() -> void:
	main.camera.set_process(false)
	main.gamepad.set_process(false)
	var map = main.map
	for i in range(60):
		map.fly_controls(PackedFloat64Array(), {}, 1.0 / 60.0)
		await get_tree().process_frame
	var up: Vector3 = map.up()
	for f in range(descend):
		map.fly(-up * 0.01 * map.height(), 1.0 / 60.0)
		await get_tree().process_frame
	var had := []
	var slow := 0
	for px in SIZES:
		main.ui.change("app", "piece_px", px)
		var began := Time.get_ticks_msec()
		var steady_since := began
		var last := []
		while true:
			await get_tree().process_frame
			var now := Time.get_ticks_msec()
			var seen := frames_now()
			if last.is_empty() or seen[0] != last[0] or seen[2] > 0:
				steady_since = now
			last = seen
			if now - steady_since >= 1000:
				break
			if now - began > SETTLE_MOST * 1000.0:
				slow += 1
				break
		print("PIECESIZE %d px: %d pieces (%d without the ceiling), settled in %.1f s" % [px, last[0], int(last[1]), (Time.get_ticks_msec() - began) / 1000.0])
		had.append(last)
	var wanted: Array = had.map(func(h): return h[1])
	var ok: bool = had[0][0] > 0 and wanted[0] > 0.0 and slow == 0
	ok = ok and wanted[1] <= FEWER_MOST * wanted[0]
	ok = ok and wanted[3] >= MORE_LEAST * wanted[2]
	ok = ok and absf(had[2][0] - had[0][0]) <= BACK_SHARE * had[0][0]
	print("PIECESIZE %d sizes unsettled after %d s; at 36, 72, 36, 18 px the pieces wanted %s, drawn %s" % [slow, int(SETTLE_MOST), str(wanted.map(func(w): return int(w))), str(had.map(func(h): return h[0]))])
	print("PIECESIZE PASS" if ok else "PIECESIZE FAIL")
	get_tree().quit()
