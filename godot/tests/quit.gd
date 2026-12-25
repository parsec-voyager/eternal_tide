extends Node
## The app closed --after=<s> seconds after its map is loaded (0: at once; main.gd --map=<map> --test=res://tests/quit.gd),
## or --after=<s> seconds after another's begun to load in its place (--then=<map>); --picture: with a map's picture
## (ui.gd's keep_thumbnail()) being saved; --busy: with more work of low priority than Godot's threads get to at once, as
## while a map loads (its shaders'); --reading: with one being read back from the graphics card (main.gd's
## picture_of(): in a window). tools/quit_check.sh looks at what comes of it.

const Args := preload("res://args.gd")


func _ready() -> void:
	var after := 0.0
	var next := ""
	for argument in Args.user():
		if argument.begins_with("--after="):
			after = float(argument.trim_prefix("--after="))
		elif argument.begins_with("--then="):
			next = argument.trim_prefix("--then=")
	var main := get_parent()
	while main.map == null:
		await get_tree().process_frame
	if next != "":
		await get_tree().create_timer(2.0).timeout
		main.load_map(next)
	await get_tree().create_timer(after).timeout
	if "--picture" in Args.user():
		main.ui.keep_thumbnail(Image.create_empty(4000, 2500, false, Image.FORMAT_RGBA8), "quit")
	if "--reading" in Args.user():
		# (the map's own, taken 2 s in, would come first)
		main.pictured = true
		while main.load_hold >= 0.0:
			await get_tree().process_frame
		main.take_thumbnail()
		while main.taking:
			await get_tree().process_frame
		if not main.keeping:
			print("QUIT FAIL: no picture was being read")
	if "--busy" in Args.user():
		for i in range(40):
			WorkerThreadPool.add_task(OS.delay_msec.bind(10), false)
	print("QUIT ASKED %d" % int(1000.0 * Time.get_unix_time_from_system()))
	get_tree().quit()
