extends Node
## The flight's sound (the panel's Sound tab). All of it is off till the pilot turns some on, and off there is none:
## main.gd's hear() makes this node with the first sound turned on, and it takes itself away once the last one turned off
## has faded, so nothing is read, mixed or run.
## - Wind: louder and higher the faster the drone flies, by its own meters a second (its size doesn't matter: a dive
##   deep down sounds as one high up), as air round it would be. Its loop is tools/make_wind.py's.
## - Drone Sound: one that follows the throttle, louder and higher the harder it's pushed and silent at rest: the
##   add-on's (its sound.py), by the same names, pitches and files, which its tools/make_sounds.py made from nothing, so
##   they're this project's to give away. Its Drone Propellers are left out (the user's, 23 December 2026: "i dont want
##   the annoying sound of drone props", "only pleasant sounds"). So is an Amen break, which is a record's: Breakbeat
##   is the add-on's own.
## Where the add-on sets them at once, they glide here (GLIDE): a gamepad's or a Quest controller's throttle is a
## button's or a grip's, on in a frame. They fade out while the flight's paused or a map is held as it loads, and what's
## silent isn't mixed.
## A spectator hears the pilot's flight by its own Sound tab, and nothing while no state of it comes. A test hears none
## without --sound (main.gd's hear()).

const FOLDER := "res://sounds/"
## The wind's share of its loudest at a speed (drone meters a second): 1 - e^(-speed / WIND_SPEED). Two thirds at the 39
## the maps' own Maximum Thrust gets to, where the pilot's flights spend most of their time, and nine tenths at a
## gamepad's or a Quest controller's 71
const WIND_SPEED := 35.0
## The wind's pitch at a standstill and at its loudest
const WIND_PITCH := [0.7, 1.4]
## A sound's pitch as the throttle leaves rest, and how much full throttle raises it (the add-on's)
const IDLE_PITCH := 0.5
const PITCH_RANGE := 2.0
## Each sound's file: how loud it is at its Volume's 100% (its samples times this), and its pitch times this (the
## add-on's speeds; the breakbeat at what the add-on plays an Amen break at, 34 beats a minute to 172, not to 430, and
## the 8-bit UFO half as high, its square wave shrill at 1,000 Hz). About as loud as each other, and the wind and any
## one of them together stay under full scale at 100%, so they never clip (tests/sound_check.gd)
const SOUNDS := {
	"wind": [1.0, 1.0],
	"spaceship": [0.85, 1.0],
	"alien": [1.2, 1.0],
	"ufo_8bit": [1.3, 0.5],
	"breakbeat": [0.85, 0.4],
}
## How long a sound takes to follow the flight, and to come in and go out altogether (s)
const GLIDE := 0.12
const FADE := 0.2
## Quieter than this is silence: not mixed
const SILENCE := 0.001


## One sound: the panel's choice for it ("" for none) and its Volume (0 to 1); the file playing; what it follows, a share
## (0 to 1), as it glides; and how far it has come in (0 to 1)
class Voice:
	var player := AudioStreamPlayer.new()
	var chosen := ""
	var volume := 0.0
	var file := ""
	var share := 0.0
	var come := 0.0


var main
var wind := Voice.new()
var drone := Voice.new()


func start(owner_main) -> void:
	main = owner_main
	# In a pause too, to fade out in; after the flight, the map's tick and main.gd's frame
	process_mode = Node.PROCESS_MODE_ALWAYS
	process_priority = 20
	for voice in [wind, drone]:
		add_child(voice.player)
	choose()


## The panel's choices taken (main.gd's hear(): as they change, not asked for every frame)
func choose() -> void:
	var ui = main.ui
	wind.chosen = "wind" if ui.app("wind") else ""
	wind.volume = float(ui.app("wind_volume")) / 100.0
	drone.chosen = String(ui.app("drone_sound"))
	drone.volume = float(ui.app("drone_volume")) / 100.0


func _process(delta: float) -> void:
	var camera: Camera3D = main.camera
	var map = main.map
	if map == null:
		return
	var speed: float = camera.glide
	var throttle := 0.0
	if camera.spectator or camera.flies():
		speed = map.velocity().length()
		# (an extension built before it had one)
		throttle = absf(map.throttle()) if map.has_method("throttle") else 0.0
	var quiet: bool = get_tree().paused or main.load_hold >= 0.0 or (camera.spectator and not followed(camera))
	# (the wind's loudness by more than its share: hardly there at a drift)
	follow(wind, quiet, 1.0 - exp(-speed / WIND_SPEED), delta)
	sound(wind, pow(wind.share, 1.5), lerpf(WIND_PITCH[0], WIND_PITCH[1], wind.share))
	follow(drone, quiet, throttle, delta)
	sound(drone, drone.share, IDLE_PITCH + PITCH_RANGE * drone.share)
	if wind.chosen == "" and drone.chosen == "" and wind.file == "" and drone.file == "":
		main.sound = null
		queue_free()


## Whether a spectator's camera follows a flight that goes on (a replay's always does): not before its first state, nor
## on another map than its pilot's, nor once the states have stopped
func followed(camera: Camera3D) -> bool:
	return camera.following != "" and (camera.link == null or camera.link.state == "" or camera.link.coming())


## A voice's frame: gliding to its share (to), coming in, or going out for a pause or another choice of the panel's,
## which begins once this one is out
func follow(voice: Voice, quiet: bool, to: float, delta: float) -> void:
	voice.share = lerpf(voice.share, clampf(to, 0.0, 1.0) if is_finite(to) else 0.0, 1.0 - exp(-delta / GLIDE))
	var on := voice.file != "" and voice.file == voice.chosen and not quiet
	voice.come = move_toward(voice.come, 1.0 if on else 0.0, delta / FADE)
	if voice.come == 0.0 and voice.file != voice.chosen:
		# (a choice this version doesn't have, a newer one's profile: none)
		if not SOUNDS.has(voice.chosen):
			voice.chosen = ""
		voice.file = voice.chosen
		voice.player.stream = null if voice.file == "" else loop(voice.file)
		if voice.file != "":
			voice.player.play()


## A voice's loudness (0 to 1, times its Volume in the panel) and pitch
func sound(voice: Voice, loud: float, pitch: float) -> void:
	if voice.file == "":
		return
	var player := voice.player
	var level: float = SOUNDS[voice.file][0] * loud * voice.come * voice.volume
	player.volume_linear = level
	player.pitch_scale = pitch * SOUNDS[voice.file][1]
	player.stream_paused = level < SILENCE


## A sound's file as a loop: 16-bit samples from byte 44 on, as Python's wave writes them. Read as it is, as the maps are,
## not by Godot's import: a checkout just pulled plays it at once, and it takes a millisecond or two where Godot's own
## reader of a file (AudioStreamWAV.load_from_file()) took 20, a frame or more lost as the panel turns it on.
## Its start is there again past its end (AHEAD frames): Godot's mixer looks that far ahead between two samples, and at a
## loop's end found nothing there, a click every time round (docs/pitfalls.md).
const HEADER := 44
const AHEAD := 4


static func loop(file: String) -> AudioStreamWAV:
	var bytes := FileAccess.get_file_as_bytes(FOLDER + file + ".wav")
	var stream := AudioStreamWAV.new()
	stream.format = AudioStreamWAV.FORMAT_16_BITS
	stream.stereo = bytes.decode_u16(22) == 2
	stream.mix_rate = bytes.decode_u32(24)
	var frame := 4 if stream.stereo else 2
	stream.loop_mode = AudioStreamWAV.LOOP_FORWARD
	stream.loop_end = (bytes.size() - HEADER) / frame
	stream.data = bytes.slice(HEADER) + bytes.slice(HEADER, HEADER + AHEAD * frame)
	return stream
