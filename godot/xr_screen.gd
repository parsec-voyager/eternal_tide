extends Control
## The picture on the headset's screen layer: the HUD's shapes and all its text, which xr.gd's draw_hud() gathers, on an
## equirect picture PPD pixels a degree, SIDE degrees either side of ahead, UP above and DOWN below. Each shape and each
## line of text is a canvas item of its own, kept while it's the same, so a change draws that one alone.
##
## What goes by the sticks (the gimbals, their values) is on the picture the frame it changes. The rest of the text is put
## together anew TEXT_EVERY s after the last at the soonest (the readouts' numbers change every frame of a flight, faster
## than they're read), a piece a frame, and shown whole once it's all there. Laid out in one frame, ten times a second and
## in every frame a stick moved, the Engine Stats' some 30 lines were most of the 6 to 8 ms between the scripts and the
## drawing in the slow frames of a fast dive, of the headset's 13.9 (its logs of 24 December 2026).

const HUD := preload("res://hud.gd")
const PPD := 20.0
const SIDE := 66.0
const UP := 30.0
const DOWN := 42.0
const TEXT_EVERY := 0.1
## The time the text's laying out is spread over (s): five frames of the headset's, done before the next is due
const TEXT_OVER := 0.07
## The text's outline and the room about its letters and lines (shares of the font size), FONT_PX the font size those
## are in
const FONT_PX := 64
const OUTLINE_PX := 6
const LETTER_SPACING := 0.05
const TEXT_LINE_SPACING := 0.35
const OUTLINE := Color(0.0, 0.0, 0.0, 0.6)
## The words whose widths are kept at one font size, for the text's wrapping (broken()): past it they're forgotten
const WORDS_KEPT := 4096

## A frame of more laying out for the text under way (lay())
signal go_on

## The default font, its letters spaced
var font := FontVariation.new()
## The picture to be drawn again, whatever has changed on it (a new one: xr.gd's, once it's lost with the session)
var again := true
## The canvas items of the shapes and the sticks' texts, in their order: each [what it shows, its RID]
var quick := []
## The rest of the text's, two a line: each [what the line shows (the next text's while that's being laid out), the RID on
## the picture, the hidden one the next is drawn into]
var written := []
## The text last asked for, whether it's still to be begun, whether it's being laid out, and when it was asked for (s)
var texts := []
var asked := false
var laying := false
var text_at := -INF
## How long this layout has taken so far, the most one takes (by the last ones'), and when this frame's piece of it ends
## (microseconds)
var took := 0.0
var takes := INF
var until := 0.0
var stepped_at := 0.0
## Each word's width in pixels, by the font's size
var word_widths := {}
## Google's logo while it's shown, and its canvas item (show_logo())
var logo: Texture2D
var logo_item := RID()


func _init() -> void:
	size = Vector2(roundi(2.0 * SIDE * PPD), roundi((UP + DOWN) * PPD))
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	font.base_font = ThemeDB.fallback_font
	font.spacing_glyph = int(round(LETTER_SPACING * FONT_PX))


func _notification(what: int) -> void:
	if what == NOTIFICATION_PREDELETE:
		for piece in quick + written:
			for item in piece.slice(1):
				RenderingServer.free_rid(item)
		if logo_item.is_valid():
			RenderingServer.free_rid(logo_item)


## Whether the text is due to be asked for again (write())
func due() -> bool:
	return not asked and not laying and Time.get_ticks_msec() / 1000.0 - text_at >= TEXT_EVERY


## The text apart from the sticks', from now on: each [words, its anchor's azimuth and elevation, letters' height,
## alignment, vertical alignment, wrap width (0: none), its place among what overlaps (the higher over the lower, the
## shapes' 0 up)], in degrees
func write(now: Array) -> void:
	text_at = Time.get_ticks_msec() / 1000.0
	if now != texts:
		texts = now
		asked = true


## A frame's step: its shapes (each [points in the HUD's space, color, width in radians (0: filled), closed]) and the
## sticks' texts (as write()'s, of one line) put on the picture, and the rest of the text laid out some more. Whether the
## picture has changed, and is to be drawn.
func step(shapes: Array, values: Array) -> bool:
	for k in range(shapes.size() + values.size()):
		var shows: Array = shapes[k] if k < shapes.size() else values[k - shapes.size()]
		if k == quick.size():
			quick.append([null, canvas_item(k)])
		if quick[k][0] == shows:
			continue
		quick[k][0] = shows
		again = true
		RenderingServer.canvas_item_clear(quick[k][1])
		if k < shapes.size():
			RenderingServer.canvas_item_set_draw_index(quick[k][1], k)
			draw_shape(quick[k][1], shows)
		else:
			RenderingServer.canvas_item_set_draw_index(quick[k][1], shows[6])
			var px := letters_px(shows)
			draw_words(quick[k][1], shows[0], screen_px(shows[1]).x, first_baseline(shows, 1), shows[3], px)
	while quick.size() > shapes.size() + values.size():
		RenderingServer.free_rid(quick.pop_back()[1])
		again = true
	lay_some()
	var changed := again
	again = false
	return changed


## This frame's piece of the text's laying out: as much of it as the frame is of TEXT_OVER, going by how long the last ones
## took (more each frame past that; the first text whole, at once)
func lay_some() -> void:
	var begun := Time.get_ticks_usec()
	var frame := begun / 1e6 - stepped_at
	stepped_at = begun / 1e6
	if not asked and not laying:
		return
	var late := maxf(0.0, Time.get_ticks_msec() / 1000.0 - text_at - TEXT_OVER)
	until = begun + takes * (frame + late) / TEXT_OVER
	if asked:
		asked = false
		laying = true
		took = 0.0
		lay(texts)
	else:
		go_on.emit()
	took += Time.get_ticks_usec() - begun
	if not laying:
		takes = took if takes == INF else maxf(took, 0.9 * takes)


## Text laid out line by line into the hidden canvas items, waiting for the next frame's piece (go_on) whenever this one's
## is up, and at the end shown whole. A line the same as on the picture stays.
func lay(now: Array) -> void:
	var count := 0
	var turned := []
	for item in now:
		var px := letters_px(item)
		if px < 2 or item[0] == "":
			continue
		var line_px := font.get_height(px) + TEXT_LINE_SPACING * px
		# (what's past the picture's bottom isn't seen: the last third of the Engine Stats)
		var most := 1 << 30 if item[4] != VERTICAL_ALIGNMENT_TOP else ceili((size.y + px - screen_px(item[1]).y) / line_px)
		var lines := []
		for line in item[0].split("\n"):
			if lines.size() < most:
				await break_line(line, item[5] * PPD, px, lines, most)
		var first := first_baseline(item, lines.size())
		for k in range(lines.size()):
			if Time.get_ticks_usec() > until:
				await go_on
			if count == written.size():
				written.append([null, canvas_item(0), canvas_item(0)])
				RenderingServer.canvas_item_set_visible(written[-1][2], false)
			var line: Array = written[count]
			count += 1
			var shows := [lines[k], px, screen_px(item[1]).x, first + k * line_px, item[3], item[6] + k]
			if line[0] == shows:
				continue
			line[0] = shows
			turned.append(line)
			RenderingServer.canvas_item_clear(line[2])
			RenderingServer.canvas_item_set_draw_index(line[2], item[6] + k)
			draw_words(line[2], lines[k], shows[2], shows[3], item[3], px)
	for line in written.slice(count):
		if line[0] != null:
			line[0] = null
			turned.append(line)
			RenderingServer.canvas_item_clear(line[2])
	for line in turned:
		RenderingServer.canvas_item_set_visible(line[1], false)
		RenderingServer.canvas_item_set_visible(line[2], true)
		var shown: RID = line[2]
		line[2] = line[1]
		line[1] = shown
	laying = false
	again = again or not turned.is_empty()


## Google's logo on the picture (null: none), its lower left corner at an azimuth and elevation, so many degrees high, at a
## place among what overlaps (write()'s). How wide it is there (degrees): widened as the letters are (draw_words())
func show_logo(now: Texture2D, at: Vector2, high: float, order: int) -> float:
	var wide := 0.0 if now == null else high * now.get_width() / now.get_height() / cos(deg_to_rad(at.y + high / 2.0))
	if now != logo:
		logo = now
		again = true
		if not logo_item.is_valid():
			logo_item = canvas_item(order)
		RenderingServer.canvas_item_clear(logo_item)
		if logo != null:
			logo.draw_rect(logo_item, Rect2(screen_px(at + Vector2(0.0, high)), Vector2(wide, high) * PPD), false)
	return wide


## A new canvas item on the picture, over those of a lower order
func canvas_item(order: int) -> RID:
	var item := RenderingServer.canvas_item_create()
	RenderingServer.canvas_item_set_parent(item, get_canvas_item())
	RenderingServer.canvas_item_set_draw_index(item, order)
	return item


## A point of the HUD's space (x right, y up, z ahead) as an azimuth and elevation (degrees)
static func angles(p: Vector3) -> Vector2:
	var direction := p.normalized()
	return Vector2(rad_to_deg(atan2(direction.x, direction.z)), rad_to_deg(asin(direction.y)))


## An azimuth and elevation (degrees) on the picture
func screen_px(at: Vector2) -> Vector2:
	return Vector2(at.x + SIDE, UP - at.y) * PPD


## A shape, each corner at its place on the picture (lines their widths in degrees, fills with an antialiased edge)
func draw_shape(item: RID, shape: Array) -> void:
	var points := PackedVector2Array()
	for p in shape[0]:
		points.append(screen_px(angles(p)))
	if shape[3]:
		points.append(points[0])
	if shape[2] == 0.0:
		RenderingServer.canvas_item_add_polygon(item, points, [shape[1]])
		RenderingServer.canvas_item_add_polyline(item, points, [shape[1]], 1.0, true)
	else:
		RenderingServer.canvas_item_add_polyline(item, points, [shape[1]], maxf(1.0, rad_to_deg(shape[2]) * PPD), true)


## The font size of a text of write()'s
func letters_px(item: Array) -> int:
	return roundi(float(item[2]) * PPD)


## The first baseline of a text of write()'s in so many lines (pixels down the picture)
func first_baseline(item: Array, lines: int) -> float:
	var px := letters_px(item)
	var anchor := screen_px(item[1]).y
	var ascent := font.get_ascent(px)
	var descent := font.get_descent(px)
	var rest := (font.get_height(px) + TEXT_LINE_SPACING * px) * (lines - 1)
	if item[4] == VERTICAL_ALIGNMENT_BOTTOM:
		return anchor - descent - rest
	if item[4] == VERTICAL_ALIGNMENT_CENTER:
		return anchor + (ascent - descent) / 2.0 - rest / 2.0
	return anchor + ascent


## A line of text, x its left end, middle or right end (align). Its letters are widened by 1 / cos(its elevation) (the
## picture's degrees of azimuth narrow toward the poles), so on the sphere they keep their shape and run along the line's
## latitude, round the user as the horizon does
func draw_words(item: RID, words: String, x: float, baseline: float, align: HorizontalAlignment, px: int) -> void:
	if px < 2 or words == "":
		return
	var elevation := deg_to_rad(UP - (baseline - (font.get_ascent(px) - font.get_descent(px)) / 2.0) / PPD)
	var widen := 1.0 / maxf(cos(elevation), 0.2)
	var width := font.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, px).x * widen
	if align == HORIZONTAL_ALIGNMENT_RIGHT:
		x -= width
	elif align == HORIZONTAL_ALIGNMENT_CENTER:
		x -= width / 2.0
	RenderingServer.canvas_item_add_set_transform(item, Transform2D(0.0, Vector2(widen, 1.0), 0.0, Vector2(x, baseline)))
	var outline_px := maxi(1, roundi(float(OUTLINE_PX) / FONT_PX * px))
	# (the letters' oversampling is Godot's own to say only in a node's _draw())
	var sampled := get_viewport().get_oversampling()
	font.draw_string_outline(item, Vector2.ZERO, words, HORIZONTAL_ALIGNMENT_LEFT, -1, px, outline_px, OUTLINE,
		TextServer.JUSTIFICATION_KASHIDA | TextServer.JUSTIFICATION_WORD_BOUND, TextServer.DIRECTION_AUTO,
		TextServer.ORIENTATION_HORIZONTAL, sampled)
	font.draw_string(item, Vector2.ZERO, words, HORIZONTAL_ALIGNMENT_LEFT, -1, px, HUD.COLOR,
		TextServer.JUSTIFICATION_KASHIDA | TextServer.JUSTIFICATION_WORD_BOUND, TextServer.DIRECTION_AUTO,
		TextServer.ORIENTATION_HORIZONTAL, sampled)


## A line of a text broken at spaces into lines that fit width pixels at font size px (no width: as it is), added to lines,
## till they're the most wanted; a piece a frame, as lay(). A line's width is its words' and the spaces between them, each
## word measured once and kept (word_widths): with the whole line up to each word measured again, the Engine Stats' 200
## words took some 9 ms of the headset's frame (19 December 2026).
func break_line(line: String, width: float, px: int, lines: Array, most: int) -> void:
	var widths: Dictionary = word_widths.get_or_add(px, {})
	# (the numbers among the words are new ones at every drawing)
	if widths.size() > WORDS_KEPT:
		widths.clear()
	var parts := line.split(" ")
	var space := word_width(" ", px, widths)
	var whole := space * (parts.size() - 1)
	for word in parts:
		if width <= 0.0 or whole > width:
			break
		whole += word_width(word, px, widths)
	if width <= 0.0 or whole <= width:
		lines.append(line)
		return
	var current := ""
	var filled := 0.0
	for word in parts:
		if Time.get_ticks_usec() > until:
			await go_on
		var wide := word_width(word, px, widths)
		if current == "":
			current = word
			filled = wide
		elif filled + space + wide <= width:
			current += " " + word
			filled += space + wide
		else:
			lines.append(current)
			if lines.size() == most:
				return
			current = word
			filled = wide
	lines.append(current)


## A word's width in pixels at font size px, from those kept (widths) or measured now
func word_width(word: String, px: int, widths: Dictionary) -> float:
	if not widths.has(word):
		widths[word] = font.get_string_size(word, HORIZONTAL_ALIGNMENT_LEFT, -1, px).x
	return widths[word]
