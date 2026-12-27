extends RefCounted
## The run's own arguments (the command line's after --), and on the Quest the lines of user://launch_args too, one
## argument a line: Android keeps launch arguments from an app's exported activities, so a test in the headset writes
## them there instead (a debug build: adb shell run-as <package> writes the app's files/, its user://). The file is read
## once, at the first ask, and deleted, so only the run it was written for takes them. Scripts preload it (const Args).

const LAUNCH_ARGS := "user://launch_args"

static var words := PackedStringArray()
static var read := false


static func user() -> PackedStringArray:
	if not read:
		read = true
		words = OS.get_cmdline_user_args()
		if FileAccess.file_exists(LAUNCH_ARGS):
			for line in FileAccess.get_file_as_string(LAUNCH_ARGS).split("\n", false):
				if line.strip_edges() != "":
					words.append(line.strip_edges())
			DirAccess.remove_absolute(LAUNCH_ARGS)
			print("launch args: %s" % " ".join(Array(words).map(public)))
	return words


## An argument as it's printed: an address in it without what can hold a key to it (what follows its ?, a name and
## password), as records.rs's public_address() has it. What's printed is kept in log files, and those are sent to others
static func public(word: String) -> String:
	var at := word.find("://")
	if at < 0:
		return word
	var rest := word.substr(at + 3).get_slice("?", 0).get_slice("#", 0)
	var host := rest.get_slice("/", 0)
	return word.left(at + 3) + host.get_slice("@", host.get_slice_count("@") - 1) + rest.substr(host.length())


## Whether a headset is a PC's (SteamVR's, Meta's by its Link, any OpenXR has), the game run by the computer; not the
## Quest running its own app. A test's --quest: the stand-in headset taken for a Quest all the same
static func pc() -> bool:
	return not OS.has_feature("android") and not user().has("--quest")
