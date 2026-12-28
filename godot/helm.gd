extends RefCounted
## Who has the controls: the one answer for whatever reads a controller (gamepad.gd, xr.gd, fly.gd) and for whatever asks
## which one flies (the panel, the HUD, notice.gd). main.helm.
## - What the drone's flown with (with()), and which of the joypads connected that is (joypad()).
## - What the flight goes on with while the panel has its controller: the controls as they last were (keep(),
##   keep_axes()). They're that flight's and that controller's own: with another map picked, another Fly With or the
##   radio pulled out there are none (look()).
## - Whose a press is (Buttons).

const Pads := preload("res://pads.gd")

var main
## How many times the flight, or what it's flown with, has changed, and what they last were (look())
var turn := 0
var flown := []
## The flight's controls as they last were: a gamepad's or the Quest controllers' effects, a radio's axes
var effects := {}
var axes := PackedFloat64Array()


func _init(owner_main) -> void:
	main = owner_main


## What the drone's flown with: "easy" (the Easy controls, whichever device works them), else what the panel's Fly With
## says: "keyboard", "gamepad", "joypad" (a radio) or "quest"
func with() -> String:
	return "easy" if main.easy != null and main.easy.on() else String(main.ui.app("fly_with"))


## The joypad that flies, or would: the radio with Fly With on a radio, else the gamepad; -1 with none connected
func joypad() -> int:
	return Pads.radio() if main.ui.app("fly_with") == "joypad" else Pads.gamepad()


## The two sticks of the controller that flies, as they are now and as the HUD's gimbals show them ([right x, right y,
## left y, left x], each -1 to 1, right and up positive), the panel open or not: the Quest controllers', a gamepad's or a
## radio's. Empty with none of them flying
func sticks() -> Array:
	var device := String(main.ui.app("fly_with"))
	if device == "quest":
		return main.xr.sticks if main.xr != null else []
	if device == "joypad":
		return main.gamepad.radio_sticks()
	if main.camera.easy:
		# (they show no gimbals, and a gamepad connected flies beside the keyboard, whichever of the two is Fly With's)
		var pad := Pads.gamepad()
		return Pads.gimbals(pad) if pad >= 0 and Pads.is_gamepad(pad) else []
	return main.camera.shown_sticks


## Whether it's the flight it was, flown with what it was: if not, a new turn begins, and nothing's kept from the one
## before. Returns the turn
func look() -> int:
	var device := with()
	var now := [main.loads, device, joypad() if device in ["gamepad", "joypad"] else -1]
	if now != flown:
		flown = now
		anew()
	return turn


## Nothing the controllers had on counts from here, and nothing they hold is a press
func anew() -> void:
	turn += 1
	effects = {}
	axes = PackedFloat64Array()


func keep(flying: Dictionary) -> void:
	look()
	effects = flying


func kept() -> Dictionary:
	look()
	return effects


func keep_axes(flying: PackedFloat64Array) -> void:
	look()
	axes = flying


func kept_axes() -> PackedFloat64Array:
	look()
	return axes


## Who has the controls now: which turn of the flight's it is, and what's open over it
func whose() -> Array:
	return [look(), main.ui.is_open, main.menu.is_open, main.menu.page]


## One controller's buttons, looked at once a frame whoever has them (take()). A press is a button going down, for
## whoever has the controls then. One held as they change hands, and the rest of a frame's presses once one of them has
## changed that, are no one's: they do nothing till they're let go. (Each reader had a memory of its own of what was down
## before, some ten of them, and a press got from the panel into the flight, or back, wherever one was missed.)
class Buttons:
	## A trigger or a grip is down past this
	const DOWN_AT := 0.6

	var helm
	## Which are down, by name, which of them went down in this frame, and who had the controls as they were looked at
	var down := {}
	var went := {}
	var whose := []


	func _init(owner_helm) -> void:
		helm = owner_helm


	## The controls this frame, by name: buttons (true or false) and how far others are pressed or pushed
	func take(controls: Dictionary) -> void:
		var now: Array = helm.whose()
		went.clear()
		for id in controls:
			var is_down: bool = controls[id] if controls[id] is bool else controls[id] > DOWN_AT
			# (one first seen down was down before: no press)
			if is_down and not down.get(id, true) and now == whose:
				went[id] = true
			down[id] = is_down
		whose = now


	func held(id: String) -> bool:
		return down.get(id, false)


	func pressed(id: String) -> bool:
		return went.has(id) and helm.whose() == whose


	## A press that has done its work
	func spend(id: String) -> void:
		went.erase(id)
