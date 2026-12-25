extends Node
## A dive filmed over the Earth wrapped onto a shape (main.gd --map=res://maps/<name>.earth.json
## --test=res://tests/shape_dive.gd --dive=<file> --out=<folder>): from outside the whole shape down to one place, then
## level along the ground there. Every picture waits for its tiles, so it takes as long as it takes, however slow the
## machine, and shows what the map looks like, not how fast it streams. <file>, JSON:
##   place: [latitude, longitude, the ground's height (m)], heading: which way it comes in (degrees east of north)
##   from, center: where it starts and what it looks at there (km, the map's axes)
##   near, height: how far short of the place the dive ends and how high (m, the Earth's own), then
##   glide: how far it goes on from there (m)
##   dive, along: seconds of each; fps
## Pictures <out>/f_00000.jpg and on; --only=<n>,<n>... just those (a look before the whole film), --first=<n>: from there
## on (a film that was stopped). (A map of Google's tiles has none here without --tiles=google, a session its owner pays
## for.)

const Args := preload("res://args.gd")
const PATIENCE := 60.0

var main
var out := ""
var dive := {}
var only: Array = []
var frames := 0
var at := 0
var steady := 0
var waited := 0.0
var late := 0
## The place on the shape: where it is, up, the way it comes in, and the ground's scale
var target := []
var up := []
var ahead := []
var scale := 1.0


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--out="):
			out = argument.trim_prefix("--out=")
		elif argument.begins_with("--dive="):
			dive = JSON.parse_string(FileAccess.get_file_as_string(argument.trim_prefix("--dive=")))
		elif argument.begins_with("--only="):
			only = Array(argument.trim_prefix("--only=").split(",")).map(func(x): return int(x))
		elif argument.begins_with("--first="):
			at = int(argument.trim_prefix("--first="))
	DirAccess.make_dir_recursive_absolute(out)
	main.show_text(false)
	main.camera.drone = true
	main.hud.visible = false
	# (waiting for tiles takes no processor from the threads that make them)
	Engine.max_fps = 40
	frames = int((dive["dive"] + dive["along"]) * dive["fps"])
	at = only.pop_front() if not only.is_empty() else at


func _process(delta: float) -> void:
	var map = main.map
	if map == null or not map.has_method("stand"):
		return
	if target.is_empty():
		var p: Array = dive["place"]
		var found: PackedFloat64Array = map.place_at(p[0], p[1], p[2])
		target = Array(found.slice(0, 3))
		up = Array(found.slice(3, 6))
		scale = found[9]
		var north := Array(found.slice(6, 9))
		var turned: float = deg_to_rad(dive["heading"])
		ahead = plus(times(north, cos(turned)), times(cross(north, up), sin(turned)))
	# (drawn once it's all in, not while it waits: in software drawing that was most of the time. The loop let go isn't
	# enough: Godot draws a frame whenever textures were made, to send them on)
	draws(false)
	if steady == 0 and waited == 0.0:
		place(map)
		waited = 1e-6
		return
	waited += delta
	steady = steady + 1 if map.settled() else 0
	if steady < 3 and waited < PATIENCE:
		return
	late += int(steady < 3)
	draws(true)
	set_process(false)
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_jpg("%s/f_%05d.jpg" % [out, at], 0.95)
	if at % 20 == 0 or not only.is_empty():
		print("DIVE %d of %d, %d not settled, %.1f s: %s" % [at, frames, late, waited, map.stats()])
	steady = 0
	waited = 0.0
	at = at + 1 if only.is_empty() else only.pop_front()
	if at >= frames or (out != "" and "--only" in " ".join(Args.user()) and only.is_empty()):
		get_tree().quit()
		return
	set_process(true)


func draws(on: bool) -> void:
	RenderingServer.render_loop_enabled = on
	RenderingServer.viewport_set_active(get_viewport().get_viewport_rid(), on)


## The camera for picture `at`: down the dive its distance falls by the same share each second (eased in and out), its way
## to the place swinging from the start's to the end's, its look from the shape's middle to the place
func place(map) -> void:
	var t: float = at / float(dive["fps"])
	var near: float = dive["near"] * scale
	var start := times(dive["from"], 1000.0)
	var first := minus(start, target)
	var far := size(first)
	var s := clampf(t / dive["dive"], 0.0, 1.0)
	# (slow away and slow down: a trapezoid of speed, its ends a seventh each)
	var ramp := 0.14
	var eased := (s * s / (2.0 * ramp) if s < ramp else s - 0.5 * ramp if s < 1.0 - ramp else 1.0 - ramp - (1.0 - s) * (1.0 - s) / (2.0 * ramp)) / (1.0 - ramp)
	var distance := far * pow(near / far, eased)
	var height: float = dive["height"] * scale
	var last := unit(plus(times(ahead, -near), times(up, height)))
	var share := smoothstep(0.0, 1.0, clampf((log(far) - log(distance)) / (log(far) - log(3.0e4 * scale)), 0.0, 1.0))
	var way := unit(plus(times(unit(first), 1.0 - share), times(last, share)))
	var from := plus(target, times(way, distance))
	var looks := smoothstep(0.0, 0.45, eased)
	var to := plus(times(times(dive["center"], 1000.0), 1.0 - looks), times(target, looks))
	var view := unit(minus(to, from))
	# Down at the ground it looks up from the place to a little under the horizon, and goes on level
	var level := unit(plus(ahead, times(up, -0.10)))
	var lift := smoothstep(0.72, 1.0, eased)
	view = unit(plus(times(view, 1.0 - lift), times(level, lift)))
	var on := clampf((t - dive["dive"]) / dive["along"], 0.0, 1.0)
	from = plus(from, times(ahead, dive["glide"] * scale * on * on * (1.5 - 0.5 * on)))
	var above := unit(plus(times([0.0, 0.0, 1.0], 1.0 - share), times(up, share)))
	map.stand(PackedFloat64Array(from), PackedFloat64Array(view), PackedFloat64Array(above))


# (three numbers in float64: Godot's Vector3 is float32, meters off a planet's size)
func plus(a: Array, b: Array) -> Array:
	return [a[0] + b[0], a[1] + b[1], a[2] + b[2]]


func minus(a: Array, b: Array) -> Array:
	return [a[0] - b[0], a[1] - b[1], a[2] - b[2]]


func times(a: Array, s: float) -> Array:
	return [a[0] * s, a[1] * s, a[2] * s]


func cross(a: Array, b: Array) -> Array:
	return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


func size(a: Array) -> float:
	return sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2])


func unit(a: Array) -> Array:
	return times(a, 1.0 / size(a))
