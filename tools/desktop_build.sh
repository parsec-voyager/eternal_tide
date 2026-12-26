#!/bin/bash
# desktop_build.sh <windows|linux|mac> <out folder> [map ...]: the game as a folder to copy to a computer and play, and
# the same folder zipped beside it: <out>/eternal-tide-<version>-<system>/ and that name with .zip. The maps are files of
# godot/maps/ as they're named there (without .json too), or paths; only those named go in, and the game starts on the
# first of them its menu shows (godot/worlds.json). The user's maps aren't in git, and what GitHub keeps of a public
# repo's builds anyone can download: its own builds (.github/workflows/game.yml) have flat Penrose alone, from
# vectors/maps/. Put others in off GitHub. A version of the game for everyone is made by game_release.sh, which runs this.
#   tools/desktop_build.sh windows /tmp/out darb_torus_smooth_frames monkey_penrose_smooth plane_penrose_frames
# Of the Earth maps only google_earth: it's locked till the player puts in a Google key of their own (docs/google-key.md).
#
# The extension is the one in godot/bin/ (windows: eternal_return_godot.dll, linux: libeternal_return_godot.so, mac:
# libeternal_return_godot.dylib), refused if it's built from other Rust code than this checkout's: the build goes out
# under this commit's name. GitHub builds the first two on main and wherever game.yml is started by hand: `gh run
# download <run> -n extension-windows-x64 -D godot/bin` (and -n extension-linux-x64), and the Mac's too:
# `tools/mac_builds.sh fetch`. Any system's Godot makes any of the builds, with its own extension in godot/bin/ too:
# without it the scripts that name its classes don't parse. How it's made, from a copy of the project with nothing else
# of this checkout's in it: game_copy.sh.
#
# GODOT: Godot's program (default the Mac's app, else `godot`). Its export templates are fetched the first time (out of
# an archive of 1.2 GB).
set -euo pipefail
source "$(dirname "$0")/game_copy.sh"
(( $# >= 2 )) || usage
system=$1
mkdir -p "$2"
out=$(cd "$2" && pwd)
shift 2
case $system in
  windows) preset=Windows program=eternal_tide.exe library=eternal_return_godot.dll ;;
  linux) preset=Linux program=eternal_tide.x86_64 library=libeternal_return_godot.so ;;
  mac) preset=Mac program="Eternal Tide Drone Sim.app" library=libeternal_return_godot.dylib ;;
  *) usage ;;
esac
need_extension $library
find_godot
fetch_templates windows_release_x86_64.exe linux_release.x86_64 macos.zip
copy_game "$@"

name=eternal-tide-$version-$system
folder=$out/$name
rm -rf "$folder" "$folder.zip"
mkdir -p "$folder"
export_game $preset "$folder/$program" "$out/$name.log" bin/$library
files=("$program" "${program%.*}.pck" "$library")
[[ $system == mac ]] && files=("$program/Contents/MacOS/${program%.app}" "$program/Contents/Resources/${program%.app}.pck"
  "$program/Contents/Frameworks/$library")
for file in "${files[@]}"; do
  [[ -s $folder/$file ]] || { echo "FAIL: no $file in the build"; exit 1; }
done
{ cat "$root/docs/playing.txt"; echo; echo "This build: version $version, $(date -u +%Y-%m-%d), $(build_commit)"; } > "$folder/READ ME.txt"
# (with the licenses of Godot, the crates and the rest of others' work in it, which have to go with it)
cp "$root/LICENSE" "$folder/LICENSE.txt"
cp "$root/THIRD_PARTY.txt" "$folder/"
(cd "$out" && zip -qry "$name.zip" "$name")
echo "$folder.zip"
