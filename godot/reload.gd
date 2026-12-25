extends Node
## The open map's file watched (main.gd's reload): when it changes, a new export, the map is loaded again in place, the
## drone where it was. A second node of the map is made from the new file, hidden, and follows the flight of the one
## flown (its follow_map(): as a spectator follows a pilot, by the new file's own settings) while its floor and frames
## are built; once they're in it takes the flight and the picture over, and the old one goes. The drone flies on all the
## while, but for the frame the node is made in (a surface map's file, the largest, is read off it). A file that can't
## be read (an export still being written, a broken one) leaves the map as it is, till the file changes again; a map the
## drone can't be on where it was (a sphere laid out another way) starts over. A setting changed meanwhile, or another
## map chosen, lets the second node go. On a machine whose maps are packed in the app (the headset) a file has no time,
## and nothing is watched. All of it goes on while the flight's paused (the panel's Pause): the new map ticks through
## the pause till it's flown, as one picked in it does (main.gd's load_map(), held_frame()).

## The file looked at this often (s), and taken once it has stayed the same this long: the exporters write it in place,
## the map's own file last, and a file's time is in whole seconds, so a write a second later is told from this one
const LOOK_EVERY := 0.5
const STEADY := 1.0
## The new node takes over this long (s) after it could follow at the latest, all of it built or not: a drone in a fast
## dive always has more on its way
const MOST := 5.0
## Its ticks before it's asked whether all it wants is in: a map asks for its builds in its first
const TICKS := 3

var main: Node
## The open map's file as it was when it was read (stamp_of()); as it was at the last look, and for how long (s)
var stamp := ""
var seen := ""
var steady := 0.0
var since_look := 0.0
## Whether the file's being read off the frame, and as what (stamp_of())
var reading := false
var read_as := ""
## The map's new node while it's made ready, how long it's followed (s, ticks), and the panel's count of changes when
## it was given the settings
var coming: Node3D
var followed := 0.0
var ticks := 0
var changes := 0
## The map's to be made again though its file's the same: its things are to draw the lines at their edges themselves, or
## no more (main.gd's own_lines(): a headset's; a node keeps the meshes and materials it was made with)
var again := false
## How many times a map has been loaded again in place (a test's)
var reloads := 0
## Why the file as it is now can't be flown, while the map flown is the one from before it changed ("": it is as the file
## has it): said over the view (notice.gd)
var problem := ""


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS


## A file's time and length; "" for one that has none (packed in the app, or gone for now)
func stamp_of(path: String) -> String:
	var time := FileAccess.get_modified_time(path) if FileAccess.file_exists(path) else 0
	return "%d %d" % [time, FileAccess.get_size(path)] if time > 0 else ""


## The new node let go (another map's loaded, or it's to be made again)
func drop() -> void:
	if coming != null:
		coming.queue_free()
		coming = null
	if reading:
		reading = false
		ClassDB.class_call_static("ErSurfaceMap", "read_ahead", "")
	seen = ""
	steady = 0.0
	again = false
	problem = ""


func _process(delta: float) -> void:
	if coming != null:
		bring(delta)
		return
	if reading:
		if not ClassDB.class_call_static("ErSurfaceMap", "reading_ahead"):
			reading = false
			begin(read_as)
		return
	# (a map packed in the app, or one still held at its own load, or with the first lesson's marks on it)
	if (stamp == "" and not again) or main.load_hold >= 0.0 or main.lesson != null:
		return
	since_look += delta
	if since_look < LOOK_EVERY:
		return
	var now := stamp_of(main.map_path)
	steady = steady + since_look if now == seen else 0.0
	seen = now
	since_look = 0.0
	if (again or (now != "" and now != stamp)) and steady >= STEADY:
		if main.kind_of(main.map_path) == "ErSurfaceMap":
			reading = true
			read_as = now
			ClassDB.class_call_static("ErSurfaceMap", "read_ahead", main.map_path)
		else:
			begin(now)


## The map's new node made from the file as it is now
func begin(now: String) -> void:
	stamp = now
	again = false
	coming = main.make_map(main.map_path, main.map)
	coming.visible = false
	# (no tick till it's where the drone is (bring()): one at its own start asks for all that stands there, and its first
	# tick by the drone then waited behind it)
	coming.process_mode = Node.PROCESS_MODE_DISABLED
	followed = 0.0
	ticks = 0
	if not coming.loaded():
		keep("its file can't be read")
		return
	problem = ""
	changes = main.ui.changes
	main.ui.dress(coming)
	main.fit_map(coming)


## The map flown kept, the changed file left alone till it changes again
func keep(why: String) -> void:
	print("RELOAD %s: kept as it was: %s" % [main.map_path.get_file(), why])
	var said: String = coming.problem()
	drop()
	problem = said if said != "" else why


## A frame of the new node's on its way: the flight followed, and taken over once all it wants is in
func bring(delta: float) -> void:
	if main.ui.changes != changes:
		# (made again with the settings as they are, once they've stayed so)
		drop()
		again = true
		return
	# (a smooth map's chart is worked out off the frame: following would wait for it)
	if coming.has_method("loading") and coming.loading():
		return
	var why: String = coming.follow_map(main.map)
	if not coming.loaded():
		keep("its file can't be flown")
		return
	if why != "":
		print("RELOAD %s: from its start: %s" % [main.map_path.get_file(), why])
		main.load_map(main.map_path)
		return
	coming.process_mode = Node.PROCESS_MODE_ALWAYS
	if ticks >= TICKS and (followed >= MOST or whole()):
		take()
		return
	followed += delta
	ticks += 1


## Whether all the new node wants is in
func whole() -> bool:
	return coming.caught_up() if coming.has_method("caught_up") else not coming.has_method("settled") or coming.settled()


## The new node flown and drawn in place of the old one
func take() -> void:
	var old: Node3D = main.map
	# (an Earth's tiles are handed over: loaded again from the coarsest, their ground stood elsewhere under the drone)
	if coming.has_method("take_tiles"):
		coming.take_tiles(old)
	if not main.camera.spectator:
		coming.take_flight()
	main.map = coming
	coming = null
	# (the scale it's drawn at: main.gd sets it after the map's tick, and the Earth's air is worked out by it in the tick)
	main.map.scale = old.scale
	main.map.visible = true
	old.visible = false
	old.queue_free()
	main.show_map(true)
	reloads += 1
	print("RELOAD %s: loaded again in place, %.2f s after it could follow" % [main.map_path.get_file(), followed])
