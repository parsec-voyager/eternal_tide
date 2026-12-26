extends SceneTree
## A spectator's end of the cable and what isn't a pilot's (godot --headless --path godot --script
## res://tests/link_strangers.gd): it's reached from this machine alone, where adb carries the headset's to, and by no
## other address of its own; a stream that says a packet is 4 GB is shut, not waited for and kept; and a pilot's states
## are taken in still, in whatever pieces they come, the newest of a pile. (Till 25 December 2026 anyone on the network
## could connect, and all that was sent was kept: 1.2 GB of it, tried.)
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
