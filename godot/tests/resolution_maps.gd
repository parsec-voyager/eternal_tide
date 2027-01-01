extends Node
## The view's own resolution as the map changes (main.gd --map=<a sphere map> --test=res://tests/resolution_maps.gd
## --auto-resolution): a sphere's pictures drawn before the view are measured with it while it's flown, and none of them
## once it's gone. A map with none (THEN) loaded in its place, the sphere again, and that begun again (a new node of the
## same map): each time the map's own pictures are measured from its first frames on, and Godot has nothing to say.
## (Till 28 December 2026 those of the map before were asked about for up to a second after they were gone, an error a
## frame: `Parameter "viewport" is null`.) "RESOLUTION MAPS PASS", or what's NOT so and FAIL.

const THEN := "res://maps/plane_2x2_strapwork.json"
const Controls := preload("res://tests/easy_controls.gd")

var main: Node
var failed := 0
var errors := Controls.Errors.new()


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	run.call_deferred()


func check(passed: bool, text: String) -> void:
	failed += 0 if passed else 1
	print("RESOLUTION MAPS %s: %s" % ["ok" if passed else "NOT", text])


func frames(count: int) -> void:
	for k in count:
		await get_tree().process_frame


## The pictures the map flown draws before the view
func drawn() -> Array:
	return main.map.find_children("*", "SubViewport", true, false).filter(
		func(view: SubViewport) -> bool: return view.render_target_update_mode != SubViewport.UPDATE_DISABLED)


## The map just changed: what's measured two frames on, and nothing said in the second and a half after
func changed(what: String) -> void:
	await frames(2)
	var measured: Array = main.resolution.passes
	check(measured == drawn(), "%s: its own %d pictures measured (%d)" % [what, drawn().size(), measured.size()])
	await get_tree().create_timer(1.5).timeout
	check(errors.found.is_empty(), "and nothing said of the ones before (%d: %s)" % [errors.found.size(), "".join(errors.found.slice(0, 1))])
	errors.found.clear()


func run() -> void:
	var first: String = main.map_path
	# (off on a Mac unless the player puts it on)
	main.ui.change("app", "auto_resolution", true)
	while main.load_hold >= 0.0 or main.since_load < 2.0:
		await get_tree().process_frame
	check(drawn().size() > 0 and main.resolution.passes == drawn(), "a sphere: its %d pictures measured" % drawn().size())
	OS.add_logger(errors)
	main.load_map(THEN)
	await changed("a map with none")
	main.load_map(first)
	await changed("the sphere again")
	main.load_map(first)
	await changed("begun again")
	OS.remove_logger(errors)
	print("RESOLUTION MAPS %s" % ("PASS" if failed == 0 else "FAIL (%d)" % failed))
	get_tree().quit()
