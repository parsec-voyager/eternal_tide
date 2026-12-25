extends Node
## Pictures of the Earth wrapped onto a shape (main.gd --map=res://maps/<name>.earth.json --test=res://tests/shape_views.gd):
## --views=<file>: a JSON list of views, each a name and either
##   from, to (km, the map's axes) and optionally up: the whole shape from outside, or
##   place: [latitude, longitude, height m, heading, pitch], as ErEarth.look_from() has them: anywhere on it.
## Each is held till it's settled (every tile it wants loaded) and saved into --out=<folder> as <name>.png, one after
## another, then the run ends. "VIEW" lines say how long each took and what the map says of it. (A map of Google's tiles
## has none here without --tiles=google, a session its owner pays for.)

const Args := preload("res://args.gd")
## Frames a view stays settled before it's taken, and seconds it's given at most
const STEADY := 4
const PATIENCE := 240.0

var main
var out := ""
var views: Array = []
var now := {}
var steady := 0
var waited := 0.0


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--out="):
			out = argument.trim_prefix("--out=")
		elif argument.begins_with("--views="):
			views = JSON.parse_string(FileAccess.get_file_as_string(argument.trim_prefix("--views=")))
	DirAccess.make_dir_recursive_absolute(out)
	main.show_text(false)
	# (flown as the drone, whose camera stand() turns, with no controller to say so)
	main.camera.drone = true
	main.hud.visible = false


func _process(delta: float) -> void:
	var map = main.map
	if map == null or not map.has_method("stand"):
		return
	if now.is_empty():
		if views.is_empty():
			get_tree().quit()
			return
		now = views.pop_front()
		steady = 0
		waited = 0.0
		place(map)
		return
	waited += delta
	steady = steady + 1 if map.settled() else 0
	# (nothing drawn while the tiles come in: where the processor draws, it has them to make meanwhile)
	RenderingServer.render_loop_enabled = steady > 0
	if int(waited) != int(waited - delta) and int(waited) % 10 == 0:
		print("VIEW %s waits, %.0f s: %s" % [now["name"], waited, map.stats()])
	if steady < STEADY and waited < PATIENCE:
		return
	RenderingServer.render_loop_enabled = true
	var name: String = now["name"]
	set_process(false)
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png("%s/%s.png" % [out, name])
	print("VIEW %s in %.1f s, settled %s: %s" % [name, waited, map.settled(), map.stats()])
	now = {}
	set_process(true)


## The camera where this view has it (once: at rest it stays there)
func place(map) -> void:
	if now.has("place"):
		var p: Array = now["place"]
		map.look_from(p[0], p[1], p[2], p[3], p[4])
		return
	var from := three(now["from"])
	var to := three(now["to"])
	var view := PackedFloat64Array([to[0] - from[0], to[1] - from[1], to[2] - from[2]])
	map.stand(from, view, three(now.get("up", [0.0, 0.0, 0.001])))


func three(km: Array) -> PackedFloat64Array:
	return PackedFloat64Array([1000.0 * km[0], 1000.0 * km[1], 1000.0 * km[2]])
