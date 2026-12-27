extends SceneTree
## A spectator's end of the cable and what isn't a pilot's (godot --headless --path godot --script
## res://tests/link_strangers.gd): it's reached from this machine alone, where adb carries the headset's to, and by no
## other address of its own; a stream that says a packet is 4 GB is shut, not waited for and kept; and a pilot's states
## are taken in still, in whatever pieces they come, the newest of a pile. (Till 25 December 2026 anyone on the network
## could connect, and all that was sent was kept: 1.2 GB of it, tried.) Then over the air: a packet of the followed
## pilot's run from another machine, its count past all others or its map another, isn't followed, and one that was, the
## pilot being quiet, is only till it's quiet itself. (Till 27 December 2026 one such packet and the pilot was never
## followed again.)
## Prints a LINK STRANGERS line a check, and LINK STRANGERS PASS or FAIL. Not while another flight of this machine sends
## or follows: the ports are theirs.

var failed := 0
var link: Node


func check(passed: bool, text: String) -> void:
	failed += 0 if passed else 1
	print("LINK STRANGERS %s: %s" % ["ok" if passed else "NOT", text])


func _init() -> void:
	link = load("res://link.gd").new()
	link.start_spectator()
	from_elsewhere()
	too_big()
	a_pilot()
	another_machine()
	link.stop()
	link.free()
	print("LINK STRANGERS %s" % ("PASS" if failed == 0 else "FAIL (%d)" % failed))
	quit(0 if failed == 0 else 1)


## The spectator's frames, so many, a hundredth of a second each
func frames(count: int) -> void:
	for k in count:
		link.take_in()
		OS.delay_msec(10)


func connected(address: String) -> StreamPeerTCP:
	var peer := StreamPeerTCP.new()
	peer.connect_to_host(address, link.STATE_PORT)
	for k in 100:
		peer.poll()
		if peer.get_status() != StreamPeerTCP.STATUS_CONNECTING:
			break
		OS.delay_msec(10)
	return peer


func from_elsewhere() -> void:
	var tried := 0
	for address in IP.get_local_addresses():
		if address.contains(":") or address.begins_with("127."):
			continue
		tried += 1
		# (told by the spectator's end, not by the caller's: on a Mac Godot says "connected" for a moment at a port nobody
		# listens on, too, and this failed there the first time it was run, 25 December 2026)
		var stranger := connected(address)
		var reached := false
		for k in 20:
			stranger.poll()
			reached = reached or link.server.is_connection_available()
			OS.delay_msec(10)
		check(not reached, "not reached by this machine's address on a network")
		stranger.disconnect_from_host()
	print("LINK STRANGERS: %d such addresses" % tried)


func too_big() -> void:
	var stranger := connected("127.0.0.1")
	check(stranger.get_status() == StreamPeerTCP.STATUS_CONNECTED, "reached from this machine")
	frames(3)
	check(link.streams.size() == 1, "and listened to")
	stranger.put_u32(4000000000)
	stranger.put_data("x".repeat(10000).to_utf8_buffer())
	frames(5)
	stranger.poll()
	check(link.streams.is_empty() and link.received == 0, "a packet of 4 GB said: shut")


func a_pilot() -> void:
	var pilot := connected("127.0.0.1")
	frames(3)
	var bytes := PackedByteArray()
	for k in 300:
		var packet := ("ER2 7 %d %f a.json\n{}\nstate-%d" % [k + 1, Time.get_unix_time_from_system(), k]).to_utf8_buffer()
		var length := PackedByteArray([0, 0, 0, 0])
		length.encode_u32(0, packet.size())
		bytes.append_array(length + packet)
	# (cut in the middle of a length, and of a state)
	var last := bytes.size() - 30
	pilot.put_data(bytes.slice(0, 2))
	frames(2)
	pilot.put_data(bytes.slice(2, last))
	frames(3)
	check(link.state == "state-298", "a pile of states, the last cut: the newest whole one is followed (%s)" % link.state)
	check(link.received == link.BACKLOG, "%d of them taken in, the newest" % link.received)
	pilot.put_data(bytes.slice(last))
	frames(3)
	check(link.state == "state-299", "the rest of it come, that one is (%s)" % link.state)
	pilot.disconnect_from_host()


## A state of a run over the air from an address, or down the cable from ""
func state(run: int, count: int, from: String, says: String, file := "a.json") -> void:
	var packet := "ER2 %d %d %f %s\n{}\n%s" % [run, count, Time.get_unix_time_from_system(), file, says]
	link.take(packet.to_utf8_buffer(), link.by_cable if from == "" else link.by_air, from)


func another_machine() -> void:
	const PILOT := "10.0.0.2"
	const STRANGER := "10.0.0.9"
	const PAST_ALL := 9000000000000000000
	link.quiet = link.KEPT
	state(9, 1, PILOT, "first")
	check(link.state == "first", "the run before quiet: the next pilot is followed")
	state(9, PAST_ALL, STRANGER, "stranger")
	state(9, 2, STRANGER, "stranger", "b.json")
	check(link.state == "first" and link.map_file == "a.json", "its run said by another machine: left alone (%s)" % link.state)
	state(9, 2, PILOT, "second")
	check(link.state == "second", "and the pilot followed on")
	state(9, 3, "", "third")
	state(9, 4, PILOT, "fourth")
	check(link.state == "fourth", "down its cable too, and over the air again")
	state(9, 3, PILOT, "third")
	check(link.state == "fourth", "an older one that comes late is not")
	link.quiet = link.KEPT
	state(9, PAST_ALL, STRANGER, "stranger")
	state(9, 5, PILOT, "fifth")
	check(link.state == "stranger", "the pilot quiet, whoever sends then is followed")
	link.quiet = link.KEPT
	state(9, 6, PILOT, "sixth")
	state(9, 7, PILOT, "seventh")
	check(link.state == "seventh" and link.history.size() == 2, "till it's quiet itself: the pilot again, from its own count")
	# (the address is the one a datagram comes from)
	var sender := PacketPeerUDP.new()
	sender.connect_to_host("127.0.0.1", link.STATE_PORT)
	link.quiet = link.KEPT
	sender.put_packet(("ER2 11 1 %f a.json\n{}\nsent" % Time.get_unix_time_from_system()).to_utf8_buffer())
	frames(3)
	check(link.state == "sent" and link.followed == "127.0.0.1", "a datagram's address is known (%s)" % link.followed)
