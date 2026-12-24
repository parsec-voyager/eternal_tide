extends Node
## The flight's sound (sound.gd, the panel's Sound tab), on a surface map (main.gd --map=<map> --sound
## --test=res://tests/sound_check.gd --profile=<a test's own>; tools/godot_test.sh plays no test aloud):
## - all of it off, as it is till the pilot turns some on, there's no node, no player and nothing in what's mixed, and
##   a test without --sound has none whatever the settings say;
## - the wind, on: silent at a standstill, louder and higher as the drone speeds up, as sound.gd's numbers have it;
## - every Drone Sound of the panel: a file of its own, looped whole, silent at rest and louder and higher as the
##   throttle is pushed;
## - what comes out is the sound, and no two of them at their loudest go past full scale;
## - a pause fades it out and gives it back, for a spectator its pilot's too, and the last one off, it all goes away.
## Its cost is printed: the script's a frame, on this thread, and that of reading each file as it's turned on.
## "SOUND PASS", or a "SOUND FAIL" line for each thing wrong.

const Args := preload("res://args.gd")
const Sound := preload("res://sound.gd")

var main: Node
var failures := 0


func _ready() -> void:
	main = get_parent()
	process_mode = Node.PROCESS_MODE_ALWAYS
	run.call_deferred()


func check(what: String, good: bool, got: Variant = "") -> void:
	if not good:
		failures += 1
	print("SOUND %s: %s%s" % ["ok" if good else "FAIL", what, "" if good else " (%s)" % str(got)])


func wait(seconds: float) -> void:
	await get_tree().create_timer(seconds).timeout


func players(node: Node) -> int:
	var count := int(node is AudioStreamPlayer)
	for child in node.get_children():
		count += players(child)
	return count


## The loudest of what was mixed over so long (0 to 1: the master bus, whatever its output is)
func loudest(seconds: float) -> float:
	var most := 0.0
	var until := Time.get_ticks_msec() + 1000.0 * seconds
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame
		most = maxf(most, db_to_linear(maxf(AudioServer.get_bus_peak_volume_left_db(0, 0), AudioServer.get_bus_peak_volume_right_db(0, 0))))
	return most


## A stream's largest sample (0 to 1)
func peak(stream: AudioStreamWAV) -> float:
	var most := 0
	# (its bytes asked for once: each ask is a copy of them all)
	var data := stream.data
	for at in range(0, data.size(), 2):
		most = maxi(most, absi(data.decode_s16(at)))
	return most / 32768.0


func run() -> void:
	var ui = main.ui
	while main.load_hold >= 0.0:
		await get_tree().process_frame
	main.camera.drone = true
	main.camera.sticks = [0.0, 0.0, 0.0, 0.0]
	main.map.set_setting("control_settings", "auto_scale", "true")
	await wait(0.5)

	# Off (as a new profile has it, whatever a run of this one that was stopped left in its own)
	for id in ["wind", "wind_volume", "drone_sound", "drone_volume"]:
		ui.profile["app"].erase(id)
	main.hear()
	await wait(2.0 * Sound.FADE + 0.1)
	for id in ["wind", "drone_sound"]:
		check("%s is off till it's chosen" % id, not ui.schema["app"][id]["default"] or ui.schema["app"][id]["default"] == "", ui.schema["app"][id]["default"])
	check("all of it off: no sound's node, no player", main.sound == null and players(get_tree().root) == 0, players(get_tree().root))
	check("and nothing mixed", await loudest(0.3) < 1e-4)
	var given := Args.words.duplicate()
	Args.words.remove_at(Args.words.find("--sound"))
	ui.change("app", "wind", true)
	check("a test without --sound: none, turned on or not", main.sound == null)
	ui.change("app", "wind", false)
	Args.words = given

	# The wind, by the drone's speed
	ui.change("app", "wind_volume", 100.0)
	ui.change("app", "wind", true)
	check("the wind turned on: the sound is there", main.sound != null)
	if main.sound == null:
		finish()
		return
	await get_tree().process_frame
	var wind = main.sound.wind
	await wait(0.5)
	var speed: float = main.map.velocity().length()
	check("at a standstill it isn't mixed", speed < 0.01 and wind.player.stream_paused, [speed, wind.player.volume_linear])
	main.camera.sticks = [1.0, 0.0, 0.0, 0.0]
	var last := [0.0, 0.0]
	for step in range(3):
		await wait(0.5)
		speed = main.map.velocity().length()
		var now := [wind.player.volume_linear, wind.player.pitch_scale]
		check("at %.0f m/s it's louder and higher: %.2f, %.2f" % [speed, now[0], now[1]], now[0] > last[0] and now[1] > last[1], last)
		last = now
	await wait(3.0)
	speed = main.map.velocity().length()
	var share := 1.0 - exp(-speed / Sound.WIND_SPEED)
	check("steady at %.0f m/s: %.2f as loud as it goes" % [speed, pow(share, 1.5)], absf(wind.player.volume_linear - Sound.SOUNDS["wind"][0] * pow(share, 1.5)) < 0.02, wind.player.volume_linear)
	var out: float = await loudest(1.0)
	check("and it's what comes out: a peak of %.2f" % out, out > 0.05 and out < 1.0)
	ui.change("app", "wind_volume", 0.0)
	await wait(0.1)
	check("at a Volume of 0 it isn't mixed", wind.player.stream_paused)
	ui.change("app", "wind_volume", 100.0)

	# Each of the panel's Drone Sounds, by the throttle
	var most_drone := 0.0
	ui.change("app", "drone_volume", 100.0)
	for item in ui.schema["app"]["drone_sound"]["items"]:
		var id: String = item[0]
		if id == "":
			continue
		main.camera.sticks = [0.0, 0.0, 0.0, 0.0]
		ui.change("app", "drone_sound", id)
		await wait(1.0)
		var drone = main.sound.drone
		var stream: AudioStreamWAV = drone.player.stream
		check("%s: its file plays" % item[1], drone.file == id and stream != null and drone.player.has_stream_playback(), drone.file)
		if stream == null:
			continue
		var frame := 4 if stream.stereo else 2
		var data := stream.data
		var end := stream.loop_end * frame
		check("  looped whole, its start there again past its end", stream.loop_mode == AudioStreamWAV.LOOP_FORWARD and stream.loop_begin == 0
			and data.size() == end + Sound.AHEAD * frame and data.slice(end) == data.slice(0, Sound.AHEAD * frame), [stream.loop_mode, stream.loop_begin, end, data.size()])
		check("  silent at rest", drone.player.stream_paused, drone.player.volume_linear)
		var heard := []
		for push in [0.5, 1.0]:
			main.camera.sticks = [push, 0.0, 0.0, 0.0]
			await wait(1.0)
			heard.append([drone.player.volume_linear, drone.player.pitch_scale])
		var level: Array = Sound.SOUNDS[id]
		check("  louder and higher with the throttle: %s" % str(heard), heard[0][0] > 0.01 and heard[1][0] > heard[0][0] and heard[1][1] > heard[0][1], main.map.throttle())
		check("  at full throttle all of it", absf(heard[1][0] - level[0]) < 0.02 and absf(heard[1][1] - level[1] * (Sound.IDLE_PITCH + Sound.PITCH_RANGE)) < 0.05, [heard[1], level])
		most_drone = maxf(most_drone, level[0] * peak(stream))
	var most_wind: float = Sound.SOUNDS["wind"][0] * peak(wind.player.stream)
	check("the wind and any of them at their loudest: %.2f of full scale" % (most_wind + most_drone), most_wind + most_drone <= 1.0)

	# A pause, and the end
	get_tree().paused = true
	await wait(2.0 * Sound.FADE + 0.1)
	check("paused: it has faded out", wind.player.stream_paused and main.sound.drone.player.stream_paused, wind.player.volume_linear)
	get_tree().paused = false
	await wait(2.0 * Sound.FADE + 0.1)
	check("and flown on, it's back", not wind.player.stream_paused and not main.sound.drone.player.stream_paused, wind.player.volume_linear)
	costs()
	await spectator()
	ui.change("app", "drone_sound", "")
	ui.change("app", "wind", false)
	await wait(2.0 * Sound.FADE + 0.1)
	check("all of it off again: gone", main.sound == null and players(get_tree().root) == 0, players(get_tree().root))
	check("and nothing mixed", await loudest(0.3) < 1e-4)
	finish()


## A spectator's: the flight's own state sent to it as a pilot's link does (given by hand, no port opened: a headset
## flying meanwhile isn't followed), then none, as from a pilot that has paused or gone, then again
func spectator() -> void:
	var link := Node.new()
	link.set_script(load("res://link.gd"))
	link.loaded = main.map_path.get_file()
	var state: String = main.map.flight_state()
	main.camera.link = link
	main.camera.spectator = true
	var feed := func(seconds: float, comes: bool) -> void:
		while seconds > 0.0:
			await get_tree().process_frame
			seconds -= get_process_delta_time()
			link.clock += get_process_delta_time()
			if comes:
				var words := "ER2 1 %d %s %s\n{}\n" % [link.latest_count + 1, link.clock, link.loaded]
				link.take((words + state).to_utf8_buffer(), link.by_air)
	var players := [main.sound.wind.player, main.sound.drone.player]
	var plays := func() -> bool: return players.all(func(p: AudioStreamPlayer) -> bool: return not p.stream_paused)
	var silent := func() -> bool: return players.all(func(p: AudioStreamPlayer) -> bool: return p.stream_paused)
	await feed.call(2.0 * Sound.FADE + 0.1, false)
	check("a spectator hears nothing before its pilot's first state", silent.call())
	await feed.call(1.0, true)
	check("then the pilot's flight", plays.call(), [main.map.velocity().length(), main.map.throttle()])
	await feed.call(link.STOPPED + 2.0 * Sound.FADE + 0.1, false)
	check("nothing once the states stop: a pilot paused, or gone", silent.call(), [players[0].volume_linear, players[1].volume_linear])
	await feed.call(1.0, true)
	check("and it again as they go on", plays.call())
	main.camera.link = null
	main.camera.spectator = false
	link.free()


## What the sound takes of this thread: its script's frame, both sounds on, and each file read
func costs() -> void:
	const ROUNDS := 1000
	var began := Time.get_ticks_usec()
	for k in range(ROUNDS):
		main.sound._process(1e-9)
	print("SOUND cost: %.1f us a frame, both sounds on" % ((Time.get_ticks_usec() - began) / float(ROUNDS)))
	for file in Sound.SOUNDS:
		began = Time.get_ticks_usec()
		var stream := Sound.loop(file)
		print("SOUND cost: %s read in %.1f ms, once, as it's turned on (%.1f s of sound)" % [file, (Time.get_ticks_usec() - began) / 1000.0, stream.get_length()])


func finish() -> void:
	print("SOUND PASS" if failures == 0 else "SOUND FAIL: %d things wrong" % failures)
	get_tree().quit()
