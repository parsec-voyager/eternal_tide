extends CanvasLayer
## The start menu, and the flight's pause menu: a short list over a live world. The app opens on it, the last world flown
## drifting by behind (home); in a flight Esc opens it (and with the Easy controls a gamepad's or the headset's menu
## button), the flight paused under it. Its pages: the list, the worlds with their pictures (worlds.json), the way to
## making one's own, the credits, the key the Earth needs (earth_key.gd's), what one flies with, asked at the very first
## start and answered by touching it, and what says that nothing flies here because a pilot's followed, with none found
## (watch_for_pilot()).
##
## Worked by the mouse, the keyboard's arrows and Enter, a gamepad or a radio (gamepad.gd) and the Quest controllers
## (xr.gd: it's shown in the settings panel's place, with its pointer), by the panel's own names: is_open, nav(),
## nav_sticks(), nav_back(). A launch with arguments of its own (a test, a map) goes straight to its flight; --menu
## opens it there too.

const Args := preload("res://args.gd")
const Pads := preload("res://pads.gd")

const WORLDS := "res://worlds.json"
const GUIDE := "https://github.com/parsec-voyager/eternal_tide/tree/main/blender#readme"
const NOTICES := "THIRD_PARTY.txt"
const NOTICES_PAGE := "https://github.com/parsec-voyager/eternal_tide/blob/main/THIRD_PARTY.txt"
## What the pages are laid out in: this many units high and wide on the screen, and this many wide in the headset
const HEIGHT := 720.0
const WIDTH := 1280.0
const HEADSET_WIDTH := 520.0
## The space round a sheet in the headset
const EDGE := 20.0
const INK := Color(0.04, 0.055, 0.165)
const PAPER := Color(0.92, 0.93, 0.97)
const DIM := Color(0.655, 0.67, 0.74)
const YELLOW := Color(0.94, 0.88, 0.5)
const GLASS := Color(0.05, 0.06, 0.11, 0.88)
## A locked world's picture, dimmed
const LOCKED := Color(0.4, 0.42, 0.5)
## The devices one flies with (the app's fly_with): how the menu names them and their pictures
const DEVICES := {"keyboard": ["Keyboard and mouse", "keyboard and mouse"], "gamepad": ["Gamepad", "a gamepad"],
	"joypad": ["Radio", "a radio"], "quest": ["Quest controllers", "the Quest controllers"],
	"vr": ["VR controllers", "the VR controllers"]}
## How far a stick is moved from where it rested to say it's the one to fly with
const MOVED := 0.4
## The home view's drift, in the drone's own meters a second (it's ten of them over the ground): on ahead, and down at
## first, less and less; how far its view is tipped down once it's there (degrees), and how fast it gets there and
## turns (degrees a second). A world with no ground only turns.
const DRIFT := 1.6
const SINK := 3.0
const SINK_FOR := 14.0
const SETTLED := -14.0
const TIP_RATE := 7.0
const TURN_RATE := 1.2
## The haze behind the titles over the world (add_haze()): its color where the map has no sky, or one darker than that,
## and how far down it goes
const HAZE := Color(0.373, 0.628, 0.961)
const HAZE_LEAST := 0.25
const HAZE_DOWN := 250.0
const QUIT_WAIT := 4.0
## How long a pilot to follow is looked for before the menu says there's none (s): one that flies is found in a second
const FIND_FOR := 3.0

var main
var is_open := false
## Whether the world's drifting behind the menu, no flight begun in it
var home := false
## The page that comes back once the settings panel is shut ("": none, the flight does)
var behind := ""
var page := ""
var worlds_title := "Worlds"
## The worlds' page: its cards (a map's path -> its button), and the folder shown, in the list beside them
var cards := {}
var folder_item: Button
var root: Control
var units := 1.0
## The home view: how long it has drifted, the loading it's of (main.loads), and the flight as it began, to begin again
## from there
var drifted := 0.0
var drift_of := -1
var began := ""
## The home view put back where it began, for a pilot: its flight's to begin the frame after, the ground there found
var returned := false
## The mouse as it was before the menu opened
var mouse_before := Input.MOUSE_MODE_VISIBLE
var quit_asked := 0.0
var quit_item: Button
## What the credits scroll, while they're shown
var scrolls: RichTextLabel
## Where each controller's axes rested as the devices' page opened ([device, axis] -> position)
var rested := {}
## What the list's Sound turned off last, to turn on again (switch_sound())
var silenced := {"wind": true}
## The pictures read so far (own_picture())
var pictures := {}
## How long a pilot's been looked for with nothing open over the picture (s), and whether it's to go on looking without
## a word (watch_for_pilot())
var unfound := 0.0
var waits := false


func start(owner_main) -> void:
	main = owner_main
	layer = 11
	process_mode = Node.PROCESS_MODE_ALWAYS
	root = Control.new()
	root.visible = false
	add_child(root)
	main.ui.closed.connect(func() -> void:
		if behind != "":
			var back := behind
			behind = ""
			open(back))
	get_viewport().size_changed.connect(func() -> void:
		if is_open:
			show_page(page))


## Whether a launch opens on the menu: one with nothing asked of it but where its settings are kept
static func at_start() -> bool:
	var asks := Array(Args.user()).filter(func(a: String) -> bool: return not a.begins_with("--profile=") and not a in ["--window", "--vr"])
	return asks.is_empty() or "--menu" in asks


## The menu over the world drifting by, as the app starts: the very first time, what to fly with first
func go_home() -> void:
	set_home(true)
	open("no headset" if main.xr == null and "--vr" in Args.user() else first_page())


func first_page() -> String:
	return "devices" if main.ui.first_start else "list"


func set_home(on: bool) -> void:
	# (a flight in a PC's headset begins the way its wearer looks as they ask for it, wherever they sat down)
	if home and not on and main.xr != null and main.xr.pc:
		main.xr.uncentered = true
	home = on
	main.camera.adrift = on
	main.camera.plain = on
	# (the engine's lines come and go with it)
	main.show_text(main.ui.app("text"))


## Opened on a page, the worlds' with those words over them in place of its name
func open(to := "list", over := "Worlds") -> void:
	worlds_title = over
	if not is_open:
		mouse_before = Input.mouse_mode
		Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
	is_open = true
	root.visible = true
	# (a flight stops under it; the home view goes on, and so does a pilot's that's only watched here)
	get_tree().paused = not home and not main.camera.spectator
	show_page(to)
	if main.xr != null:
		main.xr.show_front()


func shut() -> void:
	is_open = false
	root.visible = false
	scrolls = null
	get_viewport().gui_release_focus()
	if main.xr != null:
		main.xr.show_front()


## Back to the flight (or into the home view's: with the Easy controls on from where it has drifted to, for a pilot as
## the map begins)
func fly() -> void:
	shut()
	get_tree().paused = false
	Input.mouse_mode = mouse_before
	if not home:
		return
	if main.easy.on() or main.camera.spectator or drifted == 0.0 or drift_of != main.loads:
		set_home(false)
	elif began != "" and main.map.has_method("take_flight") and main.map.follow(began) == "":
		# (home_frame() has the rest)
		returned = true
	else:
		set_home(false)
		main.load_map(main.map_path)


func fly_world(path: String) -> void:
	if main.earth_key.locked(path):
		main.earth_key.open("worlds", "", path)
		return
	leave()
	main.load_map(path)


## Shut for a flight of its own, a world's or the lesson's: whatever was under it is over, a pilot followed too
func leave() -> void:
	set_home(false)
	fly()
	main.stop_following()


## The settings panel, over which the menu comes back
func settings() -> void:
	behind = "list"
	shut()
	if main.xr != null:
		main.xr.set_panel(true)
	else:
		main.ui.set_open(true)


## What it's flown with from now on; the first time, by the Easy controls (a radio is a pilot's either way), without the
## engine's lines of numbers on any world (they're kept by map: F1 brings them back on the one flown)
func choose(device: String) -> void:
	if main.ui.first_start:
		main.ui.first_start = false
		# (not the first time on this computer: the headset's flown as its screen is)
		if not main.ui.taken_over:
			main.ui.profile["app"]["text"] = false
			main.show_text(main.ui.app("text"))
			main.ui.change("app", "controls", "easy")
	main.ui.change("app", "fly_with", device)
	show_page("list")


# ----- the home view -----

## The home view's frame, in place of a flight's (fly.gd's)
func home_frame(delta: float) -> void:
	if returned:
		returned = false
		main.map.start_over()
		main.map.take_flight()
		set_home(false)
	else:
		main.map.fly_controls(PackedFloat64Array(), drift(delta), delta)


## This frame's move of the home view, as the flight's controls (easy.gd's: the view turned and kept level, with the
## drone's own move, which needs no thrust): down from the map's start to among its frames, then on over them, slowly
## turning. The headset's stands still: nothing moves by itself about a wearer who has just put it on.
func drift(delta: float) -> Dictionary:
	var fresh: bool = drift_of != main.loads
	if fresh:
		drift_of = main.loads
		drifted = 0.0
		began = ""
	elif began == "" and main.map.has_method("flight_state"):
		# (once it has flown a frame: its size is set in its first)
		began = main.map.flight_state()
	if fresh:
		# (its first frame as the map has it, nothing leveled yet: that's what a pilot's flight begins from)
		return {}
	var up: Vector3 = main.easy.ground()
	var effects := {"look_x": 0.0, "look_y": 0.0, "up_x": up.x, "up_y": up.y, "up_z": up.z, "tip_most": 0.0 if main.xr != null else main.easy.TIP_MOST}
	drifted += delta
	if main.xr != null:
		return effects
	effects["look_x"] = deg_to_rad(TURN_RATE) * delta
	if main.easy.walled():
		return effects
	var view: Basis = main.camera.global_transform.basis.orthonormalized()
	var tip := rad_to_deg(asin(clampf(-view.z.dot(up), -1.0, 1.0)))
	effects["look_y"] = deg_to_rad(clampf(SETTLED - tip, -TIP_RATE * delta, TIP_RATE * delta))
	var ahead := (-view.z + up * view.z.dot(up)).normalized()
	# (no more than so much of the height a frame, however long the frame)
	var move: Vector3 = (ahead * DRIFT - up * SINK * exp(-drifted / SINK_FOR)) * minf(delta, 0.1) * main.map.drone_scale()
	effects.merge({"shift_x": move.x, "shift_y": move.y, "shift_z": move.z})
	return effects


# ----- worked by whatever's at hand -----

func _input(event: InputEvent) -> void:
	if not is_open:
		return
	# (a controller works it through gamepad.gd, not by Godot's own way with one)
	if (page == "devices" and touched(event)) or event is InputEventJoypadButton or event is InputEventJoypadMotion:
		get_viewport().set_input_as_handled()
		return
	if not (event is InputEventKey and event.pressed and not event.echo):
		return
	if page == "key" and event.is_action("ui_paste"):
		main.earth_key.paste()
		get_viewport().set_input_as_handled()
		return
	# (a key typed into the page's own line. Tab goes on from there, as in any form: left alone, the panel's _input() took
	# it, and opened under the menu)
	if get_viewport().gui_get_focus_owner() is LineEdit and event.keycode != KEY_ESCAPE:
		if event.keycode in [KEY_TAB, KEY_BACKTAB]:
			nav("up" if event.shift_pressed else "down")
			get_viewport().set_input_as_handled()
		return
	match event.keycode:
		KEY_ESCAPE:
			nav_back()
		KEY_TAB:
			settings()
		KEY_N:
			pass
		_:
			return
	get_viewport().set_input_as_handled()


## The devices' page answered by what's touched: a key or the mouse, a gamepad's button or stick, a radio's stick (one
## Godot doesn't know as a gamepad). In the headset, where no controller's events reach the menu, xr.gd hands them on
func touched(event: InputEvent) -> bool:
	if event is InputEventKey and event.pressed and not event.echo and event.keycode != KEY_ESCAPE and main.xr == null:
		choose("keyboard")
		return true
	var number: int = event.device
	if event is InputEventJoypadMotion:
		var at := [number, event.axis]
		if not rested.has(at):
			rested[at] = event.axis_value
		if absf(event.axis_value - float(rested[at])) < MOVED:
			return false
	elif not (event is InputEventJoypadButton and event.pressed):
		return false
	# (the button that says so isn't the list's press as well: another page has the controls then, helm.gd)
	choose("gamepad" if Pads.is_gamepad(number) else "joypad")
	return true


## The same by the Quest controllers (xr.gd's, each frame it's shown): a stick moved, or a trigger pulled now (pulled), the
## beam at that spot of the page: on a card the pull presses that one. A or X presses what's lit, by nav()
func touched_in_hand(inputs: Dictionary, pulled: bool, at: Vector2) -> bool:
	if page != "devices":
		return false
	var said := pulled and not buttons().any(func(card: Button) -> bool:
		return Rect2(Vector2.ZERO, card.size).has_point(card.get_global_transform_with_canvas().affine_inverse() * at))
	for id in ["left_x", "left_y", "right_x", "right_y"]:
		# (one still held over from the page before isn't moved for this one: it's seen let go first)
		if absf(inputs[id]) < MOVED:
			rested[id] = 0.0
		else:
			said = said or rested.has(id)
	if said:
		choose("quest")
	return said


## A step or a press from a controller, by the panel's names (ui.gd's nav()): up, down, left and right to the nearest
## thing that way, round from the last to the first; a press presses it
func nav(action: String, repeat := false) -> void:
	if not is_open:
		return
	if scrolls != null and action in ["up", "down"]:
		var bar := scrolls.get_v_scroll_bar()
		bar.value += (0.4 if action == "down" else -0.4) * bar.page
		return
	var at: Control = get_viewport().gui_get_focus_owner()
	if at == null or not root.is_ancestor_of(at):
		first().grab_focus()
		return
	if action == "press":
		if not repeat and at is Button:
			(at as Button).pressed.emit()
		return
	var sides := {"up": SIDE_TOP, "down": SIDE_BOTTOM, "left": SIDE_LEFT, "right": SIDE_RIGHT}
	if not sides.has(action):
		return
	var to := at.find_valid_focus_neighbor(sides[action])
	if to == null and action in ["up", "down"] and not repeat:
		var all := buttons()
		to = all[-1 if action == "up" else 0]
	if to != null:
		to.grab_focus()


func nav_sticks(x: float, y: float, delta: float, dead := 0.5, first_wait := 0.0) -> void:
	var step: Array = main.ui.stick_step(x, y, delta, dead, first_wait)
	if not step.is_empty():
		nav(step[0], step[1])


## A step back: from a page to the list (from the credits to the settings they're in), from the list to the flight. At home there's nowhere behind the list. Whether
## there was a step to take (true always: what shuts the panel otherwise is for the panel)
func nav_back() -> bool:
	if page == "no headset" or (page == "devices" and main.ui.first_start):
		return true
	if page == "credits" or (page == "key" and main.earth_key.from == "settings"):
		settings()
	elif page == "key":
		show_page(main.earth_key.from)
	elif page == "following":
		wait_for_pilot()
	elif page != "list":
		show_page("list")
	elif not home:
		fly()
	return true


func buttons() -> Array[Button]:
	var out: Array[Button] = []
	for node in root.find_children("*", "Button", true, false):
		if node.focus_mode != Control.FOCUS_NONE:
			out.append(node)
	return out


## What a page starts on: what it says to, else its first
func first() -> Button:
	var all := buttons()
	for button in all:
		if button.has_meta("first"):
			return button
	return all[0]


func _process(delta: float) -> void:
	watch_for_pilot(delta)
	if quit_asked > 0.0:
		quit_asked -= delta
		if quit_asked <= 0.0 and is_instance_valid(quit_item):
			quit_item.text = "Quit"


# ----- a pilot followed, and none there -----

## Whether the panel's Follow a Pilot is on and no pilot has been heard from yet (one that was, and paused or left, isn't
## one not found: its last picture stays, with nothing over it)
func alone() -> bool:
	return main.camera.spectator and main.ui.app("spectator") and not "--spectator" in Args.user() \
		and main.link != null and main.link.received == 0 and main.camera.following == ""


## Follow a Pilot flies nothing here, and with no pilot found it said nothing either: kept from another day, it left a
## world that answered no control, in every map and the lesson (the user, 25 December 2026: "the flight controls dont
## seem to work"). So once one's been looked for a while the menu says so, with the way out; it goes by itself when a
## pilot's found.
func watch_for_pilot(delta: float) -> void:
	if not alone():
		unfound = 0.0
		waits = false
		if is_open and page == "following":
			fly()
	elif not main.busy() and not waits and main.load_hold < 0.0:
		unfound += delta
		if unfound >= FIND_FOR:
			open("following")


## The page gone, the picture as it was till a pilot's found (Esc brings the page back: main.gd)
func wait_for_pilot() -> void:
	waits = true
	fly()


## No pilot followed any more: flown here, the lesson from its start if it was that
func fly_here() -> void:
	if main.lesson != null:
		main.start_lesson()
	else:
		fly_world(main.map_path)


# ----- the pages -----

func show_page(to: String) -> void:
	page = to
	scrolls = null
	quit_asked = 0.0
	for child in root.get_children():
		root.remove_child(child)
		child.queue_free()
	var view := get_viewport().get_visible_rect().size
	var headset: bool = main.xr != null
	units = view.x / HEADSET_WIDTH if headset else minf(view.y / HEIGHT, view.x / WIDTH)
	root.scale = Vector2(units, units)
	root.size = view / units
	match page:
		"list":
			list_page()
		"worlds":
			worlds_page()
		"own":
			own_page()
		"credits":
			credits_page()
		"key":
			main.earth_key.page()
		"devices":
			devices_page()
		"no headset":
			no_headset_page()
		"following":
			following_page()
	first().grab_focus()


## Whether any of the Sound tab's is on: what the list's Sound says
func sounding() -> bool:
	return main.ui.app("wind") or main.ui.app("drone_sound") != ""


## The list's Sound pressed: all of it off, or what it last turned off on again (the wind, the first time)
func switch_sound() -> void:
	var to := silenced
	if sounding():
		silenced = {"wind": main.ui.app("wind"), "drone_sound": main.ui.app("drone_sound")}
		to = {"wind": false, "drone_sound": ""}
	for id in to:
		main.ui.change("app", id, to[id])


func list_page() -> void:
	var headset: bool = main.xr != null
	if home and not headset:
		add_haze()
		add_title("Eternal Tide", Vector2(64.0, 30.0), 92)
		add_title("Fly an FPV drone through space at infinite depth", Vector2(68.0, 146.0), 27, false)
	var column := glass_column(Rect2(64.0, 212.0, 440.0, 0.0))
	if headset or not home:
		column.add_child(words("Eternal Tide" if home else "Paused", 34 if headset else 24, PAPER if headset else DIM))
	var learned: bool = main.ui.profile["app"].get("lesson_done", false)
	var lesson: Button = add_item(column, "First lesson", main.start_lesson, "" if learned else "3 minutes") if FileAccess.file_exists(main.Lesson.MAP) else null
	var on := add_item(column, "Fly" if home else "Go on flying", fly)
	(on if learned or not home or lesson == null else lesson).set_meta("first", true)
	add_item(column, "Worlds", show_page.bind("worlds"))
	add_item(column, "Make your own world", show_page.bind("own"))
	add_item(column, "Settings", settings)
	if main.ui.schema["app"].has("wind"):
		var sound := add_item(column, "Sound", Callable(), "on" if sounding() else "off")
		sound.pressed.connect(func() -> void:
			switch_sound()
			(sound.get_child(0) as Label).text = "on" if sounding() else "off")
	# (the Quest's own menu quits its apps)
	if not headset or main.xr.pc:
		quit_item = add_item(column, "Quit", quit)
	column.add_child(words(version(), 15, DIM))
	# What it's flown with, and the way to change it
	var with := add_pill("Flying with %s" % device(main.ui.app("fly_with"))[1], show_page.bind("devices"))
	if headset:
		with.position = Vector2(20.0, root.size.y - with.size.y - 20.0)
	else:
		# (a paused flight's own numbers are at the bottom right)
		with.position = Vector2(root.size.x - with.size.x - 40.0, root.size.y - with.size.y - 32.0 if home else 32.0)
	if home and not headset and ClassDB.class_exists("ErVr") and ClassDB.class_call_static("ErVr", "runtime_there"):
		# (only on a computer with a headset's program on it)
		var vr := add_pill("Fly in VR", main.start_over.bind(true))
		vr.position = Vector2(with.position.x + with.size.x - vr.size.x, with.position.y - vr.size.y - 14.0)
		# (the arrows come to it before the one under it, and the list ends on that one with it or without)
		root.move_child(vr, with.get_index())


## What a device is called (DEVICES): a PC's headset's controllers may be anyone's
func device(id: String) -> Array:
	return DEVICES["vr" if id == "quest" and main.ui.pc else id]


## The game was started for a headset and there's none: on the screen, before anything else
func no_headset_page() -> void:
	add_haze()
	add_title("No VR headset found", Vector2(64.0, 30.0), 64)
	var column := glass_column(Rect2(64.0, 180.0, 620.0, 0.0))
	column.add_child(words("Connect it, and start its program on this computer: SteamVR, or Meta's own for a Quest. Then try again.", 24, PAPER, true))
	add_item(column, "Try again", main.start_over.bind(true)).set_meta("first", true)
	add_item(column, "Fly on the screen", main.start_over.bind(false))
	quit_item = add_item(column, "Quit", quit)


## Nothing flies here, and why (watch_for_pilot())
func following_page() -> void:
	var column := glass_column(Rect2(64.0, 212.0, 620.0, 0.0))
	column.add_child(words("No pilot found to follow", 34, PAPER))
	column.add_child(words("Follow a Pilot is on: this game shows a flight flown on another device, and flies nothing itself.", 24, PAPER, true))
	add_item(column, "Fly here instead", fly_here).set_meta("first", true)
	add_item(column, "Keep waiting for a pilot", wait_for_pilot)
	column.add_child(words("In the settings it's under View, Spectators.", 18, DIM, true))


## The app left: at once from home, at the second press from a flight
func quit() -> void:
	if home or quit_asked > 0.0:
		main.ui.quit_wanted.emit()
		return
	quit_asked = QUIT_WAIT
	quit_item.text = "Quit? Press again"


## The game's version, and the commit a build is made from (tools/game_copy.sh writes it in; none in a checkout): what a
## report of a fault has to say
static func version() -> String:
	var build: String = ProjectSettings.get_setting("application/config/build", "")
	return "Version %s" % ProjectSettings.get_setting("application/config/version", "?") + (" (%s)" % build if build != "" else "")


## The worlds: each with its picture and its name, those worlds.json names first and in its order, any others there are by
## their files' names. Many of them are in folders, as in the settings (ui.gd): a list of those down the left, and beside
## it the worlds in the one shown
func worlds_page() -> void:
	var headset: bool = main.xr != null
	var title := worlds_title
	worlds_title = "Worlds"
	var column := page_column(title)
	var body := HBoxContainer.new()
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 12 if headset else 20)
	column.add_child(body)
	main.ui.show_folder(main.ui.folder)
	var folders: Array = main.ui.folders()
	var list := VBoxContainer.new()
	list.visible = not folders.is_empty()
	body.add_child(list)
	for folder in folders:
		var item := Button.new()
		item.text = folder
		item.alignment = HORIZONTAL_ALIGNMENT_LEFT
		item.add_theme_font_size_override("font_size", 21 if headset else 25)
		dress(item, Color(1.0, 1.0, 1.0, 0.14 if folder == main.ui.folder else 0.0), 11.0 if headset else 16.0)
		item.pressed.connect(show_folder.bind(folder, title))
		item.focus_entered.connect(func() -> void: come_to.call_deferred(item, folder, title))
		list.add_child(item)
		if folder == main.ui.folder:
			folder_item = item
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.follow_focus = true
	body.add_child(scroll)
	var grid := GridContainer.new()
	grid.columns = 2 if headset else 4
	grid.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for side in ["h_separation", "v_separation"]:
		grid.add_theme_constant_override(side, 14)
	scroll.add_child(grid)
	cards = {}
	for world in worlds():
		if not folders.is_empty() and main.ui.folder_of(world["path"]) != main.ui.folder:
			continue
		var card := Button.new()
		card.text = world["name"]
		card.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		card.custom_minimum_size = Vector2(0.0, 190.0)
		card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		card.add_theme_font_size_override("font_size", 21)
		card.vertical_icon_alignment = VERTICAL_ALIGNMENT_TOP
		card.icon_alignment = HORIZONTAL_ALIGNMENT_CENTER
		card.expand_icon = true
		card.icon = picture(world["path"])
		main.ui.draw_twice(card)
		dress(card, Color(1.0, 1.0, 1.0, 0.05), 8.0)
		card.pressed.connect(fly_world.bind(world["path"]))
		if main.earth_key.locked(world["path"]):
			lock(card)
		if world["path"] == main.map_path:
			card.set_meta("first", true)
		grid.add_child(card)
		cards[world["path"]] = card
	if not folders.is_empty():
		join(list.get_children(), grid.columns)


## The folders and the shown one's cards for what moves by steps: a card's left is the folder shown, not whichever is
## beside it, and that one's right the world flown, or the first; the folders go round by themselves, Back over the first
func join(items: Array, columns: int) -> void:
	var all: Array = cards.values()
	folder_item.focus_neighbor_right = folder_item.get_path_to(cards.get(main.map_path, all[0]))
	if not cards.has(main.map_path):
		folder_item.set_meta("first", true)
	for i in range(0, all.size(), columns):
		all[i].focus_neighbor_left = all[i].get_path_to(folder_item)
	items[-1].focus_neighbor_bottom = items[-1].get_path_to(items[0])
	var back: Button = buttons()[0]
	back.focus_neighbor_bottom = back.get_path_to(folder_item)


## A folder picked: its worlds shown, itself still what's lit; picked again, on into them
func show_folder(folder: String, title: String) -> void:
	if folder == main.ui.folder:
		(folder_item.get_node(folder_item.focus_neighbor_right) as Button).grab_focus()
		return
	main.ui.show_folder(folder)
	worlds_title = title
	show_page("worlds")
	folder_item.grab_focus()


## A folder come to by steps is shown, as the settings' pages are. The mouse only lights it: on its way to the worlds it
## goes over others
func come_to(item, folder: String, title: String) -> void:
	if is_instance_valid(item) and item.has_focus() and not item.is_hovered() and folder != main.ui.folder:
		show_folder(folder, title)


## A world's card shown locked: its picture dim behind a lock, and what it takes
func lock(card: Button) -> void:
	card.add_theme_color_override("icon_normal_color", LOCKED)
	for state in ["icon_hover_color", "icon_pressed_color", "icon_focus_color", "icon_hover_pressed_color"]:
		card.add_theme_color_override(state, LOCKED)
	var over := VBoxContainer.new()
	over.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	over.offset_bottom = -34.0
	over.alignment = BoxContainer.ALIGNMENT_CENTER
	over.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var padlock := TextureRect.new()
	padlock.texture = own_picture("res://menu/lock.svg")
	padlock.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	padlock.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	padlock.custom_minimum_size.y = 40.0
	var takes := words("Needs your own key", 16, PAPER)
	takes.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	for part in [padlock, takes]:
		part.mouse_filter = Control.MOUSE_FILTER_IGNORE
		over.add_child(part)
	card.add_child(over)


## The first world shown of the maps there are: what a build without the app's own first map opens on (main.gd)
static func first_world(maps: Array) -> String:
	for world in JSON.parse_string(FileAccess.get_file_as_string(WORLDS))["worlds"]:
		if maps.has("res://maps/" + world["map"]):
			return "res://maps/" + world["map"]
	return maps[0]


## The worlds there are, in the order they're shown: [{path, name}]
func worlds() -> Array:
	var named: Array = main.ui.read_json(WORLDS).get("worlds", [])
	var out := []
	var left: Array = main.maps.duplicate()
	for world in named:
		var path: String = "res://maps/" + world["map"]
		if left.has(path):
			left.erase(path)
			out.append({"path": path, "name": world["name"]})
	for path in left:
		out.append({"path": path, "name": main.ui.name_of(path).replace("_", " ").capitalize()})
	return out


## A world's picture: the app's own, else the one taken as it was flown, which its card in the settings has
func picture(path: String) -> Texture2D:
	var ours: String = "res://worlds/%s.jpg" % main.ui.name_of(path)
	if FileAccess.file_exists(ours):
		return own_picture(ours)
	return main.ui.map_cards[path].icon if main.ui.map_cards.has(path) else null


## One of the menu's own pictures, from its file as it is (importer="keep"): a checkout that took them in with a newer
## main has them without Godot's --import run again
func own_picture(path: String) -> Texture2D:
	if not pictures.has(path):
		var file := FileAccess.get_file_as_bytes(path)
		var image := Image.new()
		var error := image.load_svg_from_buffer(file) if path.ends_with(".svg") else image.load_jpg_from_buffer(file)
		pictures[path] = ImageTexture.create_from_image(image) if error == OK else null
	return pictures[path]


func own_page() -> void:
	var column := page_column("Make your own world", false)
	column.add_child(words("Most worlds here were made in Blender, which is free, with the Eternal Tide add-on, which is free too. Its guide shows how to turn a shape of yours into a world that never runs out, and how to fly it here.", 24, PAPER, true))
	# (a PC's headset shows no window but the game's)
	add_item(column, "Open the guide" + (" on the computer's screen" if main.ui.pc else ""), func() -> void: OS.shell_open(GUIDE)).set_meta("first", true)
	column.add_child(words(GUIDE.trim_prefix("https://").trim_suffix("#readme"), 18, DIM, true))


## The credits and the licenses: THIRD_PARTY.txt, in the build, beside it, or in the checkout the app's run from
func credits_page() -> void:
	var column := page_column("Credits and licenses")
	var text := "What this app is made with, and its licenses, are listed at\n" + NOTICES_PAGE
	for path in ["res://" + NOTICES, OS.get_executable_path().get_base_dir().path_join(NOTICES), ProjectSettings.globalize_path("res://").path_join("../" + NOTICES)]:
		if FileAccess.file_exists(path):
			text = FileAccess.get_file_as_string(path)
			break
	scrolls = RichTextLabel.new()
	scrolls.threaded = true
	scrolls.text = text
	scrolls.selection_enabled = main.xr == null
	scrolls.add_theme_color_override("default_color", PAPER)
	scrolls.add_theme_font_size_override("normal_font_size", 17)
	scrolls.size_flags_vertical = Control.SIZE_EXPAND_FILL
	column.add_child(scrolls)


## What to fly with: a card each, answered by touching the thing itself (touched()), or by pressing its card
func devices_page() -> void:
	var headset: bool = main.xr != null
	var asked := "What will you fly with?"
	var how := "Pull a trigger, or move any stick." if headset else "Press any key, or move any stick."
	var cards: BoxContainer = VBoxContainer.new() if headset else HBoxContainer.new()
	if headset:
		var column := glass_column(Rect2())
		column.add_child(words(asked, 34, PAPER))
		column.add_child(words(how, 22, DIM))
		column.add_child(cards)
	else:
		add_haze()
		for title in [add_title(asked, Vector2(0.0, 36.0), 58), add_title(how, Vector2(0.0, 134.0), 27, false)]:
			title.size.x = root.size.x
			title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		cards.position = Vector2(44.0, 212.0)
		cards.size = Vector2(root.size.x - 88.0, 300.0)
		root.add_child(cards)
	cards.add_theme_constant_override("separation", 14 if headset else 26)
	rested = {}
	var there := {}
	for device in Pads.connected():
		there["gamepad" if Pads.is_gamepad(device) else "joypad"] = true
		for axis in range(8):
			rested[[device, axis]] = Input.get_joy_axis(device, axis)
	var likely := "gamepad" if there.has("gamepad") else ("quest" if headset else "keyboard")
	if not main.ui.first_start:
		likely = main.ui.app("fly_with")
	for id in ["quest", "gamepad", "joypad"] if headset else ["keyboard", "gamepad", "joypad"]:
		var card := Button.new()
		card.text = device(id)[0] + (" found" if there.has(id) else "")
		card.icon = own_picture("res://menu/%s.svg" % id)
		card.expand_icon = true
		card.icon_alignment = HORIZONTAL_ALIGNMENT_CENTER
		card.vertical_icon_alignment = VERTICAL_ALIGNMENT_TOP
		card.add_theme_font_size_override("font_size", 27)
		card.custom_minimum_size.y = 220.0 if headset else 300.0
		card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		dress(card, GLASS, 14.0, true)
		card.pressed.connect(choose.bind(id))
		if id == likely:
			card.set_meta("first", true)
		cards.add_child(card)


# ----- the look -----

func words(text: String, size: int, color: Color, wraps := false) -> Label:
	var label := Label.new()
	label.text = text
	label.add_theme_font_size_override("font_size", size)
	label.add_theme_color_override("font_color", color)
	if wraps:
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return label


## Large words over the world itself: dark ink with a pale edge (over add_haze())
func add_title(text: String, at: Vector2, size: int, bold := true) -> Label:
	var label := words(text, size, INK)
	if bold:
		var font := FontVariation.new()
		font.base_font = ThemeDB.fallback_font
		font.variation_embolden = 0.35
		label.add_theme_font_override("font", font)
	label.add_theme_color_override("font_outline_color", Color(0.62, 0.8, 1.0, 0.5))
	label.add_theme_constant_override("outline_size", roundi(4.0 + 0.06 * size))
	label.position = at
	root.add_child(label)
	return label


## The sky's own color down over the top of the view, for the dark titles: unseen before the sky, a haze before a world
## that fills the view
func add_haze() -> void:
	var sky := HAZE
	if main.map.has_method("sky") and main.map.sky().has("color"):
		sky = main.map.sky()["color"].linear_to_srgb()
		if sky.get_luminance() < HAZE_LEAST:
			sky = HAZE
	var fall := Gradient.new()
	fall.offsets = PackedFloat32Array([0.0, 0.7, 1.0])
	fall.colors = PackedColorArray([Color(sky, 0.85), Color(sky, 0.7), Color(sky, 0.0)])
	var shade := GradientTexture2D.new()
	shade.gradient = fall
	shade.width = 4
	shade.fill_to = Vector2(0.0, 1.0)
	var haze := TextureRect.new()
	haze.texture = shade
	haze.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	haze.size = Vector2(root.size.x, HAZE_DOWN)
	haze.mouse_filter = Control.MOUSE_FILTER_IGNORE
	root.add_child(haze)


## A sheet of dark glass with a column in it (as high as what it holds, for a height of 0). In the headset it's as wide as
## the view, wherever it is on the screen: a sheet placed for the screen went past the narrow view's right edge. What's
## in it wraps rather than widen it: a container grows to its widest line, and its right end is cut off
func glass_column(at: Rect2) -> VBoxContainer:
	if main.xr != null:
		at = Rect2(EDGE, EDGE, root.size.x - 2.0 * EDGE, at.size.y)
	var sheet := PanelContainer.new()
	sheet.add_theme_stylebox_override("panel", main.ui.glass(GLASS, 14.0, Color(1.0, 1.0, 1.0, 0.14)))
	sheet.position = at.position
	sheet.size = at.size
	root.add_child(sheet)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 4)
	sheet.add_child(column)
	return column


## A page's sheet over the whole view (or as high as what it holds), its name at the top beside the way back
func page_column(title: String, whole := true) -> VBoxContainer:
	var edge := Vector2(EDGE, EDGE) if main.xr != null else Vector2(64.0, 48.0)
	var column := glass_column(Rect2(edge, (root.size - 2.0 * edge) * Vector2(1.0, 1.0 if whole else 0.0)))
	column.add_theme_constant_override("separation", 14)
	var head := HBoxContainer.new()
	head.add_theme_constant_override("separation", 18)
	column.add_child(head)
	var back := Button.new()
	back.text = "Back"
	back.add_theme_font_size_override("font_size", 22)
	back.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	dress(back, Color(1.0, 1.0, 1.0, 0.07))
	back.pressed.connect(nav_back)
	head.add_child(back)
	# (in the headset a little smaller: the longest page's name fits a line)
	var name_words := words(title, 34 if main.xr == null else 32, PAPER, true)
	name_words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(name_words)
	return column


## A line of a list: its name, with a word at its right end if it has one
func add_item(column: VBoxContainer, text: String, does: Callable, aside := "") -> Button:
	var item := Button.new()
	item.text = text
	item.alignment = HORIZONTAL_ALIGNMENT_LEFT
	item.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	item.add_theme_font_size_override("font_size", 27)
	dress(item, Color(1.0, 1.0, 1.0, 0.0))
	if does.is_valid():
		item.pressed.connect(does)
	var end := words(aside, 22, DIM)
	end.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	end.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	end.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	end.offset_right = -20.0
	end.mouse_filter = Control.MOUSE_FILTER_IGNORE
	item.add_child(end)
	item.focus_entered.connect(func() -> void: end.add_theme_color_override("font_color", Color(0.29, 0.27, 0.12)))
	item.focus_exited.connect(func() -> void: end.add_theme_color_override("font_color", DIM))
	column.add_child(item)
	return item


## A button by itself over the world, as large as its words
func add_pill(text: String, does: Callable) -> Button:
	var pill := Button.new()
	pill.text = text
	pill.add_theme_font_size_override("font_size", 22)
	dress(pill, GLASS)
	pill.pressed.connect(does)
	root.add_child(pill)
	pill.reset_size()
	return pill


## A button's look: glass, and lit yellow while it's the one a press would press, whichever moved there: the mouse over it
## takes it as a stick does, so there's never one lit and another pressed. A card is only edged in yellow (its picture
## stays as it is)
func dress(button: Button, fill: Color, inset := 20.0, edged := false) -> void:
	var plain := StyleBoxFlat.new()
	plain.bg_color = fill
	plain.set_corner_radius_all(14 if edged else 9)
	plain.set_content_margin_all(inset)
	if inset == 20.0:
		plain.content_margin_top = 11.0
		plain.content_margin_bottom = 11.0
	var lit: StyleBoxFlat = plain.duplicate()
	if edged:
		lit.set_border_width_all(6)
		lit.border_color = YELLOW
	else:
		lit.bg_color = YELLOW
	for state in ["normal", "hover", "pressed", "hover_pressed", "disabled"]:
		button.add_theme_stylebox_override(state, plain)
	button.add_theme_stylebox_override("focus", StyleBoxEmpty.new())
	for state in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color", "font_hover_pressed_color"]:
		button.add_theme_color_override(state, PAPER)
	button.focus_entered.connect(func() -> void:
		for state in ["normal", "hover", "pressed", "hover_pressed"]:
			button.add_theme_stylebox_override(state, lit)
		if not edged:
			for state in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color", "font_hover_pressed_color"]:
				button.add_theme_color_override(state, INK))
	button.focus_exited.connect(func() -> void:
		for state in ["normal", "hover", "pressed", "hover_pressed"]:
			button.add_theme_stylebox_override(state, plain)
		for state in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color", "font_hover_pressed_color"]:
			button.add_theme_color_override(state, PAPER))
	button.mouse_entered.connect(button.grab_focus)
