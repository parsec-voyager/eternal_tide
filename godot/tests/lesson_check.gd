extends Node
## The first lesson flown through from the menu to the worlds' page (main.gd --test=res://tests/lesson_check.gd, on any
## map, the smooth Darb torus among them; a test's own profile), by a made-up beginner who turns to what's marked no
## faster than a hand would and pushes: with the keyboard and its mouse, then a gamepad, then the Quest controllers (with
## no headset, a stand-in for xr.gd's). Each step comes in turn, the gates stay where they are while they're flown at,
## each is a smaller one, and flown through nearer a post than its middle (with the gamepad) it counts too; their words
## name what's flown with; what a pilot has kept for that map (no Auto Scale here, and gravity) is put aside while it
## lasts, and only then; then it's chosen again over itself, and left early by Esc. In a window: the map's picture is
## taken without the lesson's words. "LESSON PASS", or what's NOT so and FAIL.
## --with=<keyboard|gamepad|quest>: that one alone.

const Args := preload("res://args.gd")
const Controls := preload("res://tests/easy_controls.gd")
## As fast as the beginner turns (degrees a second), and how near to it they push (degrees)
const TURN := 90.0
const AIMED := 6.0
const LONGEST := 90.0
## With the gamepad, how far beside a gate's middle the beginner flies through it (its opening's radii: its posts stand
## some 3 of them aside)
const BESIDE := 2.0
## The dive past the marks: worlds down, each half the size of the one over it (the ring's 2^134 units wide there: past
## 2^128 Godot's floats are infinite)
const DIVE := 128
## What a pilot has kept for the lesson's map: the lesson can't be done with either
const KEPT := {"control_settings": {"auto_scale": false}, "drone_physics": {"gravity": -9.8}}

var main
var failures := 0
var errors := Controls.Errors.new()
## Asked for a picture of each step (a scratch script's: called with its name)
var shot := Callable()


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	# Its controls set before easy.gd's frame
	process_priority = -20
	run.call_deferred()


## A script error may leave the test waiting for ever: it ends there
func _process(_delta: float) -> void:
	if not errors.found.is_empty():
		print("LESSON FAIL (%s)" % ", ".join(errors.found))
		get_tree().quit(1)
		set_process(false)


func frames(n: int) -> void:
	for i in range(n):
		await get_tree().process_frame


func check(what: String, ok: bool, got = null) -> void:
	print("LESSON %s: %s%s" % ["ok" if ok else "NOT", what, "" if ok else " (got %s)" % [got]])
	if not ok:
		failures += 1


func hold(code: Key, down: bool) -> void:
	var event := InputEventKey.new()
	event.keycode = code
	event.physical_keycode = code
	event.pressed = down
	Input.parse_input_event(event)
	Input.flush_buffered_events()


## What the beginner does this frame: turns to way (the world's, from the drone) and pushes ahead (1), back (-1) or not
func steer(with: String, way: Vector3, push: float, delta: float) -> void:
	var view: Basis = main.camera.global_transform.basis.orthonormalized()
	var local := view.inverse() * way.normalized()
	var off := Vector2(atan2(local.x, -local.z), asin(clampf(local.y, -1.0, 1.0)))
	if with != "quest" and local.z > 0.0 and absf(local.y) > 0.9:
		off.x = 0.0
	match with:
		"keyboard":
			main.easy.moved += (off * Vector2(1.0, -1.0)).limit_length(deg_to_rad(TURN) * delta) / main.easy.MOUSE_TURN
			hold(KEY_W, push > 0.0)
			hold(KEY_S, push < 0.0)
		"gamepad":
			var stick := (off * 3.0).limit_length(1.0)
			main.gamepad.test_inputs = Controls.STILL.merged({"right_x": stick.x, "right_y": stick.y, "left_y": push}, true)
		"quest":
			# (the head turned to it, and the hand pointed: at what's marked, or away from it)
			var xr: Node = main.xr
			xr.head.transform = Transform3D(Basis.looking_at(local, Vector3.UP if absf(local.y) < 0.99 else Vector3.FORWARD), Vector3.ZERO)
			var point := local * (1.0 if push >= 0.0 else -1.0)
			xr.right.transform = Transform3D(Basis.looking_at(point, Vector3.UP if absf(point.y) < 0.99 else Vector3.FORWARD), Vector3(0.2, -0.3, -0.4))
			xr.test_grip = {"left": 0.0, "right": 1.0 if push != 0.0 else 0.0}


func let_go() -> void:
	hold(KEY_W, false)
	hold(KEY_S, false)
	main.gamepad.test_inputs = {}
	if main.xr != null:
		main.xr.test_grip = {"left": 0.0, "right": 0.0}


func aside(way: Vector3) -> float:
	return main.lesson.aside(way)


## The lesson from its start to its end, flown with that
func flown(with: String) -> void:
	print("LESSON with the %s:" % with)
	main.ui.change("app", "fly_with", with)
	main.menu.open()
	main.start_lesson()
	var lesson = main.lesson
	check("the menu shut, the lesson on its world", not main.menu.is_open and lesson != null and main.map_path == lesson.MAP)
	var steps := []
	var said := {}
	var time := 0.0
	var worst := 0.0
	var marks := 0
	var found := 0
	var colors := []
	while main.lesson != null and time < LONGEST:
		await get_tree().process_frame
		if main.lesson == null or main.load_hold >= 0.0 or lesson.step < 0:
			continue
		var delta := get_process_delta_time()
		time += delta
		var now: String = lesson.now()
		if not steps.has(now):
			steps.append(now)
		if lesson.praised <= 0.0 and lesson.guiding == "" and not lesson.passed and not said.has(now):
			said[now] = lesson.said
			var size: float = main.map.drone_scale()
			print("LESSON   %5.1f s  \"%s\"%s" % [time, lesson.said, "" if lesson.gate.is_empty() else " (a gate of %.1f m's radius, the drone's, %.1f of them off and %.0f degrees aside)" % [
				lesson.gate_radius / size, lesson.gate_at.length() / lesson.gate_radius, aside(lesson.gate_at)]])
			if shot.is_valid():
				await shot.call(with + "_" + now.replace(" ", "_"))
				if main.lesson == null:
					break
		# (where things are now: this frame's flight's still to come)
		lesson.where()
		if main.xr != null:
			main.xr.origin.global_transform = main.camera.global_transform
		var what: Array = lesson.marked()
		if what.is_empty() or lesson.guiding != "":
			let_go()
			continue
		if not lesson.gate.is_empty():
			# (the gate as the map has it now, while it's among those built, is where the mark is: off by so many radii)
			marks += 1
			for here in main.map.gates(lesson.gate_at, 0.5 * lesson.gate_radius, 0.98 * lesson.gate_radius, 1.02 * lesson.gate_radius, 9):
				if here["level"] == lesson.gate["level"] and absf(here["through"].dot(lesson.gate["through"])) > 0.999:
					found += 1
					worst = maxf(worst, here["at"].distance_to(lesson.gate_at) / lesson.gate_radius)
					break
			if not colors.has(lesson.gate["color"]):
				colors.append(lesson.gate["color"])
		var to: Vector3 = what[0]
		if with == "gamepad" and not lesson.gate.is_empty():
			to += lesson.gate["through"].cross(lesson.gate["up"]) * BESIDE * lesson.gate_radius
		# (a head and a hand are turned there at once)
		var off := 0.0 if with == "quest" else aside(to)
		var push := 0.0
		if now == "back":
			push = -1.0 if off < 2.0 * AIMED else 0.0
		elif now != "look":
			push = 1.0 if off < AIMED or to.length() < 3.0 * what[1] else 0.0
		steer(with, to, push, delta)
	let_go()
	print("LESSON   %5.1f s  over" % time)
	check("the pilot's own settings for its map back", kept_settings() == KEPT, kept_settings())
	check("its steps in turn", steps == main.Lesson.STEPS, steps)
	check("done in %.0f s, the worlds' page over it" % time, main.lesson == null and main.menu.is_open and main.menu.page == "worlds", [time, main.menu.page])
	check("the marks stayed on their gates (off by %.3f radii at most, seen there %d of %d frames)" % [worst, found, marks], worst < 0.05 and found > marks / 2, [worst, found, marks])
	check("three gates, each of another color", colors.size() == 3, colors)
	var words: Dictionary = main.Lesson.WORDS
	check("said for the %s" % with, ["look", "fly", "back"].all(func(now: String) -> bool: return said.get(now, "") == words[now][with]), said)
	main.menu.fly()


## What the map flown has of the settings in KEPT
func kept_settings() -> Dictionary:
	var out := {}
	var now: Dictionary = main.ui.current()
	for group in KEPT:
		out[group] = {}
		for id in KEPT[group]:
			out[group][id] = now.get(group, {}).get(id)
	return out


## Its last step, the ring marked, with a dive on down past what Godot's floats hold and back out: the mark stays where
## the ring is, as wide as it looks, and is always drawn (the errors and warnings: a drawing given no numbers)
func dived() -> void:
	var lesson = main.lesson
	lesson.guiding = ""
	lesson.praised = 0.0
	lesson.step = main.Lesson.STEPS.find("back")
	main.map.set_ease_dives(false)
	await frames(2)
	var from: Vector3 = lesson.ring
	var reach: float = lesson.ring_reach
	var high: float = main.map.height()
	var time := 0.0
	var deep := 0
	var wide := Vector2(INF, 0.0)
	while loops() < DIVE and time < LONGEST:
		main.map.fly(-0.5 * main.map.height() * main.map.up(), get_process_delta_time())
		await get_tree().process_frame
		time += get_process_delta_time()
		deep = loops()
		if deep > DIVE / 2:
			# (that far down the ring's all round the drone, and the drone moves no part of it)
			var look: float = lesson.ring_reach / lesson.ring.length()
			wide = Vector2(minf(wide.x, look), maxf(wide.y, look))
	var farthest: float = lesson.ring.length()
	while loops() > 0 and time < LONGEST:
		main.map.fly(main.map.height() * main.map.up(), get_process_delta_time())
		await get_tree().process_frame
		time += get_process_delta_time()
	main.map.fly((high - main.map.height()) * main.map.up(), get_process_delta_time())
	await frames(2)
	main.map.set_ease_dives(true)
	check("the ring's mark kept %d worlds down (%s units off, %.4f to %.4f of that wide)" % [deep, String.num_scientific(farthest), wide.x, wide.y],
		deep >= DIVE and farthest > 1e14 and wide.x > 0.0 and wide.y < 1.001 * wide.x, [deep, farthest, wide, time])
	check("and where it was, back out (off by %.4f of the ring, %.1f s in all)" % [lesson.ring.distance_to(from) / reach, time],
		lesson.ring.distance_to(from) < 0.05 * reach and is_equal_approx(lesson.ring_reach, reach), [lesson.ring, from, lesson.ring_reach, reach])


## How many worlds down the map is, each half the size of the one over it (its stats' "n")
func loops() -> int:
	return int(main.map.stats().get_slice(" ", 1))


## xr.gd with what the lesson and a frame need of start()'s, the headset's session left out
func stand_in() -> Node:
	var tester = Controls.new()
	tester.main = main
	var made: Node = tester.stand_in()
	tester.remove_child(made)
	tester.remove_child(made.origin)
	tester.free()
	for shown in ["panel_layer"]:
		made.set(shown, OpenXRCompositionLayerQuad.new())
	made.panel_view = SubViewport.new()
	made.cursor = Panel.new()
	made.panel_view.add_child(made.cursor)
	made.add_child(made.panel_view)
	made.origin.add_child(made.panel_layer)
	add_child(made.origin)
	add_child(made)
	return made


func run() -> void:
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame
	OS.add_logger(errors)
	main.ui.profile["maps"][main.ui.name_of(main.Lesson.MAP)] = KEPT.duplicate(true)
	var only := ""
	for argument in Args.user():
		if argument.begins_with("--with="):
			only = argument.trim_prefix("--with=")
	for with in ["keyboard", "gamepad"]:
		if main.xr == null and only in ["", with]:
			await flown(with)
	if main.xr != null:
		# (in a headset, tools/stand_in_headset.sh's made-up one too: the beginner's head and hand are set each frame after
		# the tracked ones are)
		await flown("quest")
	elif only in ["", "quest"]:
		var xr := stand_in()
		main.xr = xr
		await flown("quest")
		main.xr = null
		xr.origin.queue_free()
		xr.queue_free()
	# Chosen again from the menu over it: the old one ends for good, and the new one goes on
	main.ui.change("app", "fly_with", "keyboard")
	main.start_lesson()
	await frames(3)
	var first: Node = main.lesson
	main.menu.open()
	main.start_lesson()
	await frames(5)
	check("chosen again, there's one lesson, a new one", not is_instance_valid(first) and main.lesson != null, [is_instance_valid(first), main.lesson])
	# Left early
	while main.lesson != null and (main.load_hold >= 0.0 or main.lesson.step < 0):
		await get_tree().process_frame
	await dived()
	# (a headset's words are layers of its own, never in the picture)
	if DisplayServer.get_name() != "headless" and main.xr == null:
		await RenderingServer.frame_post_draw
		main.take_thumbnail()
		check("the map's picture is taken without its words", not main.lesson.visible)
		await frames(2)
		check("and they're back after", main.lesson.visible)
	hold(KEY_ESCAPE, true)
	hold(KEY_ESCAPE, false)
	await frames(2)
	check("Esc leaves it, for the menu", main.lesson == null and main.menu.is_open and main.menu.page == "list" and not main.camera.plain, [main.lesson, main.menu.page])
	check("and it's been done: the menu doesn't start on it", main.ui.profile["app"].get("lesson_done", false) == true)
	main.menu.fly()
	await frames(2)
	check("the settings' own controls again", not main.camera.easy, main.ui.app("controls"))
	check("no errors or warnings", errors.found.is_empty(), errors.found)
	print("LESSON %s" % ("PASS" if failures == 0 else "FAIL (%d)" % failures))
	await frames(3)
	get_tree().quit()
