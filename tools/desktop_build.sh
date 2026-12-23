#!/bin/bash
# desktop_build.sh <windows|linux|mac> <out folder> [map ...]: the game as a folder to copy to a computer and play, and
# the same folder zipped beside it: <out>/eternal-tide-<system>/ and <out>/eternal-tide-<system>.zip. The maps are files
# of godot/maps/ as they're named there (without .json too), or paths; only those named go in, and the game starts on
# the first by name. The user's maps aren't in git, and what GitHub keeps of a public repo's builds anyone can download: its
# own builds (.github/workflows/game.yml) have flat Penrose alone, from vectors/maps/. Put others in off GitHub.
#   tools/desktop_build.sh windows /tmp/out darb_torus_smooth_frames monkey_penrose_smooth plane_penrose_frames
# Never an Earth map in a build for others: its tiles are asked for with the user's own Google key.
#
# The extension is the one in godot/bin/ (windows: eternal_return_godot.dll, linux: libeternal_return_godot.so, mac:
# libeternal_return_godot.dylib). GitHub builds the first two in every pull request and on main: `gh run download <run>
# -n extension-windows-x64 -D godot/bin` (and -n extension-linux-x64); the Mac's is built on a Mac. Any system's Godot
# makes any of the builds, with its own extension in godot/bin/ too: without it the scripts that name its classes don't
# parse.
# The project is copied first, only what git tracks with the extension and the maps named: nothing else of this
# checkout's (other maps, the headset's add-on, a test's leftovers) can end up in a build.
#
# GODOT: Godot's program (default the Mac's app, else `godot`). Its export templates are fetched the first time (the
# three this needs, out of an archive of 1.2 GB).
set -euo pipefail
VERSION=4.7.2
TEMPLATES_SHA512=ca4d71c4d7b81dfc15d1a98baa07534aa95b03fdda78a0075b06672e1648d2e5f40980c9adc28d23e1b92e732ee7bf3461997aa804af74ec2fcd7a93ccb84079
usage() { sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p;}' "$0"; exit 2; }
(( $# >= 2 )) || usage
system=$1
mkdir -p "$2"
out=$(cd "$2" && pwd)
shift 2
root=$(cd "$(dirname "$0")/.." && pwd)
case $system in
  windows) preset=Windows program=eternal_tide.exe library=eternal_return_godot.dll template=windows_release_x86_64.exe ;;
  linux) preset=Linux program=eternal_tide.x86_64 library=libeternal_return_godot.so template=linux_release.x86_64 ;;
  mac) preset=Mac program="Eternal Tide Drone Sim.app" library=libeternal_return_godot.dylib template=macos.zip ;;
  *) usage ;;
esac
[[ $(uname) == Darwin ]] && own=libeternal_return_godot.dylib || own=libeternal_return_godot.so
for needed in $library $own; do
  [[ -f $root/godot/bin/$needed ]] || { echo "no godot/bin/$needed: build it, or take GitHub's (see above)"; exit 1; }
done
godot=${GODOT:-/Applications/Godot.app/Contents/MacOS/Godot}
[[ -x $godot ]] || godot=$(command -v godot) || { echo "no Godot: set GODOT"; exit 1; }
[[ $("$godot" --version) == $VERSION.stable.* ]] || { echo "Godot $("$godot" --version): this builds with $VERSION"; exit 1; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The export templates, where Godot looks for them
if [[ $(uname) == Darwin ]]; then
  templates="$HOME/Library/Application Support/Godot/export_templates/$VERSION.stable"
else
  templates=${XDG_DATA_HOME:-$HOME/.local/share}/godot/export_templates/$VERSION.stable
fi
if [[ ! -f $templates/$template ]]; then
  echo "fetching Godot $VERSION's export templates"
  archive=$work/templates.tpz
  curl -sSfL --retry 3 -o "$archive" \
    "https://github.com/godotengine/godot/releases/download/$VERSION-stable/Godot_v$VERSION-stable_export_templates.tpz"
  [[ $( (sha512sum "$archive" 2>/dev/null || shasum -a 512 "$archive") | cut -d' ' -f1) == "$TEMPLATES_SHA512" ]] ||
    { echo "the templates' archive isn't the one expected"; exit 1; }
  mkdir -p "$templates"
  unzip -qoj "$archive" templates/windows_release_x86_64.exe templates/linux_release.x86_64 templates/macos.zip \
    -d "$templates"
  rm "$archive"
fi

# The project: what git tracks, the extension, the maps named
project=$work/godot
mkdir -p "$project/bin" "$project/maps"
(cd "$root/godot" && git ls-files -z | tar -cf - --null -T -) | tar -xf - -C "$project"
for map in "$@"; do
  file=$map
  [[ -f $file ]] || file=$root/godot/maps/${map%.json}.json
  [[ -f $file ]] || { echo "no map $map"; exit 1; }
  case $file in
    *.earth.json) echo "$map: an Earth map asks for its tiles with the user's Google key, not for others' builds"; exit 1 ;;
    *.scene.json) echo "$map: a scene's own files (.glb, .triangles) aren't taken along yet"; exit 1 ;;
  esac
  if grep -q '"~/' "$file"; then echo "$map: it reads files of this computer's (a planet's tiles)"; exit 1; fi
  cp "$file" "$project/maps/"
done

folder=$out/eternal-tide-$system
rm -rf "$folder" "$folder.zip"
mkdir -p "$folder"
log=$out/eternal-tide-$system.log
# (the pictures imported first, without the extension there: with it, Godot 4.7.2 aborts as it ends a project's first
# import, on Linux at least, in its own code. That it misses the extension then is all this run's errors say)
"$godot" --headless --path "$project" --import > "$log" 2>&1 || { cat "$log"; exit 1; }
for needed in $library $own; do cp "$root/godot/bin/$needed" "$project/bin/"; done
"$godot" --headless --path "$project" --export-release "$preset" "$folder/$program" > "$log" 2>&1 || { cat "$log"; exit 1; }
# (Godot's export ends well with a script that doesn't parse or a library it didn't find: said only in what it prints)
if grep -E "SCRIPT ERROR|Parse Error|^ERROR" "$log"; then
  echo "FAIL: errors in the export: $log"
  exit 1
fi
files=("$program" "${program%.*}.pck" "$library")
[[ $system == mac ]] && files=("$program/Contents/MacOS/${program%.app}" "$program/Contents/Resources/${program%.app}.pck"
  "$program/Contents/Frameworks/$library")
for file in "${files[@]}"; do
  [[ -s $folder/$file ]] || { echo "FAIL: no $file in the build"; exit 1; }
done
commit=$(git -C "$root" rev-parse --short HEAD)
git -C "$root" diff --quiet HEAD -- godot crates || commit="$commit and changes"
{ cat "$root/docs/playing.txt"; echo; echo "This build: $(date -u +%Y-%m-%d), $commit"; } > "$folder/READ ME.txt"
cp "$root/LICENSE" "$folder/LICENSE.txt"
# (the licenses of Godot, the crates and the rest of others' work in it, which have to go with it)
if [[ -f $root/THIRD_PARTY.txt ]]; then
  cp "$root/THIRD_PARTY.txt" "$folder/"
else
  echo "NOTE: no THIRD_PARTY.txt in this checkout: add it before anyone is given the build"
fi
(cd "$out" && zip -qry "eternal-tide-$system.zip" "eternal-tide-$system")
echo "$folder.zip"
