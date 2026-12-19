#!/bin/zsh
# regress.sh <out folder> <mac|quest> [name ...]: the verdict tests (tools/regress_tests.txt) run again, for what a
# change broke away from the maps and tests the batteries fly. 68 of the 94 test scripts print PASS or FAIL, and the
# batteries ran 4 of them: a spectator following a pilot onto ico_triangles drew errors every frame for a day with
# every battery passing (14 December 2026). Per test, its own profile (removed after) and folder; its verdict:
#   PASS       a PASS printed and no FAIL
#   FAIL       a FAIL printed (its first FAIL line given)
#   NO VERDICT neither (timed out, or the app didn't start: its first error given)
# and Godot's errors in its log counted, any of them a FAIL of its own (as the batteries' errors()). The summary's
# lines are "regress <name>: ...", so tools/battery_compare.py holds two runs side by side (a pass turned fail).
# Mac tests windowed and out of the way (tools/godot_test.sh); not during a battery (their frame rates). The headset
# unlocked and held for quest (tools/quest_hold.sh).
#   tools/regress.sh /tmp/er_regress1 mac
#   tools/regress.sh /tmp/er_regress1 mac ui_keys spectator_switch
here=${0:A:h}
out=${1:?the folder for its output}
where=${2:?mac or quest}
shift 2
mkdir -p $out
: > $out/summary.txt
say() { print -r -- "$*" | tee -a $out/summary.txt }
A=~/Library/Android/sdk/platform-tools/adb
P=org.eternaltide.flight
user_dir="$HOME/Library/Application Support/Godot/app_userdata/Eternal Tide Drone Sim"
# The newest recorded flight of a map (for @flight:<map>)
flight_of() { print -r -- ${here:h}/flights/*/*_$1.jsonl(Nom[1]) }
say "regress run: $(date '+%Y-%m-%d %H:%M'), $where, $(git -C ${here:h} log --oneline -1 | cut -c1-60)"
# The tests this run takes, chosen first: their count is the progress bar's (tools/progress.sh)
chosen=()
while IFS='|' read -r -u 3 name host seconds args; do
  name=${name// /}; host=${host// /}; seconds=${seconds// /}
  [[ -z $name || $name == \#* ]] && continue
  # (a spectator's test on the Mac: mac!, skipped while the headset's app runs, whose pilot it would follow)
  if [[ $host == mac! && $where == mac ]]; then
    if [[ -n $($A shell pidof $P 2>/dev/null | tr -d '\r') ]]; then
      (( $# )) && (( ! ${argv[(Ie)$name]} )) && continue
      say "regress $name: SKIPPED (the headset is flying: its pilot would be followed)"
      continue
    fi
    host=mac
  fi
  # (a radio's or Syphon's: only by name)
  [[ $host == radio || $host == syphon ]] && (( $# )) && (( ${argv[(Ie)$name]} )) && host=$where
  [[ $host != $where ]] && continue
  (( $# )) && (( ! ${argv[(Ie)$name]} )) && continue
  chosen+=("$name|$seconds|$args")
done 3< $here/regress_tests.txt
source $here/progress.sh
progress_begin "${(C)where} regression" ${chosen%%|*}
for line in $chosen; do
  name=${line%%|*}; line=${line#*|}; seconds=${line%%|*}; args=${line#*|}
  progress_step $name
  dir=$out/$name
  rm -rf $dir; mkdir -p $dir/out
  flight_args=(); godot_args=(); no_flight=; script=; test=$name; after=
  for word in ${=args}; do
    [[ $word == @script ]] && { script=1; continue }
    [[ $word == @test=* ]] && { test=${word#@test=}; continue }
    [[ $word == @after=* ]] && { after=${word#@after=}; continue }
    [[ $word == @res=* ]] && { godot_args=(--resolution ${word#@res=}); continue }
    word=${word//@out/$dir/out}
    if [[ $word == *@flight:* ]]; then
      map=${word##*@flight:}
      [[ -z $(flight_of $map) ]] && no_flight=$map
      word=${word%@flight:*}$(flight_of $map)
    fi
    flight_args+=($word)
  done
  # (no recorded flight to replay: with an empty path the camera stood still and a test of what follows it passed
  # by construction, spectator_order's: the review of 18 December 2026)
  if [[ -n $no_flight ]]; then
    say "regress $name: NO VERDICT (no recorded flight of $no_flight in flights/: tools/flights.sh pull), 0 s"
    continue
  fi
  profile=test_profile_regress_$name
  s=$SECONDS
  if [[ $where == mac && -n $script ]]; then
    # (a script of its own, no flight: headless, so no window)
    timeout $seconds ${GODOT_APP:-/Applications/Godot.app}/Contents/MacOS/Godot --headless --path ${here:h}/godot --script res://tests/$name.gd > $dir/log.txt 2> $dir.run
    log=$dir/log.txt
    errors_pattern='^(ERROR|SCRIPT ERROR|USER ERROR)'
  elif [[ $where == mac ]]; then
    timeout $seconds $here/godot_test.sh $dir $godot_args -- $flight_args --test=res://tests/$test.gd --profile=user://$profile.json > $dir.run 2>&1
    log=$dir/log.txt
    rm -rf "$user_dir/$profile.json" "$user_dir/${profile}_thumbnails"
    errors_pattern='^(ERROR|SCRIPT ERROR|USER ERROR)'
  else
    $here/quest_test.sh $dir $seconds $flight_args --test=res://tests/$test.gd --profile=user://$profile.json > $dir.run 2>&1
    log=$dir/all.txt
    $A shell "run-as $P rm -rf files/$profile.json files/${profile}_thumbnails"
    errors_pattern='godot *: (ERROR|SCRIPT ERROR|USER ERROR)'
  fi
  took=$(( SECONDS - s ))
  # (the app's own lines: in the headset's log every process's are there, one's "WaitFor... FAIL" decided xr_earth's)
  own=$dir/own.txt
  if [[ $where == mac ]]; then cp $log $own 2>/dev/null; else grep -E 'godot *: ' $log 2>/dev/null | sed -E 's/^.*godot *: //' > $own; fi
  raw=$log; log=$own
  # (a test whose verdict is read off its pictures on the Mac: the tool's lines join the test's own)
  [[ -n $after ]] && { python3 $here/$after --verdict $dir/*.full.png(N) >> $own 2>&1 || print "AFTER FAIL: $after ended with an error" >> $own }
  # (a test whose verdict is DONE, or FAIL, as xr_inside's and xr_earth's: DONE a pass)
  passes=$(grep -cE '\bPASS|^[A-Z][A-Z ]+ DONE\b' $log 2>/dev/null)
  # (Godot's own leak notes as a test quits mid-frame aren't the flight's: "N RID allocations ... leaked at exit")
  fails=$(grep -cE '\bFAIL' $log 2>/dev/null)
  errors=$(grep -E "$errors_pattern" $raw 2>/dev/null | grep -vc 'leaked at exit')
  if (( ${fails:-0} > 0 )); then
    verdict="FAIL ($(grep -m1 -E '\bFAIL' $log | sed -E 's/^.*godot *: //' | cut -c1-140))"
  elif (( ${passes:-0} > 0 )); then
    verdict="PASS"
  else
    verdict="NO VERDICT ($(grep -m1 -E "$errors_pattern" $raw 2>/dev/null | sed -E 's/^.*godot *: //' | cut -c1-140))"
  fi
  say "regress $name: $verdict, $took s"
  (( ${errors:-0} > 0 )) && say "regress $name errors: $errors of Godot's in its log FAIL (the most: $(grep -E "$errors_pattern" $raw | grep -v 'leaked at exit' | sed -E 's/^.*godot *: //' | sort | uniq -c | sort -rn | head -1 | sed 's/^ *//' | cut -c1-120))"
done
progress_end
[[ $where == quest ]] && $A shell am force-stop $P
say "regress done: $(grep -c ': PASS' $out/summary.txt) pass, $(grep -cE ': FAIL|FAIL \(' $out/summary.txt) fail lines, $(grep -c 'NO VERDICT' $out/summary.txt) without a verdict"
