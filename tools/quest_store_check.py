"""A Quest build held against Meta's rules for an upload to its store, as far as the file itself can tell.

    python3 tools/quest_store_check.py <build.apk>

A line for each rule: PASS, FAIL, or LOOK for what a person has to judge or know. It ends with STORE PASS or STORE FAIL
(and that exit code). tools/quest_build.sh runs it on every build it makes. The rules, by Meta's own names (VRC,
"virtual reality check"), and the ones only a flight in the headset can tell: docs/quest-store.md. They were read on
23 December 2026, and Meta changes them: read its pages again before an upload.

It reads the build with the Android SDK's aapt2 and apksigner: ANDROID_HOME's newest build tools, the Mac's SDK, else
the ones on the path.
"""
import glob
import os
import re
import shutil
import subprocess
import sys
import zipfile

# https://developers.meta.com/horizon/resources/publish-mobile-manifest/
TARGET_SDK = 34
MIN_SDK = range(29, 35)
DEVICES = {"quest2", "questpro", "quest3", "quest3s", "vrglasses"}
# https://developers.meta.com/horizon/resources/permissions-prohibited/ (its list of the common ones, without their
# "android.permission.")
PROHIBITED = set("""
    ACCEPT_HANDOVER ACCESS_BACKGROUND_LOCATION ACCESS_CHECKIN_PROPERTIES ACCESS_LOCATION_EXTRA_COMMANDS
    ACCESS_NOTIFICATION_POLICY ACCOUNT_MANAGER ACTIVITY_RECOGNITION ADD_VOICEMAIL ANSWER_PHONE_CALLS
    BIND_ACCESSIBILITY_SERVICE BIND_APPWIDGET BIND_AUTOFILL_SERVICE BIND_CALL_REDIRECTION_SERVICE
    BIND_CARRIER_MESSAGING_CLIENT_SERVICE BIND_CARRIER_MESSAGING_SERVICE BIND_CARRIER_SERVICES
    BIND_CHOOSER_TARGET_SERVICE BIND_CONDITION_PROVIDER_SERVICE BIND_CONTROLS BIND_DEVICE_ADMIN BIND_DREAM_SERVICE
    BIND_INCALL_SERVICE BIND_INPUT_METHOD BIND_MIDI_DEVICE_SERVICE BIND_NFC_SERVICE BIND_NOTIFICATION_LISTENER_SERVICE
    BIND_PRINT_SERVICE BIND_QUICK_ACCESS_WALLET_SERVICE BIND_QUICK_SETTINGS_TILE BIND_REMOTEVIEWS BIND_SCREENING_SERVICE
    BIND_TELECOM_CONNECTION_SERVICE BIND_TEXT_SERVICE BIND_TV_INPUT BIND_VISUAL_VOICEMAIL_SERVICE BIND_VOICE_INTERACTION
    BIND_VR_LISTENER_SERVICE BIND_WALLPAPER BLUETOOTH_PRIVILEGED BODY_SENSORS BROADCAST_PACKAGE_REMOVED BROADCAST_SMS
    BROADCAST_WAP_PUSH CALL_PHONE CALL_PRIVILEGED CAPTURE_AUDIO_OUTPUT CHANGE_COMPONENT_ENABLED_STATE
    CHANGE_CONFIGURATION CLEAR_APP_CACHE CONTROL_LOCATION_UPDATES DELETE_CACHE_FILES DELETE_PACKAGES DIAGNOSTIC DUMP
    FACTORY_TEST GET_ACCOUNTS GET_ACCOUNTS_PRIVILEGED INSTALL_LOCATION_PROVIDER INSTALL_PACKAGES
    INSTANT_APP_FOREGROUND_SERVICE LOADER_USAGE_STATS LOCATION_HARDWARE MANAGE_DOCUMENTS MANAGE_MEDIA
    MANAGE_ONGOING_CALLS MASTER_CLEAR MEDIA_CONTENT_CONTROL MODIFY_PHONE_STATE MOUNT_FORMAT_FILESYSTEMS
    MOUNT_UNMOUNT_FILESYSTEMS PACKAGE_USAGE_STATS PROCESS_OUTGOING_CALLS QUERY_ALL_PACKAGES READ_CALENDAR READ_CALL_LOG
    READ_CONTACTS READ_INPUT_STATE READ_LOGS READ_PHONE_NUMBERS READ_PHONE_STATE READ_PRECISE_PHONE_STATE READ_SMS
    READ_VOICEMAIL REBOOT RECEIVE_MMS RECEIVE_SMS RECEIVE_WAP_PUSH REQUEST_DELETE_PACKAGES REQUEST_INSTALL_PACKAGES
    SEND_RESPOND_VIA_MESSAGE SEND_SMS SET_ALWAYS_FINISH SET_ANIMATION_SCALE SET_DEBUG_APP SET_PROCESS_LIMIT SET_TIME
    SET_TIME_ZONE SIGNAL_PERSISTENT_PROCESSES SMS_FINANCIAL_TRANSACTIONS START_FOREGROUND_SERVICES_FROM_BACKGROUND
    START_VIEW_PERMISSION_USAGE STATUS_BAR SYSTEM_ALERT_WINDOW UNINSTALL_SHORTCUT UPDATE_DEVICE_STATS USB_CAMERA
    USE_ICC_AUTH_WITH_DEVICE_IDENTIFIER USE_SIP UWB_RANGING WRITE_APN_SETTINGS WRITE_CALENDAR WRITE_CALL_LOG
    WRITE_CONTACTS WRITE_GSERVICES WRITE_SECURE_SETTINGS WRITE_SETTINGS WRITE_VOICEMAIL
""".split())
# https://developers.meta.com/horizon/resources/permissions-review-required/ (each needs a reason Meta accepts)
REVIEWED = set("""
    ACCESS_MEDIA_LOCATION BLUETOOTH_CONNECT BLUETOOTH_SCAN BLUETOOTH_ADVERTISE CAMERA CHANGE_WIFI_STATE HEADSET_CAMERA
    MANAGE_EXTERNAL_STORAGE MODIFY_AUDIO_SETTINGS POST_NOTIFICATIONS READ_EXTERNAL_STORAGE READ_MEDIA_AUDIO
    READ_MEDIA_IMAGES READ_MEDIA_VIDEO READ_PHONE_STATE RECEIVE_BOOT_COMPLETED RECORD_AUDIO AVATAR_CAMERA WAKE_LOCK
    WRITE_EXTERNAL_STORAGE
""".split())
# The permissions the game has a use for. Another is a plugin's, to look into before an upload
USED = {
    "android.permission.INTERNET": "the flight sent to spectators, off till it's switched on, and Earth's tiles",
    "org.khronos.openxr.permission.OPENXR": "VR itself (OpenXR's loader)",
    "org.khronos.openxr.permission.OPENXR_SYSTEM": "VR itself (OpenXR's loader)",
}
# Maps that aren't published, by what their files' names have in them (the user's word, 23 December 2026: Blender's
# monkey stays in their own app and isn't published). vr_drone_simple has a small monkey in it
UNPUBLISHED = re.compile("monkey|vr_drone_simple", re.I)
# The app people download outside the store (quest_build.sh's DOWNLOAD=1)
DOWNLOAD_APP = "org.eternaltide.flight.test"
GIGABYTE = 1 << 30


class Element:
    """An element of the manifest: its name, its attributes (without their namespace) and the elements in it."""

    def __init__(self, name):
        self.name, self.attributes, self.inside = name, {}, []

    def all(self, name):
        for element in self.inside:
            if element.name == name:
                yield element
            yield from element.all(name)

    def get(self, name, default=None):
        return self.attributes.get(name, default)


def build_tool(name):
    sdks = [os.environ.get("ANDROID_HOME", ""), os.path.expanduser("~/Library/Android/sdk")]
    for sdk in filter(None, sdks):
        found = glob.glob(f"{sdk}/build-tools/*/{name}")
        if found:
            return max(found, key=lambda path: [int(n) for n in re.findall(r"\d+", path.split("/")[-2])])
    return shutil.which(name) or sys.exit(f"no {name}: set ANDROID_HOME to an Android SDK with build tools")


def manifest_of(apk):
    """The build's own manifest, the plugins' merged in, from aapt2's print of it (a line an element or an attribute,
    each two spaces further in than what it's in)."""
    text = subprocess.run([build_tool("aapt2"), "dump", "xmltree", "--file", "AndroidManifest.xml", apk], check=True,
                          capture_output=True, text=True).stdout
    root = Element("")
    path = [(-1, root)]
    for line in text.splitlines():
        depth = len(line) - len(line.lstrip())
        if match := re.match(r"\s*E: ([\w.-]+)", line):
            while path[-1][0] >= depth:
                path.pop()
            element = Element(match[1])
            path[-1][1].inside.append(element)
            path.append((depth, element))
        elif match := re.match(r'\s*A: (?:\S*:)?(\w+)(?:\(0x[0-9a-f]+\))?=(?:"(.*?)"|(\S+))', line):
            path[-1][1].attributes[match[1]] = match[2] if match[2] is not None else match[3]
    return next(root.all("manifest"))


def number(value):
    return int(value, 0) if value is not None and re.fullmatch(r"-?\d+|0x[0-9a-f]+", value) else None


def check(apk):
    failed = False

    def say(verdict, rule, words):
        nonlocal failed
        failed |= verdict == "FAIL"
        print(f"{verdict}  {rule:<14} {words}")

    def hold(rule, good, words, otherwise):
        say("PASS" if good else "FAIL", rule, words if good else otherwise)

    manifest = manifest_of(apk)
    application = next(manifest.all("application"))
    entries = zipfile.ZipFile(apk).infolist()
    names = [entry.filename for entry in entries]
    print(f"{apk}: {manifest.get('package')}, version {manifest.get('versionName')} ({manifest.get('versionCode')})")

    # The manifest
    hold("Packaging.1", application.get("debuggable", "false") == "false", "a release build", "a debug build")
    sdk = next(manifest.all("uses-sdk"), Element("uses-sdk"))
    least, target = number(sdk.get("minSdkVersion")), number(sdk.get("targetSdkVersion"))
    built_with = number(manifest.get("compileSdkVersion"))
    hold("Packaging.1", target == TARGET_SDK, f"made for Android's level {target}",
         f"made for Android's level {target}: the store takes {TARGET_SDK} alone")
    hold("Packaging.1", least in MIN_SDK, f"runs from Android's level {least}",
         f"runs from Android's level {least}: the store takes {MIN_SDK[0]} to {MIN_SDK[-1]}")
    hold("Packaging.1", built_with is None or built_with >= (target or 0), f"built with Android's level {built_with}",
         f"built with Android's level {built_with}, under the one it's made for")
    hold("Packaging.1", number(manifest.get("installLocation")) == 0, "installed where the headset chooses",
         f"android:installLocation is {manifest.get('installLocation')}, not auto")
    tracking = [feature for feature in manifest.all("uses-feature")
                if feature.get("name") == "android.hardware.vr.headtracking"]
    hold("Packaging.1", len(tracking) == 1 and tracking[0].get("required", "true") == "true"
         and number(tracking[0].get("version")) == 1, "a VR app: head tracking asked for",
         "android.hardware.vr.headtracking isn't asked for as required, version 1")

    # What the headset opens: an activity, or a second name of one (Godot's launcher is that), by any of the intents it
    # says it answers (Godot and the plugin each add theirs)
    activities = {activity.get("name"): activity for activity in application.all("activity")}
    opened = []
    for element in [*activities.values(), *application.all("activity-alias")]:
        for intents in element.all("intent-filter"):
            words = {each.get("name") for each in [*intents.all("action"), *intents.all("category")]}
            if "android.intent.action.MAIN" in words:
                opened.append((activities.get(element.get("targetActivity"), element), words))
    launched = {"android.intent.category.LAUNCHER", "com.oculus.intent.category.VR"}
    hold("Packaging.1", any(launched <= words for _, words in opened), "opened from the headset's apps, in VR",
         "nothing in it is opened with com.oculus.intent.category.VR and android.intent.category.LAUNCHER")
    flat = [activity.get("name") for activity, words in opened if "com.oculus.intent.category.2D" in words]
    hold("Packaging.1", len({activity.get("name") for activity, _ in opened}) == 1 and not flat, "opens as one thing",
         f"more than one thing in it to open, or a flat one: "
         f"{', '.join(sorted({str(activity.get('name')) for activity, _ in opened}))}")
    hold("Packaging.1", bool(opened) and all(activity.get("excludeFromRecents") == "true" for activity, _ in opened),
         "kept out of Android's own recent apps", "android:excludeFromRecents isn't true for what's opened")
    about = {data.get("name"): data.get("value") for data in application.all("meta-data")}
    devices = set((about.get("com.oculus.supportedDevices") or "").split("|"))
    hold("Packaging.1", bool(devices) and devices <= DEVICES, f"for {', '.join(sorted(devices))}",
         f"com.oculus.supportedDevices is {about.get('com.oculus.supportedDevices')}")

    # Its signature
    signed = subprocess.run([build_tool("apksigner"), "verify", "--verbose", "--print-certs", apk], capture_output=True,
                            text=True)
    schemes = [int(n) for n in re.findall(r"^Verified using v(\d) scheme.*: true$", signed.stdout, re.M)]
    hold("Packaging.2", signed.returncode == 0 and 2 in schemes, f"signed, schemes {schemes}",
         f"not signed with scheme 2 ({schemes}): {signed.stderr.strip()[:200]}")
    signer = re.search(r"certificate DN: (.*)", signed.stdout)
    if signer and re.search(r"Android Debug|trial build", signer[1]):
        say("LOOK", "Packaging.2", f"a key for trying, not the store's ({signer[1]}): not a build to upload")
    elif signer and "Eternal Tide download" in signer[1]:
        say("LOOK", "Packaging.2", f"the download's key, not the store's ({signer[1]}): not a build to upload")

    # What it asks of the headset
    needs = [feature.get("name") for feature in manifest.all("uses-feature")
             if feature.get("required", "true") == "true" and feature.get("name")]
    strange = [name for name in needs if not re.search(r"\.vr\.|vulkan|^com\.oculus|^oculus", name)]
    hold("Packaging.3", not strange, f"asks for no part a Quest hasn't got ({', '.join(needs)})",
         f"asks for {', '.join(strange)}: has a Quest got it?")
    hold("Packaging.4", "networkSecurityConfig" in application.attributes, "has its network security configuration",
         "android:networkSecurityConfig isn't in the manifest")
    hold("Packaging.4", "lib/arm64-v8a/libopenxr_loader.so" in names, "OpenXR's loader is in it",
         "OpenXR's loader isn't in it: it would open as a flat window")
    size = os.path.getsize(apk)
    hold("Packaging.5", size < GIGABYTE, f"{size / 1e6:.0f} MB", f"{size / 1e6:.0f} MB, over 1 GB")
    kinds = {name.split("/")[1] for name in names if re.match(r"lib/[^/]+/", name)}
    hold("Packaging.6", kinds == {"arm64-v8a"}, "64-bit alone", f"its libraries are for {', '.join(sorted(kinds))}")
    asked = sorted({permission.get("name") for permission in manifest.all("uses-permission")})
    short = {name: name.rsplit(".", 1)[-1] for name in asked}
    for name in asked:
        if short[name] in PROHIBITED:
            say("FAIL", "Security.2", f"{name}: the store takes no app that asks for it")
        elif short[name] in REVIEWED:
            say("LOOK", "Security.2", f"{name}: the store wants a reason for it")
        elif name in USED:
            say("PASS", "Security.2", f"{name}: {USED[name]}")
        elif not name.startswith(manifest.get("package") + "."):
            say("LOOK", "Security.2", f"{name}: what is it for?")
    hold("Input.4", about.get("com.oculus.vr.focusaware") == "true", "says it goes on drawing under the Quest's menu",
         "com.oculus.vr.focusaware isn't true")
    hold("Performance.3", about.get("com.oculus.ossplash") == "true" and "assets/vr_splash.png" in names,
         "a loading picture from the moment it's opened", "no loading picture (com.oculus.ossplash, vr_splash.png)")

    # Nothing in it that isn't for others
    missing = [name for name in ["libgodot_android.so", "libeternal_return_godot.so", "libgodotopenxrvendors.so"]
               if f"lib/arm64-v8a/{name}" not in names]
    hold("the game", not missing, "the engine and its plugins are in it", f"not in it: {', '.join(missing)}")
    maps = sorted(name[len("assets/maps/"):-len(".json")] for name in names if re.match(r"assets/maps/.*\.json$", name))
    # (locked till the player puts in a Google key of their own, docs/google-key.md; whether a store may have it isn't
    # settled, docs/quest-store.md)
    downloaded = manifest.get("package") == DOWNLOAD_APP
    earths = [name for name in maps if name.endswith(".earth") and not (downloaded and name == "google_earth.earth")]
    hold("the game", bool(maps) and not earths, f"maps: {', '.join(maps)}",
         f"no map in it, or an Earth map, which isn't for this build: {', '.join(maps)}")
    kept = [name for name in names if UNPUBLISHED.search(name)]
    hold("the game", not kept, "no map or picture that isn't to be published",
         f"Blender's monkey, which isn't to be published: {', '.join(kept)}")
    hold("the game", not any(name.startswith("assets/tests/") for name in names), "none of the tests in it",
         "the tests are in it")
    missing = [name for name in ["LICENSE.txt", "THIRD_PARTY.txt"] if f"assets/{name}" not in names]
    hold("the game", not missing, "its license and those of others' work in it are in it",
         f"not in it: {', '.join(missing)}, which have to go with it")
    # (Android's default is to; no rule of Meta's, but what the privacy policy says rests on it)
    hold("the game", application.get("allowBackup") == "false", "what it saves isn't copied to a backup service",
         "android:allowBackup isn't false: what it saves goes to Meta's Cloud Backup")
    with zipfile.ZipFile(apk) as build:
        keys = [entry.filename for entry in entries if re.search(rb"AIza[0-9A-Za-z_-]{35}", build.read(entry))]
    hold("the game", not keys, "no Google key in it", f"a Google key in {', '.join(keys)}")

    print("STORE FAIL" if failed else "STORE PASS (what the file can tell: the rest is flown, docs/quest-store.md)")
    return failed


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    sys.exit(check(sys.argv[1]))
