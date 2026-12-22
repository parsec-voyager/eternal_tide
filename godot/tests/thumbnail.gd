extends Node
## A map's picture in the panel is never the black its load is held over (main.gd --map=<a surface map>
## --test=res://tests/thumbnail.gd --profile=<a test's own> --build-slow=4, in a window: slowed so its load takes longer
## than the 2 s after which main.gd takes the picture). A black picture is put where the map's is kept, as those of 21
## December 2026 were (the hunt for new bugs, 22 December: kept for good): the panel's cards let go of it, and the map
## loaded again gets its own, asked for in the hold or not.
## Prints a THUMBNAIL line a check, and THUMBNAIL PASS or FAIL, then quits.

## The longest a map is waited for (s)
const LOAD_LIMIT := 60.0

var main: Node
var failed := false


func _ready() -> void:
	main = get_parent()
	run.call_deferred()


func check(what: String, good: bool) -> void:
	print("THUMBNAIL %s: %s" % [what, "yes" if good else "NO"])
	failed = failed or not good


func run() -> void:
	await get_tree().process_frame
	var ui: Node = main.ui
	var path: String = ui.thumbnail_path(ui.map_name)
	DirAccess.make_dir_recursive_absolute(ui.thumbnails_dir())
	Image.create_empty(320, 180, false, Image.FORMAT_RGB8).save_png(path)
	ui.build_maps()
	check("a black picture kept is let go", not FileAccess.file_exists(path))
	DirAccess.remove_absolute(path)
	main.load_map(main.map_path)
	var began := Time.get_ticks_msec()
	await get_tree().process_frame
	check("the map is held as it loads", main.load_hold >= 0.0)
	main.take_thumbnail()
	while main.load_hold >= 0.0 and Time.get_ticks_msec() - began < LOAD_LIMIT * 1000.0:
		await get_tree().process_frame
	print("THUMBNAIL held %.1f s" % ((Time.get_ticks_msec() - began) / 1000.0))
	check("no picture taken in the hold", not FileAccess.file_exists(path))
	while not (main.pictured and FileAccess.file_exists(path)) and Time.get_ticks_msec() - began < LOAD_LIMIT * 1000.0:
		await get_tree().process_frame
	var image := Image.load_from_file(path) if FileAccess.file_exists(path) else null
	var light := 0.0
	if image != null:
		image.resize(1, 1, Image.INTERPOLATE_TRILINEAR)
		light = image.get_pixel(0, 0).get_luminance()
	check("the map's own picture is kept (light %.3f)" % light, light > 0.02)
	print("THUMBNAIL %s" % ("FAIL" if failed else "PASS"))
	get_tree().quit()
