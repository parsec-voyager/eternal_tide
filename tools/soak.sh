#!/bin/zsh
# soak.sh <out folder> <map> <minutes> [mac|quest]: a long flight, for what grows over one. Nothing tested ran past 2
# minutes and no flight log kept what the app holds (14 December 2026) while the pilot's flights run 10 to 20. The map
# dived and climbed back again and again for that long (tests/xr_yoyo.gd, ROUNDS_A_MINUTE rounds a minute), its flight
# log's memory, video memory, nodes and objects read by tools/flight_report.py: SOAK PASS, or FAIL where one is
# GROWING (its last quarter's median a fifth over its first's), where the yoyo saw long frames, or where the flight
# crashed or ended before its minutes were up. The test's flight log kept in <out>, never among the pilot's: a soak's
# own, one from before is taken away first (tools/regress_verdicts.sh tries all this on a made-up game). The headset
# unlocked and held for quest (tools/quest_hold.sh).
#   tools/soak.sh /tmp/soak monkey_smooth 15
#   tools/soak.sh /tmp/soak darb_torus_smooth_frames 15 quest
setopt null_glob
here=${0:A:h}
out=${1:?the folder for its output}
map=${2:?the map}
minutes=${3:?how many minutes}
where=${4:-mac}
mkdir -p $out
# (a second soak in a folder was judged by the first's log, and one that crashed in its first minute passed: the review
# of 25 December 2026)
rm -f $out/*.jsonl $out/log.txt $out/all.txt
A=~/Library/Android/sdk/platform-tools/adb
P=org.eternaltide.flight
# (a round, a dive 16 levels down and the climb back, is some 7 s on the Mac's smooth monkey)
rounds=$(( minutes * ${ROUNDS_A_MINUTE:-9} ))
args=(--map=res://maps/$map.json --test=res://tests/xr_yoyo.gd --flight-log --rounds=$rounds --profile=user://test_profile_soak.json)
if [[ $where == mac ]]; then
  user_dir="$HOME/Library/Application Support/Godot/app_userdata/Eternal Tide Drone Sim"
  before=("$user_dir"/flights/*)
  timeout $(( minutes * 60 + 300 )) $here/godot_test.sh $out --resolution 1280x720 -- --window $args > $out.run 2>&1
  code=$?
  for flight in "$user_dir"/flights/*; do
    (( ${before[(Ie)$flight]} )) || mv "$flight" $out/
  done
  rm -rf "$user_dir/test_profile_soak.json"{,.last} "$user_dir/test_profile_soak_thumbnails"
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
  $A shell "run-as $P rm -rf files/test_profile_soak.json files/test_profile_soak.json.last files/test_profile_soak_thumbnails"
  $A shell am force-stop $P
  log=$out/all.txt
  # (the headset's end is only in its log)
  code=0
  grep -qE 'Fatal signal|Program crashed with signal' $log && code=139
fi
# How it ended, where that's a fault: one still flying when its time is up (code 124) is a soak as it should be
ended=
if grep -q '^GODOT_TEST STUCK' $log; then ended="stuck, and killed"
elif (( code == 70 || code > 128 )); then ended="a crash"
elif (( code && code != 124 )); then ended="it ended with $code"
fi
flight=($out/*.jsonl)
if (( ! $#flight )); then
  print -r -- "soak $map: NO FLIGHT LOG FAIL${ended:+ ($ended)}"
  exit 1
fi
report=$(python3 $here/flight_report.py $flight[1])
held=$(print -r -- $report | grep -m1 'held (first quarter')
yoyo=$(grep -m1 -oE 'YOYO (PASS|FAIL)[^"]*' $log)
# (a soak is stopped by its minutes, mid-round, before the yoyo's own verdict: said "no yoyo verdict" and passed with
# 187 and 211 frames over its limit in the headset's log, the suites of 17 and 18 December 2026. Judged then by its
# rounds' lines, as the test would: the long frames after the first round)
if [[ -z $yoyo ]]; then
  rounds=("${(@f)$(grep -oE 'YOYO round [0-9]+: .*' $log)}")
  if (( $#rounds > 1 )); then
    first=$(print -r -- $rounds[1] | grep -oE '[0-9]+ over' | grep -oE '[0-9]+')
    last=$(print -r -- $rounds[-1] | grep -oE '[0-9]+ over' | grep -oE '[0-9]+')
    longest=$(print -r -- $rounds[-1] | grep -oE 'so far [0-9]+ ms' | grep -oE '[0-9]+')
    later=$(( ${last:-0} - ${first:-0} ))
    yoyo="YOYO $( (( later > 0 )) && print FAIL || print PASS) (by its $#rounds rounds, stopped before its verdict): $later long frames after the first round, the longest of the flight $longest ms"
  fi
fi
verdict=PASS
[[ $held == *GROWING* || -z $held ]] && verdict=FAIL
# (the yoyo's long frames fail it too, as the header says: its verdict was printed and not judged, the review of 18
# December 2026)
[[ $yoyo == "YOYO FAIL"* ]] && verdict=FAIL
# (its own verdict says it did all its rounds, however fast; without it, it's to have flown its minutes)
# (its name wherever it is in the line: Godot writes them in the order of the alphabet. Looked for at the line's start,
# every headset soak, which its minutes stop before its verdict, had flown 0 s and failed: 26 December 2026)
flown=$(grep -oE '[{,]"s": ?[0-9.]+' $flight[1] | tail -n 1 | grep -oE '[0-9.]+$')
flown=${${flown:-0}%.*}
if [[ -n $ended ]] || { ! grep -qE 'YOYO (PASS|FAIL)' $log && (( flown < minutes * 60 )) }; then
  verdict=FAIL
  ended="${ended:-it ended by itself}, after $flown s of its $(( minutes * 60 ))"
fi
# (a hot headset's system holds the app to half its rate, long frames with it: the report's line said beside the
# verdict, so a soak run after a battery isn't read as the app's own)
hot=$(print -r -- $report | grep -m1 -oE "THE DISPLAY'S RATE CHANGED.*")
print -r -- "soak $map $minutes min ($where): SOAK $verdict${ended:+ ($ended)} |${held#*:} | ${yoyo:-no yoyo verdict}${hot:+ | $hot}"
[[ $verdict == PASS ]]
