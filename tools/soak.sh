#!/bin/zsh
# soak.sh <out folder> <map> <minutes> [mac|quest]: a long flight, for what grows over one. Nothing tested ran past 2
# minutes and no flight log kept what the app holds (14 December 2026) while the pilot's flights run 10 to 20. The map
# dived and climbed back again and again for that long (tests/xr_yoyo.gd, ROUNDS_A_MINUTE rounds a minute), its flight
# log's memory, video memory, nodes and objects read by tools/flight_report.py: SOAK PASS, or FAIL where one is
# GROWING (its last quarter's median a fifth over its first's), or where the yoyo saw long frames. The test's flight log
# kept in <out>, never among the pilot's. The headset unlocked and held for quest (tools/quest_hold.sh).
#   tools/soak.sh /tmp/soak monkey_smooth 15
#   tools/soak.sh /tmp/soak darb_torus_smooth_frames 15 quest
setopt null_glob
here=${0:A:h}
out=${1:?the folder for its output}
map=${2:?the map}
minutes=${3:?how many minutes}
where=${4:-mac}
mkdir -p $out
A=~/Library/Android/sdk/platform-tools/adb
P=org.eternaltide.flight
# (a round, a dive 16 levels down and the climb back, is some 7 s on the Mac's smooth monkey)
rounds=$(( minutes * ${ROUNDS_A_MINUTE:-9} ))
args=(--map=res://maps/$map.json --test=res://tests/xr_yoyo.gd --flight-log --rounds=$rounds --profile=user://test_profile_soak.json)
if [[ $where == mac ]]; then
  user_dir="$HOME/Library/Application Support/Godot/app_userdata/Eternal Tide Drone Sim"
  before=("$user_dir"/flights/*)
  timeout $(( minutes * 60 + 300 )) $here/godot_test.sh $out --resolution 1280x720 -- --window $args > $out.run 2>&1
  for flight in "$user_dir"/flights/*; do
    (( ${before[(Ie)$flight]} )) || mv "$flight" $out/
  done
  rm -rf "$user_dir/test_profile_soak.json" "$user_dir/test_profile_soak_thumbnails"
  log=$out/log.txt
else
  before=$($A shell "run-as $P ls files/flights" | tr -d '\r' | sort | tail -1)
  $here/quest_test.sh $out $(( minutes * 60 + 300 )) $args > $out.run 2>&1
  after=$($A shell "run-as $P ls files/flights" | tr -d '\r' | sort | tail -1)
  if [[ -n $after && $after != $before ]]; then
    $A shell am force-stop $P
    $A exec-out run-as $P cat files/flights/$after > $out/$after
    $A shell "run-as $P rm -f files/flights/$after"
  fi
  $A shell "run-as $P rm -rf files/test_profile_soak.json files/test_profile_soak_thumbnails"
  $A shell am force-stop $P
  log=$out/all.txt
fi
flight=($out/*.jsonl)
if (( ! $#flight )); then
  print -r -- "soak $map: NO FLIGHT LOG FAIL"
  exit 1
fi
report=$(python3 $here/flight_report.py $flight[1])
held=$(print -r -- $report | grep -m1 'held (first quarter')
yoyo=$(grep -m1 -oE 'YOYO (PASS|FAIL)[^"]*' $log)
verdict=PASS
[[ $held == *GROWING* || -z $held ]] && verdict=FAIL
# (the yoyo's long frames fail it too, as the header says: its verdict was printed and not judged, the review of 18
# December 2026)
[[ $yoyo == "YOYO FAIL"* ]] && verdict=FAIL
print -r -- "soak $map $minutes min ($where): SOAK $verdict |${held#*:} | ${yoyo:-no yoyo verdict}"
