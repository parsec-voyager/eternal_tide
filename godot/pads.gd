extends RefCounted
## The controllers that can fly the drone: Godot's joypads without the headset's own. Android lists each Quest Touch
## controller as a gamepad too (Meta's vendor 0x2833, its name only "Device 0x" and 16 hex digits, its axes never
## moving). xr.gd reads the Touch controllers by OpenXR.


## Godot's joypads as connected() last looked through them, in which frame, and those of them that can fly
static var listed: Array = []
static var listed_on := -1
static var flyers: Array[int] = []
## A test's own joypads in place of those connected: each one's number (one no real joypad has) -> [its name, whether it's a
## gamepad]; empty: none connected, whatever is; null: the real ones. Their axes and buttons are moved by events of theirs
## (Input.parse_input_event()): a radio flown where there's none, and with one on the desk too
static var made = null
## Each joypad's axes as they were in the last frame it was there: pad -> [its name, the frame, its axes, when (ms)]
static var last := {}
## The joypads announced again and not heard from since: pad -> [its axes as they were, as Godot had them when it came
## back (at 0, but for one whose event was still under way), the frame it came back in]. Android announces every controller
## again each time one of the headset's own apps changes (every quarter of an hour, in the middle of a flight): gone and
## back at once, every axis at 0 till its next event, which brings them all, and none comes while the sticks are still.
## Read as they stood, a radio's throttle was off and the switch its click is on let go of what was selected (the user's
## flights, 28 December 2026 to 1 January 2027). Its buttons aren't held so: one let go meanwhile is never told of
static var again := {}
## Those of them heard from in the last frame: an axis whose event is still under way is as it was for that frame more
static var heard := {}
const AXES := 10
## No joypad last seen longer ago is only announced again (ms): one pulled out and plugged in while the app slept, no
## frame between, is a new one
const AWAY := 1000


## The joypads connected (read-only). Asked some ten times a frame: looked through once a frame, and again as soon as
## Godot lists others
static func connected() -> Array[int]:
	var now: Array = Input.get_connected_joypads() if made == null else made.keys()
	var frame := Engine.get_process_frames()
	if frame == listed_on and now == listed:
		return flyers
	listed = now
	listed_on = frame
	var pads: Array[int] = []
	for pad in now:
		var name := name_of(pad)
		if not (name.length() == 25 and name.begins_with("Device 0x") and name.substr(9).is_valid_hex_number()):
			pads.append(pad)
	pads.make_read_only()
	flyers = pads
	for pad in pads:
		look(pad, frame)
	return flyers


static func look(pad: int, frame: int) -> void:
	if heard.erase(pad):
		again.erase(pad)
	elif again.has(pad) and raw(pad) != again[pad][1]:
		heard[pad] = true
	last[pad] = [name_of(pad), frame, range(AXES).map(func(a: int) -> float: return axis(pad, a)), Time.get_ticks_msec()]


static func raw(pad: int) -> Array:
	return range(AXES).map(func(a: int) -> float: return Input.get_joy_axis(pad, a))


## A joypad has come (Godot's joy_connection_changed): whether it's one announced again, there till the last frame or the
## one before
static func back(pad: int) -> bool:
	var was: Array = last.get(pad, ["", 0, [], 0])
	heard.erase(pad)
	again.erase(pad)
	if was[0] != name_of(pad) or Engine.get_process_frames() - was[1] > 2 or Time.get_ticks_msec() - was[3] > AWAY:
		return false
	again[pad] = [was[2], raw(pad), Engine.get_process_frames()]
	return true


## Whether it was announced again in this frame: its buttons read as let go, whatever's held
static func just_back(pad: int) -> bool:
	return again.has(pad) and again[pad][2] == Engine.get_process_frames()


## A joypad's axis as Godot has it, or as it was till one announced again is heard from
static func axis(pad: int, a: int) -> float:
	var value := Input.get_joy_axis(pad, a)
	return again[pad][0][a] if value == 0.0 and a < AXES and again.has(pad) else value


static func name_of(pad: int) -> String:
	return made[pad][0] if made != null and made.has(pad) else Input.get_joy_name(pad)


## Whether it's a gamepad: a joypad Godot has a layout of (which of its axes is which stick), which a radio's isn't
static func is_gamepad(pad: int) -> bool:
	return made[pad][1] if made != null and made.has(pad) else Input.is_joy_known(pad)


## The joypad "A radio" is flown with (and set up by, in the panel): the first that isn't a gamepad, whichever was
## connected first, else a gamepad flown by its axes; -1 with none
static func radio() -> int:
	return first(false)


## The one "A gamepad" is flown with: the first there is, else a radio; -1 with none
static func gamepad() -> int:
	return first(true)


static func first(gamepads: bool) -> int:
	var pads := connected()
	for pad in pads:
		if is_gamepad(pad) == gamepads:
			return pad
	return pads[0] if not pads.is_empty() else -1


## A gamepad's two sticks as the HUD's gimbals show them ([right x, right y, left y, left x], each -1 to 1, right and up
## positive), by Godot's layout of it (which stick is which, whatever order the pad sends its axes in), as the add-on's
## HUD reads a gamepad by SDL's layout. A radio has no such layout: its gimbals are its first four axes (hud.gd,
## gamepad.gd's radio_sticks()). Taken so, a gamepad's sticks came out on the wrong gimbals, the right one's on its
## side: its axes go left x, left y, right x, right y, down positive, where a radio's go right x, right y, left y,
## left x.
static func gimbals(pad: int) -> Array:
	return [axis(pad, JOY_AXIS_RIGHT_X), -axis(pad, JOY_AXIS_RIGHT_Y), -axis(pad, JOY_AXIS_LEFT_Y), axis(pad, JOY_AXIS_LEFT_X)]


## Each joypad's axes' least and most as Android has them, by Godot's axis index (pad -> [its name, [[least, most],
## ...], when it was asked (ms)]); empty off Android
static var ranges := {}
## A test's own in place of Android's class of input devices, android.view.InputDevice (null: Android's, if it's there)
static var android = null
## How long till Android is asked again for a joypad it had nothing on (ms)
const ASK_AGAIN := 1000


## A joypad's axis as a radio's channel: -1 to 1 over its whole travel. The desktop gives every axis of a plain
## joystick so; Android gives its throttle, gas and brake axes as 0 to 1 (a radio's seventh channel is one: a control
## on it never read below its rest, so Lens Clip only went one way), and those are stretched here. Only a joystick
## Godot has no gamepad layout for: a gamepad's triggers are 0 to 1 on both, at rest at 0.
static func position(pad: int, a: int) -> float:
	var value := axis(pad, a)
	if (OS.get_name() != "Android" and android == null) or is_gamepad(pad):
		return value
	var of := ranges_of(pad)
	if a < of.size() and of[a][0] >= 0.0 and of[a][1] > of[a][0]:
		return 2.0 * (value - of[a][0]) / (of[a][1] - of[a][0]) - 1.0
	return value


## The least and most of each of a joypad's axes, kept once Android has said them
static func ranges_of(pad: int) -> Array:
	var name := name_of(pad)
	var kept = ranges.get(pad)
	var known: bool = kept != null and kept[0] == name
	if known and (not kept[1].is_empty() or Time.get_ticks_msec() - kept[2] < ASK_AGAIN):
		return kept[1]
	var of := android_ranges(name)
	ranges[pad] = [name, of, Time.get_ticks_msec()]
	# (what the device said of it kept in the app's data, user://controllers.txt: a radio takes the headset's only
	# socket, so nothing can be read from it over the cable while it flies)
	if android == null and not (known and of.is_empty()):
		var report := FileAccess.open("user://controllers.txt", FileAccess.READ_WRITE if FileAccess.file_exists("user://controllers.txt") else FileAccess.WRITE)
		if report != null:
			report.seek_end()
			report.store_line("%s: %s: axes' least and most %s" % [Time.get_datetime_string_from_system(), name, of])
	return of


## The least and most of each axis of the Android input device of that name, in Godot's order of its axes (Godot's
## Android input: a joystick's or gamepad's axes but the hat's, each once, sorted by Android's axis code); empty if
## there's none. No method of a Java object is called here that Godot's own objects have too (a list's get()): Godot
## asks its own first, and only a debug build then refuses what's wrong for it and goes on to Java's. In a release build
## it answers null, without an error: in the download a radio had no ranges, and Lens Clip went one way (27 December
## 2026)
static func android_ranges(name: String) -> Array:
	const JOYSTICK := 0x01000010
	const GAMEPAD := 0x00000401
	const HATS := [15, 16]
	const CODES := 64
	var devices = android if android != null else JavaClassWrapper.wrap("android.view.InputDevice")
	if devices == null:
		return []
	for id in devices.getDeviceIds():
		var device = devices.getDevice(id)
		if device == null or device.getName() != name:
			continue
		var of := []
		for code in range(CODES):
			var r = device.getMotionRange(code, JOYSTICK)
			if r == null:
				r = device.getMotionRange(code, GAMEPAD)
			if r != null and not code in HATS:
				of.append([float(r.getMin()), float(r.getMax())])
		if not of.is_empty():
			return of
	return []
