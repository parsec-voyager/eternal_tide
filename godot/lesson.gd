extends CanvasLayer
## The first lesson, some three minutes on the knot (the menu's First Lesson): look about, fly through one
## of the world's own gates, then through two more, each a smaller one, grow back till the whole knot's in view, and
## pick a world. It's flown by the Easy controls whatever the settings say (a radio flies as a pilot's), and its world is
## as its file has it: what's kept for that map is put aside till the lesson's over (with Auto Scale off it never got past
## its first gate). A line of words names the key, stick or grip of what's flying, and a yellow ring marks where to go, an
## arrow at the view's edge while that's out of sight. Esc, or the button that opens the menu, ends it at any time.
##
## The gates are the map's (ErSurfaceMap.gates()), each held on to by mark_places() from when it's picked till the
## drone's through its hole. Before the first the lesson flies for a moment: from out where the whole knot's in view
## down to a blue gate; in the headset, where being flown is hard on the stomach, the view goes black instead and is
## there.

const MAP := "res://maps/knot_smooth.json"
const YELLOW := Color(0.94, 0.88, 0.5)
const INK := Color(0.04, 0.055, 0.165)
## The steps in turn, and what's said in each, by what flies ("": whatever does); [ ] are drawn as keys
const STEPS := ["look", "fly", "smaller", "smaller still", "back"]
const WORDS := {
	"look": {"keyboard": "Move the [mouse] until the knot is in the middle.", "gamepad": "Push the [right stick] until the knot is in the middle.",
		"quest": "Turn your head until the knot is in the middle.", "": "Turn until the knot is in the middle."},
	"swoop": {"": "The knot is built of gates. Down to one of them."},
	"fly": {"keyboard": "Hold [W] to fly through it. You go where you look.", "gamepad": "Push the [left stick] ahead to fly through it. You go where you look.",
		"quest": "You go where you point. Hold a [grip] to fly through it.", "": "Throttle up and fly through it."},
	"smaller": {"": "The closer you fly, the smaller you get. Now a %s gate is your size."},
	"smaller still": {"": "Now a %s one. This never ends."},
	"back": {"keyboard": "Look down and hold [S] to back away, until the whole knot is in view.",
		"gamepad": "Look down and pull the [left stick] back, until the whole knot is in view.",
		"quest": "Point a hand up and hold the [grip] until the whole knot is below you.", "": "Fly away from it, until the whole knot is in view."}}
const PRAISE := {"look": "That's it.", "fly": "Through!", "smaller": "Through! See how small you are now.", "smaller still": "Through! You're %s times smaller than you began.",
	"back": "And there it is again, all of it."}
const GATES := 3
## How long a word of praise stays (s)
const PRAISED := 1.6
## In the middle: this near the view's middle (degrees), for this long (s); in the headset not so near
const MIDDLE := 9.0
const MIDDLE_HEADSET := 25.0
const MIDDLE_FOR := 0.5
## The first view: this far aside of the knot and this far under level (degrees)
const START_ASIDE := 38.0
const START_TIP := -4.0
## The swoop down: to so many of the gate's radii before it, the share of the way left after each second, how fast the
## view turns to it (degrees a second), and near enough (radii off, degrees off)
const BEFORE := 7.0
const LEFT_A_SECOND := 0.22
const SWOOP_TURN := 60.0
const THERE := 0.3
const THERE_TURN := 3.0
## The headset's view is black instead, so long at least and at most (s), till what stands round there is built
const DARK_LEAST := 0.4
const DARK_MOST := 5.0
## The next gate: one of the next level down, no wider than this share of the last one, from so near to so far (its own
## radii), no further aside than this (degrees), and as much more each second none has been found
const NEXT_WIDEST := 0.6
const NEXT_NEAR := 7.0
const NEXT_FAR := 32.0
const NEXT_ASIDE := 50.0
const ASIDE_MORE := 40.0
## The next gate stands no higher than this over the drone by its own up (its radii), and as much more each second: one that
## does is behind the bend of the ground, and flown straight at, the ground's hit first
const NEXT_OVER := 0.5
## The marked gate passed by and this far off (its radii), another's marked in its place
const LOST := 45.0
## The whole knot in view: from its middle to its edge no more than this, its middle this near the view's (degrees)
const WHOLE := 36.0
const WHOLE_ASIDE := 28.0
## The mark on the screen no smaller than this (the look's units, 720 to the view's height)
const MARK_LEAST := 28.0
## The headset's words: their picture's size (pixels), and how wide it is and how far under level (degrees); the
## marks' picture's size, the ring's share of it, and how far from the view's middle the arrow stands (degrees)
const WORDS_PX := Vector2i(1100, 200)
const WORDS_WIDE := 52.0
const WORDS_DOWN := 24.0
const MARK_PX := 512
const MARK_SHARE := 0.7
const ARROW_OFF := 16.0

var main
## The loading of the map it's of (main.loads): another map loaded ends it
var load_of := 0
var step := -1
## How long the knot's been in the middle (s), what's left of the praise, and how long the view has been black (under 0:
## it isn't)
var held := 0.0
var praised := 0.0
var dark := -1.0
## The knot's middle from the drone and how far it reaches (map units), and how many gates were seen on it last look
var knot := Vector3.ZERO
var knot_reach := 0.0
var knot_gates := 0
## How big the drone was as the lesson began (size())
var began := 0.0
## The marked gate as it was picked (gates()'s; empty: none), its middle from the drone and its radius now, and which
## side of it the drone is on
var gate := {}
var gate_at := Vector3.ZERO
var gate_radius := 0.0
var side := 0.0
## The marked gate is behind: the next is looked for, and for how long it has been (s)
var passed := false
var looked := 0.0
## What the lesson flies by itself now ("start": the first view set, "swoop"), and how far the view's level has gone from
## the map's own up, out where the whole knot is, to the ground's (0 to 1)
var guiding := ""
var leaned := 0.0
## Whether what the lesson says and marks is shown now: not while its world loads, the panel or the menu is up, or in a
## pause
var showing := false
## The screen's picture (none in the headset, which has a layer for each part)
var canvas: Control
var line: PanelContainer
var line_row: HBoxContainer
var count: PanelContainer
var count_words: Label
var skip: PanelContainer
var said := ""
## The headset's layers: the words', the ring's and the arrow's, which way the words stand (radians), and for how many
## frames the words are still to be drawn
var words_layer: OpenXRCompositionLayerQuad
var ring_layer: OpenXRCompositionLayerQuad
var arrow_layer: OpenXRCompositionLayerQuad
var facing := 0.0
var fresh := 0


func start(owner_main) -> void:
	main = owner_main
	layer = 9
	# After the controls (easy.gd's -8), before fly.gd reads them; in a pause too, to hide what it shows
	process_priority = -7
	process_mode = Node.PROCESS_MODE_ALWAYS
	main.camera.plain = true
	main.show_text(main.ui.app("text"))
	main.ui.put_aside = main.ui.name_of(MAP)
	main.load_map(MAP)
	load_of = main.loads
	build()


## The lesson over, the flight the settings' again: done, or left early, which counts as done (the menu doesn't put it
## first again)
func finish() -> void:
	# (ended for a new one, it still has this frame's turn to come, on the new one's map: not again, over that one)
	if is_queued_for_deletion():
		return
	main.lesson = null
	main.camera.plain = false
	main.ui.put_aside = ""
	if main.ui.map_name == main.ui.name_of(MAP):
		main.ui.dress(main.map)
	if dark >= 0.0:
		curtain(false)
	for shown in [words_layer, ring_layer, arrow_layer]:
		if shown != null:
			main.xr.drop_layer(shown)
	main.show_text(main.ui.app("text"))
	main.ui.profile["app"]["lesson_done"] = true
	main.ui.save()
	queue_free()


func now() -> String:
	return STEPS[step] if step >= 0 else ""


# ----- each frame -----

func _process(delta: float) -> void:
	if main.loads != load_of:
		finish()
		return
	showing = main.load_hold < 0.0 and not main.busy() and not get_tree().paused
	if canvas != null:
		canvas.visible = showing
	if not showing:
		if main.xr != null:
			for shown in [words_layer, ring_layer, arrow_layer]:
				main.xr.hide_layer(shown)
		return
	where()
	if step < 0:
		find_knot()
	elif praised > 0.0:
		praised -= delta
		if praised <= 0.0:
			next()
			if step == STEPS.size():
				return
	else:
		match now():
			"look":
				held = held + delta if guiding == "" and aside(knot) < (MIDDLE_HEADSET if main.xr != null else MIDDLE) else 0.0
				if held >= MIDDLE_FOR:
					praise()
			"back":
				if knot.length() * sin(deg_to_rad(WHOLE)) > knot_reach and aside(knot) < WHOLE_ASIDE:
					praise()
			_:
				through(delta)
	fly(delta)
	say()
	if canvas != null:
		canvas.queue_redraw()


func next() -> void:
	step += 1
	if step == STEPS.size():
		finish()
		main.menu.open("worlds", "That's all you need. Fly anywhere.")
		return
	match now():
		"look":
			guiding = "start"
		"fly":
			choose_first()
			guiding = "swoop"
			if main.xr != null:
				curtain(true)
		"back":
			mark({})
		_:
			passed = true


func praise() -> void:
	praised = PRAISED
	var words: String = PRAISE[now()]
	put(words % thousands(began / size()) if words.contains("%s") else words)


## The drone's size beside the knot's, whatever the map's units are now
func size() -> float:
	return main.map.drone_scale() / knot_reach


## A number said roughly: its first digit, then noughts, in threes
func thousands(number: float) -> String:
	var least := pow(10.0, floorf(log(maxf(number, 1.0)) / log(10.0)))
	var digits := str(int(roundf(number / least) * least))
	for at in range(digits.length() - 3, 0, -3):
		digits = digits.insert(at, ",")
	return digits


## Where the knot and the marked gate are from the drone now
func where() -> void:
	var places: PackedVector4Array = main.map.marked_places()
	if places.size() > 0:
		knot = Vector3(places[0].x, places[0].y, places[0].z)
		knot_reach = places[0].w
	if places.size() > 1:
		gate_at = Vector3(places[1].x, places[1].y, places[1].z)
		gate_radius = places[1].w
	else:
		gate = {}


## The view: the head's in the headset, else the drone's
func eye() -> Basis:
	return (main.xr.head if main.xr != null else main.camera).global_transform.basis.orthonormalized()


## How far off the view's middle something is (degrees; its way from the drone)
func aside(at: Vector3) -> float:
	return rad_to_deg((-eye().z).angle_to(at))


## The knot's middle and how far it reaches, by its biggest gates, which all are built out where a flight begins: once
## a second look finds no more of them than the first
func find_knot() -> void:
	var all: Array = main.map.gates(Vector3.ZERO, INF, 0.0, INF, 1 << 20)
	var level := INF
	for a in all:
		level = minf(level, a["level"])
	var big := all.filter(func(a: Dictionary) -> bool: return a["level"] == level)
	if big.size() < 100 or big.size() > knot_gates:
		knot_gates = big.size()
		return
	var middle := Vector3.ZERO
	for a in big:
		middle += a["at"] / big.size()
	for a in big:
		knot_reach = maxf(knot_reach, a["at"].distance_to(middle))
	knot = middle
	main.map.mark_places(PackedVector4Array([Vector4(knot.x, knot.y, knot.z, knot_reach)]), 0)
	began = size()
	next()


# ----- the gates -----

## A gate marked from now on beside the knot ({}: none)
func mark(a: Dictionary) -> void:
	gate = a
	passed = false
	looked = 0.0
	var places := PackedVector4Array()
	if main.map.marked_places().is_empty():
		places.append(Vector4(knot.x, knot.y, knot.z, knot_reach))
	if not a.is_empty():
		var at: Vector3 = a["at"]
		places.append(Vector4(at.x, at.y, at.z, a["radius"]))
		side = signf(a["through"].dot(at))
	# (the knot's the first of them, held by the map all along: where() has it no farther off than Godot's floats go)
	main.map.mark_places(places, 1)
	where()


## How far a gate stands on the outer side of the whole (1: straight out from its middle; -1: straight in, where backing
## away from the ground ends at another part of it)
func outward(a: Dictionary) -> float:
	return a["up"].dot((a["at"] - knot).normalized())


## The first gate: one of the biggest under the drone, that the view would be turned the least to look through
func choose_first() -> void:
	var up: Vector3 = main.easy.ground()
	var high: float = absf(main.map.height())
	var ahead := -eye().z
	var best := {}
	var most := -INF
	for a in main.map.gates(-up * high, 0.3 * high, 0.0, INF, 1 << 20):
		var worth: float = absf(a["through"].dot(ahead)) + a["up"].dot(up) + outward(a) - 10.0 * a["level"]
		if worth > most:
			most = worth
			best = a
	mark(best)


## The next: one a level smaller ahead, faced as squarely as can be. None there yet (they're built as the drone comes): looked
## for again the next frame
func choose_next() -> void:
	var from := gate_radius
	var ahead := -eye().z
	var up: Vector3 = main.easy.ground()
	ahead = (ahead - up * minf(ahead.dot(up), 0.0) * 0.5).normalized()
	var best := {}
	var most := -INF
	for a in main.map.gates(Vector3.ZERO, NEXT_FAR * NEXT_WIDEST * from, 0.0, NEXT_WIDEST * from, 1 << 20):
		if a["level"] != gate["level"] + 1:
			continue
		var far: float = a["at"].length() / a["radius"]
		var way: Vector3 = a["at"].normalized()
		var off := rad_to_deg(way.angle_to(ahead))
		if far < NEXT_NEAR or far > NEXT_FAR or off > NEXT_ASIDE + ASIDE_MORE * looked:
			continue
		if a["up"].dot(a["at"]) / a["radius"] > NEXT_OVER * (1.0 + looked):
			continue
		# (a big one rather than a small one: a level's gates are of many sizes)
		var worth: float = absf(way.dot(a["through"])) - off / NEXT_ASIDE - far / NEXT_FAR + 2.0 * a["radius"] / from + outward(a)
		if worth > most:
			most = worth
			best = a
	if not best.is_empty():
		mark(best)


## Whether the drone has come through the marked gate: from one side of it to the other, between its posts and under its
## beam or nearly
func through(delta: float) -> void:
	if guiding != "":
		return
	passed = passed or (gate_at.length() > LOST * gate_radius and aside(gate_at) > 60.0)
	if passed:
		looked += delta
		choose_next()
		return
	var along: float = gate["through"].dot(gate_at)
	var high: float = gate["up"].dot(gate_at) / gate_radius
	var aside_by: float = gate["through"].cross(gate["up"]).dot(gate_at) / gate_radius
	if along * side < 0.0 and absf(high) < 1.25 and absf(aside_by) < gate["half"] / gate["radius"]:
		praise()
		return
	side = signf(along)


# ----- the lesson's own flying -----

## The flight's controls made the lesson's: level by the map's own up out where the whole knot is, by the ground's from
## the swoop on, and while it's guiding, its own moves in place of the pilot's
func fly(delta: float) -> void:
	var easy: Node = main.easy
	var effects: Dictionary = main.camera.extra
	if guiding == "" and not main.camera.easy:
		return
	if guiding == "swoop":
		leaned = move_toward(leaned, 1.0, INF if main.xr != null else delta / 1.6)
	var up: Vector3 = Vector3.UP.slerp(easy.ground(), smoothstep(0.0, 1.0, leaned))
	if guiding != "":
		effects = {"look_x": 0.0, "look_y": 0.0, "tip_most": 0.0 if main.xr != null else easy.TIP_MOST}
		if main.xr != null:
			effects.merge(main.xr.head_shift)
	effects["up_x"] = up.x
	effects["up_y"] = up.y
	effects["up_z"] = up.z
	if guiding == "start":
		guiding = ""
		var flat := (knot - up * knot.dot(up)).normalized().rotated(up, deg_to_rad(START_ASIDE))
		turn_to(effects, flat * cos(deg_to_rad(START_TIP)) + up * sin(deg_to_rad(START_TIP)), up, INF)
	elif guiding == "swoop":
		swoop(effects, up, delta)
	main.camera.extra = effects


func swoop(effects: Dictionary, up: Vector3, delta: float) -> void:
	if gate.is_empty():
		guiding = ""
		if dark >= 0.0:
			curtain(false)
		return
	# To before the gate, level with its middle, on the side of it the drone's on
	var before: Vector3 = gate["through"] * -side
	var to: Vector3 = gate_at + before * BEFORE * gate_radius
	var go := to * (1.0 if main.xr != null else 1.0 - pow(LEFT_A_SECOND, delta))
	effects["shift_x"] = go.x
	effects["shift_y"] = go.y
	effects["shift_z"] = go.z
	var off := turn_to(effects, (gate_at - go).normalized(), up, INF if main.xr != null else deg_to_rad(SWOOP_TURN) * delta)
	if main.xr != null:
		dark += delta
		if dark >= DARK_LEAST and main.map.surroundings_built() or dark >= DARK_MOST:
			curtain(false)
			guiding = ""
	elif (to - go).length() < THERE * gate_radius and off < THERE_TURN:
		guiding = ""


## The view turned to look that way, no more than so far (radians): what's asked of the flight, and how far off it was
## (degrees)
func turn_to(effects: Dictionary, way: Vector3, up: Vector3, most: float) -> float:
	# (in the headset the drone turns till the head, wherever it's turned, looks that way)
	var ahead := -eye().z
	var turn := -(ahead - up * ahead.dot(up)).signed_angle_to(way - up * way.dot(up), up)
	var tip := asin(clampf(way.dot(up), -1.0, 1.0)) - asin(clampf(ahead.dot(up), -1.0, 1.0))
	effects["look_x"] = clampf(turn, -most, most)
	effects["look_y"] = clampf(tip, -most, most)
	return rad_to_deg(ahead.angle_to(way))


## The headset's view black (as a new map's is till its first picture) or back
func curtain(down: bool) -> void:
	main.hold_load(down)
	main.load_hold = -1.0
	dark = 0.0 if down else -1.0


# ----- the look -----

func say() -> void:
	count.visible = step >= 1 and step <= GATES and guiding == ""
	count_words.text = "Gate %d of %d" % [step, GATES]
	if praised > 0.0 or step < 0:
		return
	var words: Dictionary = WORDS["swoop" if guiding == "swoop" else now()]
	var text: String = words.get(main.ui.app("fly_with"), words[""])
	if text.contains("%s"):
		# (which color's known once it's found)
		if passed:
			return
		text = text % color_name(gate["color"])
	put(text)


func color_name(color: Color) -> String:
	for pair in [[0.04, "red"], [0.2, "gold"], [0.53, "green"], [0.75, "blue"]]:
		if color.h < pair[0]:
			return pair[1]
	return "red"


func build() -> void:
	line = sheet()
	line_row = HBoxContainer.new()
	line_row.add_theme_constant_override("separation", 10)
	line.add_child(line_row)
	count = sheet()
	count_words = main.menu.words("", 24, main.menu.PAPER)
	count.add_child(count_words)
	if main.xr != null:
		build_layers()
		return
	canvas = Control.new()
	canvas.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	canvas.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(canvas)
	canvas.draw.connect(draw)
	skip = sheet()
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	row.add_child(main.menu.words("Skip the lesson", 21, main.menu.DIM))
	row.add_child(key("Esc", 18))
	skip.add_child(row)
	for part in [line, count, skip]:
		canvas.add_child(part)


func sheet() -> PanelContainer:
	var made := PanelContainer.new()
	var box: StyleBoxFlat = main.ui.glass(main.menu.GLASS, 14.0, Color(1.0, 1.0, 1.0, 0.14))
	box.content_margin_left = 24.0
	box.content_margin_right = 24.0
	made.add_theme_stylebox_override("panel", box)
	made.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return made


func key(name: String, size: int) -> PanelContainer:
	var cap := PanelContainer.new()
	var box := StyleBoxFlat.new()
	box.bg_color = Color(0.957, 0.96, 0.98)
	box.set_corner_radius_all(8)
	box.border_width_bottom = 4
	box.border_color = Color(0.66, 0.68, 0.75)
	box.content_margin_left = 12.0
	box.content_margin_right = 12.0
	box.content_margin_top = 1.0
	box.content_margin_bottom = 4.0
	cap.add_theme_stylebox_override("panel", box)
	cap.add_child(main.menu.words(name, size, INK))
	cap.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return cap


## The line's words, those in [ ] as keys
func put(text: String) -> void:
	if text == said:
		return
	said = text
	fresh = 3
	for child in line_row.get_children():
		line_row.remove_child(child)
		child.queue_free()
	var parts := text.replace("]", "[").split("[")
	for k in range(parts.size()):
		var part := parts[k].strip_edges()
		if part != "":
			line_row.add_child(key(part, 23) if k % 2 == 1 else main.menu.words(part, 27, main.menu.PAPER))


## What's marked now: its way from the drone and its radius (map units), the gate or the knot; empty: nothing
func marked() -> Array:
	if step < 0 or step == STEPS.size() or praised > 0.0 or guiding == "start":
		return []
	if now() in ["look", "back"]:
		return [knot, knot_reach]
	return [] if gate.is_empty() or passed else [gate_at, gate_radius]


## The screen's: the words, the view's middle (where it flies), and the mark
func draw() -> void:
	var room := canvas.size
	var units := minf(room.y / 720.0, room.x / 1280.0)
	for part in [line, count, skip]:
		part.scale = Vector2(units, units)
		part.reset_size()
	line.position = Vector2(0.5 * (room.x - line.size.x * units), room.y - (36.0 + line.size.y) * units)
	count.position = Vector2(0.5 * (room.x - count.size.x * units), 32.0 * units)
	skip.position = Vector2(room.x - (32.0 + skip.size.x) * units, 32.0 * units)
	var middle := 0.5 * room
	for way in [Vector2.UP, Vector2.DOWN, Vector2.LEFT, Vector2.RIGHT]:
		canvas.draw_line(middle + way * 9.0 * units, middle + way * 27.0 * units, INK, 7.0 * units)
		canvas.draw_line(middle + way * 11.0 * units, middle + way * 25.0 * units, Color.WHITE, 3.5 * units)
	where()
	var what := marked()
	if what.is_empty():
		return
	var camera: Camera3D = main.camera
	var at: Vector3 = camera.global_transform.basis.orthonormalized().inverse() * what[0]
	var focal: float = 0.5 * (room.x if camera.keep_aspect == Camera3D.KEEP_WIDTH else room.y) / tan(deg_to_rad(0.5 * camera.fov))
	var flat := Vector2(at.x, -at.y)
	if at.z < 0.0 and Rect2(Vector2.ZERO, room).grow(-24.0 * units).has_point(middle + flat / -at.z * focal):
		draw_mark(canvas, middle + flat / -at.z * focal, round_mark(at, what[1], middle, focal, units), 6.0 * units)
		return
	var way := flat.normalized() if flat.length() > 1e-6 * at.length() else Vector2.DOWN
	var reach := 0.5 * room - Vector2(70.0, 130.0) * units
	draw_arrow(canvas, middle + way * minf(reach.x / maxf(absf(way.x), 1e-6), reach.y / maxf(absf(way.y), 1e-6)), way, units)


## A circle facing the drone about what's marked, as the view sees it (stretched toward the view's edges, as all there
## is), no smaller than MARK_LEAST; none once it's all round the view
func round_mark(at: Vector3, radius: float, middle: Vector2, focal: float, units: float) -> PackedVector2Array:
	var out := PackedVector2Array()
	radius = maxf(radius, MARK_LEAST * units * -at.z / focal)
	var side_way := at.cross(Vector3.UP if absf(at.y) < 0.99 * at.length() else Vector3.BACK).normalized()
	var up_way := side_way.cross(at).normalized()
	for k in range(97):
		var turn := TAU * k / 96.0
		var point := at + radius * (cos(turn) * side_way + sin(turn) * up_way)
		if point.z > -0.2 * point.length():
			return PackedVector2Array()
		out.append(middle + Vector2(point.x, -point.y) / -point.z * focal)
	return out


func draw_mark(on: Control, at: Vector2, line_round: PackedVector2Array, width: float) -> void:
	if line_round.is_empty():
		return
	var high := at.y
	for point in line_round:
		high = minf(high, point.y)
	# (fainter as it fills the view: it's found then)
	var color := Color(YELLOW, clampf(1.7 - 3.2 * (at.y - high) / on.size.y, 0.0, 1.0))
	on.draw_polyline(line_round, color, width, true)
	var top := Vector2(at.x, high - 2.2 * width)
	on.draw_colored_polygon(PackedVector2Array([top, top + Vector2(-2.4, -4.2) * width, top + Vector2(2.4, -4.2) * width]), color)


func draw_arrow(on: Control, at: Vector2, way: Vector2, size: float) -> void:
	var across := way.orthogonal()
	on.draw_colored_polygon(PackedVector2Array([at + way * 26.0 * size, at + (across * 28.0 - way * 20.0) * size, at - way * 6.0 * size, at - (across * 28.0 + way * 20.0) * size]), YELLOW)


# ----- the headset's -----

## The words, the ring and the arrow, a layer each as the HUD's marks are (xr.gd)
func build_layers() -> void:
	var words_view: SubViewport = main.xr.viewport(WORDS_PX)
	var middle := CenterContainer.new()
	middle.size = Vector2(WORDS_PX)
	words_view.add_child(middle)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 12)
	middle.add_child(column)
	count.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	line.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	column.add_child(count)
	column.add_child(line)
	words_layer = quad(words_view, 5)
	var layers := []
	for picture in [draw_ring, draw_pointer]:
		var view: SubViewport = main.xr.viewport(Vector2i(MARK_PX, MARK_PX))
		view.msaa_2d = Viewport.MSAA_8X
		var shape := Control.new()
		shape.size = Vector2(view.size)
		shape.draw.connect(picture.bind(shape))
		view.add_child(shape)
		layers.append(quad(view, main.xr.MARKS_ORDER))
	ring_layer = layers[0]
	arrow_layer = layers[1]


func draw_ring(on: Control) -> void:
	var middle := 0.5 * on.size
	on.draw_arc(middle, MARK_SHARE * middle.y, 0.0, TAU, 128, YELLOW, 18.0, true)
	var top := Vector2(middle.x, 0.23 * middle.y)
	on.draw_colored_polygon(PackedVector2Array([top, top + Vector2(-34.0, -56.0), top + Vector2(34.0, -56.0)]), YELLOW)


func draw_pointer(on: Control) -> void:
	draw_arrow(on, 0.5 * on.size, Vector2.UP, MARK_PX / 70.0)


func quad(view: SubViewport, order: int) -> OpenXRCompositionLayerQuad:
	view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	var made := OpenXRCompositionLayerQuad.new()
	made.layer_viewport = view
	made.alpha_blend = true
	made.sort_order = order
	made.visible = false
	main.xr.origin.add_child(made)
	# (a picture drawn once is lost with the session: again when the headset wakes)
	var openxr := XRServer.find_interface("OpenXR")
	if openxr != null:
		openxr.session_visible.connect(func() -> void: main.xr.draw_once(view))
	return made


## The words before the wearer, following the head's turn a little behind; the ring round where the mark is, or the arrow
## near the view's middle, pointing there, while it's out of sight. Placed as the HUD's are, after the frame's flight
## (xr.gd's place())
func place_layers() -> void:
	if not showing or step < 0:
		return
	where()
	var delta := get_process_delta_time()
	var xr: Node = main.xr
	var head: Transform3D = xr.head.transform
	var gaze := -head.basis.orthonormalized().z
	var turned := atan2(-gaze.x, -gaze.z)
	facing = lerp_angle(facing, turned, 1.0 - exp(-3.0 * delta)) if words_layer.visible else turned
	var far: float = xr.quad_distance()
	var way := Vector3(-sin(facing), -tan(deg_to_rad(WORDS_DOWN)), -cos(facing)).normalized()
	xr.show_layer(words_layer, true)
	var wide := 2.0 * far * tan(deg_to_rad(0.5 * WORDS_WIDE))
	words_layer.quad_size = Vector2(wide, wide * WORDS_PX.y / WORDS_PX.x)
	words_layer.transform = Transform3D(Basis.looking_at(way, Vector3.UP), head.origin + way * far)
	if fresh > 0:
		fresh -= 1
		xr.draw_now(words_layer.layer_viewport)
	var what := marked()
	var eyes: Vector3 = (xr.head.global_transform.origin - main.camera.global_transform.origin) / main.render_scale
	var to: Vector3 = Vector3.ZERO if what.is_empty() else xr.origin.global_transform.basis.orthonormalized().inverse() * (what[0] - eyes)
	var seen := to != Vector3.ZERO and gaze.angle_to(to) < deg_to_rad(40.0)
	var half := 0.0 if what.is_empty() else atan(what[1] / maxf(to.length(), 1e-300))
	var ringed: bool = xr.show_layer(ring_layer, seen and half < deg_to_rad(50.0))
	var pointed: bool = xr.show_layer(arrow_layer, to != Vector3.ZERO and not seen)
	if ringed:
		xr.mark(ring_layer, to, atan(tan(maxf(half, deg_to_rad(2.0))) / MARK_SHARE), Vector3.ZERO)
	if pointed:
		# (the picture's up along the way to turn)
		var across := (to - gaze * to.dot(gaze)).normalized()
		var stands := (gaze + across * tan(deg_to_rad(ARROW_OFF))).normalized()
		xr.mark(arrow_layer, stands, deg_to_rad(5.0), across.cross(-gaze))
