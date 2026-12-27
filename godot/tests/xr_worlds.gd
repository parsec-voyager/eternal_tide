extends Node
## The start menu's worlds in the headset, each opened and dived at by the autopilot, for what only a headset can say of
## them before a release: that it holds its frame rate in each, and that each opens (main.gd --test=<this file>
## --profile=<a test's own>, by tools/quest_test.sh; nobody need wear it). The worlds are those worlds.json names, of the
## maps this app has, in its order; --maps=<name>,<name>: those in their place, whatever worlds.json names. An Earth is
## dived at with made-up ground alone (--tiles=synthetic, or synthetic-globe), and left out without it: a load of
## Google's is a billed session.
## A line a world: how long it took to open (at most OPENS s), its frames a second over the DIVE s (at least FPS), its
## longest frame (none over LONG ms) and what the app holds. Then XR WORLDS PASS, or FAIL and the worlds that weren't so.
## --slow: a machine that isn't a headset, whose frames say nothing (the made-up one's): they open and are dived at.

const Args := preload("res://args.gd")
const OPENS := 60.0
const DIVE := 8.0
## Heights a second: 8 s of it are some 23 halvings of the height, the Earth's from orbit down to a few meters
const RATE := 2.0
const FPS := 65.0
const LONG := 60.0

var main: Node
var failed: Array[String] = []


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	run.call_deferred()


func wait(seconds: float) -> void:
	var until := Time.get_ticks_msec() + seconds * 1000.0
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame


## Whether the map asked for is there and drawn, its first surface in, within OPENS s
func opened() -> bool:
	var until := Time.get_ticks_msec() + OPENS * 1000.0
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame
		if main.map != null and main.load_hold < 0.0 and main.since_load > 0.3:
			return true
	return false


## The maps to go through: the file names worlds.json or --maps= gives, of those this app has
func chosen() -> Array:
	var names: Array = main.menu.worlds().map(func(world: Dictionary) -> String: return world["path"])
	var named: Array = main.ui.read_json(main.menu.WORLDS).get("worlds", []).map(func(world: Dictionary) -> String: return "res://maps/" + world["map"])
	names = names.filter(func(path: String) -> bool: return named.has(path))
	for argument in Args.user():
		if argument.begins_with("--maps="):
			names = Array(argument.trim_prefix("--maps=").split(",")).map(func(one: String) -> String: return "res://maps/%s.json" % one)
	var made_up := Args.user().has("--tiles=synthetic") or Args.user().has("--tiles=synthetic-globe")
	return names.filter(func(path: String) -> bool: return made_up or not path.ends_with(".earth.json"))


func world(path: String, slow: bool) -> void:
	var name := path.get_file().trim_suffix(".json")
	if not main.maps.has(path):
		print("XR WORLDS NOT: %s isn't in this app" % name)
		failed.append(name)
		return
	print("XR WORLDS opening %s" % name)
	var asked := Time.get_ticks_msec()
	main.load_map(path)
	var there := await opened()
	var took := (Time.get_ticks_msec() - asked) / 1000.0
	main.camera.drone = false
	# (without an end: the seconds given it are the whole run's, all the worlds before this one's too, and past them it
	# quits the app)
	main.camera.autopilot = INF
	main.camera.dive = RATE
	var frames := 0
	var longest := 0.0
	var began := Time.get_ticks_usec()
	var last := began
	while last - began < DIVE * 1.0e6:
		await get_tree().process_frame
		var now := Time.get_ticks_usec()
		longest = maxf(longest, (now - last) / 1000.0)
		last = now
		frames += 1
	main.camera.autopilot = 0.0
	var fps := frames * 1.0e6 / (last - began)
	var problem: String = main.map.problem()
	var ok := there and problem == "" and (slow or (fps >= FPS and longest <= LONG))
	if not ok:
		failed.append(name)
	print("XR WORLDS %s: %s opened in %.1f s%s, %.1f fps, the longest frame %.0f ms, %.0f MB; %s" % ["ok" if ok else "NOT", name, took,
		"" if there else " and wasn't whole", fps, longest,
		(OS.get_static_memory_usage() + Performance.get_monitor(Performance.RENDER_VIDEO_MEM_USED)) / 1.0e6,
		problem if problem != "" else String(main.map.stats()).left(80)])


func run() -> void:
	# (the headset's log is followed from a few seconds in)
	await wait(9.0)
	var paths := chosen()
	for path: String in paths:
		await world(path, Args.user().has("--slow"))
	print("XR WORLDS %s" % ("FAIL: no world to open" if paths.is_empty() else "PASS: %d worlds" % paths.size() if failed.is_empty()
		else "FAIL: %s, of %d worlds" % [", ".join(failed), paths.size()]))
