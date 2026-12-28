#!/bin/zsh
# mac_battery.sh <out folder> [map ...]: the headset battery's flight tests (tools/quest_battery.sh) run on the Mac,
# on every smooth and Darb map by default, so a change is tried on all of them and not only the map being touched
# (the floor not keeping up with a dive on darb_torus_smooth_frames went unseen for weeks because no test ran there).
# Per map, windowed and kept out of the way (tools/godot_test.sh):
#   order  tests/floor_order.gd     the floor's levels drawn finest first, through a dive (ORDER PASS/FAIL)
#   level  tests/surface_level.gd   the map's own surface drawn where the drone's height says (LEVEL PASS/FAIL)
#   hover  tests/hover_flicker.gd   a still drone's picture holds still, and how long the frames' pieces take to come
#   loops  tests/xr_loops.gd        a 60 s autopilot dive: pictures that jump outside a loop or recenter
#                                   and pops (the map changing over 1% of the picture in a frame, its still view)
#   floor  tests/xr_loops.gd        a 30 s dive at 3 heights a second, the frames hidden: the floor's own pops (a coarse
#                                   level's bars over a finer one's design: the levels' order in depth)
#   fast   tests/xr_loops.gd        20 s at 16 heights a second, the pilot's fastest (8 to 35 levels a second by the
#                                   map), the frames hidden: the frames with under a fifth of the flight's usual
#                                   pattern, a floor gone flat or black (FAST PASS under 1% of them and the
#                                   median no less than 0.6 of the slow dive's, else FAIL)
#   faster tests/xr_loops.gd        the same at 32, twice the pilot's fastest: what breaks next
#   yoyo   tests/xr_yoyo.gd         three dives and climbs back to the top: long frames on the way back up (YOYO
#                                   PASS/FAIL; the batteries flew only dives till 14 December 2026)
#   hsyoyo tests/xr_yoyo.gd         the same with the headset's frames settings (Plainer Far Frames' 14 px, its
#                                   ceiling and reach cap, View Reach off: --frames-lod --pieces-most --reach-most
#                                   --view-reach=off), and the frames' reach share least and budget changes most in
#                                   its first 10 s: the Mac's battery flew only the screen's, and two headset bugs of
#                                   16 December showed only there (its first builds at 0.30 of the reach, a build's
#                                   detail for the eye's height when asked)
#   pilot  tools/flights.sh replay  the pilot's own flights on the map (flights/quest and flights/mac, the two
#                                   newest, the busiest 120 s of each) followed again: frames a second, and how long the floor
#                                   and the frames were behind, beside the flight's own (tools/flight_report.py);
#                                   and again at twice the pilot's speed, every dive, climb and turn of theirs
# The first five fly a test's idea of a flight; the last three are how the pilot flies and past it. Until 11 December
# 2026 there were only the five, none over 3 heights a second, and a floor that was blank in every fast dive of the
# pilot's passed them all.
# <out>/summary.txt is the table; a map's own lines in <out>/<map>/<test>/log.txt. Some four minutes a map, and
# two more a flight of the pilot's.
# A test whose window was brought forward or resized while it ran (main.gd's WATCHED lines) is marked: what it
# passes or fails stands (the pictures read are a small view of their own), its frame rates don't.
#   tools/mac_battery.sh /tmp/mac_battery knot_smooth darb_torus_smooth_frames
here=${0:A:h}
out=${1:?the folder for its output}
shift
mkdir -p $out
maps=("$@")
(( $# )) || maps=(knot_smooth monkey_smooth monkey_triangles_smooth monkey_penrose_smooth darb_torus_frames darb_torus_smooth_frames darb_sphere_frames darb_torus torus_strapwork ico_triangles plane_2x2_strapwork plane_2x2_triangles plane_penrose_frames)
: > $out/summary.txt
say() { print -r -- "$*" | tee -a $out/summary.txt }
user_dir="$HOME/Library/Application Support/Godot/app_userdata/Eternal Tide Drone Sim"
# Godot's errors in a test's log, a line of their own that FAILs: a test passed by its own measure with Godot saying
# something was wrong all through it is no pass (battery 29, 14 December 2026: 65 passes, and 41,151 lines of
# "Condition !v.is_finite()" in five of its logs, a cells map's floor placing levels at no number)
errors() {
  local log=$1 what=$2 count
  count=$(grep -cE '^(ERROR|SCRIPT ERROR|USER ERROR)' $log 2>/dev/null)
  # (a surface map's drone that never had auto scale: its flight never made or never started, the drone growing as
  # it dives, battery 31's darb_torus; every stats line saying so)
  # (how it ended, if it didn't close by itself: tools/godot_test.sh's last line. A crash after its result was none's to
  # say, till 25 December 2026)
  grep -q '^GODOT_TEST' $log 2>/dev/null && say "$what ended: FAIL ($(grep -m1 '^GODOT_TEST' $log | cut -c1-140))"
  local on=$(grep -c 'auto scale on' $log 2>/dev/null) off=$(grep -c 'auto scale off' $log 2>/dev/null)
  (( ${off:-0} > 0 && ${on:-0} == 0 )) && say "$what no flight: auto scale off all through ($(grep -m1 -oE 'auto scale off[^,]*' $log)) FAIL"
  # (the app's own warnings that say a part of it failed: a build, the giant levels' windows; said, not raised, so
  # the errors above never counted them: 2 in battery 29)
  local failed=$(grep -E '^WARNING: Er' $log 2>/dev/null | grep -ci 'fail')
  (( ${failed:-0} > 0 )) && say "$what failed: $failed of the app's warnings say a part failed FAIL (the most: $(grep -E '^WARNING: Er' $log | grep -i 'fail' | sed -E 's/^.*WARNING: //; s/[0-9]+/N/g' | sort | uniq -c | sort -rn | head -1 | sed 's/^ *//' | cut -c1-120))"
  (( ${count:-0} > 0 )) && say "$what errors: $count of Godot's in its log FAIL (the most: $(grep -E '^(ERROR|SCRIPT ERROR|USER ERROR)' $log | sort | uniq -c | sort -rn | head -1 | sed 's/^ *//' | cut -c1-120))"
}
say "mac battery $(date '+%Y-%m-%d %H:%M'), maps: ${maps[*]}"
# PILOTS_ONLY=1: only the pilot's own flights followed again, for the maps the tests above don't fit (the Earth, the
# spheres, the fractals, the scene maps): the daily suite's second part, `PILOTS_ONLY=1 tools/mac_battery.sh <out>
# sphere_penrose_frames darb_sphere sphere_cube_sierpinski_planet.sphere gem_galaxy.fractal r6c_looper.scene
# r6c_configs.scene torus_3x3` (the batteries flew 13 of 37 maps till 15 December 2026)
[[ -n ${PILOTS_ONLY:-} ]] && tests=() || tests=("order --test=res://tests/floor_order.gd --speed=0.03 --frames=1500" \
         "level --test=res://tests/surface_level.gd --speed=0.05 --frames=1500" \
         "hover --test=res://tests/hover_flicker.gd --hover=15 --quit-after" \
         "loops --test=res://tests/xr_loops.gd --autopilot=70 --dive=0.3 --span=60 --quit-after" \
         "floor --test=res://tests/xr_loops.gd --autopilot=50 --dive=3 --span=30 --quit-after --only=floor" \
         "fast --test=res://tests/xr_loops.gd --autopilot=50 --dive=16 --span=20 --quit-after --only=floor" \
         "faster --test=res://tests/xr_loops.gd --autopilot=50 --dive=32 --span=20 --quit-after --only=floor" \
         "yoyo --test=res://tests/xr_yoyo.gd --flight-log" \
         "hsyoyo --test=res://tests/xr_yoyo.gd --flight-log --frames-lod=14 --pieces-most=11.8 --reach-most=9.8 --view-reach=off")
# The progress bar's steps (tools/progress.sh): each map's tests, then its pilot's two newest flights again, twice each
source $here/progress.sh
steps=()
for map in $maps; do
  steps+=(${tests%% *})
  for flight in ${here:h}/flights/*/*_$map.jsonl(Nom[1,2]); do steps+=(pilot pilot2); done
done
progress_begin "Mac battery" $steps
# A flight followed again, by what flights.sh said of it: its frames a second, or why it's none
again() { { grep '^REPLAY FAIL' $1 || grep 'frames a second' $1 | sed -n 2p } | sed 's/^ *//' | cut -c1-230 }
for map in $maps; do
  mkdir -p $out/$map
  for t in $tests; do
    name=${t%% *}; progress_step $name; args=${t#* }
    dir=$out/$map/$name
    rm -rf $dir; mkdir -p $dir
    flights_before=("$user_dir"/flights/*(N))
    timeout 200 $here/godot_test.sh $dir --resolution 1280x720 -- --map=res://maps/$map.json --window ${=args} --profile=user://test_profile_macbattery.json > /dev/null 2>&1
    log=$dir/log.txt
    # (a test's own flight log, --flight-log's, moved into its folder: the Mac's flights are the pilot's)
    for flight in "$user_dir"/flights/*(N); do
      (( ${flights_before[(Ie)$flight]} )) || mv "$flight" $dir/
    done
    # (each test's line from its own log alone: left from the test before, a fast dive with no result printed the
    # floor test's line as its own, and one built from counts read a run that never started as a clean one: the
    # review of 18 December 2026)
    line=
    case $name in
      order) line=$(grep -E "ORDER [0-9]+ frames|ORDER (PASS|FAIL)" $log | tr '\n' ' ');;
      # (a dive and a climb back, three times: the batteries' other tests only dive, 14 December 2026)
      yoyo) line=$(grep -E "^YOYO (PASS|FAIL)" $log | tr '\n' ' ');;
      # (and from its flight log the frames' start: a map's first builds at their device's reach, the budget settled)
      hsyoyo) start=$(python3 - $dir/*.jsonl(N[1]) <<'PY'
import json, re, sys
shares, changes = [], []
for line in open(sys.argv[1]) if len(sys.argv) > 1 else []:
    try:
        r = json.loads(line)
    except ValueError:
        continue
    if r.get('s', 99) > 10 or 'stats' not in r:
        continue
    # (no "reach x" in the stats: the budget cuts nothing, the whole reach; no "changes" then either)
    m = re.search(r'reach x([0-9.]+)', r['stats']); shares += [float(m.group(1)) if m else 1.0]
    m = re.search(r'(\d+) changes', r['stats']); changes += [int(m.group(1)) if m else 0]
print(f"the first 10 s: reach share least {min(shares) if shares else '-'}, budget changes most {max(changes) if changes else '-'}")
PY
)
             line=$(grep -E "^YOYO (PASS|FAIL)" $log | tr '\n' ' ')
             [[ -n $line ]] && line="$line| $start";;
      level) line=$(grep -E "^LEVEL (the surface|the floor|[0-9]+ frames|PASS|FAIL)" $log | tr '\n' ' ');;
      hover) line=$(grep -E "HOVER (the frames|[0-9]+ frames|PASS|FAIL)" $log | tr '\n' ' ');;
      floor) slow=$(grep -oE "XR LOOPS FLAT: .*" $log | sed -nE 's/.*the median ([0-9.]+).*/\1/p')
             grep -q "XR LOOPS DONE" $log && line="a fast dive, the floor alone: $(grep -oE 'XR LOOPS STILL: [0-9]+ pops in [0-9]+ frames' $log | sed 's/XR LOOPS STILL: //'), $(grep -oE '[0-9]+ of them at a loop or recenter' $log), the most $(grep -oE 'the most in a frame [0-9.]+' $log | grep -oE '[0-9.]+$') of the picture";;
      fast|faster)
             flat=$(grep -oE "XR LOOPS FLAT: .*" $log | sed 's/XR LOOPS FLAT: //')
             under=$(print -r -- $flat | sed -nE 's/.*, ([0-9]+) with under a fifth.*/\1/p'); of=$(print -r -- $flat | sed -nE 's/^[0-9]+ of ([0-9]+) frames.*/\1/p')
             loops=$(grep -oE "loops [0-9]+, recenters" $log | tail -1 | grep -oE "[0-9]+")
             median=$(print -r -- $flat | sed -nE 's/.*the median ([0-9.]+).*/\1/p')
             # (and against the slow dive's pattern: a floor thin all the way down has no frame under its own median)
             ok=$(( ${under:-0} * 100 <= ${of:-1} && ${median:-0} >= 0.6 * ${slow:-0} ))
             [[ -n $flat ]] && line="${loops:-?} loops in 20 s; $flat; the slow dive's median ${slow:-?} ${(U)name} $( (( ok )) && print PASS || print FAIL)";;
      loops) events=$(grep -c "XR LOOPS event" $log); jumps=$(grep -c "the picture jumped" $log)
             lone=$(grep -cE "XR LOOPS +jump [0-9]+: lone" $log)
             still=$(grep -oE "XR LOOPS STILL: [0-9]+ pops in [0-9]+ frames" $log | sed 's/XR LOOPS STILL: //')
             most=$(grep -oE "the most in a frame [0-9.]+" $log | grep -oE "[0-9.]+$")
             grep -q "XR LOOPS DONE" $log && line="$events loop/recenter events, $jumps picture jumps outside them, $lone lone; the view's motion taken out: ${still:-no still view}, the most ${most:--} of the picture";;
    esac
    [[ -z $line ]] && line="NO RESULT ($(grep -m1 -E 'SCRIPT ERROR|ERROR' $log | cut -c1-100))"
    grep -q 'GODOT_TEST STUCK' $log && line="$line [STUCK: next to no CPU, killed; its threads in $dir/stuck.txt]"
    # (a window someone looked at: brought forward or resized, its frame rate isn't the test's own)
    grep -q "^WATCHED" $log && line="$line [WATCHED: $(grep -c '^WATCHED' $log) times, its frame rate is the window's]"
    say "$map $name: $line"
    errors $log "$map $name"
  done
  # The pilot's own flights on this map, followed again
  n=0
  flights=(${here:h}/flights/*/*_$map.jsonl(Nom[1,2]))   # (the two newest; none on a map the pilot hasn't flown)
  for flight in $flights; do
    n=$(( n + 1 ))
    progress_step pilot
    $here/flights.sh replay $flight mac $out/$map/pilot_$n 120 > $out/$map/pilot_$n.txt 2>&1
    say "$map pilot ${flight:t:r}: flown $(grep -m1 'frames a second' $out/$map/pilot_$n.txt | sed 's/^ *//' | cut -c1-230)"
    say "$map pilot ${flight:t:r}: again (its busiest 120 s) $(again $out/$map/pilot_$n.txt)"
    progress_step pilot2
    $here/flights.sh replay $flight mac $out/$map/pilot2_$n 120 2 > $out/$map/pilot2_$n.txt 2>&1
    say "$map pilot ${flight:t:r}: again at twice the speed $(again $out/$map/pilot2_$n.txt)"
    errors $out/$map/pilot_$n/log.txt "$map pilot ${flight:t:r} again"
    errors $out/$map/pilot2_$n/log.txt "$map pilot ${flight:t:r} at twice the speed"
  done
done
rm -f "$HOME/Library/Application Support/Godot/app_userdata/Eternal Tide Drone Sim/test_profile_macbattery.json"{,.last}
say "battery done"
