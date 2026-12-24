extends Node
## The app closed --after=<s> seconds after its map is loaded (0: at once; main.gd --map=<map> --test=res://tests/quit.gd),
## or --after=<s> seconds after another's begun to load in its place (--then=<map>), or as a map's picture is read back
## from the graphics card (--picture=read, in a window) or saved (--picture=save). tools/quit_check.sh looks at what comes
## of it.

const Args := preload("res://args.gd")


func _ready() -> void:
	var after := 0.0
	var next := ""
	var picture := ""
	for argument in Args.user():
		if argument.begins_with("--after="):
			after = float(argument.trim_prefix("--after="))
		elif argument.begins_with("--then="):
			next = argument.trim_prefix("--then=")
		elif argument.begins_with("--picture="):
			picture = argument.trim_prefix("--picture=")
	var main := get_parent()
	while main.map == null:
		await get_tree().process_frame
	if next != "":
		await get_tree().create_timer(2.0).timeout
		main.load_map(next)
	if picture != "":
		# (the map's own, taken 2 s in, would come first)
		main.pictured = true
		while main.load_hold >= 0.0:
			await get_tree().process_frame
		if picture == "read":
			main.take_thumbnail()
			while main.taking:
				await get_tree().process_frame
			if not main.keeping:
				print("QUIT FAIL: no picture was being read")
		else:
			# (a big one: it takes some frames to save)
			main.ui.keep_thumbnail(Image.create_empty(3840, 2160, false, Image.FORMAT_RGBA8), main.ui.map_name)
	else:
		await get_tree().create_timer(after).timeout
	print("QUIT ASKED %d" % int(1000.0 * Time.get_unix_time_from_system()))
	get_tree().quit()
