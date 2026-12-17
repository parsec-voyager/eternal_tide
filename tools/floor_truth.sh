#!/bin/zsh
# floor_truth.sh <out folder> <map> <recorded flight> <seconds>...: whether the build-free floor draws what the built
# one does, not only steadily. The change tests (tests/xr_loops.gd's pops) see a floor that's wrong but steady as
# right, and a change can't say which side of it was wrong (the smooth maps' slow dive, 14 December 2026: the picture
# dark, then a bar's gold over most of it). Each moment of a recorded flight (main.gd's --record-state, or a flight's
# log) held till its builds are in (SETTLE s, 4 by default), its floor drawn alone both ways (tests/replay_shots.gd,
# --built-floor the second time), and the share of pixels apart (tools/png_diff.py). Small where both are right: a
# few hundredths from cells drawn as a patch or as a build's polygons.
#   tools/floor_truth.sh /tmp/truth monkey_triangles_smooth /tmp/dive.jsonl 4.0 4.2 4.4
# FREE_EXTRA, BUILT_EXTRA: more switches for the build-free side or the built one (FREE_EXTRA=--stencil-floor).
# FROM=<s>: the replay started there and flown to each moment (0: the whole flight), so what the floor kept from
# before (a near cut cut hundreds of heights back) is in its picture; by default each moment is started at, fresh.
# Flown from before, a replay can land on another state (its recenters are the frames' timing: one run at height 6.5
# after 5, the next at 5.6 after 6, 27% apart), so the two pictures are held against each other only where their
# stats agree (the world's level, loops, recenters, height): else STATES APART.
here=${0:A:h}
out=${1:?the folder for its output}
map=${2:?the map}
flight=${3:?the recorded flight}
shift 3
mkdir -p $out
: > $out/summary.txt
say() { print -r -- "$*" | tee -a $out/summary.txt }
user_dir="$HOME/Library/Application Support/Godot/app_userdata/Eternal Tide Drone Sim"
for t in "$@"; do
  for mode in free built; do
    dir=$out/${mode}_$t
    rm -rf $dir; mkdir -p $dir
    # (FREE_EXTRA, BUILT_EXTRA: switches for one side alone, a trial's against the floor as it was)
    if [[ $mode == built ]]; then extra=(--built-floor ${=BUILT_EXTRA:-}); else extra=(${=FREE_EXTRA:-}); fi
    # (--no-link: the file alone is followed, never a pilot that's flying)
    timeout 150 $here/godot_test.sh $dir --resolution 1280x720 -- --map=res://maps/$map.json --window --spectator --no-link --replay-state=$flight --replay-from=${FROM:-$t} --replay-hold=$t --settle=${SETTLE:-4} --test=res://tests/replay_shots.gd --at=$t --shots=$dir --only=floor $extra --profile=user://test_profile_truth.json > $dir.run 2>&1
    rm -rf "$user_dir/test_profile_truth.json" "$user_dir/test_profile_truth_thumbnails"
  done
  shot=shot_$(printf '%.1f' $t).png
  state() { grep -m1 -oE 'REPLAY SHOT [0-9.]+ s: n [0-9]+ \([0-9]+ loops, [0-9]+ recenters\), height [0-9.e+-]+' $1/log.txt }
  if [[ $(state $out/free_$t) != $(state $out/built_$t) ]]; then
    say "$map at $t s: STATES APART ($(state $out/free_$t | sed 's/^.*: //') against $(state $out/built_$t | sed 's/^.*: //'))"
  elif [[ -f $out/free_$t/$shot && -f $out/built_$t/$shot ]]; then
    say "$map at $t s: $(python3 $here/png_diff.py --block=8 --skip-top=90 $out/free_$t/$shot $out/built_$t/$shot)"
  else
    say "$map at $t s: NO PICTURE ($(ls $out/free_$t $out/built_$t 2>/dev/null | grep -c png) of 2)"
  fi
done
