#!/bin/zsh
# quest_dive.sh <out folder> <map> <extra>...: the headset battery's fast dive (DIVE heights a second, 32 by default,
# for 30 s, the floor and the frames drawn) in the headset, once per extra switch set given ("-" for none): each ride's
# own log read by tools/flight_report.py (frames a second, the floor and the frames behind), the log pulled and taken
# off the headset, the test profile removed and the app stopped at the end. What a frames or floor change does to a
# fast dive in the headset, a few minutes a map where the battery takes 2.5 hours. The headset unlocked and held
# (tools/quest_hold.sh).
#   tools/quest_dive.sh /tmp/dive torus_strapwork - -
#   DIVE=16 tools/quest_dive.sh /tmp/dive darb_torus_smooth_frames - --frames-debug
here=${0:A:h}
A=~/Library/Android/sdk/platform-tools/adb
P=org.eternaltide.flight
out=${1:?the folder for its output}
map=${2:?the map}
shift 2
mkdir -p $out
$A shell "run-as $P cp files/profile.json files/test_profile_battery.json"
n=0
for extra in "$@"; do
  n=$(( n + 1 ))
  dir=$out/run_$n; rm -rf $dir
  args=(); [[ $extra != - ]] && args=(${=extra})
  before=$($A shell "run-as $P ls files/flights" | tr -d '\r' | sort | tail -1)
  $here/quest_test.sh $dir 80 --map=res://maps/$map.json --test=res://tests/xr_loops.gd --light --dive=${DIVE:-32} --span=30 --flight-log $args --profile=user://test_profile_battery.json > $dir.run 2>&1
  after=$($A shell "run-as $P ls files/flights" | tr -d '\r' | sort | tail -1)
  if [[ -n $after && $after != $before ]]; then
    $A shell am force-stop $P
    $A exec-out run-as $P cat files/flights/$after > $dir/flight.jsonl
    $A shell "run-as $P rm -f files/flights/$after"
  fi
  print -r -- "$map run $n ($extra): $(python3 $here/flight_report.py $dir/flight.jsonl 2>/dev/null | grep -m1 'frames a second' | sed 's/^ *//' | cut -c1-230)"
done
$A shell am force-stop $P
$A shell "run-as $P rm -rf files/test_profile_battery.json files/test_profile_battery.json.last files/test_profile_battery_thumbnails"
