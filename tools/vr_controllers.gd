extends SceneTree
## Which button of each make of VR controller does what on a PC (godot/vr_controllers.tres, Godot's own kind of file, made
## from the table below; docs/pc-vr.md has it in words). Godot's own map knows only the Quest's and Pico's: with it
## Valve's, HTC's and Microsoft's controllers did nothing. The Quest's own app keeps Godot's.
##   godot --headless --path godot --script ../tools/vr_controllers.gd
## A name on the left is what xr.gd reads (its quest_inputs()), by Godot's words: "ax" is A and X, "by" is B and Y,
## "primary" is the stick. On the right are the left hand's control and the right's, by OpenXR's names ("": none), or one
## that both hands have; more than one, with "+" between. What a computer's headset program keeps for itself (every
## system button) isn't in it.

const OUT := "res://vr_controllers.tres"
const ACTIONS := {
	"default_pose": ["Where the hand points", OpenXRAction.OPENXR_ACTION_POSE],
	"primary": ["Stick", OpenXRAction.OPENXR_ACTION_VECTOR2],
	"primary_click": ["Stick pressed", OpenXRAction.OPENXR_ACTION_BOOL],
	"primary_touch": ["Stick touched", OpenXRAction.OPENXR_ACTION_BOOL],
	"trigger": ["Trigger", OpenXRAction.OPENXR_ACTION_FLOAT],
	"trigger_touch": ["Trigger touched", OpenXRAction.OPENXR_ACTION_BOOL],
	"grip": ["Grip", OpenXRAction.OPENXR_ACTION_FLOAT],
	"grip_force": ["Grip squeezed hard", OpenXRAction.OPENXR_ACTION_FLOAT],
	"ax_button": ["A or X", OpenXRAction.OPENXR_ACTION_BOOL],
	"ax_touch": ["A or X touched", OpenXRAction.OPENXR_ACTION_BOOL],
	"by_button": ["B or Y", OpenXRAction.OPENXR_ACTION_BOOL],
	"by_touch": ["B or Y touched", OpenXRAction.OPENXR_ACTION_BOOL],
	"menu_button": ["Menu", OpenXRAction.OPENXR_ACTION_BOOL],
}
const STICK := {"primary": "thumbstick", "primary_click": "thumbstick/click"}
const LETTERS := {"ax_button": ["x/click", "a/click"], "by_button": ["y/click", "b/click"]}
const FELT := {"primary_touch": "thumbstick/touch", "trigger_touch": "trigger/touch", "ax_touch": ["x/touch", "a/touch"],
	"by_touch": ["y/touch", "b/touch"]}
const SQUEEZED := {"trigger": "trigger/value", "grip": "squeeze/value"}
## (a grip that's only a button is all or nothing)
const PRESSED := {"trigger": "trigger/value", "grip": "squeeze/click"}
const MENUS := {"menu_button": "menu/click"}
const LEFT_MENU := {"menu_button": ["menu/click", ""]}
## A controller with no A and B: the pad pressed is A, and X on the left hand; the right hand's menu button is B
const PADS := {"ax_button": "trackpad/click", "by_button": ["", "menu/click"], "menu_button": ["menu/click", ""]}
const CONTROLLERS := {
	"/interaction_profiles/oculus/touch_controller": [STICK, LETTERS, FELT, SQUEEZED, LEFT_MENU],
	# Its grip's value is all there when it's only held (it feels the hand round it), so how hard is asked. Its system
	# buttons are SteamVR's: the menu is the left hand's B, or its pad pressed
	"/interaction_profiles/valve/index_controller": [STICK, {"trigger": "trigger/value", "grip_force": "squeeze/force",
		"ax_button": "a/click", "by_button": ["", "b/click"], "menu_button": ["b/click+trackpad/force", ""],
		"primary_touch": "thumbstick/touch", "trigger_touch": "trigger/touch", "ax_touch": "a/touch", "by_touch": "b/touch"}],
	# A, B, X and Y are all the right hand's: the left hand's X and Y are its down and up arrows
	"/interaction_profiles/valve/frame_controller_valve": [STICK, SQUEEZED, {"ax_button": ["dpad_down/click", "a/click"],
		"by_button": ["dpad_up/click", "b/click"], "menu_button": ["view/click", "menu/click"],
		"primary_touch": "thumbstick/touch", "trigger_touch": "trigger/touch", "ax_touch": ["dpad_down/touch", "a/touch"],
		"by_touch": ["dpad_up/touch", "b/touch"]}],
	# (no stick: the pad, wherever it's touched, is one)
	"/interaction_profiles/htc/vive_controller": [PRESSED, PADS, {"primary": "trackpad", "primary_touch": "trackpad/touch"}],
	"/interaction_profiles/htc/vive_cosmos_controller": [STICK, LETTERS, PRESSED, LEFT_MENU, {"primary_touch": "thumbstick/touch"}],
	"/interaction_profiles/htc/vive_focus3_controller": [STICK, LETTERS, SQUEEZED, LEFT_MENU,
		{"primary_touch": "thumbstick/touch", "trigger_touch": "trigger/touch"}],
	"/interaction_profiles/microsoft/motion_controller": [STICK, PRESSED, PADS],
	"/interaction_profiles/samsung/odyssey_controller": [STICK, PRESSED, PADS],
	"/interaction_profiles/hp/mixed_reality_controller": [STICK, LETTERS, SQUEEZED, MENUS],
	"/interaction_profiles/bytedance/pico4_controller": [STICK, LETTERS, FELT, SQUEEZED, LEFT_MENU],
	"/interaction_profiles/bytedance/pico_neo3_controller": [STICK, LETTERS, FELT, SQUEEZED, LEFT_MENU],
	# Any newer one, by the names OpenXR has for them all: no menu button among them, so the left hand's second
	"/interaction_profiles/khr/generic_controller": [STICK, SQUEEZED, {"ax_button": "primary/click", "by_button": ["", "secondary/click"],
		"menu_button": ["secondary/click", ""]}],
	# (the least there is: it points, presses and opens the menu)
	"/interaction_profiles/khr/simple_controller": [{"trigger": "select/click"}, MENUS],
}


func _init() -> void:
	var map := OpenXRActionMap.new()
	map.resource_scene_unique_id = "map"
	var set := OpenXRActionSet.new()
	set.resource_name = "flight"
	set.localized_name = "Eternal Tide"
	set.resource_scene_unique_id = "flight"
	var actions := {}
	for name in ACTIONS:
		var action := OpenXRAction.new()
		action.resource_name = name
		action.localized_name = ACTIONS[name][0]
		action.action_type = ACTIONS[name][1]
		action.toplevel_paths = PackedStringArray(["/user/hand/left", "/user/hand/right"])
		action.resource_scene_unique_id = name
		actions[name] = action
		set.add_action(action)
	map.add_action_set(set)
	for path in CONTROLLERS:
		var profile := OpenXRInteractionProfile.new()
		profile.interaction_profile_path = path
		var short: String = path.get_slice("/", 2) + "_" + path.get_slice("/", 3)
		profile.resource_scene_unique_id = short
		var controls := {"default_pose": "aim/pose"}
		for part in CONTROLLERS[path]:
			controls.merge(part, true)
		var bindings := []
		for name in controls:
			for hand in range(2):
				var there: String = controls[name] if controls[name] is String else controls[name][hand]
				for control in there.split("+", false):
					var binding := OpenXRIPBinding.new()
					binding.action = actions[name]
					binding.binding_path = "/user/hand/%s/input/%s" % [["left", "right"][hand], control]
					binding.resource_scene_unique_id = "%s_%d" % [short, bindings.size()]
					bindings.append(binding)
		profile.bindings = bindings
		map.add_interaction_profile(profile)
	var error := ResourceSaver.save(map, OUT)
	print("%s: %d controllers, %s" % [OUT, CONTROLLERS.size(), error_string(error)])
	quit(0 if error == OK else 1)
