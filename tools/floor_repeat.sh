#!/bin/zsh
# floor_repeat.sh <out folder> <runs> map...: the battery's floor dive (30 s at 3 heights a second, the floor alone)
# flown <runs> times on each map, for what changes only in some dives: the battery flies it once a map, and a backdrop
# flip in 2 or 3 dives of 8 (the smooth Penrose monkey's, 14 December 2026) passed it. Per run its changes over 1% of
# the picture in a frame (the view's motion taken out: tests/xr_loops.gd's "pops") with their frames and loops; per
# map, the runs with a change over 2% (BIG). The daily suite runs it on the maps a floor or frames change can reach.
#   tools/floor_repeat.sh /tmp/floor_repeat 8 monkey_penrose_smooth darb_torus_smooth_frames
#   EXTRA="--built-floor" tools/floor_repeat.sh ...      (more switches for every run)
#   EXTRA="--build-slow=4 --pop-stats" tools/floor_repeat.sh ...   (the builders' work 4 times as slow, as the headset's
#       processor: the jumps of late builds, which a quiet Mac shows in none of 16 dives, in 2 of 8; each jump's stats)
here=${0:A:h}
out=${1:?the folder for its output}
runs=${2:?how many runs a map}
shift 2
mkdir -p $out
: > $out/summary.txt
say() { print -r -- "$*" | tee -a $out/summary.txt }
# (the progress bar's steps, tools/progress.sh: a dive a map a run, timed by its map)
source $here/progress.sh
progress_begin "Floor dives" $(for map in "$@"; do repeat $runs print -r -- $map; done)
for map in "$@"; do
  big=0
  for r in $(seq 1 $runs); do
    dir=$out/${map}_$r
    rm -rf $dir; mkdir -p $dir
    progress_step $map
    timeout 200 $here/godot_test.sh $dir --resolution 1280x720 -- --map=res://maps/$map.json --window --test=res://tests/xr_loops.gd --autopilot=50 --dive=3 --span=30 --quit-after --only=floor --profile=user://test_profile_macbattery.json ${=EXTRA} > /dev/null 2>&1
    log=$dir/log.txt
    still=$(grep -oE 'XR LOOPS STILL: [0-9]+ pops in [0-9]+ frames' $log | sed 's/XR LOOPS STILL: //')
    most=$(grep -oE 'the most in a frame [0-9.]+' $log | grep -oE '[0-9.]+$')
    pops=$(grep -E "XR LOOPS pop [0-9]+:" $log | sed -E 's/.*changed ([0-9.]+) of the picture in a frame.*: frame ([0-9]+) .*loops ([0-9]+).*/\1@F\2(L\3)/' | tr '\n' ' ')
    (( ${most:-0} > 0.02 )) && big=$((big + 1))
    # (a flight that stopped: tools/godot_test.sh sampled its threads into stuck.txt)
    grep -q 'GODOT_TEST STUCK' $log && pops="STUCK, its threads in $dir/stuck.txt $pops"
    say "$map $r: ${still:-NO RESULT}, the most ${most:--} | $pops"
  done
  say "$map: $big of $runs runs with a change over 2% of the picture$( (( big )) && print ' BIG')"
done
