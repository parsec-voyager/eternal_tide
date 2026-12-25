extends Node
## The headset (OpenXR: the Meta Quest), started by main.gd when OpenXR is: the drone's camera (fly.gd's, flown as on
## the screen) carries an XROrigin3D, so the head looks about from where the drone is, its eyes the drone's size apart
## (a drone meter is a drawn unit: place()); the controllers fly it, each action on the control the panel's Quest
## bindings put it on (saved for this device, changed live), by default as the user wants it: the hand whose grip is
## squeezed points the throttle (quest_throttle(); or with the panel's Quest Throttle on Forward and back, the right
## grip throttles forward, the left back), and the triggers add to it (a grip fully squeezed a third, each trigger fully
## squeezed another third, or as the panel's Trigger Boost has it: the user's, after EarthQuest's; shares of the full
## thrust, Bindings.THRUST_FULL's 100 newtons, as a gamepad's are, whatever the map's Maximum Thrust, which the panel
## hides while the controllers fly), the left stick scales (as the radio's throttle stick does) and
## rolls, the right stick pitches (pulled back: nose up) and yaws, each stick axis with its own deadzone and an expo
## curve (the panel's Quest Stick Deadzone and Expo: a short stick is touchy, the radio's long one isn't), A the click as
## the radio's switch is (pressed once: on, selecting what the view points at; again: off, letting go as the scene's
## Auto Deselect has it), B the next map, X marks the moment in the log (for a test following it to take the headset's
## picture), Y runs the black-speck check there, the right stick's click orbits, on and off as the click (the turns turn
## the drone about the selected object while it's on); zoom, lens clip and brake have no control till bound; the left menu button opens the panel (never
## rebound). The panel is dragged as the Quest's windows are: pointed at, the pointing hand's grip squeezed, it follows the hand. The head is tracked in
## OpenXR's local space (project.godot): its origin where the head was when the app started, so the eyes start on the
## drone's camera and only leaning moves them (in the room's space they sat a standing height above it, scaled by the
## drone's size: scaling the drone moved the view).
##
## The HUD is a HUD at infinity, all of it composition layers the headset's compositor draws (sharp, unblurred by the
## app's dropped frames): centered on the eyes wherever the head goes, so nothing of it shifts against the world as the
## head moves, and turned as the drone is, so turning the head looks about it. The horizon (its line, the circles 45
## degrees either side, the dots on down and up) all round, the velocity marker where the drone flies, the ring,
## crosshairs, gimbals and text where the screen's HUD has them, the text's lines curving round the user as the horizon
## does (the HUD section below). The settings panel, in a viewport of its own, shown as a composition layer (the headset's compositor draws it, sharp, unblurred by the app's dropped frames)
## in front of the head where the left controller's menu button opened it: either controller points at it (a beam, a dot
## where it meets it: the one whose trigger was pulled last) and its trigger clicks; either one's stick moves through
## it as a radio's or a gamepad's does (ui.gd's nav(): left to the panels' list, right back into the open panel, up
## and down, each a round of its own), A or X presses what it's on and B or Y steps back, or shuts it; while it's
## open, the triggers, the sticks, A, B, X and Y are the panel's. The fog is each material's own, as on the screen (fog.gdshaderinc, main.gd's show_fog()), and the lit
## materials leave specular out there (the Rust crate's material_code(): its half floats went NaN on far pieces).

const HUD := preload("res://hud.gd")
## The HUD's sizes in radians (the screen HUD's sizes over their depths, hud.gd): the horizon line's and the
## circles' half widths, the dots' radius, the velocity marker's radius, half width and ticks
const HORIZON_HALF := 0.0006 / 0.104
const LATITUDE_HALF := 0.00025 / 0.104
const VELOCITY_ANGLE := 0.0035 / 0.1032
const VELOCITY_HALF := 0.00045 / 0.1032
const TICK_ANGLE := 0.0035 / 0.1032
## The HUD is all composition layers at infinity about the eyes, drawn by the headset's compositor (sharp at the
## display's own resolution, unblurred by the app's dropped frames, as the panel):
## - the screen's HUD (the ring, gimbals and all the text, where the screen HUD has them; the crosshairs in a small
##   layer of their own, many more pixels a degree): an equirect layer
##   turned with the drone, SCREEN_PPD pixels a degree, SCREEN_SIDE degrees either side of ahead, SCREEN_UP above and
##   SCREEN_DOWN below (the screen HUD all lies in there): each line of text along its latitude, curving round the user
##   as the horizon does, its letters widened by 1 / cos(latitude) to keep their shape;
## - the horizon (its line, the circles 45 degrees either side, the dots on down and up): a whole-sphere equirect layer
##   turned so its poles are up and down and its azimuth fixed in the world, so its picture never changes: HORIZON_PPD
##   rows a degree, HORIZON_COLUMNS round; striped black and white so turning shows (hud.gd's stripes, the screen's
##   too);
## - the velocity marker: a quad layer VELOCITY_LAYER_DISTANCE room meters out the way the drone flies, its picture
##   (VELOCITY_PX across) drawn once.
## The text laid out by angles (degrees): the screen HUD's sizes taken as angles came out huge round the user (a flat
## screen shrinks things toward its edges; the sphere doesn't): the readouts right-aligned at READOUTS_AT (azimuth, the
## first line's elevation), READOUTS_DEG tall, a line every READOUTS_PITCH of that; the top left's text from TEXT_AT,
## TEXT_DEG tall, wrapped at TEXT_WIDTH (ending clear of the ring); the gimbals' values VALUE_DEG tall, VALUE_GAP (HUD
## units) from their squares. Its outline and the room about letters and lines (shares of the font size), FONT_PX the
## font size those are in.
const SCREEN_PPD := 20.0
const SCREEN_SIDE := 66.0
const SCREEN_UP := 30.0
const SCREEN_DOWN := 42.0
const TEXT_EVERY := 0.1
## The words whose widths are kept at one font size, for the text's wrapping (wrapped()): past it they're forgotten
const WORDS_KEPT := 4096
const HORIZON_PPD := 20.0
const HORIZON_COLUMNS := 720
## The layers' vertical angles stay this short of 90 degrees (Godot's setter takes a float32, whose pi / 2 rounds past
## the double pi / 2 it checks against: at 90 the setting failed, the whole horizon squeezed into the default range and
## the dots gone)
const POLE_SHORT := 0.001
const VELOCITY_LAYER_DISTANCE := 1000.0
## A sphere of the HUD's in the world (stand()): how many times as far out as the view's start, and of how many pieces
## round and up (Godot's 10 bent the horizon by 5% between two of them; these by a thousandth)
const SPHERE_OUT := 4.0
const SPHERE_SEGMENTS := 72
const VELOCITY_PX := 256
const FONT_PX := 64
const OUTLINE_PX := 6
const LETTER_SPACING := 0.05
const TEXT_LINE_SPACING := 0.35
const READOUTS_AT := Vector2(58.0, -15.0)
const READOUTS_DEG := 2.6
const READOUTS_PITCH := 1.7
const TEXT_AT := Vector2(-58.0, 24.0)
const TEXT_DEG := 2.0
const TEXT_WIDTH := 44.0
## A map's attribution line (Google's tiles: ErEarth.attribution()), at the bottom left of the screen
const ATTRIBUTION_AT := Vector2(-58.0, -38.0)
const ATTRIBUTION_DEG := 1.5
const ATTRIBUTION_WIDTH := 70.0
## Google's logo before it, on a map of its tiles: how high, and the room between (degrees), as beside the screen's line
const LOGO_DEG := 2.75
const LOGO_GAP := 1.25
const VALUE_DEG := 2.4
const VALUE_GAP := 0.0032
## The settings panel's panel: how far in front of the head (m), how tall (m), its pixels (the panel's own width at a
## window 1500 tall: ui.gd's FULL and MARGIN at 1.5 units, about the headset's own pixels at that size and distance)
const PANEL_DISTANCE := 0.7
const PANEL_HEIGHT := 0.6
const PANEL_SIZE := Vector2i(861, 1500)
## The pointer's dot on the panel: its radius and dark edge (the panel's pixels: big enough to see at arm's length, the
## user's: 7 was hard to find)
## The beam's color and width (meters)
const BEAM_COLOR := Color(1.0, 0.85, 0.3)
const BEAM_WIDTH := 0.003
const CURSOR_PX := 16
const CURSOR_EDGE := 4
## A grip squeezed past this starts the throttle
const GRIP_STARTS := 0.05
## The Quest controllers' controls by the names the panel's bindings use (quest_inputs()), and the analog ones
const QUEST_CONTROLS := ["left_x", "left_y", "right_x", "right_y", "left_grip", "right_grip", "left_trigger",
	"right_trigger", "a", "b", "x", "y", "left_stick", "right_stick"]
const ANALOG := ["left_grip", "right_grip", "left_trigger", "right_trigger"]
## The pointing hand's trigger clicks past this
const CLICK_AT := 0.6
## A grip holding the panel lets go of it below this
const GRAB_LET_GO := 0.3

## A grip squeezed this hard is squeezed fully (a share of the hardest it can feel), on a controller that feels how hard
## (Valve's Index: its grip's own value is all there once the hand only lies round it)
const GRIP_HARD := 0.5
## Frames a second while a PC's headset shows nothing of the game: still starting, asleep or taken off for long. No
## headset holds the game to its pace then, and the screen's isn't asked
const FPS_ASLEEP := 30

const Args := preload("res://args.gd")
const Bindings := preload("res://bindings.gd")

var main
var origin: XROrigin3D
var head: XRCamera3D
var left: XRController3D
var right: XRController3D
## The Quest controllers' bindings flown (bindings.gd: the panel's Quest bindings, the click's and orbit's switches),
## and the menu button's as it was last frame
var binds: RefCounted
var menu_pressed := false
var marks := 0
## The HUD's layers and the viewports drawn into them: the screen's (its canvas drawn each frame), the horizon's, the
## velocity marker's; the text's font (the default's, its letters spaced)
var screen_layer: OpenXRCompositionLayerEquirect
var screen_canvas: Control
## What the screen layer's picture was last drawn from (its shapes' and its texts' hashes; null: to draw) and when (s)
var screen_drawn := [null, null]
var screen_drawn_at := 0.0
var horizon_layer: OpenXRCompositionLayerEquirect
## The horizon's picture and the parts it was drawn with (main.hud's horizon_parts: redrawn when they change), and its
## viewport (drawn once each time: redrawing the unchanging picture every frame cost the GPU 7% of its frame)
var horizon_texture: ImageTexture
var horizon_view: SubViewport
var horizon_drawn := {}
var velocity_layer: OpenXRCompositionLayerQuad
## Orbit's pivot's mark (hud.gd's bullseye): a layer of its own, its picture's pixels across; and the horizon's two
## dots, down then up, a layer each. Each stands where its point is, in the room's meters from the head (mark()):
## in the horizon's picture, infinitely far, a dot was the same way for both eyes, and with the drone grown so large
## that the selected shape is at arm's length each eye saw it in another place on the shape (the user's, 7 December
## 2026: "each point should appear to be in the same location in space for each eye")
var pivot_layer: OpenXRCompositionLayerQuad
var dot_layers: Array[OpenXRCompositionLayerQuad] = []
const PIVOT_PX := 128
## The way home's mark (hud.gd's arrow or house, on a map with a way home), and whether it's drawn as the house
var home_layer: OpenXRCompositionLayerQuad
var home_near := false
## How much of its picture it fills from the middle to its tip (its dark edge goes on past that)
const HOME_FILLS := 0.75
## Whether the layers' pictures are translucent now (set_translucent())
var translucent := false
## How far the HUD stands with no clip start to go by (room meters: a stand-in head's, in a test)
const HUD_FAR := 1000.0
## The furthest the HUD's quad layers stand (room meters: the crosshairs, the velocity marker, the horizon's dots,
## orbit's pivot; quad_distance()), however far the clip start: the headset's compositor drops a quad somewhere past
## 4 km (shown at 4.4 km, gone at 36: the user's Earth flight of 15 December 2026, "crosshairs disappear after i
## expand lens clip length enough"; tests/xr_hud_far.gd), and past 1 km the two eyes see one within a tenth of a
## pixel of each other, so no nearer to the eye than the rest of the HUD as far as anyone can see
const QUAD_FAR := 1000.0
## The furthest the headset's view reaches (room meters): its far plane no further, whatever the clip end, the fog
## brought in with it (main.gd's scale_view()). Past some 500 km Godot's culling for the two eyes together (its
## light culler's create_frustum_points, and with it every instance) fails and the whole map is gone: the lens clip
## pushed out with Bounded off took the clip end there (the user's, 8 December 2026: "with bounded off, if i expand
## the length, everything in the map disappears"; on the headset 500 km drew, 700 km didn't, whatever the near
## plane). At rest the view ends at 50 km.
const FAR_MOST := 300000.0
## The horizon's dots and orbit's pivot's mark among the layers: with the horizon, over its lines (1) and under every
## other part of the HUD (the velocity marker's 3, the screen's and the crosshairs' 4), so where the rest of the HUD
## meets them they are behind, as the horizon is (the user's, 7 December 2026: "when the rest of the hud overlaps
## them, they should appear behind, like what the rest of horizon does")
const MARKS_ORDER := 2
## The crosshairs' own layer: its picture's pixels across, and how far past the blades' ends it reaches (of their
## length)
var cross_layer: OpenXRCompositionLayerQuad
const CROSS_PX := 512
const CROSS_REACH := 1.15
## Its canvas, and whether the drone flies backward (the way it flies is behind the drone's camera: the marker is
## drawn the opposite way then, with an X on it, as the screen's HUD and the add-on mark it)
var velocity_marker: Control
var velocity_behind := false
var font: FontVariation
## Each word's width in pixels, by the font's size (wrapped())
var word_widths := {}
## The screen layer's this frame: shapes (each [points in the HUD's space, color, width in radians (0: filled),
## closed]) and text (each [words, its anchor's azimuth and elevation, letters' height, alignment, vertical alignment,
## wrap width], in degrees)
var shapes := []
var texts := []
## Google's logo while it's shown (the screen layer's, before the map's credits)
var logo: Texture2D
## The ring's points, the HUD's space (made once)
var ring_points := []
## How many gimbal deadzone bands the screen layer drew this frame (a test's: tests/xr_hud_far.gd)
var deadzone_bands := 0
var panel_view: SubViewport
## The panel as a composition layer (the headset's compositor draws it, at the display's own resolution and pace: the
## app's dropped frames don't blur it), over the scene and the HUD's layers (behind the scene with a hole punched for it,
## the HUD's ring and gimbals lay over its rows, and map pieces nearer than it would have hidden it), and the dot
## where the beam meets it (drawn into the panel)
var panel_layer: OpenXRCompositionLayerQuad
var cursor: Panel
## The panel's place in the origin's space in meters (scaled by the drone's size each frame)
var panel_place := Transform3D()
## The beam: a layer too, over the panel's (a line in the scene was hidden wherever it crossed the panel: pointed at it,
## its end; pointed away, its start), a thin strip from the controller facing the head, one plain color
var beam: OpenXRCompositionLayerQuad
## The panel held by the pointing hand's grip (pointed at it and squeezed: it follows the hand, upright, facing the head, as the
## Quest's own windows do), and where it sat in the hand's space when grabbed
var grabbing := false
var grab_hold := Transform3D()
## Where the beam meets the panel (its pixels; negative: off it), whether the trigger's held there
var pointed := Vector2(-1.0, -1.0)
var pressing := false
## The controller that points at the panel ("left" or "right": the one whose trigger was pulled last), each trigger as
## it was last frame, and whether the pull that took the beam over is still held
var pointing := "right"
var trigger_was := {"left": false, "right": false}
var taking := false
## The controllers' effects as they last were while the panel was shut: what the flight goes on with while it's open
var kept_effects := {}
## The hand that points the throttle ("left" or "right": the one whose grip was squeezed first), "" with neither squeezed
var throttle_hand := ""
## A test's triggers (a side to how far it's pulled, 0 to 1: tests/xr_hands.gd's stand-in controllers have none)
var test_pull := {}
## A test's head: how far off the drone's camera the head is put (meters, the camera's axes), as a wearer who has
## leaned or stepped away from where the headset was recentered (lying on a table it's at the camera exactly:
## tests/xr_air.gd)
var test_head := Vector3.ZERO
## ... and its grips, the same way (tests/xr_throttle.gd)
var test_grip := {}
## A, B, X and Y as they were last frame while the panel was open (work_panel(): a press is their going down), and
## a test's controls in place of the controllers' (by quest_inputs()' names, and "menu": tests/xr_panel_list.gd)
var panel_was := {}
var test_inputs := {}
## How long the start menu has been held in front of the head since the headset first said where that is (s)
var placed_for := 0.0
## Head Moves Drone: whether it's on as of the last frame, where the head was then (the origin's space, room meters),
## the most it moves in a frame, and a test's head in place of the headset's (tests/xr_follow.gd)
var following := false
## This frame's move of the head as the flight's effects (shift_x, shift_y, shift_z: follow_head()); empty with none
var head_shift := {}
var follow_at := Vector3.ZERO
const FOLLOW_MOST := 0.5
var test_follow = null
## A test's stand-in controller counts as in use (tests/xr_panel.gd: it has no tracker and doesn't move)
var test_tracked := false
## A test's touch sensors: side -> touched (a test's stand-in for a finger on the controller)
var test_touch := {}
## Each controller's place when it last moved, and when it was last in use (ms): touched (a finger on its trigger, a
## thumb on its stick or buttons), something of it pressed, or, while the Quest controllers fly, moved HAND_MOVED m or
## turned HAND_TURNED radians from there; its beam shows for IN_USE s after
var hand_last := {}
var hand_used := {}
const HAND_MOVED := 0.01
const HAND_TURNED := 0.035
const IN_USE := 4.0
## Whether a stick was pushed past its deadzone last frame with the panel open (work_panel())
var stick_pushed := false
## The sticks as the HUD shows them (the radio's axes 0 to 3) and their deadzone, this frame
var sticks := [0.0, 0.0, 0.0, 0.0]
var dead := 0.2
## Whether the Quest controllers fly the drone (the panel's Fly With), or a radio or gamepad connected to the headset
## does (fly.gd reads it as on the screen; the Quest controllers then only open, point at and grab the panel)
var quest_flies := true
## Whether the flight has the headset's controls (OpenXR's session focused: not before the headset has first given them),
## and whether the headset's system took them from it: its own menu open over the flight, or the headset off
## (controls_gone(), till controls_back())
var focused := false
var away := false
## Whether it's a PC's headset (args.gd), not the Quest running its own app
var pc := Args.pc()
## Whether where the wearer is and looks is still to be made where the drone is and looks (center()), and how long it
## has waited (s)
var uncentered := false
var uncentered_for := 0.0
const CENTER_AFTER := 0.2
## Whether the game heeds it. A test's run doesn't (nobody's there to shut the panel after: a dialog of the system's
## over a headset held awake would end the test), but the test of it does (tests/xr_menu.gd)
var menu_pauses := true


func start(owner_main) -> void:
	main = owner_main
	# Before fly.gd reads the controls each frame
	process_priority = -10
	binds = Bindings.new(main, "quest_", QUEST_CONTROLS)
	# While the flight's paused too (the panel's Pause, an axis's Assign): the pointer, the menu button and the HUD go
	# on, as the panel does (paused with the rest, nothing could press Pause again: "things freeze")
	process_mode = Node.PROCESS_MODE_ALWAYS
	get_viewport().use_xr = true
	foveate()
	antialias()
	perform()
	var openxr := XRServer.find_interface("OpenXR")
	if openxr != null and not openxr.session_begun.is_connected(perform):
		# (asked again once the session has begun: a level asked for before it has is not kept)
		openxr.session_begun.connect(perform)
	menu_pauses = not main.testing
	if openxr != null and pc:
		start_on_pc(openxr)
	if openxr != null:
		openxr.session_focussed.connect(func() -> void: focused = true)
		for taken in [openxr.session_visible, openxr.session_synchronized, openxr.session_stopping]:
			taken.connect(controls_gone)
	# The headset sets the pace (vsync off: the compositor waits for its own frame)
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	origin = XROrigin3D.new()
	main.add_child(origin)
	head = XRCamera3D.new()
	origin.add_child(head)
	head.make_current()
	left = XRController3D.new()
	left.tracker = &"left_hand"
	origin.add_child(left)
	right = XRController3D.new()
	right.tracker = &"right_hand"
	origin.add_child(right)
	# The drone flown by the controllers, as with a controller connected
	main.camera.drone = true
	# The screen's HUD and text aren't drawn in the headset (their layer hidden): the HUD's layers are
	main.hud.get_parent().visible = false
	font = FontVariation.new()
	font.base_font = ThemeDB.fallback_font
	font.spacing_glyph = int(round(LETTER_SPACING * FONT_PX))
	var screen_view := viewport(Vector2i(roundi(2.0 * SCREEN_SIDE * SCREEN_PPD), roundi((SCREEN_UP + SCREEN_DOWN) * SCREEN_PPD)))
	screen_canvas = Control.new()
	screen_canvas.size = Vector2(screen_view.size)
	screen_canvas.mouse_filter = Control.MOUSE_FILTER_IGNORE
	screen_canvas.draw.connect(draw_screen)
	screen_view.add_child(screen_canvas)
	screen_view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	screen_layer = equirect(screen_view, SCREEN_SIDE, SCREEN_UP, SCREEN_DOWN, 4)
	# (a picture drawn once is lost with the session: again when the headset wakes)
	XRServer.find_interface("OpenXR").session_visible.connect(func() -> void: screen_drawn = [null, null])
	horizon_view = viewport(Vector2i(HORIZON_COLUMNS, roundi(180.0 * HORIZON_PPD)))
	var horizon := TextureRect.new()
	horizon_drawn = main.hud.horizon_parts.duplicate()
	horizon_texture = ImageTexture.create_from_image(horizon_picture(without_dots(horizon_drawn)))
	horizon.texture = horizon_texture
	horizon.stretch_mode = TextureRect.STRETCH_SCALE
	horizon.size = Vector2(horizon_view.size)
	horizon_view.add_child(horizon)
	horizon_layer = equirect(horizon_view, 180.0, 90.0, 90.0, 1)
	redraw_horizon()
	XRServer.find_interface("OpenXR").session_visible.connect(redraw_horizon)
	var velocity_view := viewport(Vector2i(VELOCITY_PX, VELOCITY_PX))
	var marker := Control.new()
	marker.size = Vector2(velocity_view.size)
	marker.draw.connect(draw_velocity.bind(marker))
	velocity_view.add_child(marker)
	velocity_marker = marker
	velocity_layer = OpenXRCompositionLayerQuad.new()
	velocity_layer.layer_viewport = velocity_view
	# (its picture drawn as it's shown and as its X comes and goes, show_layer() and draw_hud(): left drawing every
	# frame, as it was till 18 December 2026, it was drawn 72 times a second to change a few times a flight)
	velocity_view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	XRServer.find_interface("OpenXR").session_visible.connect(func() -> void: draw_once(velocity_view))
	velocity_layer.quad_size = Vector2.ONE * 2.0 * VELOCITY_LAYER_DISTANCE * tan(velocity_reach())
	velocity_layer.alpha_blend = true
	velocity_layer.sort_order = 3
	velocity_layer.visible = false
	origin.add_child(velocity_layer)
	# The horizon's two dots: a layer each, stood where its point is (draw_hud())
	for k in range(2):
		var dot_view := viewport(Vector2i(PIVOT_PX, PIVOT_PX))
		dot_view.msaa_2d = Viewport.MSAA_8X
		dot_view.render_target_update_mode = SubViewport.UPDATE_DISABLED
		var disk := Control.new()
		disk.size = Vector2(dot_view.size)
		disk.draw.connect(draw_dot.bind(disk))
		dot_view.add_child(disk)
		var dot := OpenXRCompositionLayerQuad.new()
		dot.layer_viewport = dot_view
		dot.alpha_blend = true
		dot.sort_order = MARKS_ORDER
		dot.visible = false
		origin.add_child(dot)
		dot_layers.append(dot)
		XRServer.find_interface("OpenXR").session_visible.connect(func() -> void: draw_once(dot_view))
	# Orbit's pivot's mark: a layer of its own, where the pivot is
	var pivot_view := viewport(Vector2i(PIVOT_PX, PIVOT_PX))
	pivot_view.msaa_2d = Viewport.MSAA_8X
	pivot_view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	var bullseye := Control.new()
	bullseye.size = Vector2(pivot_view.size)
	bullseye.draw.connect(func() -> void:
		for ring in HUD.PIVOT_RINGS:
			bullseye.draw_circle(bullseye.size / 2.0, 0.48 * PIVOT_PX * float(ring[0]), ring[1], true, -1.0, true))
	pivot_view.add_child(bullseye)
	pivot_layer = OpenXRCompositionLayerQuad.new()
	pivot_layer.layer_viewport = pivot_view
	pivot_layer.alpha_blend = true
	pivot_layer.sort_order = MARKS_ORDER
	pivot_layer.visible = false
	origin.add_child(pivot_layer)
	XRServer.find_interface("OpenXR").session_visible.connect(func() -> void: draw_once(pivot_view))
	# The way home's mark: a layer of its own, over the horizon and under the crosshairs, as on the screen
	var home_view := viewport(Vector2i(PIVOT_PX, PIVOT_PX))
	home_view.msaa_2d = Viewport.MSAA_8X
	home_view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	var home := Control.new()
	home.size = Vector2(home_view.size)
	home.draw.connect(func() -> void: HUD.draw_home(home, home_near, home.size / 2.0, HOME_FILLS * PIVOT_PX / 2.0))
	home_view.add_child(home)
	home_layer = OpenXRCompositionLayerQuad.new()
	home_layer.layer_viewport = home_view
	home_layer.alpha_blend = true
	home_layer.sort_order = 3
	home_layer.visible = false
	origin.add_child(home_layer)
	XRServer.find_interface("OpenXR").session_visible.connect(func() -> void: draw_once(home_view))
	# The crosshairs: a layer of their own, CROSS_PX across for the few degrees they span, drawn once (in the screen's
	# layer, SCREEN_PPD a degree, their thin blades were a few soft pixels wide: the user, 7 December 2026, "the
	# crosshair resolution is a little low")
	var cross_view := viewport(Vector2i(CROSS_PX, CROSS_PX))
	cross_view.msaa_2d = Viewport.MSAA_8X
	cross_view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	var cross := Control.new()
	cross.size = Vector2(cross_view.size)
	cross.draw.connect(draw_cross.bind(cross))
	cross_view.add_child(cross)
	cross_layer = OpenXRCompositionLayerQuad.new()
	cross_layer.layer_viewport = cross_view
	cross_layer.quad_size = Vector2.ONE * 2.0 * VELOCITY_LAYER_DISTANCE * tan(CROSS_REACH * HUD.CROSSHAIR_LENGTH / HUD.SHAPE_DEPTH)
	cross_layer.alpha_blend = true
	cross_layer.sort_order = 4
	cross_layer.visible = false
	# (straight ahead of the drone's camera, far off as the velocity's marker is: no nearer to one eye than the other)
	cross_layer.transform = Transform3D(Basis.IDENTITY, Vector3(0.0, 0.0, -VELOCITY_LAYER_DISTANCE))
	origin.add_child(cross_layer)
	XRServer.find_interface("OpenXR").session_visible.connect(func() -> void: draw_once(cross_view))
	# The settings panel: moved into a viewport of its own, its panel hidden till the menu button opens it
	panel_view = SubViewport.new()
	panel_view.size = PANEL_SIZE
	panel_view.transparent_bg = true
	panel_view.disable_3d = true
	panel_view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	# Its dropdowns' lists drawn inside it (a window of their own can't show in the headset)
	panel_view.gui_embed_subwindows = true
	add_child(panel_view)
	main.ui.get_parent().remove_child(main.ui)
	panel_view.add_child(main.ui)
	main.ui.place()
	cursor = Panel.new()
	var dot := StyleBoxFlat.new()
	dot.bg_color = BEAM_COLOR
	dot.set_corner_radius_all(CURSOR_PX)
	dot.set_border_width_all(CURSOR_EDGE)
	dot.border_color = Color(0.0, 0.0, 0.0, 0.85)
	cursor.add_theme_stylebox_override("panel", dot)
	cursor.size = Vector2.ONE * CURSOR_PX * 2
	cursor.mouse_filter = Control.MOUSE_FILTER_IGNORE
	cursor.visible = false
	# Over the panel's own canvas layer (ui.gd's, 10): in the viewport's layer 0 it lay under the panel's glass, a
	# sixth of it showing through
	var over := CanvasLayer.new()
	over.layer = 20
	panel_view.add_child(over)
	over.add_child(cursor)
	# The layer under the origin: its transform passes to OpenXR as it is, in the room's own meters (no world scale)
	panel_layer = OpenXRCompositionLayerQuad.new()
	panel_layer.layer_viewport = panel_view
	panel_layer.quad_size = Vector2(PANEL_HEIGHT * PANEL_SIZE.x / PANEL_SIZE.y, PANEL_HEIGHT)
	panel_layer.alpha_blend = true
	panel_layer.sort_order = 5
	panel_layer.visible = false
	origin.add_child(panel_layer)
	var beam_view := viewport(Vector2i(4, 4))
	var plain := ColorRect.new()
	plain.color = BEAM_COLOR
	plain.size = Vector2(beam_view.size)
	beam_view.add_child(plain)
	XRServer.find_interface("OpenXR").session_visible.connect(draw_once.bind(beam_view))
	beam = OpenXRCompositionLayerQuad.new()
	beam.layer_viewport = beam_view
	beam.sort_order = 6
	beam.visible = false
	origin.add_child(beam)
	XRServer.world_scale = 1.0
	# Placed last in the frame's processing, after the flight and the map's tick, before Godot hands the frame's
	# transforms to the renderer (at frame_pre_draw the map's new scale reached the screen a frame late: at a loop, a
	# frame of the world at the wrong scale, a jump cut and a flash in the fog)
	var late := Late.new()
	late.process_priority = 1000
	late.work = place
	add_child(late)
	refresh = XRServer.primary_interface.display_refresh_rate
	print("xr: started (%s, %d Hz)" % [XRServer.primary_interface.get_name(), int(refresh)])


## What a PC's headset has and the Quest's own app hasn't: a program of its own beside the game (SteamVR, Meta's), which
## says when the game is to end (its menu's Quit, or it's closed itself), and which doesn't start the room's space where
## the head is, nor turned as it is (the last seat somebody set)
## (nothing connected here is a lambda: Godot tells of the session's end once more as the game closes, its scripts gone
## by then, and one called so broke the program's memory: "double free or corruption" at every quit)
func start_on_pc(openxr: XRInterface) -> void:
	for ends in [openxr.instance_exiting, openxr.session_loss_pending]:
		ends.connect(headset_ends)
	Engine.max_fps = FPS_ASLEEP
	openxr.session_begun.connect(Engine.set_max_fps.bind(0))
	openxr.session_stopping.connect(Engine.set_max_fps.bind(FPS_ASLEEP))
	openxr.pose_recentered.connect(set.bind("uncentered", true))
	uncentered = true


func headset_ends() -> void:
	print("xr: the headset's program ends the game")
	get_tree().quit()


## Where the wearer is and looks (but for up and down) made where the drone is and looks: as the game starts, as a
## flight begins from the start menu (put on since, turned to the desk or the room) and when they ask their headset's
## program for it
func center(delta: float) -> void:
	if not uncentered or not tracked():
		uncentered_for = 0.0
		return
	# (its first poses are often still settling, and an asked for one comes a little after it's told of)
	uncentered_for += delta
	if uncentered_for < CENTER_AFTER:
		return
	uncentered = false
	XRServer.center_on_hmd(XRServer.RESET_BUT_KEEP_TILT, false)
	# (the head and the hands from there this frame already, and not a move of the head's for Head Moves Drone)
	for pair in [[head, &"head"], [left, left.tracker], [right, right.tracker]]:
		var pose := pose_of(pair[1])
		if pose != null:
			(pair[0] as Node3D).transform = pose.get_adjusted_transform()
	following = false
	print("xr: centered where the wearer is and looks")
	if main.busy():
		grabbing = false
		place_front()


## Where the headset's program says a thing is, the head or a hand (null: it hasn't yet)
func pose_of(what: StringName) -> XRPose:
	var tracker := XRServer.get_tracker(what) as XRPositionalTracker
	return tracker.get_pose(&"default") if tracker != null else null


## Whether the headset says where the head is
func tracked() -> bool:
	var pose := pose_of(&"head")
	return pose != null and pose.has_tracking_data


## The display's refresh rate as last seen (Hz), and when it was last looked at (s): a change is said in the log.
## The headset raises it from 72 to 90 by itself when it runs hot, and holds the app to half of that, 45 frames a
## second, till it has cooled (its system log: "perfmgr: New thermal state: 2", then the mitigation "+fps2" and the
## display's mode changed; "-fps2" and back to 72 a while later). The user's flights of 11 and 12 December: 18 of a
## smooth monkey's 20 minutes at 45, every second at 90 Hz in every flight at 45. Asking for 72 again then does
## nothing; the app asks for REFRESH once, at its first look (Godot asks for none of its own).
var refresh := 0.0
var refresh_looked := 0.0
## Whether the app has asked for REFRESH yet
var refresh_asked := false
## The refresh rate the app asks for (Hz): its frame's budget, 13.9 ms
const REFRESH := 72.0


func watch_refresh(delta: float) -> void:
	refresh_looked += delta
	if refresh_looked < 1.0:
		return
	refresh_looked = 0.0
	var openxr := XRServer.find_interface("OpenXR") as OpenXRInterface
	var now: float = openxr.display_refresh_rate
	if now > 0.0 and absf(now - refresh) > 0.5:
		print("xr: the display's refresh rate is %d Hz now (it was %d)" % [int(now), int(refresh)])
		refresh = now
	# (a PC's headset has the rate its wearer chose, 90 or 144 on most)
	if now > 0.0 and not refresh_asked and not pc:
		openxr.display_refresh_rate = REFRESH
		refresh_asked = true
		print("xr: asked for %d Hz (the display at %d)" % [int(REFRESH), int(now)])


## The headset's system has the controls: its own menu opened over the flight, or the headset was taken off (OpenXR's
## session no longer focused; a run's first frames aren't yet, and lose nothing). Meta's store asks two things of an app
## then (its rules VRC.Quest.Functional.2 and VRC.Quest.Input.4, read 23 December 2026): it pauses, and nothing the
## hands do reaches it, no beam or panel shown, while its picture goes on being drawn where the head looks (place()).
## A radio or a gamepad isn't OpenXR's to take away, so the panel, the menu and gamepad.gd sleep too.
func controls_gone() -> void:
	if not focused:
		return
	focused = false
	print("xr: the headset's own menu took the controls, or it was taken off%s" % (": the flight is paused" if menu_pauses else ""))
	if not menu_pauses:
		return
	away = true
	if pressing:
		button(MOUSE_BUTTON_LEFT, false, pointed)
		pressing = false
	grabbing = false
	hide_layer(beam)
	cursor.visible = false
	hide_layer(panel_layer)
	main.camera.extra = {}
	main.ui.pause()
	for node in [main.ui, main.menu, main.gamepad]:
		node.process_mode = Node.PROCESS_MODE_DISABLED


## The controls are the flight's again: it stays paused, the settings panel open in front of the head with its Pause on,
## and goes on when the pilot shuts the panel (any of the controllers' buttons does) or lets go of Pause, their hands
## back where they fly from. With the Easy controls and in the first lesson it's the menu that's open, on its Go on
## flying, as their menu button has it; a menu that was open comes back as it was. Gone on by itself, it would have dived
## on with whatever the hands held as they left the menu. What's still down (the trigger that shut the menu, B) does
## nothing till it's let go, and nothing the controllers had on before the menu flies on. (In a frame's own turn, not as
## OpenXR tells of it: the head's place is then still the one from before, wherever the headset was put on again.)
func controls_back() -> void:
	away = false
	print("xr: the controls are the flight's again: it goes on when the panel's shut")
	for node in [main.ui, main.menu, main.gamepad]:
		node.process_mode = Node.PROCESS_MODE_ALWAYS
	kept_effects = {}
	main.gamepad.let_go()
	menu_pressed = true
	taking = true
	for side in trigger_was:
		trigger_was[side] = true
	for id in ["a", "b", "x", "y"]:
		panel_was[id] = true
	if main.menu.is_open or (main.easy.on() and not main.ui.is_open):
		# (the menu's own pause from here on; behind the start menu nothing's flown, and it isn't one)
		main.ui.pause_button.button_pressed = false
		if main.menu.is_open:
			get_tree().paused = not main.menu.home
			show_front()
		else:
			main.menu.open()
		return
	set_panel(true)
	main.ui.ready_to_shut()


## A gamepad or a radio touched answers the menu's page of what to fly with (menu.gd's touched()): the menu is in the
## panel's picture, where their events don't go. Not under the headset's own menu (controls_gone())
func _input(event: InputEvent) -> void:
	if not away and main != null and main.menu != null and main.menu.is_open and main.menu.page == "devices" \
			and (event is InputEventJoypadButton or event is InputEventJoypadMotion) and main.menu.touched(event):
		get_viewport().set_input_as_handled()


func _process(delta: float) -> void:
	watch_refresh(delta)
	# (the views drawn last frame by draw_now() left undrawn: their layers keep showing those pictures)
	for view in drawn_now:
		view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	drawn_now.clear()
	leave()
	center(delta)
	if away:
		if not focused:
			return
		controls_back()
	quest_flies = main.ui.app("fly_with") == "quest"
	var inputs := quest_inputs()
	var open: bool = main.busy()
	var throttle := quest_throttle(inputs, open)
	# The stick axes' actions, the brake and orbit's switch (bindings.gd); the pointing hand's stick scrolls the panel
	# while it's open: its axes don't fly then. With a radio or gamepad flying, the Quest controllers fly nothing
	var effects := {}
	if quest_flies:
		effects = binds.effects(inputs, throttle, func(id: String) -> bool: return open and id.begins_with(pointing + "_"))
		# As a thrust outright, as a gamepad's (gamepad.gd): thirds of the full thrust, not of the map's Maximum Thrust
		# (a grip squeezed up to 33 newtons, 67 with a trigger, 100 with both), and evenly (a stick's throttle is
		# squared)
		effects.erase("throttle")
		if throttle != 0.0:
			effects["thrust"] = throttle * Bindings.THRUST_FULL
			if throttle_hand != "":
				# Pointed: the way the hand points (as its beam does), in the drone camera's axes, which are the origin's
				# the hand is tracked in (place()): it turns with the drone
				var way: Vector3 = -(left if throttle_hand == "left" else right).transform.basis.z
				effects["thrust_x"] = way.x
				effects["thrust_y"] = way.y
				effects["thrust_z"] = way.z
	dead = binds.dead
	# While the panel's open the flight goes on as the controllers' controls were when it opened (the hands are the
	# panel's: a grip let go to point with doesn't stop the drone)
	if open and quest_flies:
		effects = kept_effects
	elif quest_flies:
		kept_effects = effects
	# Head Moves Drone: the head's own move since the last frame given to the drone (follow_head()), with whichever
	# controller flies: the Quest controllers' effects here, a gamepad's in its own turn after this (gamepad.gd's
	# fly(), which takes head_shift with it)
	head_shift = {}
	follow_head(head_shift)
	effects = effects.duplicate()
	effects.merge(head_shift)
	main.camera.extra = effects
	# The panel's Quest controllers table, live
	inputs["click"] = binds.clicked
	inputs["orbit"] = binds.orbiting
	inputs["throttle"] = throttle
	main.ui.quest_state = inputs
	# The HUD's gimbals: the sticks as they are (the radio's axes: the right gimbal's x, y, the left's y, x), or the radio's
	# or gamepad's own as the screen's HUD reads them
	if quest_flies:
		sticks = [inputs["right_x"], inputs["right_y"], inputs["left_y"], inputs["left_x"]]
	else:
		sticks = [main.hud.stick(0), main.hud.stick(1), main.hud.stick(2), main.hud.stick(3)]
	# Marking the moment in the log ("XR SHOT mark <n>": a test following the log takes the headset's picture then, so
	# what the user sees can be looked at)
	# (not with the panel open: its buttons are the panel's then; asked all the same, so a button held as it shuts
	# isn't a new press after)
	var marked: bool = binds.just_pressed("mark", inputs)
	if marked and not open:
		marks += 1
		print("XR SHOT mark%d %s | %s" % [marks, main.map.stats() if main.map.has_method("stats") else "", main.map.readouts().replace("\n", ", ") if main.map.has_method("readouts") else ""])
	# The black-speck check where the user is (tests/xr_specks.gd: pictures by parts of the lighting), a debug build's
	var specked: bool = binds.just_pressed("specks", inputs)
	if specked and not open and OS.is_debug_build() and not main.has_node("Specks"):
		var specks := Node.new()
		specks.name = "Specks"
		specks.set_script(load("res://tests/xr_specks.gd"))
		main.add_child(specks)
	# The left menu button opens and closes the panel, in front of the head (the one control not rebound: the way back
	# to the bindings)
	# (on a PC's controllers that have one each, either: the Quest's right one is its system's)
	var menu: bool = test_inputs.get("menu", left.is_button_pressed("menu_button") or (pc and right.is_button_pressed("menu_button")))
	if menu and not menu_pressed:
		main.menu_button()
	menu_pressed = menu
	# (opened before the headset had said where the head is, as the app starts, the menu goes in front of it once it has)
	if main.menu.home and placed_for < 1.0:
		placed_for = placed_for + delta if tracked() else 0.0
		place_front()
	if main.busy():
		# Either controller points: the other one's trigger pulled takes the beam over to it (that pull clicks
		# nothing: the beam has only just got there)
		var pull := false
		for side in ["left", "right"]:
			var pulled: bool = float(inputs[side + "_trigger"]) > CLICK_AT
			pull = pull or (pulled and not trigger_was[side])
			if pulled and not trigger_was[side] and side != pointing and not pressing and not grabbing:
				pointing = side
				taking = true
				pointed = Vector2(-1.0, -1.0)
			trigger_was[side] = pulled
		point(inputs)
		work_panel(inputs, delta)
		if main.menu.is_open and main.menu.touched_in_hand(inputs, pull, pointed):
			# (nor does that pull click anything of the page that comes then)
			taking = true
		# (the switches' buttons as they are, nothing done: one held as the panel shuts isn't a press the frame after)
		binds.rest(inputs)
		return
	hide_layer(beam)
	if not quest_flies:
		return
	# (a button that worked the panel, still down as it shut, is let go before it's the flight's again: B shut the
	# panel and was the next map's press the frame after)
	if not panel_was.is_empty():
		var down := false
		for id in ["a", "b", "x", "y"]:
			down = down or bool(inputs[id])
		if down:
			return
		panel_was.clear()
	# The click's switch and the next map, by their buttons (a pilot's: the Easy controls have neither)
	if main.easy.on():
		binds.rest(inputs)
	else:
		binds.switches(inputs)


## The throttle this frame, a share of the full thrust (under 0: back), and throttle_hand: the hand that points it. As the
## user described EarthQuest's (28 November 2026): the hand whose grip is squeezed points it, the grip how much; both
## squeezed do nothing more, the one squeezed first pointing till it lets go, then the other. With the panel's Quest
## Throttle on Forward and back, nothing points it: only while the forward or back control is squeezed (reverse thrust:
## 3D flight mode's), the firmer of them. Either way the analog controls that aren't the throttle's (the triggers) add to
## a squeezed one, each Trigger Boost times as much as it, all of them squeezed the full thrust (the triggers are the
## panel's while it's open: either's pull points and clicks).
func quest_throttle(inputs: Dictionary, open: bool) -> float:
	var analog := func(id: String) -> float: return 0.0 if id == "" or (open and id.ends_with("_trigger")) or (grabbing and id == pointing + "_grip") else float(inputs[id])
	var brake: String = binds.bound("brake")
	var throttles := []
	var grip := 0.0
	var way := 1.0
	if main.ui.app("quest_throttle") == "pointed":
		throttles = ["left_grip", "right_grip"]
		var grips := {"": 0.0}
		for hand in ["left", "right"]:
			grips[hand] = analog.call(hand + "_grip") if brake != hand + "_grip" else 0.0
		if grips[throttle_hand] <= GRIP_STARTS:
			throttle_hand = "left" if grips["left"] > grips["right"] else "right"
			if grips[throttle_hand] <= GRIP_STARTS:
				throttle_hand = ""
		grip = grips[throttle_hand]
	else:
		throttle_hand = ""
		throttles = [binds.bound("throttle_forward"), binds.bound("throttle_back")]
		var forward: float = analog.call(throttles[0])
		var back: float = analog.call(throttles[1])
		grip = maxf(forward, back)
		way = signf(forward - back)
	if grip <= GRIP_STARTS or way == 0.0:
		return 0.0
	var boost: float = maxf(float(main.ui.app("quest_trigger_boost")) / 100.0, 0.0)
	var more := 0.0
	for id in ANALOG:
		if id != brake and not throttles.has(id):
			more += analog.call(id)
	return way * (grip + boost * more) / (1.0 + 2.0 * boost)


## Head Moves Drone (the panel's, the user's of 7 December 2026: "i want an option for the drone position to move as
## my head moves... id like to be able to lean my head into the selected object, and have auto scale etc. still apply
## as the drone gets closer"): the head's move since the last frame, room meters in the drone camera's axes, given to
## the drone as its own move in world units ("shift_x", "shift_y", "shift_z" among the frame's controls:
## drone.rs's frame() adds it before its steps, so stop at surface and auto scale take it as a flight's), and the
## origin kept as far behind the drone's camera as the head is off it (place()): the head is the drone's camera. The
## map stays where it is in the room as before (at one size nothing looks different); what's new is that the drone,
## its size, its horizon and its readouts are where the head is. Switched on, the drone goes to the head at once (the
## view as it was). A move over FOLLOW_MOST in a frame is the tracking's, not the head's: left out.
func follow_head(effects: Dictionary) -> void:
	var on := bool(main.ui.app("head_moves_drone"))
	var at: Vector3 = test_follow if test_follow != null else head.transform.origin
	var moved := Vector3.ZERO
	if on:
		moved = at - (follow_at if following else Vector3.ZERO)
		if following and moved.length() > FOLLOW_MOST:
			moved = Vector3.ZERO
		follow_at = at
	following = on
	if moved != Vector3.ZERO and main.render_scale > 0.0:
		var world: Vector3 = main.camera.global_transform.basis.orthonormalized() * moved / main.render_scale
		effects["shift_x"] = world.x
		effects["shift_y"] = world.y
		effects["shift_z"] = world.z


## The Quest controllers this frame, by the names the panel's bindings use: the sticks' axes, the grips and triggers
## (0 to 1), the buttons and the sticks' clicks
func quest_inputs() -> Dictionary:
	var lv: Vector2 = left.get_vector2("primary")
	var rv: Vector2 = right.get_vector2("primary")
	var inputs := {
		"left_x": lv.x, "left_y": lv.y, "right_x": rv.x, "right_y": rv.y,
		"left_grip": test_grip.get("left", squeezed(left)), "right_grip": test_grip.get("right", squeezed(right)),
		"left_trigger": test_pull.get("left", left.get_float("trigger")), "right_trigger": test_pull.get("right", right.get_float("trigger")),
		"a": right.is_button_pressed("ax_button"), "b": right.is_button_pressed("by_button"),
		"x": left.is_button_pressed("ax_button"), "y": left.is_button_pressed("by_button"),
		"left_stick": left.is_button_pressed("primary_click"), "right_stick": right.is_button_pressed("primary_click"),
	}
	inputs.merge(test_inputs, true)
	inputs.erase("menu")
	return inputs


## How far a controller's grip is squeezed: as it says itself, or as hard as it feels it (GRIP_HARD)
func squeezed(controller: XRController3D) -> float:
	return maxf(controller.get_float("grip"), minf(controller.get_float("grip_force") / GRIP_HARD, 1.0))


## The panel opened in front of the head (level, facing it), or closed
func set_panel(open: bool) -> void:
	main.ui.set_open(open)
	show_front()


## What's open over the flight, the panel or the menu (main.gd's front(): the menu in the panel's place, menu.gd),
## shown in front of the head, or neither. One opened from the other takes its place where it is
func show_front() -> void:
	var open: bool = main.busy()
	var stays: bool = open and panel_layer.visible and not leaving.has(panel_layer)
	grabbing = false
	cursor.visible = false
	if not open:
		hide_layer(panel_layer)
		return
	leaving.erase(panel_layer)
	panel_layer.visible = true
	panel_view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	if stays:
		return
	place_front()


func place_front() -> void:
	var size: float = maxf(XRServer.world_scale, 1e-300)
	var eye := head.transform.origin / size
	var ahead := -head.transform.basis.z
	ahead.y = 0.0
	ahead = ahead.normalized() if ahead.length() > 1e-6 else Vector3.FORWARD
	# (Its face, a quad's +z, toward the eye)
	panel_place = Transform3D(Basis.looking_at(ahead, Vector3.UP), eye + ahead * PANEL_DISTANCE)
	panel_layer.transform = panel_place


## The pointing controller's beam on the panel (either one: pointing): where it meets it, as the mouse there (moved,
## the trigger its button), its grip dragging it
func point(inputs: Dictionary) -> void:
	# A controller that isn't in a hand points at nothing: one the headset isn't tracking keeps its last place, and one
	# lying still on a table is tracked all the same, and its beam stood there frozen with a radio or a gamepad
	# flying (the user's, 7 December 2026). Moving wasn't enough to tell: one lying out of the headset's cameras'
	# sight drifts as the head turns, and its beam came and went (the user's, 8 December: "im still seeing the quest
	# controller yellow lines when not using them"). In a hand a finger rests on its trigger or a thumb on its stick or
	# buttons (their touch sensors), or something of it is pressed: in use for IN_USE s after. Moving counts too
	# while the Quest controllers fly (they're in hand then). The other one, if it's in use, points instead
	var in_use := {}
	for side in ["left", "right"]:
		var controller: XRController3D = left if side == "left" else right
		var at: Transform3D = controller.transform
		var last: Transform3D = hand_last.get(side, at)
		var moved := at.origin.distance_to(last.origin) > HAND_MOVED or at.basis.z.angle_to(last.basis.z) > HAND_TURNED
		var pressed: bool = (float(inputs[side + "_trigger"]) > 0.1 or float(inputs[side + "_grip"]) > 0.1
			or Vector2(inputs[side + "_x"], inputs[side + "_y"]).length() > 0.2 or bool(inputs[side + "_stick"])
			or bool(inputs["a" if side == "right" else "x"]) or bool(inputs["b" if side == "right" else "y"]))
		var touched: bool = test_touch.get(side, false) or (controller.is_button_pressed("trigger_touch")
			or controller.is_button_pressed("primary_touch") or controller.is_button_pressed("ax_touch")
			or controller.is_button_pressed("by_touch"))
		if moved or pressed or not hand_last.has(side):
			hand_last[side] = at
		if touched or pressed or (moved and quest_flies):
			hand_used[side] = Time.get_ticks_msec()
		in_use[side] = test_tracked or (controller.get_has_tracking_data() and Time.get_ticks_msec() - int(hand_used.get(side, -1000000)) < IN_USE * 1000.0)
	if not in_use[pointing]:
		var other := "left" if pointing == "right" else "right"
		if in_use[other] and not pressing and not grabbing:
			pointing = other
			pointed = Vector2(-1.0, -1.0)
		else:
			if pressing:
				button(MOUSE_BUTTON_LEFT, false, pointed)
				pressing = false
			grabbing = false
			hide_layer(beam)
			cursor.visible = false
			pointed = Vector2(-1.0, -1.0)
			return
	var hand: XRController3D = left if pointing == "left" else right
	# In the origin's space in the room's meters, as the panel's place is (the controller's there scaled by the world's)
	var size: float = maxf(XRServer.world_scale, 1e-300)
	var from := hand.transform.origin / size
	var direction := -hand.transform.basis.z.normalized()
	var normal := panel_place.basis.z.normalized()
	var facing := direction.dot(normal)
	var hit := Vector2(-1.0, -1.0)
	var to := from + direction * 2.0
	if absf(facing) > 1e-12:
		var along := (panel_place.origin - from).dot(normal) / facing
		if along > 0.0:
			var p := from + direction * along
			var local := panel_place.affine_inverse() * p
			var half := panel_layer.quad_size / 2.0
			if absf(local.x) <= half.x and absf(local.y) <= half.y:
				hit = Vector2(local.x / panel_layer.quad_size.x + 0.5, 0.5 - local.y / panel_layer.quad_size.y) * Vector2(PANEL_SIZE)
				to = p
	# Grabbed with the pointing hand's grip while the beam's on it, it follows the hand till let go (the throttle's grip doesn't
	# throttle meanwhile)
	var grip := squeezed(hand)
	if grabbing and grip < GRAB_LET_GO:
		grabbing = false
	elif not grabbing and grip > CLICK_AT and hit.x >= 0.0:
		grabbing = true
		grab_hold = hand.transform.affine_inverse() * panel_place
	if grabbing:
		var held := hand.transform * grab_hold
		var away := held.origin - head.transform.origin
		away.y = 0.0
		if away.length() > 1e-3:
			panel_place = Transform3D(Basis.looking_at(away.normalized(), Vector3.UP), held.origin)
			panel_layer.transform = panel_place
		to = panel_place.origin
		hit = Vector2(-1.0, -1.0)
	# The beam's strip from the controller to where it ends, its face (a quad's +z) toward the head
	var along_beam := to - from
	var toward := head.transform.origin / size - (from + to) / 2.0
	toward -= along_beam.normalized() * toward.dot(along_beam.normalized())
	if show_layer(beam, along_beam.length() > 1e-4 and toward.length() > 1e-6):
		var up := along_beam.normalized()
		var face := toward.normalized()
		beam.transform = Transform3D(Basis(up.cross(face), up, face), (from + to) / 2.0)
		beam.quad_size = Vector2(BEAM_WIDTH, along_beam.length())
	cursor.visible = hit.x >= 0.0
	cursor.position = hit - cursor.size / 2.0
	if hit.x < 0.0:
		if pressing:
			button(MOUSE_BUTTON_LEFT, false, pointed)
			pressing = false
		pointed = hit
		return
	if hit != pointed:
		var move := InputEventMouseMotion.new()
		move.position = hit
		move.global_position = hit
		move.relative = hit - pointed if pointed.x >= 0.0 else Vector2.ZERO
		if pressing:
			move.button_mask = MOUSE_BUTTON_MASK_LEFT
		panel_view.push_input(move)
		pointed = hit
	var trigger: bool = float(test_pull.get(pointing, hand.get_float("trigger"))) > CLICK_AT
	# (the pull that took the beam over is let go before this hand's trigger clicks)
	if taking:
		taking = trigger
		trigger = false
	if trigger != pressing:
		button(MOUSE_BUTTON_LEFT, trigger, hit)
		pressing = trigger


## The panel worked by the controllers' sticks and buttons, as a radio's or a gamepad's (ui.gd's nav(); the user's, 7
## December 2026: "make the quest controller sticks work the panel too"): the stick pushed furthest moves through it
## (left to the panels' list, right back into the open panel, up and down), A or X presses what it's on, B or Y
## steps back (a choice's list, the number pad) or shuts the panel. The stick had scrolled the page under the beam:
## moving through it scrolls it too.
func work_panel(inputs: Dictionary, delta: float) -> void:
	var front: CanvasLayer = main.front()
	var left_push := Vector2(inputs["left_x"], inputs["left_y"])
	var right_push := Vector2(inputs["right_x"], inputs["right_y"])
	var push := left_push if left_push.length() >= right_push.length() else right_push
	var dead := maxf(0.25, float(main.ui.app("quest_deadzone")) / 100.0)
	# (with a radio or a gamepad flying, its own sticks work the panel too, gamepad.gd's: these only while one is
	# pushed, and once more as it's let go. At rest every frame, they told the panel "let go" between the radio's
	# steps, and a radio's stick held went a step a frame)
	var pushed := maxf(absf(push.x), absf(push.y)) > dead
	if quest_flies or pushed or stick_pushed:
		front.nav_sticks(push.x, push.y, delta, dead)
	stick_pushed = pushed
	for pair in [["a", "press"], ["x", "press"], ["b", "back"], ["y", "back"]]:
		var held: bool = inputs[pair[0]]
		if held and not panel_was.get(pair[0], false):
			if pair[1] == "press":
				front.nav("press")
			elif not front.nav_back():
				set_panel(false)
		panel_was[pair[0]] = held


func button(index: MouseButton, down: bool, at: Vector2) -> void:
	var event := InputEventMouseButton.new()
	event.button_index = index
	event.pressed = down
	event.position = at
	event.global_position = at
	if down and index == MOUSE_BUTTON_LEFT:
		event.button_mask = MOUSE_BUTTON_MASK_LEFT
	panel_view.push_input(event)


## The head placed where the drone's camera is, last in the frame's processing (Late: after
## the frame's flight and the map's tick, so all of it is this frame's): the origin turned as the drone is; the map drawn
## at 1 / the drone's scale about the camera (main.gd's render_scale), so a drone meter is a drawn unit, the room's
## meter: OpenXR's world scale stays 1 (Godot clamps it to 0.01..1000, and past those the eyes and the head's moves were
## the clamped size's, the HUD and the world the drone's: the HUD swelled and shrank on the zoom map); the clip planes
## and the fog's distance at the same scale; the HUD's layers for the frame (the panel's stays where it opened)
func place() -> void:
	# (with Head Moves Drone the drone is where the head is: the origin as far behind it as the head is off it)
	origin.global_transform = main.camera.global_transform.translated_local(test_head - (follow_at if following else Vector3.ZERO))
	main.scale_view(FAR_MOST)
	head.far = minf(main.map.clip_end() * main.render_scale, FAR_MOST)
	head.near = minf(main.map.clip_start() * main.render_scale, 0.5 * head.far)
	draw_hud()
	if main.lesson != null:
		main.lesson.place_layers()


## The eyes the headset's picture is drawn from this frame, added to `transforms` (the world's) and `lenses` (their
## projections), for main's frames_look(); returns how far an eye may be from there when the picture is drawn (the
## world's units: Godot asks the headset for the head's pose again as it draws). None added if they aren't where the
## head is (a headset or a runtime that says them some other way: everything is drawn then).
func eyes(transforms: Array[Transform3D], lenses: Array[Projection]) -> float:
	var interface := XRServer.primary_interface
	if interface == null or head == null:
		return 0.0
	var size: float = maxf(XRServer.world_scale, 1e-300)
	var pixels := interface.get_render_target_size()
	var aspect := pixels.x / maxf(pixels.y, 1.0)
	var at := head.global_transform
	for view in interface.get_view_count():
		var eye := interface.get_transform_for_view(view, origin.global_transform)
		var facing := eye.basis.z.normalized().dot(at.basis.z.normalized())
		if eye.origin.distance_to(at.origin) > 0.2 * size or facing < 0.9:
			transforms.clear()
			lenses.clear()
			return 0.0
		transforms.append(eye)
		lenses.append(interface.get_projection_for_view(view, aspect, head.near, head.far))
	return 0.05 * size


## The view from the drone's camera drawn offscreen, size pixels (the panel's map thumbnails: the headset's own frames go
## to its display, not to a texture to read): the same world, its clip planes the head's, no HUD (its layers are the
## compositor's)
func picture(size: Vector2i) -> Image:
	var view := SubViewport.new()
	view.size = size
	view.world_3d = get_viewport().world_3d
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	var camera := Camera3D.new()
	camera.near = head.near
	camera.far = head.far
	camera.keep_aspect = main.camera.keep_aspect
	camera.fov = main.camera.fov
	view.add_child(camera)
	add_child(view)
	camera.global_transform = main.camera.global_transform
	camera.make_current()
	for i in range(3):
		await RenderingServer.frame_post_draw
	# (drawn: the frames are the head's alone again while it's read, main.gd's taking)
	view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	main.taking = false
	var image: Image = await main.picture_of(view)
	view.queue_free()
	return image


## The headset asked for its sustained high performance level, the CPU's and the GPU's (OpenXR's performance
## settings). An app that doesn't ask is run at a lower one: the GPU at 456 MHz of its 640 (the Quest 3's, from VrApi's
## lines of a flight) and the CPU at 1,651 to 2,208 MHz of 2,361, whatever frames it misses: a picture that took the
## GPU 12 ms at the top took 17, and a build that much longer. Warmer and harder on the battery, as any game is.
func perform() -> void:
	var openxr := XRServer.find_interface("OpenXR")
	if openxr != null and openxr.has_method("set_gpu_level"):
		openxr.set_cpu_level(OpenXRInterface.PERF_SETTINGS_LEVEL_SUSTAINED_HIGH)
		openxr.set_gpu_level(OpenXRInterface.PERF_SETTINGS_LEVEL_SUSTAINED_HIGH)


## The headset's foveation as the panel has it (Foveation: off, low, medium, high): the edges of each eye's view
## shaded coarser, by the view's variable rate shading (the level alone does nothing in this renderer). The map's
## picture only: the HUD and the panel are the compositor's layers. 0.7 ms of the plane of triangles' 13.1 ms frame at
## medium or high (tests/xr_bind.gd --fov, 2026-12-05).
func foveate() -> void:
	var level := maxi(["off", "low", "medium", "high"].find(String(main.ui.app("quest_foveation"))), 0)
	get_viewport().vrs_mode = Viewport.VRS_XR if level > 0 else Viewport.VRS_DISABLED
	XRServer.find_interface("OpenXR").foveation_level = level


## The headset's antialiasing as the panel has it (Antialiasing: off, 2x, 4x): the map's picture multisampled, its
## far thin lines' stairs and shimmer smoothed (each eye 2064 x 2208, some 25 pixels a degree; A1 step 5). The HUD
## and the panel are the compositor's layers, drawn sharp already.
func antialias() -> void:
	var level := maxi(["off", "2x", "4x"].find(String(main.ui.app("quest_antialiasing"))), 0)
	get_viewport().msaa_3d = [Viewport.MSAA_DISABLED, Viewport.MSAA_2X, Viewport.MSAA_4X][level]


# ----- the HUD -----

## A transparent 2D viewport size pixels, drawn every frame, for a layer
func viewport(size: Vector2i) -> SubViewport:
	var v := SubViewport.new()
	v.size = size
	v.transparent_bg = true
	v.disable_3d = true
	v.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	add_child(v)
	return v


## A layer's unchanging picture drawn into it once (the layer keeps showing it: Godot gives a viewport drawn once a
## static image). Only while the session runs: again each time it's shown (session_visible: the headset woken)
func draw_once(view: SubViewport) -> void:
	view.render_target_update_mode = SubViewport.UPDATE_ONCE


## Views draw_now() drew this frame, left undrawn from the next
var drawn_now: Array[SubViewport] = []


## A layer's changing picture drawn again, this frame: as a viewport drawn every frame is (Godot keeps that one's
## swapchain and draws into its next image), then left undrawn (_process(): the layer keeps showing the picture).
## Drawn once (draw_once()), a picture is a static image, and each a new swapchain: the screen's, redrawn ten times
## a second in a dive and every frame a gimbal's dot moves, was a 15 MB swapchain made and freed each time (the
## headset's log, 12 December 2026)
func draw_now(view: SubViewport) -> void:
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	if not drawn_now.has(view):
		drawn_now.append(view)


## A layer with an unchanging picture shown or hidden, which it returns: its picture drawn into it as it's shown (a
## hidden layer takes none: the beam's, drawn while it was hidden, never showed)
func show_layer(layer: OpenXRCompositionLayer, shown: bool) -> bool:
	if not shown:
		hide_layer(layer)
	elif not layer.visible or leaving.has(layer):
		leaving.erase(layer)
		draw_once(layer.layer_viewport)
		layer.visible = true
	return shown


## The layers on their way out, and for how many frames more they're still shown (hide_layer()); and those of them that
## are then done with, freed with their pictures
var leaving := {}
var dropped: Array[OpenXRCompositionLayer] = []
## How long that is (frames; 0: hidden at once, tests/xr_shut.gd's)
var rest := 3


## A layer hidden, `rest` frames late, its picture left as it is from now. Hidden, Godot 4.7 gives its images back to
## the headset as the next frame starts, while the GPU may still be drawing the last one into them (it's a frame
## behind; OpenXR asks that all such work be done first, xrDestroySwapchain). Not known to have done harm: a headset
## shut the panel 300 times at once and lost nothing (24 December 2026)
func hide_layer(layer: OpenXRCompositionLayer) -> void:
	if not layer.visible or leaving.has(layer):
		return
	if layer.layer_viewport != null:
		layer.layer_viewport.render_target_update_mode = SubViewport.UPDATE_DISABLED
	# (one with no picture, a test's stand-in, has nothing to wait for)
	if layer.layer_viewport != null and rest > 0:
		leaving[layer] = rest
	else:
		layer.visible = false


## A layer hidden for good, and freed with its picture once it is
func drop_layer(layer: OpenXRCompositionLayer) -> void:
	hide_layer(layer)
	dropped.append(layer)


## The layers on their way out, a frame on
func leave() -> void:
	for layer in leaving.keys():
		leaving[layer] -= 1
		if leaving[layer] <= 0:
			leaving.erase(layer)
			layer.visible = false
	for layer in dropped.duplicate():
		if not layer.visible:
			dropped.erase(layer)
			# (the layer first: gone after its picture, it asked for it once more)
			var view: SubViewport = layer.layer_viewport
			layer.queue_free()
			view.queue_free()


## The horizon's picture drawn into its layer again (a part of it turned off or on)
func redraw_horizon() -> void:
	draw_once(horizon_view)


## An equirect layer at infinity under the origin showing v: side degrees either side of its -z, up above, down below,
## order among the layers (higher: over)
func equirect(v: SubViewport, side: float, up: float, down: float, order: int) -> OpenXRCompositionLayerEquirect:
	var layer := OpenXRCompositionLayerEquirect.new()
	layer.layer_viewport = v
	layer.radius = INF
	layer.central_horizontal_angle = deg_to_rad(2.0 * side)
	layer.upper_vertical_angle = deg_to_rad(minf(up, 90.0 - POLE_SHORT))
	layer.lower_vertical_angle = deg_to_rad(minf(down, 90.0 - POLE_SHORT))
	layer.alpha_blend = true
	layer.sort_order = order
	layer.fallback_segments = SPHERE_SEGMENTS
	origin.add_child(layer)
	return layer


## The horizon's picture: rows of latitude (+90 at the top, -90 at the bottom, HORIZON_PPD a degree) by columns of
## azimuth (HORIZON_COLUMNS round): the horizon's line (latitude 0), its rings (45 either side) and its dots (within
## DOT_ANGLE of the poles), each pixel the share of it they cover, striped black and white (hud.gd's: each ring's
## STRIPE_SEGMENTS alternate, the horizon's line starting the other way from the rings, each dot's DOT_SECTORS). Drawn once
## (the layer's turned instead), with the parts shown (parts: line, dots, rings)
func horizon_picture(parts: Dictionary) -> Image:
	var rows := roundi(180.0 * HORIZON_PPD)
	var image := Image.create(HORIZON_COLUMNS, rows, false, Image.FORMAT_RGBA8)
	# Each: its latitude, half width (degrees), how many pieces round, and whether its first piece is dark
	var bands := []
	if parts.get("line", true):
		bands.append([0.0, rad_to_deg(HORIZON_HALF), HUD.STRIPE_SEGMENTS, true])
	if parts.get("rings", true):
		bands.append_array([[45.0, rad_to_deg(LATITUDE_HALF), HUD.STRIPE_SEGMENTS, false], [-45.0, rad_to_deg(LATITUDE_HALF), HUD.STRIPE_SEGMENTS, false]])
	if parts.get("dots", true):
		bands.append_array([[90.0, rad_to_deg(HUD.DOT_ANGLE), HUD.DOT_SECTORS, false], [-90.0, rad_to_deg(HUD.DOT_ANGLE), HUD.DOT_SECTORS, false]])
	for row in range(rows):
		var top := 90.0 - row / HORIZON_PPD
		var bottom := top - 1.0 / HORIZON_PPD
		for band in bands:
			var covered := minf(1.0, maxf(0.0, minf(top, band[0] + band[1]) - maxf(bottom, band[0] - band[1])) * HORIZON_PPD)
			if covered <= 0.0:
				continue
			for column in range(HORIZON_COLUMNS):
				var piece := int(float(column) * band[2] / HORIZON_COLUMNS)
				var dark: bool = (piece % 2 == 0) == band[3]
				image.set_pixel(column, row, Color(HUD.STRIPE_DARK if dark else HUD.STRIPE_LIGHT, covered))
	return image


## How far from its middle the velocity marker reaches (radians: its ring, ticks and their width, a little room)
func velocity_reach() -> float:
	return VELOCITY_ANGLE + TICK_ANGLE + 2.0 * VELOCITY_HALF


## The velocity marker's picture (its layer's canvas): a ring and ticks right, left and up, at their angles on the
## quad (tangents, as a flat quad at a distance shows them), and flying backward an X across the ring
func draw_velocity(canvas: Control) -> void:
	var middle := canvas.size / 2.0
	var per := middle.x / tan(velocity_reach())
	var width := 2.0 * tan(VELOCITY_HALF) * per
	canvas.draw_arc(middle, tan(VELOCITY_ANGLE) * per, 0.0, TAU, 96, HUD.COLOR, width, true)
	for side in [Vector2.RIGHT, Vector2.LEFT, Vector2.UP]:
		canvas.draw_line(middle + side * tan(VELOCITY_ANGLE) * per, middle + side * tan(VELOCITY_ANGLE + TICK_ANGLE) * per,
			HUD.COLOR, width, true)
	if velocity_behind:
		var corner := tan(VELOCITY_ANGLE) * per / sqrt(2.0)
		canvas.draw_line(middle + Vector2(-corner, -corner), middle + Vector2(corner, corner), HUD.COLOR, width, true)
		canvas.draw_line(middle + Vector2(-corner, corner), middle + Vector2(corner, -corner), HUD.COLOR, width, true)


## The HUD for the frame: the horizon's layer turned so its poles are the map's up and down, the velocity marker's out
## the way the drone flies (its ticks right, left and up of the drone's camera), and the screen layer's shapes and text
## gathered for its canvas (draw_screen()): the crosshairs, the gimbals (squares, deadzones, marks, the sticks' dots),
## the ring, the gimbals' values, the readouts (the frame rate first), the screen's text. The origin's space is the
## drone's camera's (the HUD's own frame), so the screen layer stays as it is
func draw_hud() -> void:
	var settings: Dictionary = main.map.hud() if main.map.has_method("hud") and not main.camera.plain else {}
	shapes.clear()
	deadzone_bands = 0
	texts.clear()
	var to_local: Basis = origin.global_transform.basis.orthonormalized().inverse()
	# Toward the pivot from the eyes (off the drone's camera by however the head leans), in world units (the map is drawn
	# at render_scale about the camera)
	var eyes: Vector3 = (head.global_transform.origin - main.camera.global_transform.origin) / main.render_scale
	# (the Earth's air and sky are worked out from the eyes too: high up, a head's step is a continent's)
	if main.map.has_method("set_eyes"):
		main.map.set_eyes(eyes)
	var down: Vector3 = Vector3.ZERO
	if not settings.is_empty():
		down = main.map.horizon_down_from(eyes) if main.map.has_method("horizon_down_from") else main.map.horizon_down()
	var level := show_layer(horizon_layer, down != Vector3.ZERO)
	if main.hud.horizon_parts != horizon_drawn:
		horizon_drawn = main.hud.horizon_parts.duplicate()
		horizon_texture.update(horizon_picture(without_dots(horizon_drawn)))
		redraw_horizon()
	if level:
		# Its poles the map's up and down, its azimuth fixed in the world (hud.gd's horizon_side()), so the stripes move as
		# the drone turns
		var up := -down.normalized()
		var side := HUD.horizon_side(up)
		var world := Basis(side, up, side.cross(up))
		horizon_layer.transform = Transform3D(to_local * world, Vector3.ZERO)
		stand(horizon_layer)
	stand(screen_layer)
	if bool(settings.get("translucent", false)) != translucent:
		set_translucent(not translucent)
	# The horizon's dots, each where its point is: down's the point the horizon is level with (the selected object's
	# center, or with Horizon's Mesh its surface below: down's length is how far, world units; with nothing selected
	# a way alone, as far as can be), up's the other way as far as can be
	var dotted: bool = level and main.hud.horizon_parts.get("dots", true)
	for k in range(2):
		var to: Vector3 = to_local * (down if k == 0 else -down)
		# (down with nothing selected is a way alone, as long as can be: drone.rs's FAR)
		# (the down dot on a selected object is a mark of a place: gone with its place nearer than the view starts)
		var seen: bool = dotted and (k == 1 or down.length() >= HUD.PLACELESS or place_seen(to))
		show_layer(dot_layers[k], seen)
		if seen:
			mark(dot_layers[k], to, HUD.DOT_ANGLE, to_local * HUD.horizon_side(-down.normalized()))
	# Orbit's pivot, while orbit is on with something selected: where it is from the eyes (the map's "pivot" is from
	# the drone's camera, world units)
	var pivot: Vector3 = settings.get("pivot", Vector3.ZERO)
	if show_layer(pivot_layer, settings.get("orbit_pivot", true) and pivot != Vector3.ZERO and (pivot - eyes).length() > 0.0 and place_seen(pivot - eyes)):
		mark(pivot_layer, to_local * (pivot - eyes), HUD.PIVOT_ANGLE / 0.96, Vector3.ZERO)
	var velocity: Vector3 = main.map.velocity() if not settings.is_empty() else Vector3.ZERO
	if show_layer(velocity_layer, settings.get("velocity", false) and velocity.length() > HUD.MIN_SPEED):
		var ahead := (to_local * velocity).normalized()
		# Flying backward (the way it flies is behind the drone's camera, which looks along -z here), the marker
		# stands the opposite way, where the camera looks, with an X on it: out the true way it was behind the
		# wearer and never seen (the user, 6 December 2026: "the backwards velocity marker in the hud is gone")
		var behind := ahead.z > 0.0
		if behind != velocity_behind:
			velocity_behind = behind
			velocity_marker.queue_redraw()
			draw_once(velocity_layer.layer_viewport)
		if behind:
			ahead = -ahead
		var up := Vector3.UP - ahead * ahead.y
		up = up.normalized() if up.length() > 1e-6 else Vector3.BACK
		# (Its face, the quad's +z, toward the eyes)
		var face := -ahead
		velocity_layer.quad_size = Vector2.ONE * 2.0 * quad_distance() * tan(velocity_reach())
		velocity_layer.transform = Transform3D(Basis(up.cross(face), up, face), head.transform.origin + ahead * quad_distance())
	# The way home, on a map with one: on its circle about the middle of the drone's view, or on the place
	var home: Vector3 = main.map.way_home() if not settings.is_empty() and main.map.has_method("way_home") else Vector3.ZERO
	if show_layer(home_layer, home != Vector3.ZERO and place_seen(home - eyes)):
		var way := to_local * (home - eyes)
		var at: Array = HUD.homeward(Vector3(way.x, way.y, -way.z))
		if at[0] != home_near:
			home_near = at[0]
			home_layer.layer_viewport.get_child(0).queue_redraw()
			draw_once(home_layer.layer_viewport)
		var turn: float = at[2]
		mark(home_layer, Vector3(at[1].x, at[1].y, -1.0), atan(HUD.HOME_SIZE / HOME_FILLS), Vector3(cos(turn), -sin(turn), 0.0))
	# A map of Google's tiles says whose they are always (their terms; and its tiles' trouble, a missing key, is told
	# there too): with no flight and so no HUD as well
	var credit: String = main.map.attribution() if main.map.has_method("attribution") else ""
	if not main.googles():
		logo = null
	elif logo == null:
		logo = main.google_logo(LOGO_DEG * SCREEN_PPD / main.LOGO_HIGH)
	if credit != "":
		var after := Vector2(0.0 if logo == null else logo_size().x + LOGO_GAP, 0.0)
		texts.append([credit, ATTRIBUTION_AT + after, ATTRIBUTION_DEG, HORIZONTAL_ALIGNMENT_LEFT, VERTICAL_ALIGNMENT_BOTTOM, ATTRIBUTION_WIDTH])
	if settings.is_empty():
		hide_layer(cross_layer)
		redraw_screen()
		return
	var z: float = HUD.SHAPE_DEPTH
	# (the crosshairs are a layer of their own: sharp)
	if show_layer(cross_layer, settings.get("crosshairs", false)):
		# (straight ahead of the drone's camera, from the head)
		cross_layer.quad_size = Vector2.ONE * 2.0 * quad_distance() * tan(CROSS_REACH * HUD.CROSSHAIR_LENGTH / HUD.SHAPE_DEPTH)
		cross_layer.transform = Transform3D(Basis.IDENTITY, head.transform.origin + Vector3(0.0, 0.0, -quad_distance()))
	var travel: float = HUD.GIMBAL_HALF - HUD.GIMBAL_DOT_HALF
	var line: float = 2.0 * HUD.GIMBAL_LINE / z
	var gimbals := [[-1.0, 3, 2], [1.0, 0, 1]] if settings.get("gimbals", false) and not main.camera.easy else []
	for g in gimbals:
		var middle := Vector2(g[0] * -HUD.GIMBAL_CENTER.x, HUD.GIMBAL_CENTER.y)
		shapes.append([rectangle(middle, HUD.GIMBAL_HALF, HUD.GIMBAL_HALF, z), HUD.COLOR, 0.0, true])
		if settings.get("deadzones", false):
			var bands: Array = settings.get("bands", [])
			for pair in [[g[1], true], [g[2], false]]:
				# (each axis's band: the Quest sticks' own deadzone while they fly, else the radio's or gamepad's,
				# the control's on that axis, as the screen's HUD has it: hud.gd's. Shown only with the Quest's
				# till 15 December 2026: "gimbal deadzones dont show", the user flying the radio)
				var band: Vector2 = Vector2(-dead, dead) if quest_flies else (bands[pair[0]] if pair[0] < bands.size() else Vector2(NAN, NAN))
				if is_nan(band.x) or band.x == band.y:
					continue
				var low := signf(band.x) * HUD.GIMBAL_HALF if absf(band.x) >= 1.0 else travel * band.x
				var high := signf(band.y) * HUD.GIMBAL_HALF if absf(band.y) >= 1.0 else travel * band.y
				var across := Vector2((low + high) / 2.0, 0.0) if pair[1] else Vector2(0.0, (low + high) / 2.0)
				var halves := Vector2((high - low) / 2.0, HUD.GIMBAL_HALF) if pair[1] else Vector2(HUD.GIMBAL_HALF, (high - low) / 2.0)
				shapes.append([rectangle(middle + across, halves.x, halves.y, z), HUD.BANDS, 0.0, true])
				deadzone_bands += 1
		shapes.append([[Vector3(middle.x, middle.y - HUD.GIMBAL_HALF, z), Vector3(middle.x, middle.y + HUD.GIMBAL_HALF, z)], HUD.MARKS, line, false])
		shapes.append([[Vector3(middle.x - HUD.GIMBAL_HALF, middle.y, z), Vector3(middle.x + HUD.GIMBAL_HALF, middle.y, z)], HUD.MARKS, line, false])
		var dot := middle + Vector2(travel * sticks[g[1]], travel * sticks[g[2]])
		shapes.append([rectangle(dot, HUD.GIMBAL_DOT_HALF, HUD.GIMBAL_DOT_HALF, z), HUD.MARKS, line, true])
	if settings.get("ring", false):
		if ring_points.is_empty():
			for i in range(HUD.RING_SEGMENTS):
				var angle := TAU * i / HUD.RING_SEGMENTS
				ring_points.append(Vector3(HUD.RING_RADIUS * cos(angle), HUD.RING_RADIUS * sin(angle), z))
		shapes.append([ring_points, HUD.COLOR, 2.0 * HUD.RING_TUBE / z, true])
	for g in gimbals:
		if not settings.get("gimbal_values", false):
			break
		var middle := Vector2(g[0] * -HUD.GIMBAL_CENTER.x, HUD.GIMBAL_CENTER.y)
		texts.append([str(int(round(100.0 * sticks[g[2]]))),
			angles(Vector3(middle.x, middle.y + HUD.GIMBAL_HALF + VALUE_GAP, z)), VALUE_DEG,
			HORIZONTAL_ALIGNMENT_CENTER, VERTICAL_ALIGNMENT_BOTTOM, 0.0])
		texts.append([str(int(round(100.0 * sticks[g[1]]))),
			angles(Vector3(middle.x + g[0] * (HUD.GIMBAL_HALF + VALUE_GAP), middle.y, z)), VALUE_DEG,
			HORIZONTAL_ALIGNMENT_LEFT if g[0] > 0.0 else HORIZONTAL_ALIGNMENT_RIGHT, VERTICAL_ALIGNMENT_CENTER, 0.0])
	if main.hud.readouts_shown:
		var lines := ["FPS: %d" % Engine.get_frames_per_second()] if main.hud.show_fps else []
		var readouts: String = main.map.readouts() if main.map.has_method("readouts") else ""
		if readouts != "":
			lines.append_array(readouts.split("\n"))
		for row in range(lines.size()):
			texts.append([lines[row], READOUTS_AT - Vector2(0.0, row * READOUTS_PITCH * READOUTS_DEG), READOUTS_DEG,
				HORIZONTAL_ALIGNMENT_RIGHT, VERTICAL_ALIGNMENT_BOTTOM, 0.0])
	if main.text_shown:
		texts.append([main.readout.text, TEXT_AT, TEXT_DEG, HORIZONTAL_ALIGNMENT_LEFT, VERTICAL_ALIGNMENT_TOP, TEXT_WIDTH])
	redraw_screen()


## The screen layer's picture drawn again if what's on it has changed: its shapes at once (a gimbal's dot follows its
## stick), its text alone TEXT_EVERY s after the last drawing at the soonest (the readouts' numbers change every frame
## of a flight, faster than they're read). The picture is as big as the view, and drawing it every frame was 0.45 ms
## of a 13 ms frame (tests/xr_bind.gd --hud, 2026-12-05): with the sticks at rest, or the gimbals off, it's now drawn
## a few times a second. In parts with layers of their own (the ring's never drawn again, the gimbals' a fifth of the
## pixels) it cost more, not less: the compositor takes some 0.5 ms a layer, whatever its size.
func redraw_screen() -> void:
	var now := [hash(shapes), hash(texts)]
	var clock := Time.get_ticks_msec() / 1000.0
	if now == screen_drawn or (now[0] == screen_drawn[0] and clock - screen_drawn_at < TEXT_EVERY):
		return
	screen_drawn = now
	screen_drawn_at = clock
	screen_canvas.queue_redraw()
	draw_now(screen_canvas.get_viewport() as SubViewport)


## How far from the head every part of the HUD stands (room meters): as far as the view starts (the clip start), so
## what comes nearer than the HUD is about to be cut away (the user's, 7 December 2026: "this will make dealing with
## objects at close distance easier, i can tell when they will disappear from view"; a switch for it at first, then
## "get rid of the hud at clip start setting, i want it always on")
func hud_distance() -> float:
	return head.near if head.near > 0.0 else HUD_FAR


## How far a quad layer of the HUD stands: as the rest of it, but no further than QUAD_FAR
func quad_distance() -> float:
	return minf(hud_distance(), QUAD_FAR)


## An equirect layer at the HUD's distance about the head. Where the headset's program doesn't draw such layers itself,
## Godot stands a sphere of the picture in the world instead, over everything in it: far enough out then that the
## view's start, a flat plane, leaves it whole out to the edges of what's seen
func stand(layer: OpenXRCompositionLayerEquirect) -> void:
	layer.radius = hud_distance() * (1.0 if layer.is_natively_supported() else SPHERE_OUT)
	layer.transform.origin = head.transform.origin
	if not layer.is_natively_supported():
		# (the map's levels, and its surface last, are drawn one after another by their materials' ranks: this at the
		# surface's, the highest there is, and nearer than anything)
		for sphere in layer.get_children(true):
			var look: Material = (sphere as MeshInstance3D).get_surface_override_material(0) if sphere is MeshInstance3D else null
			if look != null:
				look.render_priority = Material.RENDER_PRIORITY_MAX
				sphere.sorting_offset = 1.0e6 * layer.sort_order


## A mark's layer stood the way its point is, as far off as the rest of the HUD (quad_distance()): to, from the head
## (the origin's axes, world units: the map is drawn at render_scale), angle (radians) across as the head sees it,
## facing the head, its picture's right along side (the origin's axes; zero: level).
func mark(layer: OpenXRCompositionLayerQuad, to: Vector3, angle: float, side: Vector3) -> void:
	var way := to.normalized()
	var far := quad_distance()
	var over := Vector3.UP - way * way.y
	over = over.normalized() if over.length() > 1e-6 else Vector3.BACK
	var right := over.cross(-way)
	if side != Vector3.ZERO and (side - way * side.dot(way)).length() > 1e-6:
		right = (side - way * side.dot(way)).normalized()
		over = (-way).cross(right)
	layer.quad_size = Vector2.ONE * 2.0 * far * tan(angle)
	layer.transform = Transform3D(Basis(right, over, -way), head.transform.origin + way * far)


## Whether a mark of a place in the map (the down dot on a selected object, orbit's pivot: to, from the head, world
## units) is seen: not with its place nearer than the view starts, as nothing nearer than that is. Asked before its
## layer is shown: shown first and hidden by mark(), as it was till 18 December 2026, a mark that near had its picture
## drawn again (a new swapchain) and was hidden again every frame.
func place_seen(to: Vector3) -> bool:
	return to.length() * main.render_scale >= head.near


## The HUD's Translucent switch (the scene's): every layer's picture at hud.gd's OPACITY, or whole again, drawn anew
func set_translucent(on: bool) -> void:
	translucent = on
	var layers: Array = [screen_layer, horizon_layer, velocity_layer, cross_layer, pivot_layer, home_layer]
	layers.append_array(dot_layers)
	for layer in layers:
		var view: SubViewport = layer.layer_viewport
		for child in view.get_children():
			if child is CanvasItem:
				child.modulate.a = HUD.OPACITY if on else 1.0
		if view.render_target_update_mode != SubViewport.UPDATE_ALWAYS:
			draw_once(view)
	screen_drawn = [null, null]


## The horizon's parts without its dots (they're layers of their own: its picture is infinitely far)
func without_dots(parts: Dictionary) -> Dictionary:
	var out := parts.duplicate()
	out["dots"] = false
	return out


## A horizon's dot drawn into its layer's picture: hud.gd's quarters, light and dark in turn
func draw_dot(canvas: Control) -> void:
	var middle := canvas.size / 2.0
	for sector in range(HUD.DOT_SECTORS):
		var from := TAU * (float(sector) / HUD.DOT_SECTORS - 0.75)
		var wedge := PackedVector2Array([middle])
		for i in range(17):
			var a := from + TAU / HUD.DOT_SECTORS * i / 16.0
			wedge.append(middle + 0.48 * canvas.size.x * Vector2(cos(a), -sin(a)))
		canvas.draw_colored_polygon(wedge, HUD.STRIPE_LIGHT if sector % 2 == 0 else HUD.STRIPE_DARK)


## The crosshairs drawn into their own layer's picture: four blades from the middle, each a point there and
## CROSSHAIR_TIP_WIDTH wide at CROSSHAIR_LENGTH (hud.gd's), the picture CROSS_REACH of their length either way
func draw_cross(canvas: Control) -> void:
	var middle := canvas.size / 2.0
	var k: float = middle.x / (CROSS_REACH * HUD.CROSSHAIR_LENGTH)
	var half: float = HUD.CROSSHAIR_TIP_WIDTH / 2.0
	for turn in range(4):
		var c := cos(turn * PI / 2.0)
		var s := sin(turn * PI / 2.0)
		var spike := PackedVector2Array()
		for p in [Vector2(0.0, 0.0), Vector2(-half, HUD.CROSSHAIR_LENGTH), Vector2(half, HUD.CROSSHAIR_LENGTH)]:
			spike.append(middle + k * Vector2(c * p.x - s * p.y, -(s * p.x + c * p.y)))
		canvas.draw_colored_polygon(spike, HUD.COLOR)


## The HUD's rectangle half_x by half_y about middle at depth z (counterclockwise from bottom left)
func rectangle(middle: Vector2, half_x: float, half_y: float, z: float) -> Array:
	var out := []
	for corner in [Vector2(-1, -1), Vector2(1, -1), Vector2(1, 1), Vector2(-1, 1)]:
		out.append(Vector3(middle.x + corner.x * half_x, middle.y + corner.y * half_y, z))
	return out


## A point of the HUD's space (x right, y up, z ahead) as an azimuth and elevation (degrees)
func angles(p: Vector3) -> Vector2:
	var direction := p.normalized()
	return Vector2(rad_to_deg(atan2(direction.x, direction.z)), rad_to_deg(asin(direction.y)))


## An azimuth and elevation (degrees) on the screen layer's picture, SCREEN_PPD pixels a degree
func screen_px(at: Vector2) -> Vector2:
	return Vector2(at.x + SCREEN_SIDE, SCREEN_UP - at.y) * SCREEN_PPD


## The frame's screen layer (screen_canvas's draw): the shapes, each corner at its place on the equirect picture (lines
## their widths in degrees, fills with an antialiased edge), then the text, each line at its place, its letters
## SCREEN_PPD a degree tall and widened by 1 / cos(its elevation) (the picture's degrees of azimuth narrow toward the
## poles), so on the sphere they keep their shape and run along the line's latitude, round the user as the horizon does
func draw_screen() -> void:
	for shape in shapes:
		var points := PackedVector2Array()
		for p in shape[0]:
			points.append(screen_px(angles(p)))
		if shape[3]:
			points.append(points[0])
		if shape[2] == 0.0:
			screen_canvas.draw_colored_polygon(points, shape[1])
			screen_canvas.draw_polyline(points, shape[1], 1.0, true)
		else:
			screen_canvas.draw_polyline(points, shape[1], maxf(1.0, rad_to_deg(shape[2]) * SCREEN_PPD), true)
	var outline := Color(0.0, 0.0, 0.0, 0.6)
	for item in texts:
		var words: String = item[0]
		var at: Vector2 = item[1]
		var align: HorizontalAlignment = item[3]
		var valign: VerticalAlignment = item[4]
		var px := roundi(float(item[2]) * SCREEN_PPD)
		if px < 2 or words == "":
			continue
		var outline_px := maxi(1, roundi(float(OUTLINE_PX) / FONT_PX * px))
		var lines := wrapped(words, float(item[5]) * SCREEN_PPD, px)
		var line_px := font.get_height(px) + (TEXT_LINE_SPACING * px if lines.size() > 1 else 0.0)
		# The anchor: the point's azimuth and elevation (the HUD's space: x right, y up, z ahead) on the image
		var anchor := screen_px(at)
		var ascent := font.get_ascent(px)
		var descent := font.get_descent(px)
		var first := anchor.y + ascent
		if valign == VERTICAL_ALIGNMENT_BOTTOM:
			first = anchor.y - descent - line_px * (lines.size() - 1)
		elif valign == VERTICAL_ALIGNMENT_CENTER:
			first = anchor.y + (ascent - descent) / 2.0 - line_px * (lines.size() - 1) / 2.0
		for k in range(lines.size()):
			var baseline := first + k * line_px
			var elevation := deg_to_rad(SCREEN_UP - (baseline - (ascent - descent) / 2.0) / SCREEN_PPD)
			var widen := 1.0 / maxf(cos(elevation), 0.2)
			var width := font.get_string_size(lines[k], HORIZONTAL_ALIGNMENT_LEFT, -1, px).x * widen
			var x := anchor.x
			if align == HORIZONTAL_ALIGNMENT_RIGHT:
				x -= width
			elif align == HORIZONTAL_ALIGNMENT_CENTER:
				x -= width / 2.0
			screen_canvas.draw_set_transform(Vector2(x, baseline), 0.0, Vector2(widen, 1.0))
			screen_canvas.draw_string_outline(font, Vector2.ZERO, lines[k], HORIZONTAL_ALIGNMENT_LEFT, -1, px, outline_px, outline)
			screen_canvas.draw_string(font, Vector2.ZERO, lines[k], HORIZONTAL_ALIGNMENT_LEFT, -1, px, HUD.COLOR)
	screen_canvas.draw_set_transform(Vector2.ZERO)
	if logo != null:
		var size := logo_size() * SCREEN_PPD
		screen_canvas.draw_texture_rect(logo, Rect2(screen_px(ATTRIBUTION_AT) - Vector2(0.0, size.y), size), false)


## Google's logo on the screen layer (degrees), wider than it is by itself as the letters are there (draw_screen())
func logo_size() -> Vector2:
	return Vector2(logo.get_width() / float(logo.get_height()) / cos(deg_to_rad(ATTRIBUTION_AT.y)), 1.0) * LOGO_DEG


## words' lines, each broken at spaces to fit width pixels at font size px (no width: as they are). A line's width is
## its words' and the spaces between them, each word measured once and kept (word_widths, by the size): till 19
## December 2026 every word was tried by measuring the whole line up to it again, the Engine Stats' 200 words some 9
## ms of the headset's frame at each drawing, ten times a second, and a frame slipped each time (the tests fly with
## the stats shown, as a new profile has them).
func wrapped(words: String, width: float, px: int) -> PackedStringArray:
	if width <= 0.0:
		return words.split("\n")
	var out := PackedStringArray()
	var widths: Dictionary = word_widths.get_or_add(px, {})
	# (the numbers among the words are new ones at every drawing)
	if widths.size() > WORDS_KEPT:
		widths.clear()
	var space := word_width(" ", px, widths)
	for line in words.split("\n"):
		var parts := line.split(" ")
		var whole := space * (parts.size() - 1)
		for word in parts:
			whole += word_width(word, px, widths)
		if whole <= width:
			out.append(line)
			continue
		var current := ""
		var filled := 0.0
		for word in parts:
			var wide := word_width(word, px, widths)
			if current != "" and filled + space + wide > width:
				out.append(current)
				current = word
				filled = wide
			elif current == "":
				current = word
				filled = wide
			else:
				current += " " + word
				filled += space + wide
		out.append(current)
	return out


## A word's width in pixels at font size px, from those kept (widths) or measured now
func word_width(word: String, px: int, widths: Dictionary) -> float:
	if not widths.has(word):
		widths[word] = font.get_string_size(word, HORIZONTAL_ALIGNMENT_LEFT, -1, px).x
	return widths[word]


## A node that does work last in the frame's processing (its process_priority set high)
class Late extends Node:
	var work: Callable

	func _process(_delta: float) -> void:
		work.call()
