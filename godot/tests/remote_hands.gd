extends RefCounted
## A made-up wearer for the stand-in headset (tools/stand_in_headset.sh with HANDS=1): the head and two Valve Index
## controllers, moved and pressed by a test through the stand-in's own port, so all of it comes to the game the way a
## real headset's does, by OpenXR and the controllers' map of buttons. Set what's held, then send() it.

const PORT := 4242

class Hand:
	## Where it's held (the room's space, meters)
	var place := Transform3D()
	var trigger := 0.0
	## How hard the grip is squeezed; its own value is 1 all the while, a hand lies round it
	var force := 0.0
	var stick := Vector2.ZERO
	var pad_force := 0.0
	var a := false
	var b := false
	var stick_click := false

	static func put_place(to: StreamPeerBuffer, at: Transform3D) -> void:
		var turn := at.basis.get_rotation_quaternion()
		for value in [turn.x, turn.y, turn.z, turn.w, at.origin.x, at.origin.y, at.origin.z]:
			to.put_float(value)

	func write(to: StreamPeerBuffer) -> void:
		put_place(to, place)
		# (how fast it moves and turns, and the fingers' curls)
		for i in range(6 + 5):
			to.put_float(0.0)
		for value in [trigger, 1.0, force, stick.x, stick.y, pad_force, 0.0, 0.0]:
			to.put_float(value)
		# (tracked by hand, in use; the system's button clicked, touched; A; B; the trigger; the stick; the pad touched)
		for on in [true, true, false, false, a, a, b, b, trigger > 0.9, trigger > 0.0, stick_click, stick != Vector2.ZERO,
				pad_force > 0.0, false, false, false]:
			to.put_u8(int(on))


var head := Transform3D(Basis(), Vector3(0.0, 1.6, 0.0))
var left := Hand.new()
var right := Hand.new()
var line := StreamPeerTCP.new()


func _init() -> void:
	left.place.origin = Vector3(-0.2, 1.3, -0.3)
	right.place.origin = Vector3(0.2, 1.3, -0.3)
	line.connect_to_host("127.0.0.1", PORT)


## Whether the stand-in listens (asked till it says)
func there() -> bool:
	line.poll()
	return line.get_status() == StreamPeerTCP.STATUS_CONNECTED


func send() -> void:
	var to := StreamPeerBuffer.new()
	to.put_data("mndrmt3".to_ascii_buffer())
	to.put_u8(0)
	# (each eye's own lens and place: not given)
	for i in range(2 * 12):
		to.put_float(0.0)
	Hand.put_place(to, head)
	to.put_u32(0)
	left.write(to)
	right.write(to)
	line.poll()
	line.put_data(to.data_array)
