extends SceneTree
## The spectator's link when the pilot changes map within one session (godot --headless --path godot --script
## res://tests/link_switch.gd): the states of the map before are gone once the first of the next one's has come in, so
## the new map is never followed with an old map's state. LINK SWITCH PASS if so (and a second pilot is left alone till
## the first has gone quiet; and a map's file is known by its whole name, spaces in it or not; and the backlog thrown away
## after a stall keeps the newest states; and a link started as another stops, the panel's switch from sending to
## following or back, has its ports). Not while another flight of this Mac sends or follows: the ports are theirs.

var failed := 0


func check(passed: bool, text: String) -> void:
	failed += 0 if passed else 1
	print("LINK SWITCH %s: %s" % ["ok" if passed else "NOT", text])


func packet(session: int, count: int, time: float, file: String, state: String) -> PackedByteArray:
	return ("ER2 %d %d %f %s\n{}\n%s" % [session, count, time, file, state]).to_utf8_buffer()


func _init() -> void:
	var link: Node = load("res://link.gd").new()
	var way := [0, 0, 0.0]
	var now := Time.get_unix_time_from_system()
	for k in range(5):
		link.take(packet(7, k + 1, now + k * 0.014, "zoom.scene.json", "scene-%d" % k), way)
	check(link.history.size() == 5 and link.map_file == "zoom.scene.json", "five states of the scene map kept")
	# the same session, the pilot on the Earth now
	link.take(packet(7, 6, now + 0.1, "google_earth.earth.json", "earth-0"), way)
	check(link.history.size() == 1 and link.map_file == "google_earth.earth.json", "the first state of the Earth: the scene's gone")
	check(link.history[0][1] == "earth-0" and link.state == "earth-0", "and it's the one to follow")
	for k in range(1, 4):
		link.take(packet(7, 6 + k, now + 0.1 + k * 0.014, "google_earth.earth.json", "earth-%d" % k), way)
	check(link.history.size() == 4, "the Earth's states go on being kept")
	# another session while this one's still sending: another pilot's
	link.take(packet(8, 1, now + 1.0, "google_earth.earth.json", "earth-new"), way)
	check(link.history.size() == 4 and link.state == "earth-3" and link.latest_session == 7, "a second pilot's state is left alone")
	# and once it's gone quiet: the pilot started again, or the other one, cleared as before
	for k in range(10):
		link._process(10.0)
	check(link.quiet < link.KEPT, "ten long frames of this end's say nothing of the pilot (%.1f s)" % link.quiet)
	for k in range(30):
		link._process(0.1)
	link.take(packet(8, 2, now + 1.1, "google_earth.earth.json", "earth-new"), way)
	check(link.history.size() == 1 and link.state == "earth-new", "quiet for %.1f s: a new session starts again" % link.KEPT)
	# a map saved with spaces in its name (from Blender: any name goes), and one that isn't a name of a map's file
	link.take(packet(8, 3, now + 1.2, "My first map.sphere.json", "mine"), way)
	check(link.map_file == "My first map.sphere.json" and link.state == "mine", "a map's name with spaces in it (%s)" % link.map_file)
	link.take(packet(8, 4, now + 1.3, "../../elsewhere/odd.json", "odd"), way)
	check(link.map_file == "odd.json", "a path is a file of the maps' folder (%s)" % link.map_file)
	# The socket's buffer: 500 states of 1.5 KB sent while nothing takes them in (a stall) are all there after it on a Mac.
	# Linux and Windows keep fewer unless the whole system is told to (88 and 92 on GitHub's, 24 December 2026): a second's
	var listener := PacketPeerUDP.new()
	check(listener.bind(47999, "127.0.0.1", link.RECV_BUFFER) == OK, "a socket bound with the link's buffer")
	var sender := PacketPeerUDP.new()
	sender.set_dest_address("127.0.0.1", 47999)
	var body := PackedByteArray()
	body.resize(1500)
	for k in range(500):
		sender.put_packet(body)
	OS.delay_msec(300)
	var waiting := listener.get_available_packet_count()
	var kept := 495 if OS.get_name() == "macOS" else 72
	check(waiting >= kept, "of 500 states sent in a stall %d are kept (at least %d)" % [waiting, kept])
	listener.close()
	sender.close()
	# Send to Spectators switched to Follow a Pilot and back in one run: main.gd starts the new link in the frame the
	# old one is stopped in, its node still there until the frame's end, and the new one has the ports all the same
	var flying: Node = load("res://link.gd").new()
	flying.start_pilot("")
	var beacon_port: int = flying.socket.get_local_port()
	check(beacon_port == flying.BEACON_PORT, "a pilot listens for spectators on the beacons' port (%d)" % beacon_port)
	flying.stop()
	var following: Node = load("res://link.gd").new()
	following.start_spectator()
	check(following.hearing.is_bound() and following.socket.is_bound(), "a spectator started as the pilot's link stops hears pilots, and takes states in")
	following.stop()
	var again: Node = load("res://link.gd").new()
	again.start_pilot("")
	check(again.socket.get_local_port() == again.BEACON_PORT, "a pilot started as the spectator's link stops listens for spectators (port %d)" % again.socket.get_local_port())
	again.stop()
	for node in [flying, following, again]:
		node.free()
	print("LINK SWITCH PASS" if failed == 0 else "LINK SWITCH FAIL")
	link.free()
	quit()
