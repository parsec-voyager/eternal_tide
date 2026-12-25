extends SceneTree
## A spectator that stops reading never holds the pilot up (godot --headless --path godot --script
## res://tests/link_stalled.gd): a pilot sends 20 MB of states down the cable to one that reads none of them, more than
## the system keeps between the two, and no frame of it waits. Once it's read again, what comes is whole states in their
## order, and the pilot's newest after them. Then a spectator's own link while its view is paused: it goes on taking the
## pilot's states in. (Till 25 December 2026 the pilot waited for the room: its game stood still for as long as the
## spectator's was paused, and the spectator's link was paused with its view.)
## Prints a LINK STALLED line a check, and LINK STALLED PASS or FAIL. Not while another flight of this machine sends or
## follows: the ports are theirs.

const STATE := 2000
const STATES := 10000
## A send that takes this long (ms) has waited (they take a hundredth of one)
const WAITED := 500.0
## How long the spectator reads nothing for (ms) where the pilot does wait: it would for good
const LONGEST := 3000

var failed := 0
var pilot: Node
var read := PackedByteArray()
var sent := false


func check(passed: bool, text: String) -> void:
	failed += 0 if passed else 1
	print("LINK STALLED %s: %s" % ["ok" if passed else "NOT", text])


func _init() -> void:
	run.call_deferred()


func run() -> void:
	stalled()
	await paused_view()
	print("LINK STALLED %s" % ("PASS" if failed == 0 else "FAIL (%d)" % failed))
	quit(0 if failed == 0 else 1)


## A frame of the pilot's: its state sent, how long that took (ms)
func frame(text: String) -> float:
	pilot.clock += 1.0 / 72.0
	var began := Time.get_ticks_usec()
	pilot.send(text, "a.json", "{}")
	return (Time.get_ticks_usec() - began) / 1000.0


## What the spectator has been sent, read off till there's no more: on a thread of its own, once the pilot has sent all
## of it, or stands waiting
func drain(peer: StreamPeerTCP) -> void:
	var began := Time.get_ticks_msec()
	while not sent and Time.get_ticks_msec() - began < LONGEST:
		OS.delay_msec(10)
	take(peer)


func take(peer: StreamPeerTCP) -> void:
	var quiet := 0
	while quiet < 20 or not sent:
		peer.poll()
		var waiting := peer.get_available_bytes()
		quiet = 0 if waiting > 0 else quiet + 1
		if waiting > 0:
			read.append_array(peer.get_data(waiting)[1])
		else:
			OS.delay_msec(10)


func stalled() -> void:
	var server := TCPServer.new()
	pilot = load("res://link.gd").new()
	check(server.listen(pilot.STATE_PORT, "127.0.0.1") == OK, "the cable's port listened on")
	pilot.start_pilot("")
	while not server.is_connection_available():
		frame("before")
		OS.delay_msec(5)
	var spectator := server.take_connection()
	while pilot.cable.get_status() != StreamPeerTCP.STATUS_CONNECTED:
		pilot.cable.poll()
	var reader := Thread.new()
	reader.start(drain.bind(spectator))
	var worst := 0.0
	for k in STATES:
		worst = maxf(worst, frame("%d " % k + "x".repeat(STATE)))
	sent = true
	check(worst < WAITED, "%d states sent to a spectator that reads none: the longest took %.1f ms" % [STATES, worst])
	reader.wait_to_finish()
	# The spectator reads again, and the pilot flies on: what was under way comes to its end, then the newest
	for k in 5:
		frame("last %d" % k)
	take(spectator)
	var states := PackedStringArray()
	var at := 0
	while at + 4 <= read.size() and at + 4 + read.decode_u32(at) <= read.size():
		states.append(read.slice(at + 4, at + 4 + read.decode_u32(at)).get_string_from_utf8())
		at += 4 + read.decode_u32(at)
	# (as many as the system keeps between the two: some 70 on Windows)
	check(at == read.size() and states.size() > 10 and states.size() < STATES, "it reads %d whole states of those %d, %.1f MB, with nothing left over" % [states.size(), STATES, read.size() / 1e6])
	var last := 0
	var whole := true
	for text in states:
		var words := text.get_slice("\n", 0).split(" ")
		whole = whole and words[0] == "ER2" and int(words[2]) > last and text.count("\n") == 2
		last = int(words[2])
	check(whole, "each one a state, newer than the one before")
	check(states[states.size() - 1].ends_with("last 4"), "the pilot's newest is the last")
	pilot.stop()
	pilot.free()
	server.stop()


func paused_view() -> void:
	var link: Node = load("res://link.gd").new()
	root.add_child(link)
	link.start_spectator()
	paused = true
	var sender := PacketPeerUDP.new()
	sender.set_dest_address("127.0.0.1", link.STATE_PORT)
	for k in 30:
		sender.put_packet(("ER2 7 %d %f a.json\n{}\nstate-%d" % [k + 1, Time.get_unix_time_from_system(), k]).to_utf8_buffer())
		await process_frame
	await process_frame
	check(link.state == "state-29" and link.missed == 0, "a paused spectator's link takes in the pilot's states (the last %s)" % link.state)
	paused = false
	link.stop()
	link.free()
