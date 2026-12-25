#!/bin/bash
# quest_build.sh <out folder> <map> ...: the game for the Quest as Meta's store takes it,
# <out>/eternal-tide-<version>-quest.apk: a release build with only the maps named (files of godot/maps/ as they're named
# there, or paths; it starts on the first by name), then checked against the store's rules for an upload
# (quest_store_check.py). Nothing is uploaded.
#   tools/quest_build.sh /tmp/out darb_torus_smooth_frames knot_smooth plane_penrose_frames
# The app flown and tested every day is another build: docs/quest.md's, a debug one with every map.
#
# It's the "Quest" preset (godot/export_presets.cfg) with what the store asks for changed in the build's copy of it, so
# what's set there for the headset holds for both. The copy, and which maps never go in: game_copy.sh.
#
# Signing: the store takes every later version only if it's signed with the first one's key, so that key is the
# user's to make and keep (docs/quest-store.md says how), never in the repo or on GitHub. Given to this script by
# GODOT_ANDROID_KEYSTORE_RELEASE_PATH, _USER (the key's alias) and _PASSWORD. Without them the build is signed with a
# key made for it and thrown away, and is an app of its own, org.eternaltide.flight.check: it installs beside the one
# the user flies and leaves that and its flights alone. Such a build is for trying, not for the store.
#
# DOWNLOAD=1: the one people download outside the store (docs/game-release.md), an app of its own too,
# org.eternaltide.flight.test, so the store's can go beside it one day. A headset puts a new version over an old one, and
# keeps its settings, only if both are signed with one key: DOWNLOAD_KEY (by default
# ~/.config/eternal_tide/quest-download.keystore, its password in the file beside it), made here the first time. It's not
# the store's, and stays off GitHub like it. Lost, a new one does, but people have to remove the old app first.
#
# It needs, in godot/bin/, this machine's own extension and the Quest's (docs/quest.md, "Building and installing"; or
# GitHub's, `gh run download <run> -n godot-android-arm64 -D godot/bin/android/arm64`), built from this checkout's Rust
# code; a JDK (JAVA_HOME) and the Android SDK (ANDROID_HOME), by default the Mac's; and GODOT, as game_copy.sh has it.
set -euo pipefail
source "$(dirname "$0")/game_copy.sh"
(( $# >= 2 )) || usage
mkdir -p "$1"
out=$(cd "$1" && pwd)
shift
library=android/arm64/libeternal_return_godot.so
need_extension $library
find_godot
if [[ $(uname) == Darwin ]]; then
  export JAVA_HOME=${JAVA_HOME:-/opt/homebrew/opt/openjdk@17} ANDROID_HOME=${ANDROID_HOME:-$HOME/Library/Android/sdk}
fi
[[ -x ${JAVA_HOME:-}/bin/keytool ]] || { echo "no JDK: set JAVA_HOME"; exit 1; }
[[ -d ${ANDROID_HOME:-}/build-tools ]] || { echo "no Android SDK: set ANDROID_HOME"; exit 1; }
fetch_templates android_source.zip
copy_game "$@"
# (the game's own license too: a zip has it beside the game, an app has nowhere else)
cp "$root/LICENSE" "$project/LICENSE.txt"
"$root/tools/fetch_godot_addons.sh"
mkdir -p "$project/addons"
cp -R "$root/godot/addons/godotopenxrvendors" "$project/addons/"
# (its libraries with the extension's own, after the pictures' import: export_game())
libraries=addons/godotopenxrvendors/.bin
rm -r "$project/$libraries"

# The Android project Godot builds in, as its own "Install Android Build Template" lays it out. What the store asks for
# in its manifest is put in below; the network security configuration (VRC.Quest.Packaging.4): nothing sent unencrypted
android=$project/android/build
mkdir -p "$android"
unzip -q "$templates/android_source.zip" -d "$android"
echo "$VERSION.stable" > "$project/android/.build_version"
touch "$android/.gdignore"
mkdir -p "$android/res/xml"
cat > "$android/res/xml/network_security_config.xml" <<'XML'
<?xml version="1.0" encoding="utf-8"?>
<network-security-config>
    <base-config cleartextTrafficPermitted="false" />
</network-security-config>
XML

# A key for signing: new_key <keystore> <alias> <password> <bits> <whose it is>
new_key() {
  PASSWORD=$3 "$JAVA_HOME/bin/keytool" -genkeypair -keystore "$1" -alias "$2" -storepass:env PASSWORD \
    -keypass:env PASSWORD -keyalg RSA -keysize "$4" -validity 10000 -dname "CN=$5" 2> /dev/null
}
unique= title=
if [[ -n ${DOWNLOAD:-} ]]; then
  unique=org.eternaltide.flight.test title="Eternal Tide (test version)"
  key=${DOWNLOAD_KEY:-$HOME/.config/eternal_tide/quest-download.keystore}
  if [[ ! -f $key ]]; then
    mkdir -p "$(dirname "$key")"
    (umask 077 && openssl rand -hex 24 > "$key.password")
    (umask 077 && new_key "$key" download "$(cat "$key.password")" 4096 "Eternal Tide download")
    echo "made the download's key: $key"
  fi
  export GODOT_ANDROID_KEYSTORE_RELEASE_PATH=$key GODOT_ANDROID_KEYSTORE_RELEASE_USER=download
  GODOT_ANDROID_KEYSTORE_RELEASE_PASSWORD=$(cat "$key.password")
  export GODOT_ANDROID_KEYSTORE_RELEASE_PASSWORD
elif [[ -z ${GODOT_ANDROID_KEYSTORE_RELEASE_PATH:-} ]]; then
  unique=org.eternaltide.flight.check title="Eternal Tide (store check)"
  export GODOT_ANDROID_KEYSTORE_RELEASE_PATH=$work/trying.keystore
  export GODOT_ANDROID_KEYSTORE_RELEASE_USER=trying GODOT_ANDROID_KEYSTORE_RELEASE_PASSWORD=thrown-away
  new_key "$GODOT_ANDROID_KEYSTORE_RELEASE_PATH" trying thrown-away 2048 "Eternal Tide trial build"
fi

# What the store asks for that the daily build hasn't got (the rules, with their pages: docs/quest-store.md)
UNIQUE=$unique TITLE=$title python3 - "$project" <<'PY'
import os
import re
import sys
import time

project = sys.argv[1]


def change(path, section, values):
    """These keys of a section of one of Godot's config files, changed where they are, else added at its top."""
    text = open(path).read()
    start = text.index(section + "\n") + len(section) + 1
    end = re.search(r"^\[|\Z", text[start:], re.M).start() + start
    body = text[start:end]
    for key, value in values.items():
        line = f"{key}={value}"
        body, found = re.subn(rf"^{re.escape(key)}=.*$", lambda _: line, body, flags=re.M)
        body = body if found else f"{line}\n{body}"
    open(path, "w").write(text[:start] + body + text[end:])


presets = f"{project}/export_presets.cfg"
quest, packed = re.search(r'^\[(preset\.\d+)\]\s+name="Quest"$.*?^include_filter="(.*?)"$', open(presets).read(),
                          re.M | re.S).groups()
change(presets, f"[{quest}]", {"exclude_filter": '"tests/*"',
                               "include_filter": f'"{packed}, LICENSE.txt"'})
options = {
    # Android 14's rules, the one target the store takes, and at least Android 12L, which it recommends
    "gradle_build/target_sdk": '"34"',
    "gradle_build/min_sdk": '"32"',
    "package/exclude_from_recents": "true",
    # The Quest 3 and 3S, one chip: nobody has flown it on a Quest Pro, whose is a generation older
    "meta_xr_features/quest_pro_support": "false",
    # Meta's own loading picture from the moment the app is opened, till the game draws (VRC.Quest.Performance.3)
    "meta_xr_features/instant_splash_screen": "true",
    # Each upload's has to be higher than the last's: the hour it was built
    "version/code": time.strftime("%y%m%d%H", time.gmtime()),
}
if os.environ["UNIQUE"]:
    options["package/unique_name"] = f'"{os.environ["UNIQUE"]}"'
    options["package/name"] = f'"{os.environ["TITLE"]}"'
change(presets, f"[{quest}.options]", options)
change(f"{project}/project.godot", "[application]", {"boot_splash/image": '"res://icons/icon_512.png"'})
# (on by default, and the plugin then asks for the permission to follow the eyes, which a Quest 3 or 3S can't do)
change(f"{project}/project.godot", "[xr]", {"openxr/foveation_eye_tracked": "false"})

manifest = f"{project}/android/build/src/main/AndroidManifest.xml"
text = open(manifest).read()
assert text.count("<application\n") == 1, "the template's manifest isn't the one expected"
# (Godot and the plugin ask for head tracking too, but as something to do without, which is a flat app's to say: where
# the manifests are put together, one that can't do without it wins)
open(manifest, "w").write(text.replace("<application\n", """\
<uses-feature
        android:name="android.hardware.vr.headtracking"
        android:required="true"
        android:version="1" />

    <application
        android:networkSecurityConfig="@xml/network_security_config"
"""))
PY

name=eternal-tide-$version-quest
apk=$out/$name.apk
rm -f "$apk"
export_game Quest "$apk" "$out/$name.log" bin/$library $libraries
[[ -s $apk ]] || { echo "FAIL: no build: $out/$name.log"; exit 1; }
echo "$apk, from $(build_commit)"
python3 "$root/tools/quest_store_check.py" "$apk"
