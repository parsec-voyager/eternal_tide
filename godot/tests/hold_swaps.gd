extends Node
## A recorded flight followed to a moment and held there (main.gd --spectator --no-link --replay-state=<a flight>
## --replay-from=<s> --replay-hold=<s> --map=<its map> --test=res://tests/hold_swaps.gd --shots=<folder>, in a
## window), and every change of the picture from then on told: the view is still, so whatever changes is the map
## swapping what it draws (a level's build for a newer one, a build for patches), with no luck of a dive's timing in
## it. A frame whose picture differs from the one before by more than --over (0.002 of its pixels), and the frame after
## it still does, is a HOLD SWAP line with the levels drawn before and after (xr_loops.gd's list) and, with --shots, its
## two pictures (swapNN_before.png, swapNN_after.png); a change gone again a frame later is a flash, only counted (new
## frames' pieces shown a frame before --only hides them, the HUD hidden for the map's thumbnail). Ends --settle s (4) after the last change, with the last picture
## (settled.png: what the place looks like with its builds in) and HOLD DONE. --only=floor|frames as replay_shots.gd.
## Flown there from before (--replay-from under --replay-hold) the builds the flight left are swapped under the still
## view; started there (--replay-from the same) the place is built fresh, the picture to hold the others against.
## --then=<s>: once the held moment's builds are in, the replay is moved to that second moment in one step and held
## there: its swaps are then of the first moment's builds, fresh, for the second's, the same pairs every run, whatever
## the frames' timing (flown there, which builds are stale at a moment is the timing's); with --build-slow high enough
## they land one at a time after the second moment's first picture.
## --rank=<n>: only the floor's part drawn n-th (its material's render_priority: 0 the finest level, the HOLD RANKS
## line lists them; the coarsest levels, the builds, come last), so one level's old build is seen against its new one
## with nothing over it; --no-body with it: without the map's own surface, which hides what lies under it.

const Args := preload("res://args.gd")

var main: Node
var folder := ""
var settle := 4.0
var over := 0.002
var only := ""
## --then=<s>: the second moment (see the header), 0 for none; whether the replay is there
var then := 0.0
var moved := false
## --rank and --no-body (see the header), and the ranks met
var rank := -1000
var no_body := false
var ranks := {}
var busy := false
var first: Image
var last: Image
var last_levels := ""
## The picture before a change, till the frame after it tells a swap from a flash, and the levels drawn then
var pending: Image
var pending_levels := ""
var flashes := 0
var swaps := 0
var most := 0.0
var quiet := 0.0
var held_for := 0.0


func only_layers(node: Node) -> void:
	for child in node.get_children():
		if child is GeometryInstance3D:
			var material = child.material_override
			var floor_part: bool = material is ShaderMaterial and material.get_shader_parameter("floor_color") != null
			child.layers = 1 if floor_part == (only == "floor") else 0
			# (--rank: one draw rank alone, the map's own surface left or, --no-body, hidden)
			if floor_part and rank != -1000:
				var body: bool = String(child.name).begins_with("Plain")
				if body:
					child.layers = 0 if no_body else 1
				else:
					ranks[material.render_priority] = true
					child.layers = 1 if material.render_priority == rank else 0
		only_layers(child)


func _ready() -> void:
	main = get_parent()
	for argument in Args.user():
		if argument.begins_with("--shots="):
			folder = argument.trim_prefix("--shots=")
		elif argument.begins_with("--settle="):
			settle = float(argument.trim_prefix("--settle="))
		elif argument.begins_with("--over="):
			over = float(argument.trim_prefix("--over="))
		elif argument.begins_with("--only="):
			only = argument.trim_prefix("--only=")
		elif argument.begins_with("--then="):
			then = float(argument.trim_prefix("--then="))
		elif argument.begins_with("--rank="):
			rank = int(argument.trim_prefix("--rank="))
		elif argument == "--no-body":
			no_body = true


## The levels drawn, as xr_loops.gd lists them: "d+N" a level d drawn from a node N worlds up
func levels() -> String:
	var sizes: Array = []
	var flat: PackedFloat64Array = main.map.floor_drawn()
	for i in range(0, flat.size(), 3):
		var d := int(flat[i])
		var up := int(round((flat[i + 1] + d * log(2.0)) / log(2.0)))
		sizes.append("%d%s" % [d, ("+%d" % up) if up != 0 else ""])
	return " ".join(sizes)


## The share of two pictures' pixels apart (a colour's parts 30 of 255 apart in sum)
func apart(a: Image, b: Image) -> float:
	var x := a.get_data()
	var y := b.get_data()
	if x.size() != y.size():
		return 1.0
	var step := 4 if a.get_format() == Image.FORMAT_RGBA8 else 3
	var count := 0
	for i in range(0, x.size(), step):
		if absi(x[i] - y[i]) + absi(x[i + 1] - y[i + 1]) + absi(x[i + 2] - y[i + 2]) > 30:
			count += 1
	return float(count) * step / x.size()


func _process(delta: float) -> void:
	var camera = main.camera
	if busy or camera == null or camera.replay_states.is_empty() or camera.replay_hold <= 0.0:
		return
	if camera.replayed < camera.replay_hold:
		return
	busy = true
	if last == null and camera.replayed > camera.replay_hold:
		# (a frame's step carried the replay past the moment, by more the slower the frames: back at the moment's own
		# state, so the place held is the same whatever the frame rate, and one run's pictures can be held against
		# another's)
		camera.replayed = camera.replay_hold
		while camera.replay_at > 0 and camera.replay_times[camera.replay_at] > camera.replay_hold:
			camera.replay_at -= 1
		await get_tree().process_frame
		await get_tree().process_frame
	if only != "":
		only_layers(main.map)
	await RenderingServer.frame_post_draw
	var image: Image = get_viewport().get_texture().get_image()
	var now := levels()
	held_for += delta
	quiet += delta
	if pending != null:
		# (the frame after a change: held against the picture before it, so a change that lasted one frame isn't a swap)
		var share := apart(pending, image)
		if share > over:
			swaps += 1
			most = maxf(most, share)
			quiet = 0.0
			print("HOLD SWAP %d: %.4f of the picture, %.1f s into the hold | before: %s | after: %s | %s" % [swaps, share,
				held_for, pending_levels, now, String(main.map.stats())])
			if folder != "":
				pending.save_png(folder.path_join("swap%02d_before.png" % swaps))
				image.save_png(folder.path_join("swap%02d_after.png" % swaps))
		else:
			flashes += 1
		pending = null
	elif last != null:
		if apart(last, image) > over:
			pending = last
			pending_levels = last_levels
	else:
		print("HOLD START at %.2f s: %s | %s" % [camera.replayed, now, String(main.map.stats())])
		if rank != -1000:
			var met := ranks.keys()
			met.sort()
			print("HOLD RANKS: ", met)
		first = image
		if folder != "":
			image.save_png(folder.path_join("start.png"))
	last = image
	last_levels = now
	# (not settled while a build is waiting or under way: slowed builders take longer than --settle between landings)
	var working := RegEx.create_from_string("builds waiting (\\d+) under way (\\d+)").search(String(main.map.stats()))
	if working != null and (int(working.get_string(1)) > 0 or int(working.get_string(2)) > 0):
		quiet = 0.0
	if quiet >= settle and then > 0.0 and not moved:
		# (--then: the first moment's builds are in; on to the second in one step, and the same from its first picture)
		print("HOLD FIRST DONE at %.2f s: %d swaps, the most %.4f of the picture: %s" % [camera.replayed, swaps, most, now])
		moved = true
		camera.replay_hold = then
		camera.replayed = then
		while camera.replay_at > 0 and camera.replay_times[camera.replay_at] > then:
			camera.replay_at -= 1
		first = null
		last = null
		pending = null
		swaps = 0
		most = 0.0
		flashes = 0
		quiet = 0.0
		held_for = 0.0
		for i in 8:
			await get_tree().process_frame
		busy = false
		return
	if quiet >= settle:
		if folder != "":
			image.save_png(folder.path_join("settled.png"))
		print("HOLD DONE: %d swaps, the most %.4f of the picture, %.4f from the start to settled, %d flashes, settled after %.1f s: %s | %s" % [swaps,
			most, apart(first, image), flashes, held_for - quiet, now, String(main.map.stats())])
		set_process(false)
		get_tree().quit()
		return
	busy = false
