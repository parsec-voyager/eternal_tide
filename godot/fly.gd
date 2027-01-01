extends Camera3D
## Flies the camera about the map. It stays at the origin: the map is drawn about it, so the scene's floats stay small
## however deep it flies.
## - The drone (a controller connected, or --drone): the scene's sticks fly the engine's drone (ErSurfaceMap
##   .fly_controls(): the core's rates, physics and scaling features), its axes mapped as the scene maps them; without
##   a controller the keys: W/S throttle, A/D yaw, the arrows pitch and roll, Z/X scale, C/V zoom, [ and ] lens clip, B brake,
##   O orbit (held: the turns turn the drone about the selected object).
## - The click (the scene's click axis on the controller, or Space) selects what the view points at, its scaling config
##   applied, as the add-on's click does; with the scene's Auto Deselect, letting go lets go of it.
## - Free flight otherwise: WASD move along the view, Q/E down and up, the mouse turns it while it's locked to the
##   window (a click there locks it, the menu and the panel free it); its speed is its height over the surface a second
##   (times speed), so it flies the same at every scale.
## --autopilot=<s>: a test flight of that long, the floor's stats printed every second, then quit: a dive toward the
## surface (--look=<degrees under the horizon>, --dive=<heights a second>), or with --sticks=<throttle>,<yaw>,<pitch>,<roll> (effects: forward thrust is positive) and
## --controls=<control>:<effect>,... (scale, zoom, lens_clip, brake, orbit) the drone flown by those held; --click=<s>
## clicks then (and lets go 0.2 s later). --trace prints every
## frame.
## --spectator: the map follows a pilot's flight and is never flown here (no controller, keys, mouse or autopilot):
## each frame the latest flight state (following: set by whoever receives the pilot's states) goes to the map's
## follow(), and the camera is turned as the drone it gives. --replay-state=<file> (a spectator too): the states a
## pilot's --record-state wrote (main.gd) played back by their times, in real time.

const Args := preload("res://args.gd")
const Pads := preload("res://pads.gd")

var map
## The height past which the free camera flies no faster (map units)
const MOST_HEIGHT := 1e30
@export var speed := 1.0
@export var turn := 0.003
var autopilot := 0.0
## The camera's own lens (its aspect kept, its field of view), as the scene has it: a map with no rig's (view())
var own_lens := [Camera3D.KEEP_HEIGHT, 75.0]
## The autopilot's view (degrees under the horizon) and how fast it dives (heights a second; it glides along the view
## half that)
var look := 51.3
var dive := 0.8
## A test flight's click (--click=<s>): pressed then, let go 0.2 s later
var click_at := -1.0
var click_state := 0
var sticks := []
var held := {}
## The keyboard's controls: each control's keys (more, less)
const KEYS := {"throttle": [KEY_W, KEY_S], "yaw": [KEY_D, KEY_A], "pitch": [KEY_UP, KEY_DOWN], "roll": [KEY_RIGHT, KEY_LEFT],
	"scale": [KEY_X, KEY_Z], "zoom": [KEY_V, KEY_C], "lens_clip": [KEY_BRACKETRIGHT, KEY_BRACKETLEFT], "brake": [KEY_B, KEY_NONE], "orbit": [KEY_O, KEY_NONE]}
## Every key a flight is flown by, easy.gd's and the free camera's among them
const HOLDS := [KEY_W, KEY_A, KEY_S, KEY_D, KEY_Q, KEY_E, KEY_UP, KEY_DOWN, KEY_LEFT, KEY_RIGHT, KEY_SHIFT, KEY_SPACE, KEY_Z,
	KEY_X, KEY_C, KEY_V, KEY_B, KEY_O, KEY_BRACKETLEFT, KEY_BRACKETRIGHT]
var drone := false
## Whether it's flown by the Easy controls (easy.gd sets it: extra is then all there is to fly by, the mouse and the keys
## among it)
var easy := false
## Whether the free camera has the mouse (a click in the window gave it), to be given back once the drone's flown
var mouse_taken := false
## Whether the world drifts by behind the start menu, nobody flying (menu.gd)
var adrift := false
## Whether it's shown plain, without the pilot's HUD and lines of numbers: behind the start menu, and in the first lesson
## (menu.gd and lesson.gd)
var plain := false
## Whether the pilot has touched a control since the flight began (touched()): main.gd's flight log begins then, so an
## app left idle, or a map only looked at, logs no flight; the controller's axes as they first read in it
var handled := false
var rest_axes := PackedFloat64Array()
## Controls' effects from elsewhere (xr.gd: the headset's controllers), on top of the keyboard's. A view turned outright
## ("look_x": the Easy controls', easy.gd, and the first lesson's own turns, lesson.gd) is one frame's, gone once it's
## flown (_process()): whoever turns it so says it anew each frame, and nothing of it is left on whoever flies next
var extra := {}
## Whether a radio's sticks are the panel's for now (gamepad.gd): the flight goes on by its axes as they last were
## (helm.gd's kept_axes()), its feature controls at rest
var radio_rests := false
## The map whose controls are held while the panel has the radio (its hold_controls(): the drone flies on by the flight
## sticks as they were, every feature control at rest, a setting changed meanwhile applied once the panel gives the
## radio back): the map then, or null
var held_on: Object = null
## The sticks for the HUD's gimbals while a gamepad flies (as a radio's axes 0 to 3; empty: the radio's own)
var shown_sticks := []
## The frame the drone was last flown in: held (paused, a map being loaded, behind the start menu) it takes nothing of what's
## asked of it, the head's moves neither (xr.gd's follow_head())
var flown_on := -1
var flown := 0.0
var printed := 0.0
var aimed := false
var clicked := false
## How fast free flight moves the camera, as a drone's own meters a second: auto scale keeps a drone 10 of them over the
## surface, so a height a second is 10 (sound.gd's wind, where there's no drone flown to ask)
var glide := 0.0
## The controller axes that have reported a position (device, axis): Godot reads an axis as 0 until it first moves, which
## for a one-way control (the orbit switch, a throttle at the bottom of its stick) is halfway on; until then it's at
## rest. Forgotten with the controller gone (gone()): Godot has them all at 0 again when it's back, a radio's cable nudged
var reported := {}
## --spectator: the pilot's latest flight state (its map's flight_state(); "" before the first), followed each frame,
## what the map last said was wrong with one (told once while it stays), and how long the last follow() took (us)
var spectator := false
var following := ""
## A spectator's link to its pilot (main.gd's: link.gd), whose newest state is the one followed
var link: Node
var follow_problem := ""
var follow_usec := 0
## --replay-state: the recorded states and their times (s), the one shown now, and how long the replay has run
var replay_times := PackedFloat64Array()
var replay_states := PackedStringArray()
var replay_at := 0
## --replay-speed=<x>: the flight followed x times as fast as it was flown (2: every dive, climb and turn of the
## pilot's at twice their speed, a test's); --replay-to=<s>: only the flight's first so many seconds
var replay_speed := 1.0
var replay_to := 0.0
var replay_loop := false
## --replay-smooth: the states followed drawn on a smooth curve (the map's flight_between()), a flight log's nine a
## second too, not each held till the next's time: how a movie of a flight is made (tests/replay_movie.gd)
var replay_smooth := false
## The replay's clock (s into the flight). It comes to rest on --replay-hold and to --replay-fly to the moment, whatever the
## frames' times, and goes on past the flight's end, whose last state is shown from there on (replay_time())
var replayed := 0.0
## --replay-from=<s>: the replay begins that far into the flight (its state there followed from a standing start);
## --replay-hold=<s>: and stops there, the state then held (a test's: one moment of a flight looked at for a while)
var replay_hold := 0.0
## --replay-fly=<s>: the replay flown on from that far into the flight (a test's: tests/replay_fly.gd): there the map
## takes the drone back from the states (take_flight()), and it flies on by this host's controls, or none, from the
## pose and velocity followed last. A moment of the pilot's flight tried again: what the drone does from there.
var replay_fly := -1.0


func _ready() -> void:
	own_lens = [keep_aspect, fov]
	Input.joy_connection_changed.connect(came)
	for argument in Args.user():
		if argument.begins_with("--autopilot"):
			autopilot = float(argument.trim_prefix("--autopilot=")) if "=" in argument else 20.0
		elif argument.begins_with("--sticks="):
			sticks = Array(argument.trim_prefix("--sticks=").split(",")).map(func(x): return float(x))
		elif argument.begins_with("--click="):
			click_at = float(argument.trim_prefix("--click="))
		elif argument.begins_with("--look="):
			look = float(argument.trim_prefix("--look="))
		elif argument.begins_with("--dive="):
			dive = float(argument.trim_prefix("--dive="))
		elif argument.begins_with("--controls="):
			for pair in argument.trim_prefix("--controls=").split(","):
				held[pair.get_slice(":", 0)] = float(pair.get_slice(":", 1))
		elif argument == "--spectator":
			spectator = true
		elif argument == "--replay-loop":
			replay_loop = true
		elif argument == "--replay-smooth":
			replay_smooth = true
		elif argument.begins_with("--replay-from="):
			replayed = float(argument.trim_prefix("--replay-from="))
		elif argument.begins_with("--replay-hold="):
			replay_hold = float(argument.trim_prefix("--replay-hold="))
		elif argument.begins_with("--replay-speed="):
			replay_speed = float(argument.trim_prefix("--replay-speed="))
		elif argument.begins_with("--replay-fly="):
			replay_fly = float(argument.trim_prefix("--replay-fly="))
		elif argument.begins_with("--replay-to="):
			replay_to = float(argument.trim_prefix("--replay-to="))
		elif argument.begins_with("--replay-state="):
			spectator = true
			load_replay(argument.trim_prefix("--replay-state="))
	drone = "--drone" in Args.user() or not sticks.is_empty() or not held.is_empty()


## A recorded flight's states (main.gd's --record-state: a line {"t":<s>,"state":<the state>} a frame), each kept as
## the text it was written as: parsed and written again, its floats would no longer be exactly the pilot's
func load_replay(path: String) -> void:
	if not FileAccess.file_exists(path):
		push_error("--replay-state: no file %s" % path)
		return
	for line in FileAccess.get_file_as_string(path).split("\n", false):
		var at := line.find(",\"state\":")
		if not line.begins_with("{\"t\":") or at < 0 or not line.ends_with("}"):
			continue
		replay_times.append(float(line.substr(5, at - 5)))
		replay_states.append(line.substr(at + 9, line.length() - at - 10))
	print("replaying %d states over %.1f s from %s" % [replay_states.size(), replay_end(), path])


## How long the replay runs (s): its last state's time
func replay_end() -> float:
	var end: float = replay_times[replay_times.size() - 1] if not replay_times.is_empty() else 0.0
	return minf(end, replay_to) if replay_to > 0.0 else end


## The moment of the flight shown now (s): the clock's, no later than the replay's end. (A frame's step went past the end
## and past --replay-hold, and followed the state it came to: up to half a second of the flight more on a slow machine, and
## another place held at every frame rate, till 28 December 2026)
func replay_time() -> float:
	return minf(replayed, replay_end())


## The clock a frame on
func replay_step(delta: float) -> void:
	if replay_hold > 0.0 and replayed >= replay_hold:
		return
	var next := replayed + delta * replay_speed
	for stop: float in [replay_hold, replay_fly]:
		if stop > replayed:
			next = minf(next, stop)
	# (--replay-loop: from the start again, for a long run of a short flight)
	if replay_loop and next > replay_end():
		next = 0.0
		replay_at = 0
	replayed = next


## The replay's state for now: the last whose time has come, or with --replay-smooth the one on the curve through it and
## its neighbors (the two before and the two after: flight_between())
func replay_state() -> String:
	if not (replay_smooth and map.has_method("flight_between")):
		return whole_state(replay_at)
	var near := range(maxi(replay_at - 1, 0), mini(replay_at + 3, replay_states.size()))
	return map.flight_between(replay_times.slice(near[0], replay_at + 3), PackedStringArray(near.map(whole_state)), replay_time())


## A state of the replay's, whole: a log may have only what's new of it since the one before (ErRooms.logged_state())
func whole_state(at: int) -> String:
	return ClassDB.class_call_static("ErFlight", "whole", replay_states, at)


## A spectator's frame: the replay's state for now (replay_state()), then the latest state followed and
## the camera turned as the drone it gives
func follow_frame(delta: float) -> void:
	if not replay_states.is_empty():
		replay_step(delta)
		while replay_at + 1 < replay_states.size() and replay_times[replay_at + 1] <= replay_time():
			replay_at += 1
		following = replay_state()
	if link != null and link.state != "":
		# (the pilot on another map: nothing to follow till main.gd has loaded it)
		following = link.shown() if link.map_file == link.loaded else ""
	# (nor a map still being made ready, a smooth one's chart: following waits for it, the frame stopped)
	if following == "" or not map.has_method("follow") or (map.has_method("loading") and map.loading()):
		return
	var began := Time.get_ticks_usec()
	var problem: String = map.follow(following)
	follow_usec = Time.get_ticks_usec() - began
	if problem != follow_problem:
		follow_problem = problem
		if problem != "":
			push_error("following: %s" % problem)
	global_transform.basis = map.camera_basis()
	if replay_fly >= 0.0 and replayed >= replay_fly and problem == "" and map.has_method("take_flight"):
		map.take_flight()
		spectator = false
		drone = true
		replay_states.clear()
		print("REPLAY FLY: flown from %.2f s: %s" % [replayed, map.stats()])


func _input(event: InputEvent) -> void:
	if event is InputEventJoypadMotion:
		reported[Vector2i(event.device, event.axis)] = true


## A joypad plugged in has reported nothing yet; one only announced again is as it was (Pads.again)
func came(device: int, connected: bool) -> void:
	if connected and not Pads.back(device):
		for key in reported.keys():
			if key.x == device:
				reported.erase(key)


## The keys held as another window takes the keyboard are let go: their own release goes to that window, and on Linux
## Godot had them down till they were pressed again (W held, Alt-Tab, and the drone thrust on by itself)
func _notification(what: int) -> void:
	if what != NOTIFICATION_APPLICATION_FOCUS_OUT and what != NOTIFICATION_WM_WINDOW_FOCUS_OUT:
		return
	for code in HOLDS:
		for physical in [false, true]:
			if Input.is_physical_key_pressed(code) if physical else Input.is_key_pressed(code):
				var event := InputEventKey.new()
				event.set("physical_keycode" if physical else "keycode", code)
				Input.parse_input_event(event)


## An axis's raw position, NAN until it has reported one (the core takes that as the control at rest). Reported: its
## event seen (_input), or its position read as anything but the 0 Godot gives an axis that hasn't moved yet. Not by
## the event alone: the panel takes a flying controller's events before this node sees them (ui.gd's _input, so
## Godot's own way with a controller doesn't work the panel too), and on the screen the radio then never flew
func axis(device: int, a: int) -> float:
	var key := Vector2i(device, a)
	if not reported.has(key):
		if Pads.axis(device, a) == 0.0:
			return NAN
		reported[key] = true
	return Pads.position(device, a)


func _unhandled_input(event: InputEvent) -> void:
	if spectator:
		return
	if easy:
		return
	if event is InputEventMouseMotion and Input.mouse_mode == Input.MOUSE_MODE_CAPTURED:
		rotate(Vector3.UP, -event.relative.x * turn)
		rotate_object_local(Vector3.RIGHT, -event.relative.y * turn)
	elif event is InputEventKey and event.keycode == KEY_SPACE and not event.echo and map.has_method("select_center"):
		# The click: pressed selects what the view points at, let go lets go of it with Auto Deselect
		if event.pressed:
			map.select_center()
		elif map.has_method("click_released"):
			map.click_released()
	elif event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT and not flies() and get_parent().xr == null:
		Input.mouse_mode = Input.MOUSE_MODE_CAPTURED
		mouse_taken = true


## A new flight, none of its controls touched yet (main.gd's start_flight_log()): what the last one was flown with, its
## throttle left where it was, is these controls' rest
func untouched() -> void:
	handled = false
	rest_axes = PackedFloat64Array()


## Whether these controls say the pilot has touched one: a controller's axis moved from where it first read (a radio's
## throttle rests at an end, not at 0), or a key's or the headset's control in effect (not the head's own small moves)
func touched(axes: PackedFloat64Array, effects: Dictionary) -> bool:
	if rest_axes.size() != axes.size():
		rest_axes = axes.duplicate()
	for a in range(axes.size()):
		# (an axis not reported yet reads NaN, axis(): one that reports since has been moved. Its NaN kept as its rest,
		# no move of it ever counted, and a flight on the radio was never logged till the radio was found again: the
		# user's strapwork torus, smooth Darb torus and smooth monkey flights of 12 December)
		if is_nan(rest_axes[a]):
			if not is_nan(axes[a]):
				return true
			continue
		if not is_nan(axes[a]) and absf(axes[a] - rest_axes[a]) > 0.2:
			return true
	for control in effects:
		# (nor what the Easy controls say of the ground, easy.gd, nor the thrust's way without a thrust)
		if str(control).get_slice("_", 0) in ["shift", "up", "tip"]:
			continue
		if absf(float(effects[control])) > 0.2:
			return true
	return false


## The keyboard's controls, as effects (-1 to 1: the scene's inverts don't apply), those pressed; --sticks and
## --controls (a test flight's) held instead
func keys() -> Dictionary:
	if not sticks.is_empty() or not held.is_empty():
		var out := held.duplicate()
		for k in range(mini(sticks.size(), 4)):
			out[["throttle", "yaw", "pitch", "roll"][k]] = sticks[k]
		return out
	var out := extra.duplicate()
	if easy:
		return out
	for control in KEYS:
		var plus: Key = KEYS[control][0]
		var minus: Key = KEYS[control][1]
		var effect := float(Input.is_key_pressed(plus)) - float(Input.is_key_pressed(minus))
		if effect != 0.0:
			out[control] = effect
	return out


## The camera's clip planes (in drawn units: the map is drawn at render_scale, main.gd's) and lens as the map has them,
## set by main.gd each frame after this frame's flight and the
## map's tick: set before a loop (a scene's in the flight, a surface map's in its tick), the frame drew with the clip end
## the loop's factor short of the drone's new size, black where things lay past it
func view(render_scale: float) -> void:
	near = map.clip_start() * render_scale
	far = map.clip_end() * render_scale
	if map.has_method("fov") and map.fov() > 0.0:
		keep_aspect = Camera3D.KEEP_WIDTH
		fov = map.fov()
	else:
		# (a map with no rig: the camera's own lens, not the map before's)
		keep_aspect = own_lens[0]
		fov = own_lens[1]


## Whether the drone is flown here, not the camera alone nor a pilot's followed: a controller found since (Godot finds
## them a few frames in) flies it too; on either side of the surface (under a sphere's or the Mandelbrot floor the height
## is negative). Nor does what the panel has it flown with keep an autopilot from its dive: with the keyboard or the Easy
## controls saved there it stood still, waiting for them
func flies() -> bool:
	var helm: RefCounted = get_parent().helm
	var flying: bool = not spectator and (drone or (autopilot == 0.0 and (helm.with() in ["easy", "keyboard"] or helm.joypad() >= 0)))
	return flying and map.has_flight() and absf(map.height()) > 0.0 and map.up() != Vector3.ZERO


## Looking down at the surface, some 50 degrees under the horizon (--look), ahead the way it looked before (up: the
## map's there)
func look_ahead(up: Vector3) -> void:
	var ahead := -global_transform.basis.z
	ahead = (ahead - up * ahead.dot(up))
	if ahead.length() < 1e-3:
		ahead = up.cross(Vector3.RIGHT if absf(up.x) < 0.9 else Vector3.FORWARD)
	ahead = ahead.normalized()
	look_at(ahead * cos(deg_to_rad(look)) - up * sin(deg_to_rad(look)), up)
	aimed = true


## The view as a map's flight starts, nothing flown: a map picked while the flight's paused (main.gd's held_frame())
func stand() -> void:
	if spectator:
		return
	if flies():
		global_transform.basis = map.camera_basis()
	elif map.up() != Vector3.ZERO and not aimed:
		look_ahead(map.up())


func _process(delta: float) -> void:
	if spectator:
		follow_frame(delta)
		# The spectator view's camera set here, before any map's own frame reads the camera (the Earth's tiles are
		# chosen for it, the sphere's, the fractal's and the Mandelbrot's views too): placed later in the frame, they
		# were chosen for the drone's camera, not the one the picture is drawn from
		var spectating: Node = get_parent().spectating
		if spectating != null:
			spectating.place(delta)
		return
	# (a new map held till its first picture is whole, main.gd's load_hold: not flown blind)
	if get_parent().load_hold >= 0.0:
		return
	# The world drifting by behind the start menu
	if adrift:
		if map.has_flight():
			get_parent().menu.home_frame(delta)
			global_transform.basis = map.camera_basis()
		else:
			stand()
		return
	# (how far from the surface, either side of it: under a sphere's or the Mandelbrot floor the height is negative, and
	# the controls went dead there)
	var h: float = absf(map.height())
	if click_at >= 0.0 and map.has_method("select_center"):
		if click_state == 0 and flown >= click_at:
			map.select_center()
			click_state = 1
			print("click at %.2f s: %s" % [flown, map.stats()])
		elif click_state == 1 and flown >= click_at + 0.2:
			if map.has_method("click_released"):
				map.click_released()
			click_state = 2
			print("let go at %.2f s: %s" % [flown, map.stats()])
	# The radio that flies, and its click, the panel's while its sticks are (a press that shut it isn't the flight's too)
	var helm: RefCounted = get_parent().helm
	var pad: int = helm.joypad() if helm.with() == "joypad" else -1
	var radio: RefCounted = get_parent().gamepad.radio
	if pad >= 0 and not radio_rests:
		if radio.pressed("click"):
			map.select_center()
			clicked = true
		elif clicked and not radio.held("click"):
			clicked = false
			if map.has_method("click_released"):
				map.click_released()
	if flies():
		if mouse_taken:
			mouse_taken = false
			# (the Easy controls hold it themselves)
			if not easy:
				Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
		var axes := PackedFloat64Array()
		if pad >= 0 and sticks.is_empty() and held.is_empty():
			if radio_rests:
				# The panel has the controller: the flight goes on as its controls were when the panel took it (a
				# throttle that was on stays on: the drone keeps flying past while a setting is changed)
				axes = helm.kept_axes()
			else:
				for a in range(8):
					axes.append(axis(pad, a))
				# (not the sticks held in the panel's stick command: as they were before it)
				if not radio.held("command"):
					helm.keep_axes(axes)
		var effects := keys()
		if effects.has("look_x"):
			# (that frame's alone: kept, the first lesson's first turn was made again every frame, in every map, till the
			# game was quit, by a radio or the pilot's keys, which write nothing here; and a pilot's drone stayed level
			# after the Easy controls. The user, 25 December 2026: "now the drone wont stop spinning")
			extra = {}
			# (and the radio's sticks rest while the lesson has the drone: its own moves are in their place)
			axes = PackedFloat64Array()
		if not handled:
			handled = touched(axes, effects)
		# (held while the panel has the radio, a map chosen in it meanwhile too; given back as it does)
		var hold: bool = radio_rests and map.has_method("hold_controls")
		if hold and held_on != map:
			map.hold_controls(true)
			held_on = map
		elif not hold and held_on != null:
			if is_instance_valid(held_on):
				held_on.hold_controls(false)
			held_on = null
		flown_on = Engine.get_process_frames()
		map.fly_controls(axes, effects, delta)
		global_transform.basis = map.camera_basis()
		if autopilot > 0.0:
			flown += delta
			if "--trace" in Args.user():
				print("frame %d: %s" % [Engine.get_frames_drawn(), map.trace()])
			if flown - printed >= 1.0:
				printed = flown
				print("t %.1f s, %d fps, clip end %s, fog %s: %s | %s" % [flown, Engine.get_frames_per_second(), String.num_scientific(map.clip_end()), String.num_scientific(map.fog_distance()), map.stats(), map.readouts().replace("\n", ", ")])
			if flown >= autopilot:
				get_tree().quit()
		return
	var up: Vector3 = map.up()
	if up != Vector3.ZERO and (not aimed or autopilot > 0.0):
		look_ahead(up)
	var move := Vector3.ZERO
	if autopilot > 0.0:
		flown += delta
		# Dive: toward the surface at most of the height a second (--dive), gliding along the view half that
		move = global_transform.basis.inverse() * (-map.up() * dive) + Vector3(0.0, 0.0, -0.5 * maxf(dive, 0.4))
		if "--trace" in Args.user():
			print("frame %d: %s" % [Engine.get_frames_drawn(), map.trace()])
		if flown - printed >= 1.0:
			printed = flown
			print("t %.1f s: %s" % [flown, map.stats()])
		if flown >= autopilot:
			get_tree().quit()
	else:
		move.x = Input.get_axis("ui_left", "ui_right") + float(Input.is_key_pressed(KEY_D)) - float(Input.is_key_pressed(KEY_A))
		var stick := func(a: JoyAxis) -> float: return Pads.axis(Pads.gamepad(), a) if Pads.gamepad() >= 0 else 0.0
		move.z = float(Input.is_key_pressed(KEY_S)) - float(Input.is_key_pressed(KEY_W)) + stick.call(JOY_AXIS_LEFT_Y)
		move.x += stick.call(JOY_AXIS_LEFT_X)
		move.y = float(Input.is_key_pressed(KEY_E)) - float(Input.is_key_pressed(KEY_Q)) + stick.call(JOY_AXIS_TRIGGER_RIGHT) - stick.call(JOY_AXIS_TRIGGER_LEFT)
		rotate(Vector3.UP, -stick.call(JOY_AXIS_RIGHT_X) * 2.0 * delta)
		rotate_object_local(Vector3.RIGHT, -stick.call(JOY_AXIS_RIGHT_Y) * 2.0 * delta)
	# (and the host's own move of the drone, the headset's Head Moves Drone, as the flown drone takes it)
	var shift := Vector3(extra.get("shift_x", 0.0), extra.get("shift_y", 0.0), extra.get("shift_z", 0.0))
	# (the autopilot's dive on a long frame: no more than a third of a second's dive at once. A step is so much of the
	# height as the frame began, and a frame of 137 ms at 6 heights a second, the glide's own descent with it, was more
	# than the whole height: through the surface, the height 40 times less in a frame)
	var step := minf(delta, 0.35 / absf(dive)) if autopilot > 0.0 and dive != 0.0 else delta
	flown_on = Engine.get_process_frames()
	handled = handled or move != Vector3.ZERO
	glide = 10.0 * move.length() * speed
	# (a move is a Vector3, 32-bit numbers: past 1e37 map units, some 90 s of climbing, it came out infinite and the
	# drone's place no number, for good. Past MOST_HEIGHT it goes on at that height's speed, out and back alike)
	map.fly(global_transform.basis * move * minf(h, MOST_HEIGHT) * speed * step + shift, delta)
