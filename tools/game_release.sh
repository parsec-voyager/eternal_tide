#!/bin/bash
# game_release.sh <game run> <out folder> <map> ...: the game's download made and checked, as a draft of a release on
# GitHub that only the repo's owner sees: Windows, Linux, the Mac and the Quest, with the maps named (files of
# godot/maps/ as they're named there, or paths). Run on the Mac, in a checkout of the commit to release (a worktree
# will do: MAPS=<folder> for the maps then); a few minutes, no window opened. The whole way there: docs/game-release.md.
#   tools/game_release.sh 51543133784 /tmp/release knot_smooth forest.copies plane_penrose_frames
# <game run>: a passed "game" run on main of that commit, at most 7 days old: the engine's libraries are its own, the
# Mac's GitHub's too (mac_builds.sh), so nothing is compiled here.
# NOTES=<file>: the release's text, else docs/game-release-notes.md (a line a paragraph: GitHub breaks lines as they are).
# DRAFT=: only build and check, nothing to GitHub.
# A map in a release is public from then on: only those the user picked. The draft goes out by the user's yes alone.
set -euo pipefail
(( $# >= 3 )) || { sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p;}' "$0"; exit 2; }
root=$(cd "$(dirname "$0")/.." && pwd)
run=$1
mkdir -p "$2"
out=$(cd "$2" && pwd)
shift 2
cd "$root"
repo=$(git remote get-url origin | sed -E 's#^.*github\.com[:/]##; s#\.git$##')
version=$(sed -n 's/^config\/version="\(.*\)"$/\1/p' godot/project.godot)
tag=game-v$version
notes=${NOTES:-docs/game-release-notes.md}
fail() { echo "FAIL: $*"; exit 1; }

# The commit, on main and built by that run; the tag still free
commit=$(git rev-parse HEAD)
[[ -n $version ]] || fail "no config/version in godot/project.godot"
grep -q "eternal-tide-$version-" "$notes" || fail "$notes isn't $version's"
[[ -z $(git status --porcelain --untracked-files=no) ]] || fail "this checkout has changes that aren't committed"
ran=$(gh api "repos/$repo/actions/runs/$run" -q '"\(.name) \(.conclusion) \(.head_branch) \(.head_sha)"')
[[ $ran == "game success main $commit" ]] || fail "run $run is: $ran, and this checkout $commit"
! gh api "repos/$repo/git/ref/tags/$tag" > /dev/null 2>&1 || fail "$tag is out already: a new version in godot/project.godot first"
# (GitHub takes no release from gh's login at a commit whose workflows aren't main's: "workflow scope may be required",
# 26 December 2026, with everything made and tested)
if [[ -n ${DRAFT-1} ]]; then
  git fetch -q origin main
  git diff --quiet "$commit" origin/main -- .github/workflows \
    || fail "main's workflows have changed since $commit: GitHub would refuse the release. Take a commit since then"
fi

# The maps: none that isn't published (Blender's monkey, the user's word, 23 December 2026), and nothing of this computer
# or of its owner's keys in them
files=()
for map in "$@"; do
  file=$map
  [[ -f $file ]] || file=${MAPS:-godot/maps}/${map%.json}.json
  [[ -f $file ]] || fail "no map $map"
  [[ ! $(basename "$file") =~ monkey|vr_drone_simple ]] || fail "$map isn't published"
  ! grep -qE '/Users/|/home/|"~/|AIza' "$file" || fail "$map names this computer's files, or has a key in it"
  files+=("$file")
done

# The engine's libraries
mkdir -p godot/bin/android/arm64
rm -f godot/bin/eternal_return_godot.dll godot/bin/libeternal_return_godot.* godot/bin/android/arm64/*.so
for what in extension-windows-x64:godot/bin extension-linux-x64:godot/bin godot-android-arm64:godot/bin/android/arm64; do
  gh run download "$run" -R "$repo" -n "${what%%:*}" -D "${what#*:}"
done
tools/mac_builds.sh fetch

for system in windows linux mac; do tools/desktop_build.sh $system "$out" "${files[@]}"; done
DOWNLOAD=1 tools/quest_build.sh "$out" "${files[@]}"
name=eternal-tide-$version
builds=("$out/$name-windows.zip" "$out/$name-linux.zip" "$out/$name-mac.zip" "$out/$name-quest.apk")

# What's in each: the maps named and no others, the licenses, no sound but the repo's own, no key
python3 - "${builds[@]}" -- "${files[@]}" <<'PY'
import os
import re
import subprocess
import sys
import zipfile

split = sys.argv.index("--")
builds, maps = sys.argv[1:split], sorted(os.path.basename(m) for m in sys.argv[split + 1:])
ours = set(subprocess.run(["git", "ls-files", "godot/sounds"], capture_output=True, text=True, check=True).stdout.split())
ours = {os.path.basename(s) for s in ours}
for build in builds:
    with zipfile.ZipFile(build) as archive:
        names = archive.namelist()
        packs = [n for n in names if n.endswith(".pck")]
        # (a pack's own names stand in it as they are; an app's files are the archive's)
        inside = b"".join(archive.read(n) for n in packs) if packs else None
        text = " ".join(names) if inside is None else inside.decode("latin-1")
        found = sorted(set(re.findall(r"maps/([\w.]+?\.json)", text)))
        assert found == maps, f"{build}: the maps in it are {found}, not {maps}"
        pictures = set(re.findall(r"worlds/(\w+)\.jpg", text))
        # (Earth's picture goes by the name it's shown under, not its file's: ui.gd's RENAMED)
        shown = {{"google_earth": "earth"}.get(m.split(".")[0], m.split(".")[0]) for m in maps}
        assert pictures == shown, f"{build}: the start menu's pictures in it are {sorted(pictures)}"
        sounds = {os.path.basename(s) for s in re.findall(r"[\w./-]+\.(?:mp3|ogg|wav)\b", text)}
        assert sounds <= ours, f"{build}: sounds that aren't the repo's: {sorted(sounds - ours)}"
        assert "THIRD_PARTY.txt" in text, f"{build}: no THIRD_PARTY.txt for the menu"
        for name in names:
            assert not re.search(rb"AIza[\w-]{30}", archive.read(name)), f"{build}: a Google key in {name}"
    print(f"{os.path.basename(build)}: {os.path.getsize(build) / 1e6:.0f} MB, {len(maps)} maps, licenses, no key")
PY

# The Mac's, as it's downloaded: its signature as macOS checks it, then each map dived at for 8 s without a window, in a
# home of its own (the game keeps its settings and last 12 flights there: these mustn't push the user's out). No Google
# key of the owner's reaches it, neither their file (in their home) nor their environment's, so nothing's asked of Google,
# which counts each start; the Earth isn't dived at, but has to be locked, as every download has it
if [[ $(uname) == Darwin ]]; then
  unset GOOGLE_MAPS_API_KEY
  try=$(mktemp -d)
  ditto -x -k "$out/$name-mac.zip" "$try"
  app="$try/$name-mac/Eternal Tide Drone Sim.app"
  codesign --verify --deep --strict "$app" || fail "the Mac's signature doesn't hold: a download would be called damaged"
  codesign -d --entitlements - "$app" 2>&1 | grep -q disable-library-validation || fail "the Mac's app may not load its own extension"
  for file in "${files[@]}"; do
    map=$(basename "$file")
    [[ $map != google_earth.* ]] || continue
    HOME=$try/home "$app/Contents/MacOS/Eternal Tide Drone Sim" --headless --log-file "$try/$map.txt" -- \
      --map="res://maps/$map" --autopilot=8 --flight-log > /dev/null 2>&1 || fail "$map ended with $?: $try/$map.txt"
    ! grep -E "^(SCRIPT )?ERROR|panicked" "$try/$map.txt" || fail "errors on $map: $try/$map.txt"
    grep -qE "^t [0-9.]+ s: " "$try/$map.txt" || fail "$map wasn't flown: $try/$map.txt"
    echo "$map: flown in the Mac's app"
  done
  # Then as a player flies them, each picked in the start menu, by a key and by a radio's sticks, after a look into the
  # lesson: the autopilot's dives passed while no control would have flown them, or the drone wouldn't stop turning (the
  # first draft, 25 December 2026). In a home of its own again: a download's first start
  HOME=$try/hand "$app/Contents/MacOS/Eternal Tide Drone Sim" --headless --log-file "$try/hand.txt" -- --menu \
    --test="$root/godot/tests/flown_by_hand.gd" --profile=user://by_hand.json > /dev/null 2>&1 || true
  grep "^BY HAND" "$try/hand.txt" || true
  grep -q "^BY HAND PASS" "$try/hand.txt" || fail "a world isn't flown by hand as it should be: $try/hand.txt"
  ! grep -E "^(SCRIPT )?ERROR|panicked" "$try/hand.txt" || fail "errors as it's flown by hand: $try/hand.txt"
  [[ " ${files[*]##*/} " != *" google_earth."* ]] || grep -q "^BY HAND ok: Earth: locked" "$try/hand.txt" \
    || fail "the Earth isn't locked: $try/hand.txt"
  rm -rf "$try"
fi
shasum -a 256 "${builds[@]}"

[[ -n ${DRAFT-1} ]] || { echo "ALL PASSED: $out (nothing sent to GitHub)"; exit 0; }
# A draft: nobody but the owner sees it or its files, and its tag is made only as it's published. Marked a test version
# (a pre-release), so the engine's stays the "latest" one. One of this version from before gives way to it, once it's
# there (found by its title too: a draft whose text was edited by hand came out with another tag)
title="Eternal Tide $version, an early test version"
old=$(gh api "repos/$repo/releases?per_page=100" -q ".[] | select(.draft and (.tag_name == \"$tag\" or .name == \"$title\")) | .id")
gh release create "$tag" "${builds[@]}" --repo "$repo" --draft --prerelease --target "$commit" \
  --title "$title" --notes-file "$notes"
for id in $old; do gh api -X DELETE "repos/$repo/releases/$id"; done
echo "ALL PASSED: the draft $tag is at https://github.com/$repo/releases, for the user's yes"
