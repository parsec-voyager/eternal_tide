extends Node
## The pilot a watcher follows (main.gd --map=<a map> --test=res://tests/pilots_followed.gd --profile=<a test's own>,
## headless is fine), with two made-up pilots on two maps sending to this machine: the first is followed onto its map;
## its map comes back once the watcher has opened one of its own, with N or with Follow a Pilot off and on again; the
## second, sending beside it, changes nothing till the first has gone quiet, and then has the watcher; a pilot on a map
## that isn't among this machine's loads nothing, and is followed again once it's on one that is. Prints a line a check,
## and PILOTS FOLLOWED PASS or FAIL. Not while another flight of this machine sends or follows: the ports are theirs.
## (Till 25 December 2026 each map of a pilot's was loaded once and never again, and two pilots had their maps loaded
## by turns, 8 a second.)

const MAPS := ["plane_2x2_strapwork.json", "plane_penrose_frames.json"]

var main: Node
var failed := 0
## Each pilot: the map it says it's on, its state there, and whether it's sending
var files := MAPS.duplicate()
var states := ["", ""]
var sending := [false, false]
var counts := [0, 0]
var clock := 0.0
var out := PacketPeerUDP.new()


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	run.call_deferred()


func check(passed: bool, text: String) -> void:
	failed += 0 if passed else 1
	print("PILOTS FOLLOWED %s: %s" % ["ok" if passed else "NOT", text])


## The pilots' frame: a state each
func _process(delta: float) -> void:
	clock += delta
	for k in 2:
		if sending[k]:
			counts[k] += 1
			out.put_packet(("ER2 %d %d %f %s\n{}\n%s" % [101 + k, counts[k], 1000.0 * k + clock, files[k], states[k]]).to_utf8_buffer())


func frames(count: int) -> void:
	for k in count:
		await get_tree().process_frame


func flying() -> void:
	await frames(2)
	while main.map == null or main.load_hold >= 0.0:
		await get_tree().process_frame


func seconds(most: float) -> void:
	var until := clock + most
	while clock < until:
		await get_tree().process_frame


## Whether pilot k is followed on its map within so long (s, of the watcher's frames)
func followed(k: int, most := 8.0) -> bool:
	var until := clock + most
	while clock < until:
		await get_tree().process_frame
		if main.link != null and main.link.latest_session == 101 + k and main.map_path.get_file() == files[k] \
				and main.load_hold < 0.0 and main.camera.following != "" and main.camera.follow_problem == "":
			return true
	return false


func where() -> String:
	return "on %s, following %s" % [main.map_path.get_file(), "a state" if main.camera.following != "" else "nothing"]


func run() -> void:
	await flying()
	out.set_dest_address("127.0.0.1", 47475)
	for k in 2:
		main.load_map("res://maps/" + MAPS[k])
		await flying()
		await frames(5)
		states[k] = main.map.flight_state()
	main.maps = main.maps.filter(func(path: String) -> bool: return path.get_file().begins_with("torus_"))
	main.load_map(main.maps[0])
	await flying()
	main.ui.change("app", "spectator", true)
	sending[0] = true
	check(await followed(0), "a pilot is followed onto its map (%s)" % where())
	# A map of the watcher's own
	for down in [true, false]:
		var event := InputEventKey.new()
		event.keycode = KEY_N
		event.pressed = down
		Input.parse_input_event(event)
	await frames(2)
	check(await followed(0), "N pressed: back on the pilot's (%s)" % where())
	main.ui.change("app", "spectator", false)
	await flying()
	main.load_map(main.maps[0])
	await flying()
	await frames(5)
	main.ui.change("app", "spectator", true)
	check(await followed(0), "Follow a Pilot off, another map flown, on again: on the pilot's (%s)" % where())
	# A second pilot beside it
	var loads: int = main.loads
	sending[1] = true
	await seconds(main.link.KEPT + 1.0)
	check(main.loads == loads and main.link.latest_session == 101, "a second pilot sends too: %d maps loaded, still the first's flight" % (main.loads - loads))
	sending[0] = false
	check(await followed(1), "the first gone quiet: the second is followed (%s)" % where())
	sending[0] = true
	loads = main.loads
	await seconds(1.0)
	check(main.loads == loads and main.link.latest_session == 102, "the first back: still the second")
	sending[0] = false
	# A map this machine hasn't got
	files[1] = "nobody has this one.json"
	await seconds(1.0)
	check(main.loads == loads and main.link.map_file == files[1] and main.camera.following == "", "a pilot on a map that isn't here: none loaded")
	files[1] = MAPS[1]
	check(await followed(1) and main.loads == loads, "back on one that is: followed again")
	out.close()
	print("PILOTS FOLLOWED %s" % ("PASS" if failed == 0 else "FAIL (%d)" % failed))
	get_tree().quit()
