extends Node
## The Earth's key (main.gd --map=<any but the Earth> --test=res://tests/google_key.gd, a test's own profile; the list's
## --maps= is for tools/tests_for.py, which flies this for a change to the Earth's code), with a server
## of its own in Google's place on this machine, so nothing is asked of Google and nobody pays: without a key the Earth is
## locked, never flown by going from map to map, and asked for by nobody; a key is tried without a session, what Google
## says to it is told in words that fit the page, and a good one is kept in a file of its own, for its owner's eyes alone;
## the Earth is then flown in one session however often it's left and come back to; refused, the map is left and the page
## says why, once for one who follows a pilot there too; the settings' button opens the same page, as new; the app never opens on it; the key's in nothing that's
## printed, nor among the settings; the headset's page for a phone, there only while a key's asked for and only at the
## address with its number, takes one that was locked for it and nothing else, and is left at once; and it's removed; another provider's key,
## in its tiles' address, is in nothing printed either. The sessions are counted, and no more started than the player lets
## it. "KEY PASS", or what's NOT so and FAIL.

const EARTH := "res://maps/google_earth.earth.json"
## Google's reasons (google.rs's refusal()) and the page's words for them
const REASONS := {"API_KEY_INVALID": "key", "API_KEY_SERVICE_BLOCKED": "api", "API_KEY_HTTP_REFERRER_BLOCKED": "place",
	"SERVICE_DISABLED": "off", "BILLING_DISABLED": "billing", "CONSUMER_SUSPENDED": "project", "ACCESS_DENIED": "region"}
const STARTS := "user://google_starts_test"
const GOOD := "made-up-key-one-made-up-key-one-good"
const OTHER := "made-up-key-two-made-up-key-two-well"
const THIRD := "made-up-key-three-made-up-key-three-well"

var main
var menu
var keys
var failures := 0
var words := Words.new()
var google := Google.new()


## All that's printed and all errors, to look for the key in
class Words extends Logger:
	var said := PackedStringArray()
	var wrong := PackedStringArray()

	func _log_message(message: String, _error: bool) -> void:
		said.append(message)

	func _log_error(_function: String, file: String, line: int, code: String, rationale: String, _editor: bool, type: int, _traces: Array[ScriptBacktrace]) -> void:
		said.append(code + rationale)
		if type != Logger.ERROR_TYPE_WARNING:
			wrong.append("%s:%d %s %s" % [file.get_file(), line, code, rationale])


## Google's place taken: a key whose words end in one of its reasons is refused for that, a good one gets a planet of one
## bare tileset. What was asked for, and with which keys
class Google extends Node:
	var server := TCPServer.new()
	var peers := []
	var asked := []
	var with := []
	## What a good key is told from now on ("": it's good)
	var refuses := ""
	## The sessions started: roots given
	var started := 0

	func roots() -> int:
		return asked.count("root.json")

	func _ready() -> void:
		process_mode = Node.PROCESS_MODE_ALWAYS
		server.listen(0, "127.0.0.1")

	func _process(_delta: float) -> void:
		while server.is_connection_available():
			peers.append([server.take_connection(), ""])
		for peer in peers:
			peer[0].poll()
			if peer[0].get_status() == StreamPeerTCP.STATUS_CONNECTED and peer[0].get_available_bytes() > 0:
				peer[1] += peer[0].get_utf8_string(peer[0].get_available_bytes())
				while peer[1].contains("\r\n\r\n"):
					answer(peer[0], peer[1].get_slice(" ", 1))
					peer[1] = peer[1].substr(peer[1].find("\r\n\r\n") + 4)

	func answer(peer: StreamPeerTCP, target: String) -> void:
		var key := target.get_slice("key=", 1)
		asked.append(target.get_slice("?", 0).get_file())
		with.append(key.get_slice("&", 0))
		var reason := refuses
		for of in REASONS:
			if key.ends_with(of):
				reason = of
		var status := 200
		var body := {"asset": {"version": "1.1"}, "geometricError": 1.0e6, "root": {"boundingVolume": {"sphere": [0, 0, 0, 6.4e6]}, "geometricError": 1.0e6, "refine": "REPLACE",
			"children": [{"boundingVolume": {"sphere": [0, 0, 0, 6.4e6]}, "geometricError": 1.0e6, "content": {"uri": "/v1/3dtiles/under.json?session=1"}}]}}
		if reason != "":
			status = 403
			body = {"error": {"message": "no", "details": [{"reason": reason}]}}
		elif asked[-1] != "root.json":
			status = 404
			body = {"error": {"message": "no such tile"}}
		started += int(status == 200 and asked[-1] == "root.json")
		var text := JSON.stringify(body)
		peer.put_data(("HTTP/1.1 %d X\r\nContent-Length: %d\r\n\r\n%s" % [status, text.length(), text]).to_utf8_buffer())


## Enough of the link for one who follows a pilot, who's on the Earth
class Followed extends Node:
	var pilot := false
	var map_file := EARTH.get_file()
	var loaded := ""


const Args := preload("res://args.gd")
const Xr := preload("res://xr.gd")


## Enough of the headset for the menu's page (its narrow one, and the phone's)
class Headset extends Node:
	var pc := false
	func show_front() -> void:
		pass


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	add_child(google)
	get_tree().create_timer(100.0).timeout.connect(func() -> void:
		print("KEY FAIL (stuck)")
		get_tree().quit(1))
	run.call_deferred()


## A script error may leave the test waiting for ever: it ends there
func _process(_delta: float) -> void:
	if not words.wrong.is_empty():
		print("KEY FAIL (%s)" % ", ".join(words.wrong))
		get_tree().quit(1)
		set_process(false)


func frames(n: int) -> void:
	for i in range(n):
		await get_tree().process_frame


func check(what: String, ok: bool, got = null) -> void:
	print("KEY %s: %s%s" % ["ok" if ok else "NOT", what, "" if ok else " (got %s)" % [got]])
	if not ok:
		failures += 1


func within(seconds: float, so: Callable) -> bool:
	var until := Time.get_ticks_msec() + 1000.0 * seconds
	while not so.call() and Time.get_ticks_msec() < until:
		await get_tree().process_frame
	return so.call()


## A key tried, Google's answer waited for: what's said of it
func tried(text: String) -> String:
	keys.said = ""
	keys.try_key(text)
	await within(20.0, func() -> bool: return keys.asking == null)
	await frames(2)
	return keys.said


func press(text: String) -> void:
	for button in menu.buttons():
		if button.text.begins_with(text):
			button.pressed.emit()
			await frames(3)
			return
	check("%s is there to press" % text, false, menu.buttons().map(func(b: Button) -> String: return b.text))


func tab() -> void:
	for down in [true, false]:
		var event := InputEventKey.new()
		event.keycode = KEY_TAB
		event.pressed = down
		Input.parse_input_event(event)
		await frames(3)


## The page by the settings' button, Google's last no still in it
func by_settings() -> void:
	menu.shut()
	keys.said = "billing"
	main.ui.set_open(true)
	await frames(3)
	var there: Array = main.ui.find_children("*", "Button", true, false).filter(func(b: Button) -> bool: return b.text == "Google Key for Earth")
	check("the settings have the key's button", there.size() == 1, there.size())
	if not there.is_empty():
		there[0].pressed.emit()
	await frames(3)


func fits() -> bool:
	return menu.root.get_children().all(func(part: Control) -> bool: return part.position.y + part.size.y <= menu.root.size.y + 1.0)


## The page in all its states, with the key there is or none: those that run past the window's end, [for another key, what
## was said]
func too_long() -> Array:
	await frames(2)
	var over := []
	for changing in [false, true]:
		for word in [""] + keys.WORDS.keys():
			keys.said = word
			keys.changing = changing
			menu.show_page("key")
			await frames(2)
			if not fits():
				over.append([changing, word, menu.root.get_children().map(func(part: Control) -> float: return part.position.y + part.size.y - menu.root.size.y).max()])
	keys.said = ""
	keys.changing = false
	return over


## The page on a computer's screen, in windows as wide as they come beside their height, and nearly square ones
func in_windows(what: String) -> void:
	var window := get_window()
	var size := window.size
	var over := []
	for wide in [Vector2i(1280, 720), Vector2i(1024, 768)]:
		window.size = wide
		over += (await too_long()).map(func(state: Array) -> Array: return [wide] + state)
	check("the page fits a computer's window, %s" % what, over.is_empty(), over)
	window.size = size
	await frames(2)


func run() -> void:
	while main.map == null or main.menu == null:
		await get_tree().process_frame
	OS.add_logger(words)
	menu = main.menu
	keys = main.earth_key
	# (what another run of this test has counted)
	DirAccess.remove_absolute(STARTS)
	check("a stand-in takes Google's place, on this machine alone", not ClassDB.class_call_static("ErGoogleKey", "stand_in", "http://example.com:80/root.json")
		and ClassDB.class_call_static("ErGoogleKey", "stand_in", "http://127.0.0.1:%d/v1/3dtiles/root.json" % google.server.get_local_port()))
	ClassDB.class_call_static("ErGoogleKey", "forget")
	main.maps.assign(["res://maps/a.json", EARTH, "res://maps/b.json"])
	var began: String = main.map_path
	# Without a key
	check("no key: the Earth's locked, no other map is", keys.locked(EARTH) and not keys.locked(began), keys.place())
	check("from map to map, the Earth's passed over", keys.next_map("res://maps/a.json") == "res://maps/b.json" and keys.next_map("res://maps/b.json") == "res://maps/a.json" and keys.next_map(EARTH) == "res://maps/b.json")
	menu.open("worlds")
	await frames(2)
	await press("Earth")
	check("picked, it asks for a key", menu.page == "key" and main.map_path == began, [menu.page, main.map_path])
	check("no key in some words", await tried("hello") == "nothing", keys.said)
	for reason in REASONS:
		var word: String = await tried("made-up-key-made-up-key-" + reason)
		check("%s: told in words that fit" % reason, word == REASONS[reason] and keys.status.text == keys.WORDS[word] and fits() and keys.place() == "", [word, keys.status.text, fits(), keys.place()])
	await in_windows("with no key")
	menu.nav_back()
	check("Back goes to the worlds", menu.page == "worlds", menu.page)
	check("and Google wasn't asked for a session", google.roots() == 0 and google.asked.size() == REASONS.size(), google.asked)
	# Tab in its field, as in any form
	keys.open("worlds")
	keys.field.grab_focus()
	var stopped := get_tree().paused
	for k in range(2):
		await tab()
		var at := get_viewport().gui_get_focus_owner()
		check("Tab in the key's field goes on to the button beneath%s" % ["", ", and again"][k], at is Button and at.text == "Check and save" and menu.is_open and menu.page == "key"
			and not main.ui.is_open and get_tree().paused == stopped, [at, menu.page, main.ui.is_open, get_tree().paused])
		keys.field.grab_focus()
	# A good one
	check("a good key, with a line's end after it, is kept", await tried(GOOD + "\n") == "good" and keys.place() == "kept" and not keys.locked(EARTH), [keys.said, keys.place()])
	var file := ProjectSettings.globalize_path("user://google_maps_key_test")
	check("in a file of its own", FileAccess.get_file_as_string(file) == GOOD)
	if OS.get_name() != "Windows":
		check("that nobody else reads", FileAccess.get_unix_permissions(file) == (FileAccess.UNIX_READ_OWNER | FileAccess.UNIX_WRITE_OWNER), FileAccess.get_unix_permissions(file))
	check("still without a session", google.roots() == 0, google.asked)
	await press("Fly to Earth")
	check("the Earth's flown", main.map_path == EARTH and main.googles() and not menu.is_open and await within(20.0, func() -> bool: return google.roots() == 1), [main.map_path, google.asked])
	check("with Google's logo", main.google_mark.visible)
	main.since_load = main.LAST_AFTER
	await frames(3)
	check("but not to be opened on the next time", main.ui.profile["app"].get("last_map", "") != EARTH, main.ui.profile["app"].get("last_map", ""))
	main.load_map(began)
	await frames(20)
	main.load_map(EARTH)
	await frames(60)
	check("left and come back to in the same session", google.roots() == 1 and main.map.refused() == "", [google.roots(), main.map.refused()])
	main.load_map(began)
	# One that's good when it's tried and refused later
	check("another key in its place", await tried(OTHER) == "good" and ClassDB.class_call_static("ErGoogleKey", "ending") == OTHER.right(4), keys.said)
	google.refuses = "BILLING_DISABLED"
	menu.fly_world(EARTH)
	var left: bool = await within(20.0, func() -> bool: return menu.is_open and menu.page == "key")
	await frames(2)
	check("refused, the map's left and the page says why", left and main.map_path == began and keys.said == "billing" and keys.status.text == keys.WORDS["billing"] and fits() and keys.place() == "kept", [main.map_path, keys.said, menu.page, keys.place()])
	# The same for one who follows a pilot there
	var roots := google.roots()
	var loads: int = main.loads
	menu.fly()
	main.link = Followed.new()
	# (as apply_link() has it when Follow a Pilot is switched on)
	main.map_missing = ""
	var told: bool = await within(20.0, func() -> bool: return menu.is_open and menu.page == "key")
	menu.show_page("list")
	# (the menu stops no flight that's followed)
	get_tree().paused = false
	await get_tree().create_timer(1.0).timeout
	check("a pilot followed there, it's asked for once and the page put up once", told and menu.page == "list" and google.roots() == roots + 1 and main.loads == loads + 2 and main.map_path == began,
		[told, menu.page, google.roots() - roots, main.loads - loads, main.map_path])
	google.refuses = ""
	await tried(OTHER)
	menu.shut()
	check("and gone after with a key that's good", await within(20.0, func() -> bool: return main.map_path == EARTH and google.roots() == roots + 2), [main.map_path, google.roots() - roots])
	main.link.free()
	main.link = null
	# Another key put in while the Earth's flown
	await tried(GOOD)
	google.with.clear()
	menu.fly_world(EARTH)
	check("flown again with another key, it's that one Google's asked with", await within(10.0, func() -> bool: return GOOD in google.with), google.asked)
	await tried(OTHER)
	main.load_map(began)
	await as_many_as_allowed(began)
	await headset()
	# The settings' own button, in an app that hasn't been asked for the Earth yet, and with an old no still said
	keys.wanted = ""
	await by_settings()
	check("the settings' button opens the page as new", menu.is_open and menu.page == "key" and not main.ui.is_open and keys.said == "", [menu.page, main.ui.is_open, keys.said])
	menu.nav_back()
	check("Back goes to the settings", main.ui.is_open and not menu.is_open, [main.ui.is_open, menu.page])
	await by_settings()
	await press("Fly to Earth")
	check("and the Earth's flown from there", main.map_path == EARTH and main.googles(), main.map_path)
	main.load_map(began)
	# Removed
	keys.open("worlds")
	await in_windows("with one")
	menu.show_page("key")
	await frames(2)
	await press("Remove")
	check("removed: locked again, the file gone", keys.locked(EARTH) and not FileAccess.file_exists(file), keys.place())
	await another_provider()
	# Said and saved nowhere
	main.ui.write_profile()
	var all: String = "".join(words.said) + FileAccess.get_file_as_string(main.ui.profile_path)
	check("the keys are in nothing printed, nor among the settings", all.length() > 100 and not GOOD in all and not OTHER in all and not THIRD in all)
	print("KEY PASS" if failures == 0 else "KEY FAIL (%d)" % failures)
	get_tree().quit(0 if failures == 0 else 1)


## The sessions Google bills, counted, and no more of them than the player lets the game start: past it Google isn't asked,
## the map's left and the page says why, with the way to let it more often
func as_many_as_allowed(began: String) -> void:
	var starts := func() -> Array: return Array(ClassDB.class_call_static("ErGoogleKey", "starts"))
	var made: int = google.started
	check("the starts are counted as Google has them, refused ones left out", made >= 2 and starts.call() == [made, made, 0] and google.roots() > made, [starts.call(), made, google.roots()])
	check("in a file, for the next time the game's opened", FileAccess.get_file_as_string(STARTS).split("\n", false).size() == made)
	check("up to thirty a day at first", keys.most_starts() == 30, keys.most_starts())
	main.ui.profile["app"]["earth_starts"] = made + 1
	keys.hold_starts()
	keys.open("worlds")
	await tried(THIRD)
	# (a disk that nothing can be written on, made up by a folder where the file is written anew)
	DirAccess.make_dir_absolute(STARTS + ".part")
	var before := google.roots()
	menu.fly_world(EARTH)
	var said: bool = await within(20.0, func() -> bool: return menu.is_open and menu.page == "key" and keys.said != "good")
	await frames(2)
	check("a start that can't be written down isn't made, and the page says why", said and keys.said == "uncounted" and google.roots() == before and fits(), [keys.said, google.roots() - before, fits()])
	DirAccess.remove_absolute(STARTS + ".part")
	main.ui.profile["app"]["earth_starts"] = made
	keys.hold_starts()
	keys.open("worlds")
	check("the page says how many", keys.counted.text.begins_with("%d of %d starts used in 24 hours. The next in 2" % [made, made]), keys.counted.text)
	var roots := google.roots()
	menu.fly_world(EARTH)
	var left: bool = await within(20.0, func() -> bool: return menu.is_open and menu.page == "key")
	await frames(2)
	check("as many as allowed: Google isn't asked, the map's left and the page says why", left and main.map_path == began and keys.said == "limit" and google.roots() == roots and fits(), [main.map_path, keys.said, google.roots() - roots, fits()])
	await press("More")
	check("let more often there", keys.most_starts() > made and keys.counted.text == "%d of %d starts used in 24 hours" % [made, keys.most_starts()], keys.counted.text)
	await press("Try again")
	check("and flown", main.map_path == EARTH and await within(20.0, func() -> bool: return google.roots() == roots + 1), [main.map_path, google.roots() - roots])
	check("the Engine Stats say it too", main.engine_stats().contains("starts of Earth: %d since the game was opened, %d of %d in 24 hours" % [made + 1, made + 1, keys.most_starts()]), main.engine_stats())
	main.ui.profile["app"].erase("earth_starts")
	keys.hold_starts()
	main.load_map(began)
	await tried(OTHER)


## Another provider's tiles, whose address has its key in it (--tiles= in a run's arguments, here a map's own): it's asked
## with it, and what's printed, which the log files keep, has the address without it; the headset's arguments too
func another_provider() -> void:
	var secret := "their-own-secret"
	var address := "http://127.0.0.1:%d/theirs/root.json" % google.server.get_local_port()
	var map: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(EARTH))
	map["tiles"] = address + "?key=" + secret
	var path := "user://another_provider.earth.json"
	FileAccess.open(path, FileAccess.WRITE).store_string(JSON.stringify(map))
	var before := words.said.size()
	google.with.clear()
	main.load_map(path)
	check("another provider's tiles are asked for with their key", await within(10.0, func() -> bool: return secret in google.with), google.with)
	var args: PackedStringArray = Args.words.duplicate()
	var launch := FileAccess.open(Args.LAUNCH_ARGS, FileAccess.WRITE)
	launch.store_string("--maps=a,b\n--tiles=http://me:%s@127.0.0.1:81/root.json?key=%s\n" % [secret, secret])
	launch.close()
	Args.read = false
	check("the headset's arguments are whole for the game", Args.user().has("--tiles=http://me:%s@127.0.0.1:81/root.json?key=%s" % [secret, secret]))
	Args.words = args
	var said := "".join(words.said.slice(before))
	check("what's printed has the address without the key", said.contains(address) and said.contains("--maps=a,b --tiles=http://127.0.0.1:81/root.json") and not said.contains(secret), said)
	DirAccess.remove_absolute(path)


## What a phone is answered by the headset's page: [the status, the words]
func phone(request: String, body := "", to := "") -> Array:
	var peer := StreamPeerTCP.new()
	peer.connect_to_host("127.0.0.1", int(keys.wifi.host.get_slice(":", 1)))
	var got := [""]
	await within(5.0, func() -> bool:
		peer.poll()
		return peer.get_status() == StreamPeerTCP.STATUS_CONNECTED)
	peer.put_data(("%s HTTP/1.1\r\nHost: %s\r\nContent-Length: %d\r\n\r\n%s" % [request, keys.wifi.host if to == "" else to, body.length(), body]).to_utf8_buffer())
	await within(20.0, func() -> bool:
		peer.poll()
		if peer.get_status() == StreamPeerTCP.STATUS_CONNECTED and peer.get_available_bytes() > 0:
			got[0] += peer.get_utf8_string(peer.get_available_bytes())
		return peer.get_status() != StreamPeerTCP.STATUS_CONNECTED)
	return [got[0].get_slice(" ", 1), got[0].get_slice("\r\n\r\n", 1)]


## The page in the headset, and the one it shows a phone while it's open
func headset() -> void:
	menu.shut()
	await frames(2)
	main.set_process(false)
	main.frames_whole = true
	main.xr = Headset.new()
	keys.addresses = ["127.0.0.1"]
	keys.open("worlds")
	keys.changing = true
	# (each lock takes its own time to make, some none to speak of)
	var tries := 0
	while tries < 6 and (keys.lock == null or keys.lock.made()):
		tries += 1
		if keys.lock != null:
			keys.lock.wait()
			keys.lock = null
		menu.show_page("key")
		while keys.wifi == null:
			await frames(1)
		menu.show_page("list")
		while keys.get_child_count() > 0:
			await frames(1)
	var left = keys.lock
	check("left before its lock is made, the page is gone without waiting for that", not left.made(), tries)
	menu.show_page("key")
	await frames(3)
	check("and the next one has it", keys.wifi.lock == left)
	var said := [keys.address.text, keys.wifi.address]
	check("the headset's page says where a phone's is", said[0] == said[1] and said[0].begins_with("http://127.0.0.1:"), said)
	for path in ["/", "/%04d" % ((int(keys.wifi.code) + 1) % 10000), "/favicon.ico"]:
		var lost: Array = await phone("GET " + path)
		check("not without the number at the address's end (%s)" % ["another", "none", "a browser's own ask"][["/", "/favicon.ico"].find(path) + 1], lost[0] == "404" and not lost[1].contains(keys.wifi.token), lost)
	var page: Array = await phone("GET /" + keys.wifi.code)
	check("there it is, with its lock", page[0] == "200" and page[1].contains(keys.wifi.token) and not page[1].contains("{{"), page[0])
	check("not under another name", (await phone("GET /" + keys.wifi.code, "", "example.com"))[0] == "403")
	var locked := func(text: String) -> String: return Marshalls.raw_to_base64(Crypto.new().encrypt(keys.wifi.lock.key, text.to_utf8_buffer()))
	check("a key without the page's word isn't taken", (await phone("POST /key", JSON.stringify({"token": "", "key": locked.call(GOOD)})))[0] == "403" and ClassDB.class_call_static("ErGoogleKey", "ending") == OTHER.right(4))
	var bad: Array = await phone("POST /key", JSON.stringify({"token": keys.wifi.token, "key": locked.call("made-up-key-made-up-key-SERVICE_DISABLED")}))
	check("a refused one: the phone's told why", bad[1].contains(keys.WORDS["off"]) and bad[1].contains("false"), bad)
	var good: Array = await phone("POST /key", JSON.stringify({"token": keys.wifi.token, "key": locked.call(GOOD)}))
	check("a good one is kept", good[1].contains("true") and ClassDB.class_call_static("ErGoogleKey", "ending") == GOOD.right(4), good)
	await frames(3)
	check("with one there, the headset shows it and nobody can send another", menu.page == "key" and keys.wifi == null, menu.page)
	check("a lock that was given with a page is no other page's", keys.lock == null)
	# Every answer in the room the headset's panel has, by itself and as a PC's: with a key, and for another in its place
	var window := get_window()
	var size := window.size
	window.size = Xr.PANEL_SIZE
	var over := []
	for pc in [false, true]:
		main.xr.pc = pc
		over += (await too_long()).map(func(state: Array) -> Array: return [pc] + state)
	check("the headset's page fits its panel, whatever it says", over.is_empty() and menu.root.size.y > menu.root.size.x, [over, menu.root.size])
	main.xr.pc = false
	keys.changing = true
	menu.show_page("key")
	await frames(3)
	for k in range(keys.wifi.WRONG_MOST - 1):
		await phone("GET /%d" % (10000 + k))
	check("nineteen wrong numbers, and the page is still there", keys.wifi.address != "", keys.address.text)
	await phone("GET /99999")
	check("one more, and it's closed", keys.wifi.address == "" and not keys.wifi.server.is_listening() and keys.address.text.begins_with("(closed") and fits(), [keys.address.text, fits()])
	keys.changing = false
	window.size = size
	menu.show_page("list")
	await frames(3)
	check("the page's gone with the headset's", keys.wifi == null)
	main.xr.free()
	main.xr = null
	main.frames_whole = false
	main.set_process(true)
	menu.shut()
