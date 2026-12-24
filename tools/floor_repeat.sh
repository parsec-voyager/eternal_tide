#!/bin/zsh
# floor_repeat.sh <out folder> <runs> map...: the battery's floor dive (30 s at 3 heights a second, the floor alone)
# flown <runs> times on each map, for what changes only in some dives: the battery flies it once a map, and a backdrop
# flip in 2 or 3 dives of 8 (the smooth Penrose monkey's, 14 December 2026) passed it. Per run its changes over 1% of
# the picture in a frame (the view's motion taken out: tests/xr_loops.gd's "pops") with their frames and loops; per
# map, the runs with a change over 2% (BIG). The daily suite runs it on the maps a floor or frames change can reach.
#   tools/floor_repeat.sh /tmp/floor_repeat 8 monkey_penrose_smooth darb_torus_smooth_frames
#   EXTRA="--built-floor" tools/floor_repeat.sh ...      (more switches for every run)
#   EXTRA="--pop-stats" tools/floor_repeat.sh ...        (each jump's stats, the frame before and after)
#   EXTRA="--from=0.3" tools/floor_repeat.sh ...         (a dive's first 3 seconds counted too: levels landing late)
# The builders' work is flown SLOW times as long (--build-slow, 4 by default: the headset's processor against the
# Mac's), so a jump from a build that lands late doesn't hang on how busy the Mac is: quiet, the triangles monkey
# jumped in none of 16 dives, busy in one of four, and a count taken one way was held against one taken the other
# (19 December 2026). SLOW=1 flies the Mac as it is; the summary's first line says which, and two runs are compared
# only at the same. Each run's line ends with how many loops old the floor's levels drawn were (XR LOOPS AGE: on
# average, and each frame's oldest on average), and each map's with their means over its runs: some 3 dives in 10
# have a pop, so a count of 8 tells little of a change to the builders' lag, where the age is read every frame.
here=${0:A:h}
out=${1:?the folder for its output}
runs=${2:?how many runs a map}
shift 2
mkdir -p $out
: > $out/summary.txt
say() { print -r -- "$*" | tee -a $out/summary.txt }
slow=${SLOW:-4}
say "floor dives $(date '+%Y-%m-%d %H:%M'), builds x$slow slow, $(git -C ${here:h} log --oneline -1 | cut -c1-60)"
# (the progress bar's steps, tools/progress.sh: a dive a map a run, timed by its map)
source $here/progress.sh
progress_begin "Floor dives" $(for map in "$@"; do repeat $runs print -r -- $map; done)
for map in "$@"; do
  big=0
  ages=()
  for r in $(seq 1 $runs); do
    dir=$out/${map}_$r
    rm -rf $dir; mkdir -p $dir
    progress_step $map
    timeout 200 $here/godot_test.sh $dir --resolution 1280x720 -- --map=res://maps/$map.json --window --test=res://tests/xr_loops.gd --autopilot=50 --dive=3 --span=30 --quit-after --only=floor --build-slow=$slow --profile=user://test_profile_macbattery.json ${=EXTRA} > /dev/null 2>&1
    log=$dir/log.txt
    still=$(grep -oE 'XR LOOPS STILL: [0-9]+ pops in [0-9]+ frames' $log | sed 's/XR LOOPS STILL: //')
    most=$(grep -oE 'the most in a frame [0-9.]+' $log | grep -oE '[0-9.]+$')
    pops=$(grep -E "XR LOOPS pop [0-9]+:" $log | sed -E 's/.*changed ([0-9.]+) of the picture in a frame.*: frame ([0-9]+) .*loops ([0-9]+).*/\1@F\2(L\3)/' | tr '\n' ' ')
    (( ${most:-0} > 0.02 )) && big=$((big + 1))
    # (a flight that stopped: tools/godot_test.sh sampled its threads into stuck.txt)
    grep -q 'GODOT_TEST STUCK' $log && pops="STUCK, its threads in $dir/stuck.txt $pops"
    # (the levels' age: on average, and each frame's oldest on average)
    age=$(grep -oE "XR LOOPS AGE: the floor's levels drawn -?[0-9.]+ loops old on average, each frame's oldest -?[0-9.]+" $log | grep -oE -- '-?[0-9.]+' | tr '\n' ' ')
    [[ -n $age ]] && ages+=("$age")
    say "$map $r: ${still:-NO RESULT}, the most ${most:--} | $pops${age:+| age ${age% }}"
  done
  # (the age's means over the runs)
  mean=$( (( ${#ages} )) && print -l -- $ages | awk '{a += $1; o += $2} END {printf "; levels drawn %.2f loops old on average, each frame'"'"'s oldest %.2f", a / NR, o / NR}')
  say "$map: $big of $runs runs with a change over 2% of the picture$( (( big )) && print ' BIG')$mean"
done
