#!/bin/zsh
# group.sh <out folder> [checks|owner] [main's checkout]: what this branch's joined changes want of a Mac, beyond
# regress.sh (the branch is a test, never merged). Run from its own checkout, the extension built. Silent, no headset, out
# of the way of whoever is at the Mac. Everything to send back is in <out>/summary.txt.
#   checks (some 10 minutes): pass or fail, on fractals made here from their formulas: for GitHub's Mac (mac.yml's `script`),
#     as good on any other
#   owner (some 20 minutes): what's left for the owner's Mac, cool, nothing else heavy running, the usual maps in
#     godot/maps/ and the pilot's flights in flights/ (tools/flights.sh pull): the timings, and the tests whose maps aren't
#     public. The fractals' frames are timed on main too, if its checkout is given
# Ends with 1 if anything failed.
here=${0:A:h} group=${0:A:h:h}
out=${1:?the folder for its output} part=${2:-checks} main=${3:+${3:A}}
[[ $part == checks || $part == owner ]] || { print "no part called $part"; exit 1 }
mkdir -p $out
out=${out:A}
say() { print -r -- "$*" | tee -a $out/summary.txt }
user_dir="$HOME/Library/Application Support/Godot/app_userdata/Eternal Tide Drone Sim"
[[ $OSTYPE == linux* ]] && user_dir="$HOME/.local/share/godot/app_userdata/Eternal Tide Drone Sim"

# flown <name> [Godot's options] -- <arguments>: a test flight with a new profile of its own, so it goes by the app's own
# settings, never the user's (without --profile a test borrows theirs) nor what the last flight of that name left
flown() {
  local name=$1 profile=test_profile_group_$1
  shift
  rm -rf "$user_dir/$profile.json" "$user_dir/${profile}_thumbnails"
  timeout 400 $here/godot_test.sh $out/$name "$@" --profile=user://$profile.json > /dev/null 2>&1
  rm -rf "$user_dir/$profile.json" "$user_dir/${profile}_thumbnails"
}
# judged <what> <name>: a flight's own verdict, and how many errors it told
judged() {
  local log=$out/$2/log.txt
  local verdict=$(grep -hE '^(RELOAD MAP |LENS CLIP )?(PASS|FAIL)' $log 2> /dev/null | tail -1)
  local errors=$(grep -E '^(ERROR|SCRIPT ERROR|USER ERROR)' $log 2> /dev/null | grep -vc 'leaked at exit')
  say "$1: ${verdict:-NO VERDICT}, $errors errors"
  if [[ $verdict != *PASS* ]] || (( errors )); then
    { grep -E 'FAIL|NOT|WRONG|ERROR|panicked|STUCK' $log | cut -c1-300 | sort | uniq -c | head -20; print "its end:"; tail -8 $log | cut -c1-300 } 2>&1 | sed 's/^/    /'
  fi
}
# maps_into <checkout> <names>: those fractals' maps put there, each its formula and place with the flight of one of the
# repo's maps
maps_into() {
  mkdir -p $1/godot/maps
  python3 - $group $1/godot/maps ${@[2,-1]} <<'P' || { say "FAIL: the maps couldn't be made"; exit 1 }
import json, sys
group, maps, *names = sys.argv[1:]
flight = json.load(open(f"{group}/vectors/maps/plane_2x2_strapwork.json"))
for name, data in json.load(open(f"{group}/tools/group_maps.json")).items():
    if name not in names:
        continue
    rig = dict(flight["rig"], drone_scale=1.0, camera_rotation=data.pop("camera_rotation"))
    data |= {key: flight[key] for key in ("sky", "config", "configs", "scene")} | {"rig": rig}
    with open(f"{maps}/{name}.march.json", "w") as file:
        json.dump(data, file, indent=1)
P
}
fractals=(menger menger_edge mandelbulb mandelbulb_near mandelbulb_deep)
boxes=(mandelbox mandelbox_dense mandelbox_near mandelbox_deep)
maps_into $group $fractals $boxes
[[ -f $group/godot/maps/plane_2x2_strapwork.json ]] || cp $group/vectors/maps/plane_2x2_strapwork.json $group/godot/maps/
say "group 2, $part: $(git -C $group log --format=%h -1), $(date '+%Y-%m-%d %H:%M')"

if [[ $part == checks ]]; then
  # The picture against the engine's own rays: PR 48 (the sponge), 76 (the Mandelbulb), the Mandelbox's
  for map in menger_edge mandelbulb_near mandelbulb_deep mandelbox_near mandelbox_deep; do
    for size in 1 0.5; do
      flown check_${map}_$size --resolution 1280x720 -- --map=res://maps/$map.march.json --drone --resolution=$size \
        --test=res://tests/march_check.gd
      judged "march_check $map at $size" check_${map}_$size
    done
  done
  # Nothing moves nor changes color as it's neared: 76
  for map in mandelbulb_near mandelbulb_deep; do
    flown still_$map --resolution 1280x720 -- --map=res://maps/$map.march.json --drone --resolution=1 \
      --test=res://tests/march_still.gd
    judged "march_still $map" still_$map
  done
  # The lens clip held out near a fractal leaves the drone where it is: 48
  for map in menger mandelbulb; do
    flown clip_$map --resolution 1280x720 -- --map=res://maps/$map.march.json --test=res://tests/fractal_lens_clip.gd
    judged "fractal_lens_clip $map" clip_$map
  done
  # A fractal loaded again in place: 75 with 48 and the Mandelbox
  for map in menger mandelbulb_near mandelbox; do
    flown reload_$map --resolution 1280x720 -- --map=res://maps/$map.march.json --autopilot=200 --sticks=0,0,0,0 \
      --test=res://tests/reload_map.gd
    judged "reload_map $map" reload_$map
  done
fi

# A pilot and a spectator, two windows of this Mac: 47 (the states between two that came), 79 (the spectator's start)
linked=plane_2x2_strapwork
[[ $part == owner ]] && linked=torus_strapwork
rm -f "$user_dir/test_profile_link.json"
$here/link_check.sh $linked $out/link > $out/link.txt 2>&1
rm -f "$user_dir/test_profile_link.json"
grep -hE "^LINK|ERROR" $out/link.txt | sed "s/^/link_check $linked: /" | tee -a $out/summary.txt
grep -q "LINK PASS" $out/link.txt || say "link_check $linked: NO VERDICT or FAIL (${$(tail -3 $out/link.txt)//$'\n'/ | })"

# The panel's lines on the fractals, and what they cost a frame (its ms: only the owner's Mac's count). On views with sky in
# them: a fractal is one piece, so its outline is where it ends (mandelbulb_near fills the picture and has none)
for map in menger_edge mandelbulb; do
  flown lines_$map --resolution 2560x1600 -- --map=res://maps/$map.march.json --window --drone \
    --test=res://tests/blender_lines.gd
  judged "blender_lines $map" lines_$map
  [[ $part == owner ]] && grep -h "ms" $out/lines_$map/log.txt | tee -a $out/summary.txt
done

if [[ $part == owner ]]; then
  # The lesson: 57 and 79. The longest frame while a map is loaded again, one with frames and one without: 75. A flight on
  # its curve, a movie of two seconds, the followed picture and the map's own: 47
  $here/regress.sh $out/regress mac lesson_check reload_map reload_map_sticks replay_smooth_scene replay_movie spectator_order \
    thumbnail | grep -E "^regress [a-z_]+( errors)?: .*(PASS|FAIL|NO VERDICT)" | tee -a $out/summary.txt
  for name in reload_map reload_map_sticks; do
    grep -h "^RELOAD MAP .*longest frame" $out/regress/$name/log.txt | sed "s/^/$name: /" | tee -a $out/summary.txt
  done
  # A frame of each fractal. "not drawn" is one with no fractal in it: over some 10 ms, something else holds the frames
  # (24 December: 25 to 28), and none of these lines is to be trusted
  time_them() {
    say "the fractals' frames, $1:"
    GODOT_PROJECT=$2/godot flown time_$1 --disable-vsync --resolution 1280x720 -- --map=res://maps/menger.march.json --drone \
      --test=res://tests/march_time.gd --maps=${(j:,:)@[3,-1]}
    grep -hE "^XR MARCH|ERROR" $out/time_$1/log.txt | tee -a $out/summary.txt
  }
  if [[ -n $main ]]; then
    maps_into $main $fractals
    time_them main $main $fractals
  fi
  time_them group $group $fractals $boxes
fi
bad=$(grep -cE 'FAIL|NO VERDICT|[1-9][0-9]* errors|ERROR' $out/summary.txt)
say "GROUP 2 DONE, $part: $bad lines to look at"
(( bad == 0 ))
