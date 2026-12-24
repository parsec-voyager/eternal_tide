#!/bin/zsh
# regress.sh <out folder> <mac|quest|public> [name ...]: the verdict tests (tools/regress_tests.txt) run again, for what a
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
# public: the Mac's tests with nothing but this repo's own maps (vectors/maps/, and the sphere maps made from them), on a
# Mac that hasn't the author's: a contributor's, or GitHub's (.github/workflows/mac.yml). A map that isn't public has
# one flown in its place (stand_in, below), which its line says: a flat one, without a torus's bend, corners and seams,
# so a pass says less of the floor and the frames than on the map the test was written on. What can't be flown that way
# (@public=no in the list) is left out, and named at the end.
#   tools/regress.sh /tmp/er_regress1 mac
#   tools/regress.sh /tmp/er_regress1 mac ui_keys spectator_switch
#   tools/regress.sh /tmp/er_regress1 public
here=${0:A:h}
out=${1:?the folder for its output}
where=${2:?mac, quest or public}
shift 2
public=
[[ $where == public ]] && { public=1; where=mac }
typeset -A stand_in=(torus_strapwork plane_2x2_strapwork)
for name in darb_torus_frames darb_torus_smooth_frames knot_smooth monkey_smooth monkey_triangles_smooth; do
  stand_in[$name]=plane_penrose_frames
done
mkdir -p $out
: > $out/summary.txt
say() { print -r -- "$*" | tee -a $out/summary.txt }
A=~/Library/Android/sdk/platform-tools/adb
P=org.eternaltide.flight
user_dir="$HOME/Library/Application Support/Godot/app_userdata/Eternal Tide Drone Sim"
# The newest recorded flight of a map (for @flight:<map>)
flight_of() { print -r -- ${here:h}/flights/*/*_$1.jsonl(Nom[1]) }
# A flight of a map recorded where there's none yet: the autopilot's dive, 12 s (--flight-log: the pilot's own are kept)
record_flight() {
  $here/godot_test.sh $out/flight_$1 -- --map=res://maps/$1.json --tiles=synthetic --autopilot=12 --flight-log --profile=user://test_profile_regress_flight.json > /dev/null 2>&1
  mkdir -p ${here:h}/flights/mac
  mv "$user_dir"/flights/*_$1.jsonl(om[1]) ${here:h}/flights/mac/
  rm -f "$user_dir/test_profile_regress_flight.json"
}
# A map one of this repo's tools makes, for the tests that ask for it (--map=@made:<name>): into the run's own folder,
# not godot/maps, which is what the pilot has to pick from
make_map() {
  local to=$out/made/$1 like=${1%%.*} start=() close=(--center 0.25 -0.75 1.25 --look -0.311 0.932 -0.186)
  [[ -f $to ]] && return
  mkdir -p $out/made
  case $like in
    menger|mandelbulb|mandelbox|climb|odd|forest|cantor) ;;
    sierpinski) cp ${here:h}/vectors/maps/sierpinski.fractal.json $to; return ;;   # the old map's file read as copies
    mandelbulb_near) start=(--center 0.319454997 -0.743952795 0.465205755 --unit 5.5e-7 --look -0.421 0.713 -0.560) ;;
    fork_near) start=($close) ;;
    fork_deep) start=($close --down $(repeat 200 print straight leaning mirrored)) ;;   # 240 decades down a branch
    fork_inside) start=(--center 0.01 0.0 0.55 --unit 0.0001 --look 0.05 0.02 0.999) ;;   # in a branch
    forest_in) start=(--center 5.2 0.4 1.0 --look -0.969 -0.242 0.048) ;;   # among its trees
    forest_ground) start=(--center -0.37 6.93 0.0000001 --unit 1e-10 --look 0.957 -0.287 -0.048) ;;
    *) print -u2 "regress.sh: no way to make $1"; return 1 ;;
  esac
  python3 $here/${${1%.json}##*.}_map.py ${here:h}/vectors/maps/plane_2x2_strapwork.json ${like%%_*} $to $start
}
if [[ -n $public ]]; then
  # (none that's there is written over. r6c_configs' meshes aren't in the repo)
  maps=${here:h}/godot/maps
  mkdir -p $maps
  for map in ${here:h}/vectors/maps/*.json; do [[ $map == *r6c_configs* || -f $maps/${map:t} ]] || cp $map $maps/; done
  for map in "sphere_cube cube stars" "sphere_ico ico stars" "sphere_ico_sierpinski ico"; do
    map=(${=map})
    [[ -f $maps/$map[1].sphere.json ]] || python3 $here/sphere_map.py $maps/plane_2x2_strapwork.json $maps/$map[1].sphere.json $map[2,-1]
  done
fi
say "regress run: $(date '+%Y-%m-%d %H:%M'), ${public:+public, }$where, $(git -C ${here:h} log --oneline -1 | cut -c1-60)"
# The tests this run takes, chosen first: their count is the progress bar's (tools/progress.sh)
chosen=()
left_out=()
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
  [[ -n $public && $args == *@public=no* ]] && (( ! $# )) && { left_out+=($name); continue }
  chosen+=("$name|$seconds|$args")
done 3< $here/regress_tests.txt
source $here/progress.sh
progress_begin "${(C)where} regression" ${chosen%%|*}
for line in $chosen; do
  name=${line%%|*}; line=${line#*|}; seconds=${line%%|*}; args=${line#*|}
  progress_step $name
  dir=$out/$name
  rm -rf $dir; mkdir -p $dir/out
  flight_args=(); godot_args=(); no_flight=; script=; test=$name; after=; flown=
  for word in ${=args}; do
    [[ $word == @script ]] && { script=1; continue }
    [[ $word == @test=* ]] && { test=${word#@test=}; continue }
    [[ $word == @after=* ]] && { after=${word#@after=}; continue }
    [[ $word == @res=* ]] && { godot_args+=(--resolution ${word#@res=}); continue }
    [[ $word == @fps=* ]] && { godot_args+=(--fixed-fps ${word#@fps=}); continue }
    if [[ $word == @public=* ]]; then
      word=${word#@public=}
      [[ -n $public && $word != no ]] && flight_args=(${flight_args:#${word%%=*}=*} $word)
      continue
    fi
    if [[ -n $public && $word == *maps/*.json ]]; then
      map=${${word##*maps/}%.json}
      [[ -n ${stand_in[$map]} ]] && { word=${word/$map/${stand_in[$map]}}; flown=", on ${stand_in[$map]}" }
    fi
    word=${word//@out/$dir/out}
    [[ $word == --map=@made:* ]] && { make_map ${word#*:}; word=--map=${out:A}/made/${word#*:} }
    if [[ $word == *@flight:* ]]; then
      map=${word##*@flight:}
      [[ -n $public && -n ${stand_in[$map]} ]] && { word=${word%@flight:*}@flight:${stand_in[$map]}; map=${stand_in[$map]} }
      [[ -n $public && -z $(flight_of $map) ]] && record_flight $map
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
  # (the map flown when none is named, torus_strapwork, isn't there: the first by name would be, the Earth)
  [[ -n $public && -z $script && -z ${flight_args[(r)--map=*]} ]] && flight_args+=(--map=res://maps/plane_penrose_frames.json)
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
  say "regress $name: $verdict, $took s$flown"
  (( ${errors:-0} > 0 )) && say "regress $name errors: $errors of Godot's in its log FAIL (the most: $(grep -E "$errors_pattern" $raw | grep -v 'leaked at exit' | sed -E 's/^.*godot *: //' | sort | uniq -c | sort -rn | head -1 | sed 's/^ *//' | cut -c1-120))"
done
progress_end
(( $#left_out )) && say "regress left out, needing what isn't public: $left_out"
[[ $where == quest ]] && $A shell am force-stop $P
say "regress done: $(grep -c ': PASS' $out/summary.txt) pass, $(grep -cE ': FAIL|FAIL \(' $out/summary.txt) fail lines, $(grep -c 'NO VERDICT' $out/summary.txt) without a verdict"
