extends Node
## A map loaded again in place when its file changes (reload.gd; main.gd --test=res://tests/reload_map.gd): the map is
## copied to user:// and flown there (--autopilot=<s> with --dive=<rate> or --sticks=<...>, as long as the test takes,
## a minute), and while it flies its file is written over: with another floor color, name and nothing else
## (EDITED), cut off halfway as an export being written is (BROKEN: the map must stay), as it was again (BACK), the
## same once more (AGAIN: nothing may be seen of it), again with a setting changed while it's made ready (SETTING), and
## again while the flight's paused (PAUSED).
## --with=<file>: with that file last (WITH: another shape, a finer mesh), --starts-over if the drone can't be where it
## was on it (a sphere laid out another way). An autopilot's dive is climbed back out of at the end (CLIMB), past where
## the flight began.
## "RELOAD MAP <step>" says how long the change took to be seen and flown, the longest frame meanwhile, how far the drone
## moved in the frame the map was swapped (drone meters a second, against the most of the second before), how its height
## in its own meters changed, the levels drawn just before and after, and where there's a screen how much the picture
## changed as the map was swapped, against the most of the second before (a channel's share on average).
## RELOAD MAP PASS if
## - each change came in with the map shown and the drone flying all the while: no jump and no stop (seen with --sticks
##   only: a dive's autopilot moves the drone past any), the view, the settings and the HUD's Scale as they were, AGAIN's
##   picture changing no more than flying changes it; and the broken file left the map alone;
## - climbing out, the drone grew as it shrank coming in, to the size it began at and no bigger (Max Distance From the
##   Start; not held to that where the drone looped: a scene's loop takes the start along);
## - a map's new node is given every one of the app's settings the panel changes on the one flown (SETTINGS: main.gd's
##   fit_map() against its app_changed()).
## A drone that never sets off fails it at once.

const Args := preload("res://args.gd")
const FOLDER := "user://reload_map"
## Flown this long before the first change, and between them (s; --before=<s>: a deeper dive)
const BEFORE := 6.0
const BETWEEN := 2.0
## A change not in by now (s) never comes; a broken file is given this long to do harm
const LONGEST := 25.0
const BROKEN_FOR := 4.0
## The most the drone may do in the frame of the swap: move this many times its fastest of the second before and this
## many of its meters a second more, turn this much (radians), have its height in its own meters change this much (log)
const FASTER := 2.0
const SLACK := 5.0
const TURNED := 0.05
const HIGHER := 0.05
## Nor may it fly slower than this share of the least of the second before, in this many frames after a reload
const SLOWER := 0.5
const STOOD := 5
## A drone that's to be flown and was never faster than this (its own meters a second) before the first change never set
## off (one a scene's dive has brought down onto an object rests there)
const STILL := 0.01
## A dive's pace (Ease Fast Dives) the same as before if it's within this (log)
const PACED := 0.2
## The HUD's Scale at the new node's first reading is what it was if it's within this and the most it changed between two
## readings before (log10: a dive goes on meanwhile)
const READ := 1.0
## The climb out: this many heights a second at the least (twice the dive's else), for this long at the most (s: out of a
## fractal's holes it's slow), at least this far (log10), to this far past the flight's first height (log10), the drone's
## size there within this of its first and what the dive's first two readings differ by (log10: the first is a moment into
## the dive)
const CLIMBS := 4.0
const CLIMBING := 40.0
const CLIMBED := 0.5
const PAST := 1.0
const FIRST_SIZE := 0.15
## At the map's own smallest size (Min Scale) if it's within this (log10)
const AS_SMALL := 0.01
## The picture compared at this size; a swap may change it this many times the most of the second before, and this much
## more (a channel's share), in the frame it's drawn and the two after
const SIZE := Vector2i(256, 144)
const REDRAWN := 2.0
const REDRAWN_SLACK := 0.005
## The first frames, whose pictures aren't asked for: the first of all takes a moment longer than the rest, and on a Mac
## with its graphics shared (GitHub's) more than the second Godot waits for a picture ("timeout waiting for fence")
const UNSEEN := 30

var main
var before := BEFORE
var last := {}
var speeds: Array[float] = []
var fastest := 0.0
## How much the HUD's Scale changed between each two of the last readings (log10), between the first two, and how much
## the drone's height in its own meters did in each of the last frames (log): what a fast dive does by itself
var scaled: Array[float] = []
var first_scaled := 0.0
var rose: Array[float] = []
## The longest frame of a step (s, by the clock: Godot tells a script of no frame longer than 0.15 s or so)
var longest := 0.0
## What the reload was at in it, and what the new map's own tick took of it (at_work())
var longest_at := ""
var ticked := 0
var hidden := false
## The frame a reload came in: the one before, it, and the drone's speed in it
var swap := {}
## How much the picture changed in each of the last frames, the picture before, and how many frames ago the swap was
var redrawn: Array[float] = []
var picture: Image
var whole_picture: Image
var since_swap := -1
var unseen := UNSEEN
var swap_redrawn := [0.0, 0.0]
var failed := PackedStringArray()
## The readouts as the flight began (readings())
var first := {}


class Errors extends Logger:
	var found := PackedStringArray()

	func _log_error(function: String, file: String, line: int, code: String, rationale: String, _editor_notify: bool,
			error_type: int, _script_backtraces: Array) -> void:
		if error_type != Logger.ERROR_TYPE_WARNING:
			found.append("%.1f s in: %s %s:%d %s %s" % [Time.get_ticks_msec() / 1000.0, function, file, line, code, rationale])

	func _log_message(_message: String, _error: bool) -> void:
		pass


var errors := Errors.new()


func _ready() -> void:
	main = get_parent()
	# (after main.gd's own frame: what's drawn)
	process_priority = 20
	process_mode = Node.PROCESS_MODE_ALWAYS
	OS.add_logger(errors)
	get_tree().create_timer(150.0).timeout.connect(func() -> void:
		print("RELOAD MAP FAIL (stuck)")
		get_tree().quit(1))
	run.call_deferred()


## The flight as drawn this frame
func look() -> Dictionary:
	var map: Node3D = main.map
	var text: String = map.flight_state()
	var state = JSON.parse_string(text) if text != "" else null
	if not state is Dictionary:
		return {}
	var at: Array = state["drone"]["position"].map(func(x): return float(x))
	return {"map": map, "name": state["map"], "world": JSON.stringify(state["world"]), "jumps": int(state["drone"]["jumps"]), "at": at, "scale": map.drone_scale(),
		"height": map.height() if map.has_method("height") else 0.0, "basis": map.camera_basis(), "end": map.clip_end(),
		"levels": map.floor_drawn().size() / 3 if map.has_method("floor_drawn") else 0, "settings": map.settings_json(),
		"paced": paced(), "read": readings(state)}


## What the reload is at, and what the last tick of the new map (or the one flown, with none) took, of that waiting for
## a smooth chart's numbers
func at_work() -> String:
	var reload = main.reload
	var map: Node3D = reload.coming if reload.coming != null else main.map
	var at := "the new map's tick %d" % reload.ticks
	if reload.reading != "":
		at = "the file being read"
	elif reload.coming == null:
		at = "no new map"
	elif map.has_method("loading") and map.loading():
		at = "its chart being made"
	if map == null or not map.has_method("tick_cost"):
		return at
	var cost: Dictionary = map.tick_cost()
	return at + ", %.0f ms, %.0f waiting" % [cost.get("total", 0.0), cost.get("lock_wait", 0.0)]


func _process(delta: float) -> void:
	var usec := Time.get_ticks_usec()
	if (usec - ticked) / 1e6 > longest:
		longest = (usec - ticked) / 1e6
		longest_at = at_work()
	ticked = usec
	if last.is_empty() and speeds.is_empty() and main.load_hold >= 0.0:
		return
	var now := look()
	if now.is_empty():
		return
	hidden = hidden or not main.map.visible or main.load_hold >= 0.0
	# (the world's own units change at a loop or a recenter: no speed is told across one, nor across a scene's loop, whose
	# world has no text)
	var speed := -1.0
	if not last.is_empty() and last["world"] == now["world"] and last["jumps"] == now["jumps"] and delta > 0.0:
		var square := 0.0
		for a in range(3):
			square += pow(now["at"][a] - last["at"][a], 2.0)
		speed = sqrt(square) / now["scale"] / delta
		fastest = maxf(fastest, speed)
	if unseen > 0:
		unseen -= 1
	else:
		look_at_picture()
	if not last.is_empty() and last["map"] != now["map"]:
		since_swap = 0
		swap_redrawn = [0.0, most_of(redrawn)]
		swap = {"was": last, "is": now, "speed": speed, "most": most_of(speeds), "scaled": most_of(scaled), "rose": most_of(rose),
			"least": speeds.min() if not speeds.is_empty() else 0.0, "slow": INF, "frames": 0}
	elif speed >= 0.0:
		keep_last(speeds, speed, 60)
		if swap.has("slow") and swap["frames"] < STOOD:
			swap["slow"] = minf(swap["slow"], speed)
			swap["frames"] += 1
	# (the new node's own first reading: at the swap it has the old one's still)
	if not swap.is_empty() and not swap.has("read") and now["read"] != swap["is"]["read"]:
		swap["read"] = now["read"]
	if not last.is_empty() and last["map"] == now["map"]:
		if not now["read"].is_empty() and not last["read"].is_empty() and now["read"] != last["read"]:
			keep_last(scaled, absf(now["read"]["scale"] - last["read"]["scale"]), 20)
			if scaled.size() == 1:
				first_scaled = scaled[0]
		if now["height"] > 0.0 and last["height"] > 0.0:
			keep_last(rose, absf(log(now["height"] / now["scale"]) - log(last["height"] / last["scale"])), 60)
	last = now
	if first.is_empty():
		first = now["read"]


## The last `most` of a run of values
func keep_last(values: Array[float], value: float, most: int) -> void:
	values.append(value)
	if values.size() > most:
		values.pop_front()


func most_of(values: Array[float]) -> float:
	return values.max() if not values.is_empty() else 0.0


## The altitude and the drone's true scale as the HUD has them (log10), how much higher in its own meters that is, and the
## jumps so far; empty before the first reading
func readings(state: Dictionary) -> Dictionary:
	var drone: Dictionary = state["drone"]
	if drone["readings"] == null or drone["readings"]["altitude"] == null:
		return {}
	var altitude := float(drone["readings"]["altitude"])
	var scale := float(drone["readings"]["scale"])
	return {"altitude": altitude, "scale": scale, "own": altitude - scale, "jumps": int(drone["jumps"])}


## The dive flown back out of, past the height the flight began at
func climb() -> void:
	var from: Dictionary = look()["read"]
	var dived: float = main.camera.dive
	main.camera.dive = -maxf(CLIMBS, 2.0 * dived)
	var began := Time.get_ticks_msec()
	var now := from
	var wrong := PackedStringArray()
	# (a loop of the scene's takes the start's distance along: only how it grows is held to then)
	var looped: bool = from["jumps"] != first["jumps"]
	var own: float = from["own"]
	var was_small := false
	var read := {}
	var control: Dictionary = JSON.parse_string(main.map.settings_json())["control_settings"]
	var smallest: float = log(control.get("min_scale", 0.0)) / log(10.0)
	# (Max Distance From the Start off: the drone grows on past its size at the start, as tools/shape_map.py's maps have it)
	var held: bool = control.get("auto_scale_max_at_start", true)
	while Time.get_ticks_msec() - began < 1000.0 * (BETWEEN if looped else CLIMBING) and now["altitude"] < first["altitude"] + PAST:
		await get_tree().process_frame
		now = look()["read"]
		looped = looped or now["jumps"] != first["jumps"]
		# (as small as the map lets it be, one that doesn't loop, the rooms: its height grows alone, to what it was as the
		# flight began, till it may grow too, and is held to what it is at the first reading it does. At each new reading:
		# the drone's scale is this frame's)
		if now != read:
			var small: bool = now["scale"] < smallest + AS_SMALL and absf(now["scale"] - log(main.map.drone_scale()) / log(10.0)) < AS_SMALL
			if (small or was_small) and now["own"] < first["own"] + HIGHER:
				own = now["own"]
			was_small = small
			read = now
		if now["altitude"] < first["altitude"] and wrong.is_empty() and absf(now["own"] - own) > HIGHER:
			wrong.append("another HEIGHT in its meters at 10^%.1f m" % now["altitude"])
	main.camera.dive = dived
	var out: bool = now["altitude"] >= first["altitude"] + PAST
	if not looped and now["altitude"] < from["altitude"] + CLIMBED:
		wrong.append("never UP")
	elif held and not looped and out and absf(now["scale"] - first["scale"]) > FIRST_SIZE + first_scaled:
		wrong.append("another SIZE than it began at")
	print("RELOAD MAP CLIMB: from 10^%.1f m to 10^%.1f m (begun at 10^%.1f m), %.1f of the drone's meters then %.1f, its scale 10^%.2f then 10^%.2f (begun at 10^%.2f)%s%s" % [
		from["altitude"], now["altitude"], first["altitude"], pow(10.0, from["own"]), pow(10.0, now["own"]), from["scale"], now["scale"],
		first["scale"], ", looped" if looped else "" if out else ", still on its way", "" if wrong.is_empty() else ": " + ", ".join(wrong)])
	if not wrong.is_empty():
		failed.append("CLIMB")


## The levels a second Ease Fast Dives lets a dive pass now, as the map's stats() say it (0: not eased)
func paced() -> float:
	var text: String = main.map.stats() if main.map.has_method("stats") else ""
	var at := text.find("paced to ")
	return text.substr(at + 9).to_float() if at >= 0 else 0.0


## A node that takes every setting a map's can (the extension's set_...()) and writes it down
func listener() -> Node3D:
	var code := "extends Node3D\nvar told := {}\n"
	var names := {}
	for kind in ClassDB.get_inheriters_from_class("Node3D"):
		if not kind.begins_with("Er"):
			continue
		for method in ClassDB.class_get_method_list(kind, true):
			var name: String = method["name"]
			if name.begins_with("set_") and not names.has(name) and not ClassDB.class_has_method("Node3D", name):
				names[name] = true
				var given := ", ".join(range(method["args"].size()).map(func(i): return "a%d" % i))
				code += "func %s(%s):\n\ttold[\"%s\"] = [%s]\n" % [name, given, name, given]
	var script := GDScript.new()
	script.source_code = code
	script.reload()
	var node := Node3D.new()
	node.set_script(script)
	return node


## Every setting of the app's changed in the panel (to what it is) on one such node, and another fitted as a new map's
func settings_kept() -> void:
	var flown: Node3D = main.map
	var changed := listener()
	main.map = changed
	for item in main.ui.items.values():
		if item["group"] == "app":
			main.app_changed(item["id"], main.ui.app(item["id"]))
	main.map = flown
	var fitted := listener()
	main.fit_map(fitted)
	var lost := PackedStringArray()
	for name in changed.told:
		if fitted.told.get(name) != changed.told[name]:
			lost.append("%s%s is %s" % [name, changed.told[name], fitted.told.get(name, "not given")])
	print("RELOAD MAP SETTINGS: %d of the app's given to a map flown (%s), a new one %s" % [changed.told.size(),
		", ".join(changed.told.keys()), "has them all" if lost.is_empty() else "LACKS " + ", ".join(lost)])
	if changed.told.is_empty() or not lost.is_empty():
		failed.append("SETTINGS")
	changed.free()
	fitted.free()


## The picture drawn last (the frame before's) held against the one before it
func look_at_picture() -> void:
	if DisplayServer.get_name() == "headless":
		return
	var image := get_viewport().get_texture().get_image()
	# (with --out=<folder>: the pictures either side of a swap)
	if since_swap == 0 and whole_picture != null:
		keep(whole_picture, "before")
	elif since_swap == 2:
		keep(image, "after")
	whole_picture = image.duplicate()
	image.resize(SIZE.x, SIZE.y, Image.INTERPOLATE_BILINEAR)
	image.convert(Image.FORMAT_RGB8)
	if picture != null:
		var changed: float = image.compute_image_metrics(picture, false)["mean"] / 255.0
		if since_swap >= 0 and since_swap < 3:
			swap_redrawn[0] = maxf(swap_redrawn[0], changed)
			since_swap += 1
		else:
			keep_last(redrawn, changed, 60)
	picture = image


func keep(image: Image, when: String) -> void:
	for argument in Args.user():
		if argument.begins_with("--out="):
			image.save_png("%s/reload_%d_%s.png" % [argument.trim_prefix("--out="), main.reload.reloads, when])


func write(text: String) -> void:
	var file := FileAccess.open(main.map_path, FileAccess.WRITE)
	file.store_string(text)
	file.close()


func wait(seconds: float) -> void:
	await get_tree().create_timer(seconds).timeout


## The name a map's file gives it
func name_in(text: String) -> String:
	return JSON.parse_string(text)["name"]


## The file written over, and the reload waited for and judged (same: the surface is the one it was; setting: one of the
## panel's changed as soon as the map's new node is there, [group, id, value])
func change(step: String, text: String, name: String, same: bool, setting := []) -> void:
	var count: int = main.reload.reloads
	var loads: int = main.loads
	swap = {}
	longest = 0.0
	hidden = false
	write(text)
	var began := Time.get_ticks_msec()
	var set_yet := setting.is_empty()
	while main.reload.reloads == count and main.loads == loads and Time.get_ticks_msec() - began < 1000.0 * LONGEST:
		if not set_yet and main.reload.coming != null:
			set_yet = true
			main.ui.change(setting[0], setting[1], setting[2])
		await get_tree().process_frame
	var took := (Time.get_ticks_msec() - began) / 1000.0
	await wait(0.2)
	while since_swap >= 0 and since_swap < 3 and picture != null:
		await get_tree().process_frame
	var wrong := PackedStringArray()
	if step == "WITH" and "--starts-over" in Args.user():
		print("RELOAD MAP WITH: %s" % ("started over, as it must" if main.loads != loads else "DIDN'T start over"))
		if main.loads == loads:
			failed.append(step)
		return
	if swap.is_empty() or main.loads != loads:
		wrong.append("never came in" if main.loads == loads else "started over")
		print("RELOAD MAP %s: %s" % [step, wrong[0]])
		failed.append(step)
		return
	var was: Dictionary = swap["was"]
	var now: Dictionary = swap["is"]
	var turned: float = Quaternion(was["basis"].orthonormalized()).angle_to(Quaternion(now["basis"].orthonormalized()))
	var higher := 0.0
	if was["height"] > 0.0 and now["height"] > 0.0:
		higher = log(now["height"] / now["scale"]) - log(was["height"] / was["scale"])
	# (the map before was measured the frame before: the drone flew on in this one)
	if hidden:
		wrong.append("HIDDEN meanwhile")
	# (another shape's place under the drone is another place of the world's)
	if same and swap["speed"] > FASTER * swap["most"] + SLACK:
		wrong.append("JUMPED")
	if same and swap["frames"] > 0 and swap["slow"] < SLOWER * swap["least"] - SLACK * SLOWER:
		wrong.append("STOOD STILL (%.1f m/s, never under %.1f before)" % [swap["slow"], swap["least"]])
	if turned > TURNED:
		wrong.append("TURNED")
	if absf(higher) > HIGHER + swap["rose"]:
		wrong.append("another HEIGHT")
	# (the first the new node made: a very fast dive is far deeper by now)
	var read: Dictionary = swap.get("read", now["read"])
	if not read.is_empty() and not was["read"].is_empty() and absf(read["scale"] - was["read"]["scale"]) > READ + swap["scaled"]:
		wrong.append("the HUD's SCALE 10^%.1f, then 10^%.1f" % [was["read"]["scale"], read["scale"]])
	if now["name"] != name:
		wrong.append("the OLD file's name")
	if same and now["settings"] != was["settings"]:
		wrong.append("other SETTINGS")
	if (now["paced"] > 0.0) != (was["paced"] > 0.0) or (was["paced"] > 0.0 and absf(log(now["paced"] / was["paced"])) > PACED):
		wrong.append("another PACE (%.1f levels a second, then %.1f)" % [was["paced"], now["paced"]])
	if not setting.is_empty() and JSON.parse_string(now["settings"])[setting[0]][setting[1]] != setting[2]:
		wrong.append("the setting LOST")
	if step == "AGAIN" and swap_redrawn[0] > REDRAWN * swap_redrawn[1] + REDRAWN_SLACK:
		wrong.append("SEEN")
	print("RELOAD MAP %s: in after %.2f s, longest frame %.0f ms (%s), at the swap %s m/s (most before %.1f), turned %.4f, height in its meters %+.4f (log), clip end %.4f times, levels %d then %d, world %s then %s%s%s" % [
		step, took, 1000.0 * longest, longest_at, "%.1f" % swap["speed"] if swap["speed"] >= 0.0 else "(another world)", swap["most"], turned, higher,
		(now["end"] / now["scale"]) / (was["end"] / was["scale"]), was["levels"], now["levels"], was["world"].left(60), now["world"].left(60),
		"" if picture == null else ", the picture changed %.4f (most before %.4f)" % swap_redrawn,
		"" if wrong.is_empty() else ": " + ", ".join(wrong)])
	if not wrong.is_empty():
		failed.append(step)


func run() -> void:
	var with := ""
	for argument in Args.user():
		if argument.begins_with("--with="):
			with = argument.trim_prefix("--with=")
		elif argument.begins_with("--before="):
			before = float(argument.trim_prefix("--before="))
	# A copy flown in place of the map, a scene's other files beside it
	var path: String = main.map_path
	var stem: String = main.ui.name_of(path)
	DirAccess.make_dir_recursive_absolute(FOLDER)
	for ending in [".glb", ".triangles"]:
		var beside := path.get_base_dir().path_join(stem + ending)
		if FileAccess.file_exists(beside):
			DirAccess.copy_absolute(beside, FOLDER.path_join(stem + ending))
	var text := FileAccess.get_file_as_string(path)
	var copy := FOLDER.path_join(path.get_file())
	DirAccess.copy_absolute(path, copy)
	last = {}
	# (the map's picture alone compared, not the numbers over it)
	main.show_text(false)
	main.hud.visible = false
	main.load_map(copy)
	# (off by default: a new node without it is told from one that has it)
	main.ui.change("app", "ease_dives", true)
	while main.load_hold >= 0.0:
		await get_tree().process_frame
	await wait(before)
	print("RELOAD MAP flown %.0f s: %s" % [before, String(main.map.stats()).left(200) if main.map.has_method("stats") else ""])
	# (hovering, --sticks=0,0,0,0, it's to stand still)
	var flying: bool = main.camera.dive != 0.0 if main.camera.sticks.is_empty() else main.camera.sticks.any(func(x): return x != 0.0)
	if flying and (first.is_empty() or fastest < STILL):
		print("RELOAD MAP FAIL (never FLOWN: %.3f m/s at the most, %s: nothing can be told of a reload)" % [
			fastest, "never read by the HUD" if first.is_empty() else "%d loops" % last["read"].get("jumps", 0)])
		get_tree().quit(1)
		return
	# Another color and name (the map's own: its pattern's rule has one too, the first in a file the core has written)
	var name := name_in(text)
	var edited := text.replace("\"name\": \"%s\"" % name, "\"name\": \"edited\"")
	edited = RegEx.create_from_string("\"floor\": \\[[^\\]]*\\]").sub(edited, "\"floor\": [0.6, 0.05, 0.3, 1.0]")
	await change("EDITED", edited, "edited", true)
	await wait(BETWEEN)
	# An export cut off halfway: nothing happens
	var kept: Node3D = main.map
	# (the node says it can't be read, an error as it must be: not this test's, nor tools/regress.sh's)
	Engine.print_error_messages = false
	write(text.left(text.length() / 2))
	await wait(BROKEN_FOR)
	Engine.print_error_messages = true
	var stayed: bool = main.map == kept and main.map.visible and main.load_hold < 0.0 and main.reload.coming == null
	print("RELOAD MAP BROKEN: %s" % ("the map stayed" if stayed else "the map DIDN'T stay"))
	if not stayed:
		failed.append("BROKEN")
	await change("BACK", text, name, true)
	await wait(BETWEEN)
	await change("AGAIN", text, name, true)
	await wait(BETWEEN)
	var thrust: float = JSON.parse_string(main.map.settings_json())["control_settings"]["max_thrust"]
	await change("SETTING", text, name, true, ["control_settings", "max_thrust", thrust + 1.0])
	await wait(BETWEEN)
	get_tree().paused = true
	await change("PAUSED", edited, "edited", true)
	get_tree().paused = false
	await wait(0.5)
	if main.map.process_mode != Node.PROCESS_MODE_INHERIT:
		print("RELOAD MAP PAUSED: the map would go on in the next pause")
		failed.append("PAUSED")
	if with != "":
		await wait(BETWEEN)
		var other := FileAccess.get_file_as_string(with)
		await change("WITH", other, name_in(other), false)
	if main.camera.dive > 0.0 and not main.camera.drone and not "--starts-over" in Args.user():
		await climb()
	await wait(1.0)
	settings_kept()
	print("RELOAD MAP at the end: %s" % (String(main.map.stats()).left(200) if main.map.has_method("stats") else ""))
	for error in errors.found:
		print("RELOAD MAP error: %s" % error)
	print("RELOAD MAP %s" % ("PASS" if failed.is_empty() and errors.found.is_empty() else "FAIL (%s)" % ", ".join(failed)))
	get_tree().quit()
