#!/bin/zsh
# quest_battery.sh <out folder> [map ...]: the flight tests that run on the Mac, run IN the headset (tools/quest_test.sh
# for each), on each map (default: the Mac battery's thirteen: the headset's CPU builds a floor and frames much more
# slowly than the Mac's, and what only shows with a build still under way never does on the Mac; some twelve minutes a
# map, two and a half hours for them all). The user's own profile is copied to a test profile first (their Detail, Clip Start...: the test never
# writes theirs). Per map:
#   order  tests/floor_order.gd     the floor's levels drawn finest first, through a dive (ORDER PASS/FAIL)
#   level  tests/surface_level.gd   the map's own surface drawn where the drone's height says (LEVEL PASS/FAIL)
#   hover  tests/hover_flicker.gd   a still drone's picture holds still, and how long the frames' pieces take to come
#   loops  tests/xr_loops.gd        a 60 s autopilot dive: pictures that jump outside a loop or recenter (flicker)
#   fast   tests/xr_loops.gd        30 s at 16 heights a second, the pilot's fastest: the flight's own log read
#                                   (tools/flight_report.py: frames a second, the floor and the frames behind), and
#                                   on a map with frames the device's ceiling they began with (CEILING FAIL if it isn't
#                                   main.gd's headset's: the headset once began at the screen's, 16 December 2026)
#   faster tests/xr_loops.gd        the same at 32, twice the pilot's fastest
#   pilot  tools/flights.sh replay  the pilot's own flights on the map (the two newest, the busiest 120 s of each) followed
#                                   again in the headset, beside the flight's own numbers, then at twice the speed
#   fastpic tests/xr_loops.gd       the fast dive again with only the floor drawn and its picture read: the frames
#                                   with under a fifth of the usual pattern, a floor gone flat or black in the
#                                   headset alone, whose CPU builds and uploads several times slower than a Mac's
#                                   (FASTPIC PASS under 1% of them; the picture's reading halves this run's rate)
#   yoyo   tests/xr_yoyo.gd         three dives and climbs back to the top: long frames on the way back up
# (fast and faster draw no second view: their rates are the headset's own)
# with the headset's frame rate through each (the VrApi lines; the hover and loops tests draw the view a second time
# offscreen each frame to compare pictures, so their rates are about half of the headset's own). <out>/summary.txt is the table. The headset must be
# unlocked and held (tools/quest_hold.sh on). It's left stopped, its test profile removed.
#   tools/quest_battery.sh /tmp/battery knot_smooth darb_torus_smooth_frames
A=~/Library/Android/sdk/platform-tools/adb
P=org.eternaltide.flight
here=${0:A:h}
out=${1:?the folder for its output}
shift
mkdir -p $out
maps=("$@")
(( $# )) || maps=(knot_smooth monkey_smooth monkey_triangles_smooth monkey_penrose_smooth darb_torus_frames darb_torus_smooth_frames darb_sphere_frames darb_torus torus_strapwork ico_triangles plane_2x2_strapwork plane_2x2_triangles plane_penrose_frames)
$A shell "run-as $P cp files/profile.json files/test_profile_battery.json"
: > $out/summary.txt
say() { print -r -- "$*" | tee -a $out/summary.txt }
# Godot's errors in a test's log (the app's logcat), a line of their own that FAILs (tools/mac_battery.sh's errors())
errors() {
  local log=$1 what=$2 count
  count=$(grep -cE 'godot *: (ERROR|SCRIPT ERROR|USER ERROR)' $log 2>/dev/null)
  # (a surface map's drone that never had auto scale: its flight never made or never started, the drone growing as
  # it dives, battery 31's darb_torus; every stats line saying so)
  # (a crash, whose words are the system's or Godot's: one after its result was none's to say, till 25 December 2026)
  grep -qE 'Fatal signal|Program crashed with signal' $log 2>/dev/null && say "$what ended: FAIL ($(grep -m1 -oE '(Fatal signal|Program crashed with signal).*' $log | cut -c1-140))"
  local on=$(grep -c 'auto scale on' $log 2>/dev/null) off=$(grep -c 'auto scale off' $log 2>/dev/null)
  (( ${off:-0} > 0 && ${on:-0} == 0 )) && say "$what no flight: auto scale off all through ($(grep -m1 -oE 'auto scale off[^,]*' $log)) FAIL"
  # (the app's own warnings that say a part of it failed: a build, the giant levels' windows; said, not raised, so
  # the errors above never counted them: 2 in battery 29)
  local failed=$(grep -E 'godot *: WARNING: Er' $log 2>/dev/null | grep -ci 'fail')
  (( ${failed:-0} > 0 )) && say "$what failed: $failed of the app's warnings say a part failed FAIL (the most: $(grep -E 'godot *: WARNING: Er' $log | grep -i 'fail' | sed -E 's/^.*WARNING: //; s/[0-9]+/N/g' | sort | uniq -c | sort -rn | head -1 | sed 's/^ *//' | cut -c1-120))"
  (( ${count:-0} > 0 )) && say "$what errors: $count of Godot's in its log FAIL (the most: $(grep -oE 'godot *: (ERROR|SCRIPT ERROR|USER ERROR).*' $log | sed -E 's/^godot *: //' | sort | uniq -c | sort -rn | head -1 | sed 's/^ *//' | cut -c1-120))"
}
say "headset battery $(date '+%Y-%m-%d %H:%M'), maps: ${maps[*]}"
# (the settings it flies with: the user's own, copied above, so its frame rates compare only with a battery's that had
# the same: the battery of 16 December 2026 ran with Antialiasing 4x the user had left on, every map's least frame rate
# lower, and nothing said why)
say "headset settings: $($A exec-out run-as $P cat files/test_profile_battery.json | python3 -c 'import json, sys; app = json.load(sys.stdin).get("app", {}); print(", ".join(f"{k} {app[k]}" for k in sorted(app) if k in ("detail", "piece_px", "far_arches", "view_reach", "quest_foveation", "quest_antialiasing", "fog")))' 2>/dev/null)"
fps() {  # the headset's frame rate through a run: mean and least a second (the first 15 s, loading, left out)
  sed -n 's/.*FPS=\([0-9]*\)\/.*/\1/p' $1/vrapi.txt | tail -n +16 | awk 'BEGIN{m=999} {s+=$1; n++; if ($1<m) m=$1} END{ if (n) printf "fps %.0f (least %d)", s/n, m; else printf "fps ?" }'
}
# PILOTS_ONLY=1: only the pilot's own flights followed again (the Earth, the spheres, the fractals, the scene maps:
# tools/mac_battery.sh's PILOTS_ONLY)
[[ -n ${PILOTS_ONLY:-} ]] && tests=() || tests=("order --test=res://tests/floor_order.gd --speed=0.03 --frames=1500|150" \
         "level --test=res://tests/surface_level.gd --speed=0.05 --frames=1500|150" \
         "hover --test=res://tests/hover_flicker.gd --hover=15|180" \
         "loops --test=res://tests/xr_loops.gd --dive --span=60|100" \
         "fast --test=res://tests/xr_loops.gd --light --dive=16 --span=30 --flight-log|80" \
         "faster --test=res://tests/xr_loops.gd --light --dive=32 --span=30 --flight-log|80" \
         "fastpic --test=res://tests/xr_loops.gd --dive=16 --span=20 --only=floor|70" \
         "yoyo --test=res://tests/xr_yoyo.gd --flight-log|120")
# The progress bar's steps (tools/progress.sh): each map's tests, then its pilot's two newest flights again, twice each
source $here/progress.sh
steps=()
for map in $maps; do
  steps+=(${tests%% *})
  for flight in ${here:h}/flights/*/*_$map.jsonl(Nom[1,2]); do steps+=(pilot pilot2); done
done
progress_begin "Quest battery" $steps
# A flight followed again, by what flights.sh said of it: its frames a second, or why it's none
again() { { grep '^REPLAY FAIL' $1 || grep 'frames a second' $1 | sed -n 2p } | sed 's/^ *//' | cut -c1-230 }
for map in $maps; do
  mkdir -p $out/$map
  for t in $tests; do
    name=${t%% *}; progress_step $name; rest=${t#* }; args=${rest%|*}; limit=${rest#*|}
    dir=$out/$map/$name
    rm -rf $dir
    mkdir -p $out/$map
    before=$($A shell "run-as $P ls files/flights" | tr -d '\r' | sort | tail -1)
    $here/quest_test.sh $dir $limit --map=res://maps/$map.json ${=args} --profile=user://test_profile_battery.json > $dir.run 2>&1
    log=$dir/all.txt
    # (a test's own flight log taken and removed: never the flight before it, which is the pilot's)
    after=$($A shell "run-as $P ls files/flights" | tr -d '\r' | sort | tail -1)
    if [[ $args == *--flight-log* && -n $after && $after != $before ]]; then
      $A shell am force-stop $P
      $A exec-out run-as $P cat files/flights/$after > $dir/flight.jsonl
      $A shell "run-as $P rm -f files/flights/$after"
    fi
    # (each test's line from its own log alone, as mac_battery.sh's)
    line=
    case $name in
      order) line=$(grep -E "ORDER [0-9]+ frames|ORDER (PASS|FAIL)" $log | sed 's/^.*godot *: //' | tr '\n' ' ');;
      # (three dives and climbs back: the battery flew only dives till 14 December 2026)
      yoyo) line=$(grep -E "godot *: YOYO (PASS|FAIL)" $log | sed 's/^.*godot *: //' | tr '\n' ' ');;
      level) line=$(grep -E "LEVEL [0-9]+ frames|LEVEL the floor|LEVEL (PASS|FAIL)" $log | sed 's/^.*godot *: //' | tr '\n' ' ');;
      hover) line=$(grep -E "HOVER (the frames|[0-9]+ frames|PASS|FAIL)" $log | sed 's/^.*godot *: //' | tr '\n' ' ');;
      loops) events=$(grep -c "XR LOOPS event" $log); jumps=$(grep -c "the picture jumped" $log)
             lone=$(grep -cE "XR LOOPS +jump [0-9]+: lone" $log)
             still=$(grep -oE "XR LOOPS STILL: [0-9]+ pops in [0-9]+ frames" $log | sed 's/XR LOOPS STILL: //')
             most=$(grep -oE "the most in a frame [0-9.]+" $log | grep -oE "[0-9.]+$")
             # (the jumps count the view's own motion too: the pops are what the map did, as in mac_battery.sh's line)
             grep -q "XR LOOPS DONE" $log && line="$events loop/recenter events, $jumps picture jumps outside them, $lone lone; the view's motion taken out: ${still:-no still view}, the most ${most:--} of the picture";;
      fast|faster) line=$(python3 $here/flight_report.py $dir/flight.jsonl 2>/dev/null | grep -m1 "frames a second" | sed 's/^ *//' | cut -c1-260)
             ceiling=$(grep -m1 -oE "ceiling at the start [0-9.]+k pieces, reach [0-9.inf]+ cells" $dir/flight.jsonl 2>/dev/null)
             if [[ $name == fast && -n $ceiling ]]; then
               want="ceiling at the start $(sed -nE 's/^const PIECES_MOST_HEADSET := ([0-9.]+)$/\1/p' $here/../godot/main.gd)k pieces, reach $(sed -nE 's/^const REACH_MOST_HEADSET := ([0-9.]+)$/\1/p' $here/../godot/main.gd) cells"
               [[ $ceiling == $want ]] && line="$line; $ceiling" || line="$line; $ceiling CEILING FAIL (want $want)"
             fi;;
      fastpic)
             flat=$(grep -oE "XR LOOPS FLAT: .*" $log | sed 's/XR LOOPS FLAT: //')
             under=$(print -r -- $flat | sed -nE 's/.*, ([0-9]+) with under a fifth.*/\1/p'); of=$(print -r -- $flat | sed -nE 's/^[0-9]+ of ([0-9]+) frames.*/\1/p')
             [[ -n $flat ]] && line="$flat FASTPIC $( (( ${under:-0} * 100 <= ${of:-1} )) && print PASS || print FAIL)";;
    esac
    [[ -z $line ]] && line="NO RESULT (timed out, or the app didn't start: $(grep -m1 -E 'SCRIPT ERROR|ERROR' $log | sed 's/^.*godot *: //' | cut -c1-100))"
    say "$map $name: $line | $(fps $dir)"
    errors $dir/all.txt "$map $name"
  done
  n=0
  flights=(${here:h}/flights/*/*_$map.jsonl(Nom[1,2]))   # (the two newest; none on a map the pilot hasn't flown)
  for flight in $flights; do
    n=$(( n + 1 ))
    progress_step pilot
    $here/flights.sh replay $flight quest $out/$map/pilot_$n 120 > $out/$map/pilot_$n.txt 2>&1
    say "$map pilot ${flight:t:r}: flown $(grep -m1 'frames a second' $out/$map/pilot_$n.txt | sed 's/^ *//' | cut -c1-230)"
    say "$map pilot ${flight:t:r}: again (its busiest 120 s) $(again $out/$map/pilot_$n.txt)"
    progress_step pilot2
    $here/flights.sh replay $flight quest $out/$map/pilot2_$n 120 2 > $out/$map/pilot2_$n.txt 2>&1
    say "$map pilot ${flight:t:r}: again at twice the speed $(again $out/$map/pilot2_$n.txt)"
    errors $out/$map/pilot_$n/all.txt "$map pilot ${flight:t:r} again"
    errors $out/$map/pilot2_$n/all.txt "$map pilot ${flight:t:r} at twice the speed"
  done
done
$A shell am force-stop $P
$A shell "run-as $P rm -rf files/test_profile_battery.json files/test_profile_battery.json.last files/test_profile_battery_thumbnails"
say "battery done"
