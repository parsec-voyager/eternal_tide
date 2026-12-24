extends Node
## The app closed --after=<s> seconds after its map is loaded (0: at once; main.gd --map=<map> --test=res://tests/quit.gd),
## or --after=<s> seconds after another's begun to load in its place (--then=<map>). tools/quit_check.sh looks at what
## comes of it.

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
	print("QUIT ASKED %d" % int(1000.0 * Time.get_unix_time_from_system()))
	get_tree().quit()
