extends Node
## The Earth's key: Google gives its tiles to who asks with a key of their own, so each player brings one. Here: which maps
## need it and whether there is one (without it they're shown locked), the menu's page where it's put in, tried and taken
## away again, and what Google's no means. In the headset, where nobody types 39 characters, it comes from a phone or a
## computer on the same Wi-Fi (key_by_wifi.gd), or from the headset's own browser by a copy.
##
## The key itself is the extension's (ErGoogleKey: a file of the app's own on this device, sent to Google alone). It's never
## printed, nor in the profile, a flight's log or a picture: the page shows its last four characters. Trying it starts no
## session of Google's, which is what Google bills: that's only ever a map's, once one that needs the key is flown. Those are
## counted (session.rs), the page and the Engine Stats show how many, and no more than the player lets it are started in 24
## hours.

const Args := preload("res://args.gd")
const ByWifi := preload("res://key_by_wifi.gd")

const GUIDE := "https://github.com/parsec-voyager/eternal_tide/blob/main/docs/google-key.md"
const TERMS := "https://maps.google.com/help/terms_maps/"
const PRIVACY := "https://policies.google.com/privacy"
## What Google says to a key (google.rs's refusal()), or what went wrong before it could, as the player's told it
const WORDS := {
	"good": "The key works.",
	"nothing": "There's no key in that. It's one long word, and begins with AIza.",
	"key": "Google doesn't know this key. Copy it once more, all 39 characters of it.",
	"api": "This key isn't allowed to open the Map Tiles API. In Google's console, open the key and add that to its API restrictions.",
	"place": "This key is only allowed for certain websites or apps. In Google's console, set its application restrictions to None.",
	"off": "The Map Tiles API isn't on in this key's project. Turn it on in Google's console, wait a few minutes, and try again.",
	"billing": "This key's project has no billing account yet. Google wants one, even for what it gives away.",
	"project": "Google has closed the project this key is from.",
	"quota": "The limit for today is used up: yours at Google, or Google's own. Tomorrow it goes on.",
	"region": "Google says no to this key, and not why. It does so for some minutes after the Map Tiles API is turned on, and to accounts billed in the European Economic Area.",
	"limit": "All the starts of Earth the game allows in 24 hours are used. Allow it more here, or come back later.",
	"uncounted": "The game couldn't write down this start of Earth, so it didn't make it. Is the disk full?",
	"later": "Google has trouble of its own just now. Try again in a while.",
	"offline": "No answer from Google. Is this device on the internet?",
	"unkept": "The key works, but couldn't be saved on this device.",
}
## Those that say it's no use to go on asking for a map's tiles: it's left, and the page says why
const NO_USE := ["key", "api", "place", "off", "billing", "project", "quota", "region", "limit", "uncounted"]
## The most starts in 24 hours a player may let the game make, a step at a time, and at first: as many as are free
const MOST_STARTS := [1, 2, 3, 5, 10, 20, 30, 50, 100, 200, 500]
const MOST_AT_FIRST := 30
const STEPS := ["In Google's console, make a project with a billing account. That takes a card, even for what's free.",
	"Turn on the Map Tiles API.", "Make an API key for it.", "Set a limit of 30 starts a day: that stays inside what's free."]
const COST := "Google gives 1,000 starts of Earth a month for free, then takes $6 for the next 1,000 (its prices in October 2026). You use one each time you open the game and fly to Earth, and another after every three hours or more there."

var main
## The map to fly once there's a key, and the page to go back to
var wanted := ""
var from := "worlds"
## The key being tried, what was last said of one (WORDS), and who's to be told besides the page (key_by_wifi.gd)
var asking: RefCounted
var said := ""
var tell := Callable()
var wifi: Node
## Its lock, if it was left before anybody was given that (perhaps still in the making): the next one's
var lock: ByWifi.Lock
var addresses := []
var status: Label
var address: Label
var field: LineEdit
## How often the Earth was started, and how often it may be (there())
var counted: Label
## Whether each map is one of Google's (its file read once)
var known := {}
## The tiles are others than the maps' own, by a test's --tiles=
var bare := false
## Another key is being put in place of the one there is
var changing := false


func start(owner_main) -> void:
	main = owner_main
	process_mode = Node.PROCESS_MODE_ALWAYS
	for argument in Args.user():
		# (another planet in place of the maps' own: a test's)
		if argument.begins_with("--tiles="):
			bare = argument != "--tiles=google"


# ----- which maps, and whether there's a key -----

## Whether a map's tiles are Google's
func of_google(path: String) -> bool:
	if bare or not path.ends_with(".earth.json"):
		return false
	if not known.has(path):
		var file: Variant = JSON.parse_string(FileAccess.get_file_as_string(path))
		known[path] = file is Dictionary and file.get("tiles", "") == "google"
	return known[path]


## Where the key's from: "kept" (given to the game), "configured" (the player's own file), "environment"; "" for none
func place() -> String:
	return ClassDB.class_call_static("ErGoogleKey", "place")


func locked(path: String) -> bool:
	return of_google(path) and place() == ""


## Whether any of the maps there are needs a key
func needed() -> bool:
	return main.maps.any(of_google)


## The next map after one, round from the last to the first, without Google's: each of those is flown only when it's picked,
## as its first tile asks Google for a session, which counts (path itself where there's no other)
func next_map(path: String) -> String:
	var maps: Array = main.maps
	for k in range(1, maps.size() + 1):
		var next: String = maps[(maps.find(path) + k) % maps.size()]
		if not of_google(next):
			return next
	return path


# ----- how often the Earth is started: what Google counts -----

## The most starts in 24 hours, by the player's settings
func most_starts() -> int:
	return clampi(int(main.ui.profile["app"].get("earth_starts", MOST_AT_FIRST)), MOST_STARTS[0], MOST_STARTS[-1])


## The game held to them from now on. (Once the settings are read, before any map is: main.gd's)
func hold_starts() -> void:
	ClassDB.class_call_static("ErGoogleKey", "hold_starts", most_starts())


## One step more of them, or fewer
func let_start(step: int) -> void:
	var at := MOST_STARTS.bsearch(most_starts())
	main.ui.profile["app"]["earth_starts"] = MOST_STARTS[clampi(at + step, 0, MOST_STARTS.size() - 1)]
	main.ui.save()
	hold_starts()
	show_starts()


## For the Engine Stats
func starts_line() -> String:
	var starts: PackedInt64Array = ClassDB.class_call_static("ErGoogleKey", "starts")
	return "starts of Earth: %d since the game was opened, %d of %d in 24 hours" % [starts[0], starts[1], most_starts()]


func show_starts() -> void:
	if not is_instance_valid(counted):
		return
	var starts: PackedInt64Array = ClassDB.class_call_static("ErGoogleKey", "starts")
	var minutes := ceili(starts[2] / 60.0)
	counted.text = "%d of %d starts used in 24 hours%s" % [starts[1], most_starts(), "" if minutes == 0 else ". The next in %d h %02d min" % [minutes / 60, minutes % 60]]


# ----- a key put in, tried, and taken away -----

## The page, and what it goes back to ("settings": the panel): for a map picked (none: the Earth), and why Google said no to
## the key there is
func open(back: String, why := "", path := "") -> void:
	wanted = path if path != "" else first_map()
	from = back
	said = why
	changing = false
	if main.ui.is_open:
		main.menu_from_panel("key")
	else:
		main.menu.open("key")


## The map flown is one Google doesn't give its tiles for: the one before in its place, or its tiles were asked for in
## vain every two minutes, with the page that says why over it. One who follows a pilot there stays off it, as off a map
## that isn't on this machine: taken back to it the next frame, they'd be refused again, thirty times a second
func refused(why: String) -> void:
	var path: String = main.map_path
	main.map_missing = path.get_file()
	leave()
	open("list", why, path)


## The map flown left for the one flown before it, or the next, where that's one of Google's too
func leave() -> void:
	var before: String = main.map_before
	main.load_map(next_map(main.map_path) if before == "" or of_google(before) else before)


## The key in a text tried with Google, and kept if it's good; answered: called with what's said of it
func try_key(text: String, answered := Callable()) -> void:
	if asking != null:
		return
	tell = answered
	asking = ClassDB.instantiate("ErGoogleKey")
	if not asking.ask(text):
		answer("nothing")
	else:
		show_status("Asking Google...")


func answer(word: String) -> void:
	asking = null
	said = word
	if tell.is_valid():
		tell.call(word)
	tell = Callable()
	if word == "good":
		changing = false
		# (a pilot on the Earth, followed without a key or with one Google refused, is gone after now)
		main.map_missing = ""
		main.ui.build_maps()
		if shown():
			main.menu.show_page("key")
			return
	show_status(WORDS[word])


func forget() -> void:
	ClassDB.class_call_static("ErGoogleKey", "forget")
	said = ""
	main.ui.build_maps()
	if place() == "" and of_google(main.map_path):
		leave()
	main.menu.show_page("key")


func _process(_delta: float) -> void:
	if asking != null:
		var word: String = asking.answer()
		if word != "":
			answer(word)
	# (only while a key's asked for: with one there, whoever found the page could put another over it)
	var receives: bool = shown() and alone() and (place() == "" or changing)
	if receives and wifi == null:
		wifi = ByWifi.new()
		wifi.keys = self
		add_child(wifi)
		show_address()
	elif not receives and wifi != null:
		wifi.queue_free()
		wifi = null


func _exit_tree() -> void:
	if lock != null:
		lock.wait()


# ----- the page (the menu's "key") -----

func shown() -> bool:
	return main.menu != null and main.menu.is_open and main.menu.page == "key"


func show_status(text: String) -> void:
	if shown() and is_instance_valid(status):
		status.text = text
		status.add_theme_color_override("font_color", main.menu.YELLOW if asking == null else main.menu.DIM)


## The page filled in: what the key is for and how one gets it, beside (in the headset under) the place to put it in
func page() -> void:
	var menu = main.menu
	var headset: bool = main.xr != null
	var column: VBoxContainer = menu.page_column("Earth", headset)
	status = null
	address = null
	field = null
	counted = null
	var sides: BoxContainer = VBoxContainer.new() if headset else HBoxContainer.new()
	sides.add_theme_constant_override("separation", 14 if headset else 48)
	column.add_child(sides)
	var size := 19 if headset else 20
	var how: VBoxContainer = side(sides, 1.0)
	how.add_child(menu.words("The real Earth, in Google's 3D photographs. Google gives them to whoever asks with a key, so to fly there you bring your own.", size + 2, menu.PAPER, true))
	var put: VBoxContainer = side(sides, 0.85)
	if place() == "" or changing:
		put_in(put)
	else:
		there(put)
	if headset:
		how = side(sides, 1.0)
	var steps := place() == "" and not headset
	if steps:
		for k in range(STEPS.size()):
			how.add_child(menu.words("%d.  %s" % [k + 1, STEPS[k]], size, menu.PAPER, true))
	# (where a headset waits for a key, a phone's page says it; and there's no room for it with something wrong to say)
	if not headset or (said in ["", "good"] and not (alone() and (place() == "" or changing))):
		how.add_child(menu.words(COST, size - 2, menu.DIM, true))
	if not alone():
		link(how, "How to get a key, step by step" + (" (on the computer's screen)" if headset else ""), GUIDE)
	# (under the key's place where the steps are beside it: under those a 16:9 window ends before them)
	var under := put if steps else how
	under.add_child(menu.words("Earth is made with features and content of Google Maps. Google's terms and privacy policy hold for them:", size - 3, menu.DIM, true))
	var links := HBoxContainer.new()
	links.add_theme_constant_override("separation", 10)
	under.add_child(links)
	link(links, "Google's terms", TERMS, 17)
	link(links, "Privacy policy", PRIVACY, 17)


## In a headset by itself, with no computer
func alone() -> bool:
	return main.xr != null and not main.xr.pc


func side(sides: BoxContainer, share: float) -> VBoxContainer:
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 12)
	column.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	column.size_flags_stretch_ratio = share
	sides.add_child(column)
	return column


func link(on: Container, text: String, to: String, size := 20) -> void:
	press(on, text, func() -> void: OS.shell_open(to), size).tooltip_text = to


func press(on: Container, text: String, does: Callable, size := 22) -> Button:
	var button := Button.new()
	button.text = text
	button.add_theme_font_size_override("font_size", size)
	button.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	main.menu.dress(button, Color(1.0, 1.0, 1.0, 0.07))
	button.pressed.connect(does)
	on.add_child(button)
	return button


func say(on: Container, text: String) -> void:
	status = main.menu.words(text, 20, main.menu.YELLOW, true)
	on.add_child(status)


## With a key: where it is, the way to the Earth, and the ways to change it or be rid of it
func there(on: VBoxContainer) -> void:
	var menu = main.menu
	var at := place()
	var device := "in this headset" if alone() else "on this computer"
	var ending: String = ClassDB.class_call_static("ErGoogleKey", "ending")
	on.add_child(menu.words("Your key", 27, menu.PAPER))
	on.add_child(menu.words({"kept": "It's saved %s, and ends in %s.", "configured": "It's %s, in the file ~/.config/eternal_return/google_maps_key, and ends in %s.",
		"environment": "It's %s, in GOOGLE_MAPS_API_KEY, and ends in %s."}[at] % [device, ending], 20, menu.PAPER, true))
	if said != "":
		say(on, WORDS[said])
	press(on, "Try again" if said in NO_USE else "Fly to Earth", main.menu.fly_world.bind(wanted), 27).set_meta("first", true)
	var line := HBoxContainer.new()
	line.add_theme_constant_override("separation", 8)
	on.add_child(line)
	counted = menu.words("", 18, menu.PAPER, true)
	counted.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(counted)
	for step in [-1, 1]:
		var button := press(line, "Fewer" if step < 0 else "More", let_start.bind(step), 18)
		button.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		button.tooltip_text = "How often the game may start Earth in 24 hours"
	show_starts()
	var ways := HBoxContainer.new()
	ways.add_theme_constant_override("separation", 10)
	on.add_child(ways)
	press(ways, "Use another key", func() -> void:
		said = ""
		changing = true
		menu.show_page("key"), 20)
	if at == "kept":
		press(ways, "Remove the key", forget, 20)
		on.add_child(menu.words("Removing it takes it off this device. To end it for good, delete it in Google's console too.", 17, menu.DIM, true))


## Without one: the place to put it in. On a computer it's typed or pasted; in the headset it's sent from a phone or a
## computer, or pasted from the headset's browser
func put_in(on: VBoxContainer) -> void:
	var menu = main.menu
	if not alone():
		on.add_child(menu.words("Your key", 27, menu.PAPER))
	else:
		on.add_child(menu.words("On your phone, or a computer, on the same Wi-Fi as this headset, open", 20, menu.PAPER, true))
		address = menu.words("", 30, menu.YELLOW, true)
		on.add_child(address)
		show_address()
		on.add_child(menu.words("It says how to get a key, and sends it here. Keep the headset on: two taps on its side let you see your phone.", 19, menu.PAPER, true))
		on.add_child(menu.words("Or, with a key copied in the headset's browser:", 19, menu.PAPER, true))
	if main.xr != null and main.xr.pc:
		on.add_child(menu.words("Copy it on the computer, and then:", 20, menu.PAPER, true))
	if main.xr == null:
		field = LineEdit.new()
		field.secret = true
		field.placeholder_text = "Paste it here"
		field.add_theme_font_size_override("font_size", 22)
		field.custom_minimum_size.y = 48.0
		for state in ["normal", "focus"]:
			var box: StyleBoxFlat = main.ui.glass(Color(1.0, 1.0, 1.0, 0.09), 9.0, menu.YELLOW if state == "focus" else Color(1.0, 1.0, 1.0, 0.25))
			box.shadow_size = 0
			box.set_content_margin_all(12.0)
			field.add_theme_stylebox_override(state, box)
		field.text_submitted.connect(func(text: String) -> void: try_key(text))
		on.add_child(field)
	var line := HBoxContainer.new()
	line.add_theme_constant_override("separation", 10)
	on.add_child(line)
	press(line, "Paste the key", paste).set_meta("first", true)
	if field != null:
		press(line, "Check and save", func() -> void: try_key(field.text))
	say(on, WORDS.get(said, ""))
	on.add_child(menu.words("It stays on this device, and goes to nobody but Google. Checking it costs nothing.", 17, menu.DIM, true))


## What was copied last, tried as the key: by the page's button, or by the keyboard's own way to paste
func paste() -> void:
	var copied := DisplayServer.clipboard_get()
	if is_instance_valid(field):
		field.text = copied.strip_edges().left(200)
	try_key(copied)


## Where the page for a phone is, once it's there (key_by_wifi.gd)
func show_address() -> void:
	if is_instance_valid(address):
		address.text = "..." if wifi == null else wifi.address if wifi.address != "" \
			else "(closed after too many wrong numbers: go back, and open this page again)" if wifi.closed else "(this headset isn't on a Wi-Fi network)"


## The first of Google's maps, as the menu has them ("": none in this build)
func first_map() -> String:
	var paths: Array = main.menu.worlds().map(func(world: Dictionary) -> String: return world["path"]).filter(of_google)
	return "" if paths.is_empty() else paths[0]
