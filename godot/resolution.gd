extends Node
## The view's resolution on a screen (the panel's View, Auto Resolution), the same for every kind of map: while the
## graphics card can't keep up, the 3D picture is drawn in fewer pixels and scaled up to the view, and in more again as it
## can (how many: ErViewShare, crates/godot/src/view_share.rs). The HUD, the panel and the menu are drawn over it as sharp
## as ever. Only the pixels change: every level, piece and tile is chosen as for the whole view, so nothing comes or goes.
##
## Not in a headset (its own system sizes its view, and this would draw nothing there: main.gd makes none), nor in a movie
## or a test, whose pictures would go by how busy the computer is (a test's --auto-resolution: it is). A map that sizes a
## costly picture of its own by itself has the view left whole (sizes_itself(): the Mandelbrot floor's Auto Resolution).

const Args := preload("res://args.gd")
## The fewest lines the picture is drawn in: at 1080 half of them, across as well, at 2160 a quarter. A view of no more is
## always drawn whole
const LEAST_LINES := 540.0
## The rate a screen quicker than this is held to
const RATE := 60.0
## How often what changes seldom is asked again (s): the screen's rate, and the pictures the map draws besides the view
const ASKED := 1.0

var main: Node
var rule: ErViewShare = ErViewShare.make()
## The share of the view's pixels, across and down, its picture is drawn in
var share := 1.0
var least_lines := LEAST_LINES
## The most a frame may take (s), and the pictures measured besides the screen's own: those the map draws first
var may := 1.0 / RATE
var passes := []
## When what changes seldom was last asked, and the map it was asked of (its instance's id)
var asked := -INF
var asked_of := 0
## A test's made-up graphics card (tests/auto_resolution.gd): how long a frame at a share took, the card was at work on it,
## and the processor (ms), in the real ones' place
var made_up := Callable()


func start(owner_main: Node) -> void:
	main = owner_main
	# (the frame just over is known, main.gd's frame_begin(); before the flight and the map, which go by the share)
	process_priority = -1999
	process_mode = Node.PROCESS_MODE_ALWAYS


## Whether the picture is sized here now
func on() -> bool:
	return bool(main.ui.app("auto_resolution")) and not OS.has_feature("movie") \
		and (not main.testing or "--auto-resolution" in Args.user()) \
		and not (main.map != null and main.map.has_method("sizes_itself") and main.map.sizes_itself())


func _process(_delta: float) -> void:
	if not on():
		if asked != -INF:
			asked = -INF
			rule = ErViewShare.make()
			draw_at(1.0)
		return
	var now := Time.get_ticks_msec() / 1000.0
	# (another map at once: one kept to the second's end had the pictures of the map before measured on, gone by then, an
	# error a frame, and its own not. 28 December 2026)
	if now - asked >= ASKED or asked_of != map_id():
		asked = now
		asked_of = map_id()
		ask()
	var told: Array = made_up.call(share) if made_up.is_valid() else took()
	var lines := get_viewport().get_visible_rect().size.y
	draw_at(rule.frame(told[0] / 1000.0, may, told[1] / 1000.0, told[2] / 1000.0, least_lines / maxf(lines, 1.0)))


func map_id() -> int:
	return main.map.get_instance_id() if main.map != null else 0


## How long the frame just over took (0: not one to go by), the card was at work on it (0: it doesn't tell), and the
## processor (ms; both as last told, some frames late)
func took() -> Array:
	var own := get_viewport().get_viewport_rid()
	var card := RenderingServer.viewport_get_measured_render_time_gpu(own)
	for pass_view in passes:
		if is_instance_valid(pass_view):
			card += RenderingServer.viewport_get_measured_render_time_gpu(pass_view.get_viewport_rid())
	var processor: float = main.frame_scripts + main.frame_between + RenderingServer.get_frame_setup_time_cpu() \
		+ RenderingServer.viewport_get_measured_render_time_cpu(own)
	# (a map being made ready is hidden over black)
	return [main.frame_took if main.load_hold < 0.0 else 0.0, card, processor]


## The screen's rate, and which views' times are a frame's
func ask() -> void:
	var rate := DisplayServer.screen_get_refresh_rate(get_window().current_screen)
	may = 1.0 / minf(rate if rate > 0.0 else RATE, RATE)
	if Engine.max_fps > 0:
		may = maxf(may, 1.0 / Engine.max_fps)
	var all: Array = main.map.find_children("*", "SubViewport", true, false) if main.map != null else []
	passes = all.filter(func(view: SubViewport) -> bool: return view.render_target_update_mode != SubViewport.UPDATE_DISABLED)
	for view: Viewport in [get_viewport()] + passes:
		RenderingServer.viewport_set_measure_render_time(view.get_viewport_rid(), true)


func draw_at(new_share: float) -> void:
	if new_share == share:
		return
	share = new_share
	get_viewport().scaling_3d_scale = share
