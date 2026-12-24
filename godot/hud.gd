extends Control
## The drone's HUD as the add-on draws it (its hud.py, hud_draw.py, horizon.py and velocity.py), over the view: the ring
## round its middle (and crosshairs), the gimbals (a square for each stick with a dot where it is, its value and its
## deadzone), the readouts (the frame rate first), the horizon (a line level with what's down, circles 45 degrees either
## side of it, dots on down and up) and the velocity marker (where the drone flies; an X on it flying backward). And one
## mark of its own, on a map with a way home (ErRooms.way_home()): an arrow that points there.
## Everything is in the HUD's space as the add-on's is: x right, y up, z ahead of the camera, in HUD units, 0.1 of
## which ahead is the camera's clip start, so it's as big on screen at any scale, drawn through the camera's own lens.
## Its text shows with the rest of the text (F1).

const Pads := preload("res://pads.gd")

var map
var camera: Camera3D
## The readouts shown (the panel's Readouts: the bottom right's text, apart from the top left's)
var readouts_shown := true
## The frame rate first among the readouts (the panel's Frame Rate)
var show_fps := true
## The horizon's parts shown (the panel's Horizon Line, Up and Down Dots, 45° Rings: main.gd)
var horizon_parts := {"line": true, "dots": true, "rings": true}
## The HUD's strength with its Translucent switch on (the scene's, the add-on's hud.OPACITY): every part of it, the
## map showing through
const OPACITY := 0.5
## A way with no point in the map is this long or more (drone.rs's FAR: down with nothing selected)
const PLACELESS := 1e14

# The add-on's sizes, in HUD units (hud.py, horizon.py, velocity.py)
const SHAPE_DEPTH := 0.1008
const RING_RADIUS := 0.01
const RING_TUBE := 0.0008
const RING_SEGMENTS := 96
const CROSSHAIR_LENGTH := 0.0065
const CROSSHAIR_TIP_WIDTH := 0.00172
const GIMBAL_CENTER := Vector2(-0.0227, -0.0385)
const GIMBAL_HALF := 0.0108
const GIMBAL_LINE := 0.00019
const GIMBAL_DOT_HALF := 0.00125
const VALUE_SIZE := 0.0065
const VALUE_GAP := 0.0014
const READOUTS_RIGHT := 0.17
const READOUTS_TOP := -0.0709
const READOUTS_LINE := -0.0092
const READOUTS_SIZE := 0.0070854
const TEXT_DEPTH := 0.101
const HORIZON_DEPTH := 0.104
const LATITUDE_STEP := 45
const HORIZON_RADIUS := 0.0006
const LATITUDE_RADIUS := 0.00025
const ARC_POINTS := 49
const MIN_VIEW_Z := 0.15
const DOT_RADIUS := 0.0025
const DOT_DEPTH := 0.1035
## The horizon's stripes, the same on the screen and in the headset (xr.gd's picture), so turning shows: each circle in
## STRIPE_SEGMENTS pieces of one color, black and white in turn, the horizon's line the other way round from the
## 45-degree circles; each dot (DOT_ANGLE across: half the dot the add-on draws) in DOT_SECTORS, their edges on the
## circles' (every 30 degrees takes in every 90). Counted round the map's up from a direction fixed in the world
## (horizon_side())
const STRIPE_SEGMENTS := 12
const DOT_SECTORS := 4
const STRIPE_LIGHT := Color(0.95, 0.95, 0.95)
const STRIPE_DARK := Color(0.05, 0.05, 0.05)
const DOT_ANGLE := 0.5 * DOT_RADIUS / DOT_DEPTH
## Orbit's pivot's mark: a bullseye, its rings out from the middle light, dark, light (the horizon's dots are
## quartered), each this share of PIVOT_ANGLE across; a little bigger than a dot
const PIVOT_ANGLE := 1.3 * DOT_ANGLE
const PIVOT_RINGS := [[1.0, STRIPE_LIGHT], [0.68, STRIPE_DARK], [0.34, STRIPE_LIGHT]]
const VELOCITY_DEPTH := 0.1032
const VELOCITY_RADIUS := 0.0035
const TICK_LENGTH := 0.0035
const VELOCITY_LINE := 0.00045
const VELOCITY_RESOLUTION := 64
const MIN_SPEED := 0.05
## The way home's mark: an arrow on a circle about the middle of the view, HOME_RING across from it to there (the tangent
## of the angle), that points the way to turn, or with home inside the circle a little house on it. HOME_SIZE (as
## HOME_RING) is from its middle to its tip, its points in those (up is up), with a dark edge HOME_EDGE wide round them.
## Its color is the first room's beams' (tools/rooms_map.py), brighter
const HOME_RING := 2.2 * RING_RADIUS / SHAPE_DEPTH
const HOME_SIZE := 0.028
const HOME_ARROW := [Vector2(0.0, 1.0), Vector2(0.8, -0.8), Vector2(0.0, -0.4), Vector2(-0.8, -0.8)]
const HOME_HOUSE := [Vector2(0.0, 1.0), Vector2(1.0, 0.1), Vector2(0.65, 0.1), Vector2(0.65, -0.8), Vector2(-0.65, -0.8),
	Vector2(-0.65, 0.1), Vector2(-1.0, 0.1)]
const HOME_EDGE := 0.22
const HOME_COLOR := Color(1.0, 0.6, 0.2)
# Solid mode's colors (hud_draw.py's COLORS, LIGHT_MARKS, LIGHT_BANDS): the HUD's, the gimbals' marks', their deadzones'
const COLOR := Color(0.72, 0.72, 0.72)
const MARKS := Color(0.25, 0.25, 0.25)
const BANDS := Color(0.52, 0.52, 0.52)


## The HUD's layers, bottom to top, each drawn again only when what it shows changes, and the marks that only move
## (the velocity marker, the way home's, the gimbals' dots) drawn once and moved: every line and fill drawn is a GPU buffer made on
## the main thread, and drawn whole every frame the HUD was 28 of them and a millisecond a frame, 4 at times (19
## December 2026). This node draws nothing: its _draw(), every frame where its own drawing was (after every script has
## moved the camera), sets the layers.
##   under   the horizon and orbit's pivot's mark
##   fills   the crosshairs' spikes, the gimbals' squares and their deadzones
##   marker  the velocity marker
##   home    the way home's mark
##   lines   the ring and the gimbals' cross marks
##   dots    the gimbals' dots
##   words   the gimbals' values and the readouts
var under: Control
var fills: Control
var marker: Node2D
var home: Node2D
var lines: Control
var dots: Array[Node2D] = []
var words: Control
## What each layer was last drawn from, and what the layers draw: the map's HUD settings, the way down
## (the world's), the pivot's (zero for none), whether the marks of places are drawn (placed()), the velocity marker's
## X (flying backward), whether home is in the way home's circle (homeward()), and the texts (each its words, anchor, height, align and middle)
var drawn_from := {}
var settings := {}
var down := Vector3.ZERO
var pivot := Vector3.ZERO
var down_placed := true
var backward := false
var home_near := false
var texts := []


func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	under = Control.new()
	fills = Control.new()
	marker = Node2D.new()
	home = Node2D.new()
	lines = Control.new()
	words = Control.new()
	layer(under, draw_under)
	layer(fills, draw_fills)
	layer(marker, draw_marker)
	layer(home, func() -> void: draw_home(home, home_near, Vector2.ZERO, HOME_SIZE * focal()))
	layer(lines, draw_lines)
	for k in range(2):
		var dot := Node2D.new()
		dots.append(dot)
		layer(dot, draw_dot.bind(dot))
	layer(words, draw_words)


## A layer added over those before it, drawn by drawing once the map's HUD settings are known (a layer is drawn as
## it's first shown, whatever is there yet)
func layer(node: CanvasItem, drawing: Callable) -> void:
	if node is Control:
		node.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
		node.mouse_filter = Control.MOUSE_FILTER_IGNORE
	node.draw.connect(func() -> void:
		if not settings.is_empty():
			drawing.call())
	add_child(node)


## A layer drawn again if what it's drawn from (from) has changed
func redraw(node: CanvasItem, from: Array) -> void:
	if drawn_from.get(node) != from:
		drawn_from[node] = from
		node.queue_redraw()


func _process(_delta: float) -> void:
	queue_redraw()


## Pixels a HUD unit is wide at a HUD unit's depth: the lens's focal length in pixels
func focal() -> float:
	var across := size.x if camera.keep_aspect == Camera3D.KEEP_WIDTH else size.y
	return across / 2.0 / tan(deg_to_rad(camera.fov) / 2.0)


## A point of the HUD's space on the screen
func at(p: Vector3) -> Vector2:
	return size / 2.0 + Vector2(p.x / p.z, -p.y / p.z) * focal()


## A length in the HUD's space at depth z, in pixels
func pixels(length: float, z: float) -> float:
	return length / z * focal()


## A direction of Godot's world in the HUD's space
func in_hud(direction: Vector3) -> Vector3:
	var local := camera.global_transform.basis.inverse() * direction
	return Vector3(local.x, local.y, -local.z)


## Points of the HUD's space on the screen, as at() has each (the lens worked out once for them all: a frame's
## horizon is some 300 points), or (a moved mark's own) from the screen's middle
func on_screen(points: PackedVector3Array, moved := false) -> PackedVector2Array:
	var lens := focal()
	var middle := Vector2.ZERO if moved else size / 2.0
	var screen := PackedVector2Array()
	screen.resize(points.size())
	for i in range(points.size()):
		var p := points[i]
		screen[i] = middle + Vector2(p.x / p.z, -p.y / p.z) * lens
	return screen


## A line through points (the HUD's space) on a layer, from the screen's corner or (a moved mark's) its middle
func polyline(on: CanvasItem, points: PackedVector3Array, radius: float, color: Color, moved := false) -> void:
	on.draw_polyline(on_screen(points, moved), color, 2.0 * pixels(radius, points[0].z), true)


## A line through points on a layer, each point its own color (a change of color at a point given twice)
func striped(on: CanvasItem, points: PackedVector3Array, radius: float, colors: PackedColorArray) -> void:
	on.draw_polyline_colors(on_screen(points), colors, 2.0 * pixels(radius, points[0].z), true)


## Filled shapes on a layer (each its points, convex, and its color), a later one over an earlier: all of them one
## drawing, a fan of triangles a shape (each shape drawn alone was triangulated and a GPU buffer of its own)
func fill(on: CanvasItem, shapes: Array) -> void:
	var screen := PackedVector2Array()
	var colors := PackedColorArray()
	var corners := PackedInt32Array()
	for shape in shapes:
		var first := screen.size()
		screen.append_array(on_screen(shape[0]))
		for p in shape[0]:
			colors.append(shape[1])
		for k in range(1, shape[0].size() - 1):
			corners.append(first)
			corners.append(first + k)
			corners.append(first + k + 1)
	if not corners.is_empty():
		RenderingServer.canvas_item_add_triangle_array(on.get_canvas_item(), corners, screen, colors)


## A text at anchor (the HUD's space), size its height in HUD units, aligned LEFT, CENTER or RIGHT on it, its baseline
## or its digits' middle there (hud_draw.draw_texts())
func text(said: String, anchor: Vector3, height: float, align: String, middle: bool) -> void:
	var font := ThemeDB.fallback_font
	var font_size := maxi(1, int(round(pixels(height, anchor.z))))
	var place := at(anchor)
	var width := font.get_string_size(said, HORIZONTAL_ALIGNMENT_LEFT, -1, font_size).x
	if align == "RIGHT":
		place.x -= width
	elif align == "CENTER":
		place.x -= width / 2.0
	if middle:
		place.y += font.get_ascent(font_size) * 0.36
	words.draw_string(font, place, said, HORIZONTAL_ALIGNMENT_LEFT, -1, font_size, COLOR)


## The square of side 2 half about center at depth z, counterclockwise from bottom left
func square(center: Vector2, half: float, z: float) -> PackedVector3Array:
	return PackedVector3Array([Vector3(center.x - half, center.y - half, z), Vector3(center.x + half, center.y - half, z),
		Vector3(center.x + half, center.y + half, z), Vector3(center.x - half, center.y + half, z)])


## The controller's axis as the fly script reads it (0 until it has reported a position)
func stick(a: int) -> float:
	if a < camera.shown_sticks.size():
		return clampf(camera.shown_sticks[a], -1.0, 1.0)
	var pads := Pads.connected()
	if pads.is_empty() or not camera.has_method("axis"):
		return 0.0
	# (a gamepad flown by its axes, as a radio is: its sticks by its layout, not its axes' order)
	if a < 4 and Input.is_joy_known(pads[0]):
		return clampf(Pads.gimbals(pads[0])[a], -1.0, 1.0)
	var raw: float = camera.axis(pads[0], a)
	return 0.0 if is_nan(raw) else clampf(raw, -1.0, 1.0)


## The direction the horizon's stripes are counted from: level with up, fixed in the world (the world's x along up's
## square, or its z where up is near x), so the stripes stay with the world as the drone turns
static func horizon_side(up: Vector3) -> Vector3:
	var side := Vector3.RIGHT - up * up.x
	if side.length() < 0.1:
		side = Vector3.BACK - up * up.z
	return side.normalized()


## Which of count pieces round the horizon the angle a falls in (a from horizon_side() toward side x up): the columns
## of the headset's picture, whose middle looks along -(side x up), a quarter turn back from side
static func stripe(a: float, count: int) -> int:
	return int(floor(fposmod(0.75 + a / TAU, 1.0) * count)) % count


## The horizon's circles (each one's arc in view a polyline with its thickness and its points' colors), then the down
## dot's sectors and the up dot's (each a filled wedge with its color), level with down (the world's;
## horizon.lines(), striped)
func horizon(down_world: Vector3) -> Array:
	var up_world := -down_world.normalized()
	var side_world := horizon_side(up_world)
	var down := in_hud(-up_world)
	var across := in_hud(side_world)
	var across_too := in_hud(side_world.cross(up_world))
	var curves := []
	for step in range(1, 180 / LATITUDE_STEP):
		var line := 2 * step * LATITUDE_STEP == 180
		if not horizon_parts["line" if line else "rings"]:
			continue
		var latitude := deg_to_rad(step * LATITUDE_STEP)
		var middle := cos(latitude) * down.z
		var swing := sin(latitude) * Vector2(across.z, across_too.z).length()
		var widest := atan2(across_too.z, across.z)
		var sweep := acos(clampf((MIN_VIEW_Z - middle) / maxf(swing, 1e-6), -1.0, 1.0))
		if sweep < 1e-5:
			continue
		# The arc in view as one line, a piece of one color at a time: where two meet, the point twice, once in each
		# color (a line a piece was three GPU buffers a piece, a frame)
		var a := widest - sweep
		var to := widest + sweep
		var points := PackedVector3Array()
		var colors := PackedColorArray()
		while a < to - 1e-9:
			var along := fposmod(0.75 + a / TAU, 1.0) * STRIPE_SEGMENTS
			var end := minf(a + (floor(along + 1e-7) + 1.0 - along) * TAU / STRIPE_SEGMENTS, to)
			var count := maxi(2, ceili((end - a) / (2.0 * sweep) * (2 * ARC_POINTS - 2)) + 1)
			var dark := (stripe((a + end) / 2.0, STRIPE_SEGMENTS) % 2 == 0) == line
			for i in range(count):
				var angle := lerpf(a, end, float(i) / (count - 1))
				var direction := cos(latitude) * down + sin(latitude) * (cos(angle) * across + sin(angle) * across_too)
				points.append(direction * (HORIZON_DEPTH / direction.z))
				colors.append(STRIPE_DARK if dark else STRIPE_LIGHT)
			a = end
		curves.append([points, HORIZON_RADIUS if line else LATITUDE_RADIUS, colors])
	var dots := [[], []]
	for k in range(2):
		var pole: Vector3 = down if k == 0 else -down
		if not horizon_parts["dots"] or pole.z <= MIN_VIEW_Z:
			continue
		for sector in range(DOT_SECTORS):
			# The sector's angles: stripe() counts from three quarters of a turn back
			var from := TAU * (float(sector) / DOT_SECTORS - 0.75)
			var wedge := PackedVector3Array([pole * (DOT_DEPTH / pole.z)])
			for i in range(9):
				var angle := from + TAU / DOT_SECTORS * i / 8.0
				var direction: Vector3 = cos(DOT_ANGLE) * pole + sin(DOT_ANGLE) * (cos(angle) * across + sin(angle) * across_too)
				wedge.append(direction * (DOT_DEPTH / direction.z))
			dots[k].append([wedge, STRIPE_LIGHT if sector % 2 == 0 else STRIPE_DARK])
	return [curves, dots[0], dots[1]]


## Whether a mark of a place in the map is drawn: to, the way to it from the camera (world units), no nearer than the
## view starts (the map's clip start). What's nearer than that is cut away, and so is its mark (the user's, 7
## December 2026: "nothing should be visible when its closer than that length")
func placed(to: Vector3) -> bool:
	return to.length() >= map.clip_start()


## Orbit's pivot's mark toward pole (the HUD's space, a unit vector): its disks, the widest first, each its points
## and its color; none with the pivot behind the view
func pivot_marker(pole: Vector3) -> Array:
	if pole.z <= MIN_VIEW_Z:
		return []
	var across := pole.cross(Vector3.RIGHT if absf(pole.x) < 0.9 else Vector3.UP).normalized()
	var across_too := pole.cross(across)
	var disks := []
	for ring in PIVOT_RINGS:
		var angle: float = PIVOT_ANGLE * float(ring[0])
		var disk := PackedVector3Array()
		for i in range(32):
			var turn := TAU * i / 32.0
			var direction: Vector3 = cos(angle) * pole + sin(angle) * (cos(turn) * across + sin(turn) * across_too)
			disk.append(direction * (DOT_DEPTH / direction.z))
		disks.append([disk, ring[1]])
	return disks


## The velocity marker's lines (velocity.lines()), about the screen's middle (its layer is moved to where the drone
## flies): its ring and ticks, and flying backward (behind) an X on it
func velocity_marker(behind: bool) -> Array:
	var center := Vector3(0.0, 0.0, VELOCITY_DEPTH)
	var shapes := []
	var ring := PackedVector3Array()
	for i in range(VELOCITY_RESOLUTION + 1):
		var angle := TAU * i / VELOCITY_RESOLUTION
		ring.append(center + Vector3(VELOCITY_RADIUS * cos(angle), VELOCITY_RADIUS * sin(angle), 0.0))
	shapes.append(ring)
	for side in [-1.0, 1.0]:
		shapes.append(PackedVector3Array([center + Vector3(side * VELOCITY_RADIUS, 0.0, 0.0),
			center + Vector3(side * (VELOCITY_RADIUS + TICK_LENGTH), 0.0, 0.0)]))
	shapes.append(PackedVector3Array([center + Vector3(0.0, VELOCITY_RADIUS, 0.0),
		center + Vector3(0.0, VELOCITY_RADIUS + TICK_LENGTH, 0.0)]))
	if behind:
		var corner := VELOCITY_RADIUS / sqrt(2.0)
		shapes.append(PackedVector3Array([center + Vector3(-corner, -corner, 0.0), center + Vector3(corner, corner, 0.0)]))
		shapes.append(PackedVector3Array([center + Vector3(-corner, corner, 0.0), center + Vector3(corner, -corner, 0.0)]))
	return shapes


## Where the way home's mark is, for home along way (the HUD's space, any length): whether home is inside the circle, the
## mark's place (its x and y at a depth of 1), and how far its arrow is turned from up, to the right (radians)
static func homeward(way: Vector3) -> Array:
	var aside := Vector2(way.x, way.y)
	if way.z > 0.0 and aside.length() <= HOME_RING * way.z:
		return [true, aside / way.z, 0.0]
	# (right behind, any way to turn is as good)
	aside = aside.normalized() if aside.length() > 1e-6 * absf(way.z) else Vector2.DOWN
	return [false, aside * HOME_RING, atan2(aside.x, aside.y)]


## The way home's mark drawn on a layer about middle (pixels), size pixels from there to its tip: the arrow, or the house
static func draw_home(on: CanvasItem, near: bool, middle: Vector2, big: float) -> void:
	var points: PackedVector2Array = Transform2D(0.0, Vector2(big, -big), 0.0, middle) * PackedVector2Array(HOME_HOUSE if near else HOME_ARROW)
	for shape in [[Geometry2D.offset_polygon(points, HOME_EDGE * big, Geometry2D.JOIN_ROUND)[0], STRIPE_DARK], [points, HOME_COLOR]]:
		var screen: PackedVector2Array = shape[0]
		on.draw_colored_polygon(screen, shape[1])
		# (its edge smooth: a filled shape's is not)
		screen.append(screen[0])
		on.draw_polyline(screen, shape[1], 1.0, true)


## The gimbals in the map's HUD settings: each its side (-1 left, 1 right), its axis across and its axis up
func gimbals() -> Array:
	return [[-1.0, 3, 2], [1.0, 0, 1]] if settings["gimbals"] else []


## Every frame: what the layers show taken from the map and the camera as they are now, each layer drawn again if
## its own has changed, the moved marks put in place
func _draw() -> void:
	var on: bool = map != null and camera != null and map.has_method("hud") and not camera.plain
	settings = map.hud() if on else {}
	on = not settings.is_empty()
	# (the Easy controls fly by no sticks to show)
	if on and camera.easy:
		settings["gimbals"] = false
	# (each layer's visible set once a frame: shown again, a layer is drawn again)
	for node in [under, fills, lines, words]:
		node.visible = on
	if not on:
		marker.visible = false
		home.visible = false
		for dot in dots:
			dot.visible = false
		return
	modulate.a = OPACITY if settings.get("translucent", false) else 1.0
	var z := SHAPE_DEPTH
	var lens := focal()
	var travel := GIMBAL_HALF - GIMBAL_DOT_HALF
	var axes := [stick(0), stick(1), stick(2), stick(3)]
	# The horizon, its dots and orbit's pivot's mark (while orbit is on with something selected). A mark of a place in
	# the map (the down dot on a selected object, the pivot) not with its place nearer than the view starts: nothing
	# nearer than that is seen (placed())
	down = map.horizon_down()
	down_placed = down.length() >= PLACELESS or placed(down)
	var to_pivot: Vector3 = settings.get("pivot", Vector3.ZERO)
	pivot = to_pivot.normalized() if settings.get("orbit_pivot", true) and to_pivot != Vector3.ZERO and placed(to_pivot) else Vector3.ZERO
	redraw(under, [size, lens, camera.global_transform.basis, down, down_placed, pivot,
		horizon_parts["line"], horizon_parts["dots"], horizon_parts["rings"]])
	# The crosshairs, the gimbals' squares and deadzones, the ring and the gimbals' marks: the settings' own (a band
	# that isn't a number, an axis with none, as one that never matches itself would draw them every frame)
	var bands := []
	for band in settings["bands"] if settings["gimbals"] and settings["deadzones"] else []:
		bands.append(Vector2.INF if is_nan(band.x) else band)
	var fixed := [size, lens, settings["crosshairs"], settings["gimbals"], settings["deadzones"], bands, settings["ring"]]
	redraw(fills, fixed)
	redraw(lines, fixed)
	# The velocity marker where the drone flies (an X on it flying backward), and the gimbals' dots where the sticks are
	var velocity: Vector3 = map.velocity()
	var marked := Vector3.ZERO
	if settings["velocity"] and velocity.length() > MIN_SPEED:
		var direction := in_hud(velocity).normalized()
		backward = direction.z < 0.0
		marked = -direction if backward else direction
	marker.visible = marked.z > MIN_VIEW_Z
	if marker.visible:
		marker.position = at(marked * (VELOCITY_DEPTH / marked.z))
		redraw(marker, [lens, backward])
	# The way home, on a map with one
	var to_home: Vector3 = map.way_home() if map.has_method("way_home") else Vector3.ZERO
	home.visible = to_home != Vector3.ZERO and placed(to_home)
	if home.visible:
		var mark := homeward(in_hud(to_home))
		home_near = mark[0]
		home.position = at(Vector3(mark[1].x, mark[1].y, 1.0))
		home.rotation = mark[2]
		redraw(home, [lens, home_near])
	var boxes := gimbals()
	for k in range(dots.size()):
		dots[k].visible = k < boxes.size()
		if dots[k].visible:
			var g: Array = boxes[k]
			dots[k].position = at(Vector3(g[0] * -GIMBAL_CENTER.x + travel * axes[g[1]], GIMBAL_CENTER.y + travel * axes[g[2]], z))
			redraw(dots[k], [lens])
	# The texts: the gimbals' values, then the readouts
	texts = []
	for g in boxes:
		if not settings["gimbal_values"]:
			break
		var middle := Vector2(g[0] * -GIMBAL_CENTER.x, GIMBAL_CENTER.y)
		texts.append([str(int(round(100.0 * axes[g[2]]))), Vector3(middle.x, middle.y + GIMBAL_HALF + VALUE_GAP, TEXT_DEPTH), VALUE_SIZE, "CENTER", false])
		texts.append([str(int(round(100.0 * axes[g[1]]))), Vector3(middle.x + g[0] * (GIMBAL_HALF + VALUE_GAP), middle.y, TEXT_DEPTH), VALUE_SIZE,
			"LEFT" if g[0] > 0.0 else "RIGHT", true])
	if readouts_shown:
		var rows := ["FPS: %d" % Engine.get_frames_per_second()] if show_fps else []
		var readouts: String = map.readouts() if map.has_method("readouts") else ""
		if readouts != "":
			rows.append_array(readouts.split("\n"))
		for row in range(rows.size()):
			texts.append([rows[row], Vector3(READOUTS_RIGHT, READOUTS_TOP + row * READOUTS_LINE, TEXT_DEPTH), READOUTS_SIZE, "RIGHT", false])
	redraw(words, [size, lens, texts])


## The horizon, under the rest of the HUD where they meet (the headset's layers the same): its lines, its dots, and
## orbit's pivot's mark
func draw_under() -> void:
	var shapes := horizon(down) if down != Vector3.ZERO else [[], [], []]
	for curve in shapes[0]:
		striped(under, curve[0], curve[1], curve[2])
	var filled: Array = shapes[1] if down_placed else []
	filled.append_array(shapes[2])
	if pivot != Vector3.ZERO:
		filled.append_array(pivot_marker(in_hud(pivot)))
	fill(under, filled)


## The crosshairs' spikes and the gimbals' squares; then the deadzones on them
func draw_fills() -> void:
	var z := SHAPE_DEPTH
	var travel := GIMBAL_HALF - GIMBAL_DOT_HALF
	var filled := []
	if settings["crosshairs"]:
		var half := CROSSHAIR_TIP_WIDTH / 2.0
		for turn in range(4):
			var c := cos(turn * PI / 2.0)
			var s := sin(turn * PI / 2.0)
			var spike := PackedVector3Array()
			for p in [Vector2(0.0, 0.0), Vector2(-half, CROSSHAIR_LENGTH), Vector2(half, CROSSHAIR_LENGTH)]:
				spike.append(Vector3(c * p.x - s * p.y, s * p.x + c * p.y, z))
			filled.append([spike, COLOR])
	for g in gimbals():
		var middle := Vector2(g[0] * -GIMBAL_CENTER.x, GIMBAL_CENTER.y)
		filled.append([square(middle, GIMBAL_HALF, z), COLOR])
		if settings["deadzones"]:
			for pair in [[g[1], true], [g[2], false]]:
				var band: Vector2 = settings["bands"][pair[0]]
				if is_nan(band.x):
					continue
				var low := signf(band.x) * GIMBAL_HALF if absf(band.x) >= 1.0 else travel * band.x
				var high := signf(band.y) * GIMBAL_HALF if absf(band.y) >= 1.0 else travel * band.y
				var corners := PackedVector3Array()
				if pair[1]:
					corners = PackedVector3Array([Vector3(middle.x + low, middle.y - GIMBAL_HALF, z), Vector3(middle.x + high, middle.y - GIMBAL_HALF, z),
						Vector3(middle.x + high, middle.y + GIMBAL_HALF, z), Vector3(middle.x + low, middle.y + GIMBAL_HALF, z)])
				else:
					corners = PackedVector3Array([Vector3(middle.x - GIMBAL_HALF, middle.y + low, z), Vector3(middle.x + GIMBAL_HALF, middle.y + low, z),
						Vector3(middle.x + GIMBAL_HALF, middle.y + high, z), Vector3(middle.x - GIMBAL_HALF, middle.y + high, z)])
				filled.append([corners, BANDS])
	fill(fills, filled)


## The velocity marker, about its layer's own place
func draw_marker() -> void:
	for shape in velocity_marker(backward):
		polyline(marker, shape, VELOCITY_LINE, COLOR, true)


## The ring, then the gimbals' cross marks
func draw_lines() -> void:
	var z := SHAPE_DEPTH
	if settings["ring"]:
		var ring := PackedVector3Array()
		for i in range(RING_SEGMENTS + 1):
			var angle := TAU * i / RING_SEGMENTS
			ring.append(Vector3(RING_RADIUS * cos(angle), RING_RADIUS * sin(angle), z))
		polyline(lines, ring, RING_TUBE, COLOR)
	for g in gimbals():
		var middle := Vector2(g[0] * -GIMBAL_CENTER.x, GIMBAL_CENTER.y)
		polyline(lines, PackedVector3Array([Vector3(middle.x, middle.y - GIMBAL_HALF, z), Vector3(middle.x, middle.y + GIMBAL_HALF, z)]), GIMBAL_LINE, MARKS)
		polyline(lines, PackedVector3Array([Vector3(middle.x - GIMBAL_HALF, middle.y, z), Vector3(middle.x + GIMBAL_HALF, middle.y, z)]), GIMBAL_LINE, MARKS)


## A gimbal's dot, about its layer's own place
func draw_dot(dot: Node2D) -> void:
	var outline := square(Vector2.ZERO, GIMBAL_DOT_HALF, SHAPE_DEPTH)
	outline.append(outline[0])
	polyline(dot, outline, GIMBAL_LINE, MARKS, true)


func draw_words() -> void:
	for t in texts:
		text(t[0], t[1], t[2], t[3], t[4])
