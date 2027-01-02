#!/bin/zsh
# regress.sh <out folder> <mac|quest|public|standin> [name ...]: the verdict tests (tools/regress_tests.txt) run again,
# for what a change broke away from the maps and tests the batteries fly. 68 of the 94 test scripts print PASS or FAIL,
# and the batteries ran 4 of them: a spectator following a pilot onto ico_triangles drew errors every frame for a day with
# every battery passing (14 December 2026). Per test, its own profile (removed after) and folder; its verdict:
#   PASS       a PASS printed and no FAIL, and the game closed by itself, with 0
#   FAIL       a FAIL printed (its first FAIL line given), or a PASS and then a crash, or a hang to the time limit
#   NO VERDICT neither printed (how it ended, and its first error, given)
# and Godot's errors in its log counted, any of them a FAIL of its own (as the batteries' errors()). The summary's
# lines are "regress <name>: ...", so tools/battery_compare.py holds two runs side by side (a pass turned fail). A name
# that's in no list is a FAIL too, and so is a test that was to be flown and has no line at the end. Exits with 0 only
# if every test chosen passed. (tools/regress_verdicts.sh tries all this on a made-up Godot.)
# Mac tests windowed and out of the way (tools/godot_test.sh); not during a battery (their frame rates). The headset
# unlocked and held for quest (tools/quest_hold.sh).
# public: the Mac's tests with nothing but this repo's own maps (vectors/maps/, and the sphere maps made from them), on a
# Mac that hasn't the author's: a contributor's, or GitHub's (.github/workflows/mac.yml). A map that isn't public has
# one flown in its place (stand_in, below), which its line says: a small one made up for it (tools/curved_maps.py), with
# bends, corners and seams of its own, so a fault that shows on the author's alone still slips by. What can't be flown
# that way (@public=no in the list) is left out, and named at the end.
# On Linux and on Windows (in MSYS2's zsh; GODOT: Godot's program) `public` flies the tests marked @pc, on a machine
# without a graphics chip too, where the processor draws (GitHub's: .github/workflows/game.yml). Their time limits are 4
# times as long there, those marked @pc=headless aren't drawn at all, nor those marked @pc=beside, which are flown LANES
# at once. SLOW=1: those marked @pc=slow in the others' place, two at once, 25 minutes of their own. PART=2/3: the second
# of three machines that share a run's tests, each with a third of those flown alone and of those flown beside others.
# standin: the headset's tests marked @standin, on Linux, in a headset made up for them, two at once, drawn by the
# processor (stand_in_headset.sh, whose head says what to install), on the maps `public` flies. What the headset's own
# code does shows there: the panel, the menu, the hands, the throttle, the two eyes' clips. Never how fast.
# On a Mac the tests marked @beside in the list are flown several at once (LANES, 3; 1: one after another, as the
# headset's are, and `public`'s: on GitHub's Mac, with 3 cores, three at once saved 3 minutes of 25), after the others,
# flown alone: those that go by the clock, or use the link's ports. One that doesn't pass beside others is flown again
# alone at the end, and its line says so: a pass then is one to look at, not yet a pass (a fault that shows now and then
# is one too).
#   tools/regress.sh /tmp/er_regress1 mac
#   tools/regress.sh /tmp/er_regress1 mac ui_keys spectator_switch
#   tools/regress.sh /tmp/er_regress1 public
#   tools/regress.sh /tmp/er_regress1 standin
here=${0:A:h}
out=${1:?the folder for its output}
where=${2:?mac, quest, public or standin}
shift 2
public=
[[ $where == public ]] && { public=1; where=mac }
[[ $where == standin ]] && public=1
typeset -A stand_in=(torus_strapwork torus_cells darb_torus_frames torus_penrose darb_torus_smooth_frames torus_penrose
  knot_smooth knobs monkey_smooth knobs monkey_triangles_smooth knobs_triangles)
mkdir -p $out
: > $out/summary.txt
say() { print -r -- "$*" | tee -a $out/summary.txt }
A=~/Library/Android/sdk/platform-tools/adb
P=org.eternaltide.flight
case $OSTYPE in
  darwin*) user_dir="$HOME/Library/Application Support/Godot" godot=${GODOT_APP:-/Applications/Godot.app}/Contents/MacOS/Godot ;;
  linux*) user_dir="${XDG_DATA_HOME:-$HOME/.local/share}/godot" godot=${GODOT:-godot} ;;
  *) user_dir="$(cygpath $APPDATA)/Godot" godot=${GODOT:-godot} ;;
esac
user_dir+="/app_userdata/Eternal Tide Drone Sim"
# (a PC without a graphics chip: what's flown there is marked, and its time is 4 times as long)
pc=
[[ $OSTYPE == darwin* ]] || pc=1
# The newest recorded flight of a map (for @flight:<map>)
flight_of() { print -r -- ${here:h}/flights/*/*_$1.jsonl(Nom[1]) }
# A flight of a map recorded where there's none yet: the autopilot's dive, 12 s (--flight-log: the pilot's own are kept)
record_flight() {
  $here/godot_test.sh $out/flight_$1 -- --map=res://maps/$1.json --tiles=synthetic --autopilot=12 --flight-log --profile=user://test_profile_regress_flight.json > /dev/null 2>&1
  mkdir -p ${here:h}/flights/mac
  mv "$user_dir"/flights/*_$1.jsonl(om[1]) ${here:h}/flights/mac/
  rm -f "$user_dir/test_profile_regress_flight.json"{,.last}
}
# A map one of this repo's tools makes, for the tests that ask for it (--map=@made:<name>): into the run's own folder,
# not godot/maps, which is what the pilot has to pick from
make_map() {
  local to=$out/made/$1 like=${1%%.*} start=() close=(--center 0.25 -0.75 1.25 --look -0.311 0.932 -0.186)
  local what=${like%%_*}   # the fractal: the map's name up to its first _, but for those below
  [[ -f $to ]] && return
  mkdir -p $out/made
  case $like in
    menger|mandelbulb|mandelbox|land|climb|odd|forest|pythagoras|horned|city|cantor|crystal|cathedral) ;;
    gyroid|hilbert|koch) ;;
    painted_canyons|skyscrapers|slate_cliffs) what=$like ;;
    menger_in) start=(--center 0.03 -0.05 0.02 --look 0 1 0) ;;   # in the hole through it, looking along it
    mandelbox_dense) start=(--center -6.0000637111614 0.1224944984653 -1.2878204587716 --unit 1.3448289834251356e-6 \
      --look 0.40454 0.887132 -0.222135) ;;
    mandelbulb_near) start=(--center 0.319454997 -0.743952795 0.465205755 --unit 5.5e-7 --look -0.421 0.713 -0.560) ;;
    hilbert_near) start=(--center 0.99061877560380363002885926 0.63113153839794961788788902 0.07384598164110125791455890 \
      --unit 5.4e-7 --look 0.4364 0.8729 -0.2182) ;;   # between its folds
    koch_near) start=(--center 0.52506543221070081912679782 0.62438037336314422619912063 0.03854422074467972161675077 \
      --unit 9.2e-7 --look 0.5392 0.647 -0.5392) ;;   # low over a slope
    fork_near) start=($close) ;;
    fork_deep) start=($close --down $(repeat 200 print straight leaning mirrored)) ;;   # 240 decades down a branch
    fork_inside) start=(--center 0.01 0.0 0.55 --unit 0.0001 --look 0.05 0.02 0.999) ;;   # in a branch
    fork_end) start=(--center 0.02333333333336 0.04666666666672 -0.04666666666672 --unit 1e-14 --look -0.333 -0.667 0.667) ;;   # at the trunk's round foot
    forest_in) start=(--center 5.2 0.4 1.0 --look -0.969 -0.242 0.048) ;;   # among its trees
    forest_lace) start=(--down lace head --center 0.35 -0.75 1.55 --look -0.279 0.669 -0.689) ;;   # over its flower
    forest_puzzle) start=(--down puzzle "cone 1" --center 1.4 -1.8 0.9 --look -0.571 0.734 -0.367) ;;   # by a cone of it
    forest_dragon) start=(--down dragon 20 --center 0.6 -1.1 1.2 --look -0.387 0.703 -0.597) ;;   # over its crown
    crystal_deep) start=(--down flake "arm 1" "right 2" up "flake 1" "arm 3" "left 2" tip "arm 5" "right 1" down "flake 1" \
      --center 0.9 -0.5 0.6 --look -0.75 0.45 -0.48) ;;   # five decades down an arm
    cathedral_rose) start=(--center 0.003 4.35 1.54 --look 0 1 0) ;;   # before the choir's rose window, into its middle
    cathedral_deep) start=(--down choir left right door right rose middle "light 3" --center 0.05 -0.9 0.1 \
      --look -0.1 1 -0.05) ;;   # four decades in, before a rose window
    forest_ground) start=(--center -0.37 6.93 0.0000001 --unit 1e-10 --look 0.957 -0.287 -0.048) ;;
    pythagoras_deep) start=(--center -2.2 0.8 1.2 --look 0.05 -1 0 --unit 0.0001 --down $(repeat 30 print big small big)) ;;   # 90 cubes up it
    city_deep) start=(--down edge316 3 53 29 49 --center 0.25 -0.45 0.6 --look -0.5 0.8 -0.4) ;;   # five windows in
    horned_deep) start=(--down gate left left right left --center 0 0.6 0.6 --look 0.323 -0.669 -0.669) ;;   # its fifth links
    horned_inside) start=(--down gate left left right left left right --center -0.727 0.3629 -0.0036 --look 0.421 0.833 0.358) ;;   # in a horn of its seventh, by the ball at its end
    hoops_in) start=(--center 4.8776 0.4794 0.05 --look 0.515 -0.858 -0.043) ;;   # in the horn, looking at its thick end
    hoops_near) start=(--center 5.16427025146429 0.36015099312002 -0.18420994310118 \
      --unit 1e-11 --look 0.070 1.068 -0.322) ;;   # in the horn, a billionth of its thickness off its wall
    hoops_ring) start=(--center 1.0003 0 0.101 --look -0.285 -0.948 -0.142) ;;   # on the ring, where it starts
    *) print -u2 "regress.sh: no way to make $1"; return 1 ;;
  esac
  python3 $here/${${1%.json}##*.}_map.py ${here:h}/vectors/maps/plane_2x2_strapwork.json $what $to $start
}
rm -f $out/*.beside(N) $out/*.pid(N)
# A flight in the background is stopped with this script (Ctrl-C, a timeout), or it goes on hidden under what's next
trap 'for pid in $out/*.pid(N); do kill $(<$pid) 2> /dev/null; done; exit 143' TERM INT HUP
# This repo's own maps, lent to godot/maps where it hasn't them, and taken back at the run's end, a stopped run's too:
# godot/maps is what the pilot has to pick from, and a run left its maps in their list. None that was there is written
# over or taken away, nor one that something else has written there since. (So one run at a time in a checkout)
maps=${here:h}/godot/maps
lent=()
lend() { [[ -f $maps/${1:t} ]] && return; lent+=(${1:t}); cp $1 $maps/ }
take_back() {
  local map
  for map in $lent; do cmp -s $out/lent/$map $maps/$map && rm -f $maps/$map; done
}
# (progress.sh has a trap of its own for the end)
source $here/progress.sh
trap 'take_back; progress_end' EXIT
other=()
if [[ $where != quest ]]; then
  rm -rf $out/lent
  mkdir -p $maps $out/lent
  # (r6c_configs' meshes aren't in the repo)
  for map in ${here:h}/vectors/maps/*.json(N); do
    [[ $map == *r6c_configs* ]] && continue
    cp $map $out/lent/
    lend $out/lent/${map:t}
    # (one that isn't the repo's of today is named in a public run: a verdict may be its own)
    [[ -n $public ]] && ! cmp -s $map $maps/${map:t} && other+=(${map:t})
  done
  for map in "sphere_cube cube stars" "sphere_ico ico stars" "sphere_ico_sierpinski ico"; do
    map=(${=map})
    [[ -f $maps/$map[1].sphere.json || ! -f $maps/plane_2x2_strapwork.json ]] && continue
    python3 $here/sphere_map.py $maps/plane_2x2_strapwork.json $out/lent/$map[1].sphere.json $map[2,-1]
    lend $out/lent/$map[1].sphere.json
  done
fi
say "regress run: $(date '+%Y-%m-%d %H:%M'), ${public:+public, }$where, ${PART:+part $PART, }$(git -C ${here:h} log --oneline -1 | cut -c1-60)"
(( $#other )) && say "regress: flown as they are in godot/maps, not as in vectors/maps: $other"
# The tests this run takes, chosen first: their count is the progress bar's (tools/progress.sh)
chosen=()
listed=()
left_out=()
not_drawn=()
slow=()
while IFS='|' read -r -u 3 name host seconds args; do
  name=${name// /}; host=${host// /}; seconds=${seconds// /}
  [[ -z $name || $name == \#* ]] && continue
  listed+=($name)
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
  [[ $where == standin && $args == *@standin* ]] && host=standin
  [[ $host != $where ]] && continue
  (( $# )) && (( ! ${argv[(Ie)$name]} )) && continue
  [[ -n $public && $args == *@public=no* ]] && (( ! $# )) && { left_out+=($name); continue }
  if [[ $where == mac && -n $public && -n $pc ]] && (( ! $# )); then
    [[ $args != *@pc* || $args == *@pc=no* ]] && { not_drawn+=($name); continue }
    [[ $args == *@pc=slow* ]] && { [[ -n $SLOW ]] || { slow+=($name); continue } } || { [[ -n $SLOW ]] && continue }
  fi
  chosen+=("$name|$(( pc ? seconds * 4 : seconds ))|$args")
done 3< $here/regress_tests.txt
# (a name spelt wrong was dropped without a word, and the run a pass by the others: 25 December 2026)
elsewhere=()
for name in ${(u)argv}; do
  if (( ! ${listed[(Ie)$name]} )); then say "regress $name: FAIL (no test of that name in tools/regress_tests.txt)"
  elif [[ -z ${(M)chosen:#$name\|*} ]] && ! grep -q "^regress $name: " $out/summary.txt; then elsewhere+=($name); fi
done
(( $#elsewhere )) && say "regress not flown here, by the list (${public:+public, }$where): $elsewhere"
lanes=${LANES:-$([[ $where == quest || -n $public ]] && print 1 || print 3)}
beside=() drawn=()
if [[ $where == standin ]]; then
  lanes=2 beside=($chosen)
elif (( lanes > 1 )) && [[ -n $pc ]]; then
  beside=(${(M)chosen:#*@pc=beside*})
  drawn=(${(M)chosen:#*@pc=slow*})
elif (( lanes > 1 )); then
  beside=(${(M)chosen:#*@beside*})
fi
(( $#beside > 1 )) || beside=()
(( $#drawn > 1 )) || drawn=()
alone=(${${chosen:|beside}:|drawn})
if [[ -n $PART ]]; then
  for kind in alone beside drawn; do
    all=(${(P)kind}) mine=()
    for (( i = ${PART%/*}; i <= $#all; i += ${PART#*/} )); do mine+=($all[i]); done
    set -A $kind $mine
  done
  chosen=($alone $beside $drawn)
fi
progress_begin "${(C)where} regression" ${chosen%%|*}

# One test flown, and its lines said. Beside others ($2, how many at once), one that doesn't pass says nothing yet: its
# verdict is kept in <out>/<name>.beside for the flight alone.
fly() {
  local line=$1 others=${2:-}
  name=${line%%|*}; line=${line#*|}; seconds=${line%%|*}; args=${line#*|}
  dir=$out/$name code=0
  rm -rf $dir; mkdir -p $dir/out
  flight_args=(); godot_args=(); no_flight=; script=; test=$name; after=; flown=
  for word in ${=args}; do
    [[ $word == @script ]] && { script=1; continue }
    [[ $word == @beside ]] && continue
    [[ $word == @pc=(headless|beside) && -n $pc ]] && godot_args+=(--headless --max-fps 72)
    [[ $word == @pc* ]] && continue
    [[ $word == @standin=* && $where == standin ]] && flight_args+=(${word#@standin=})
    [[ $word == @standin* ]] && continue
    [[ $word == @test=* ]] && { test=${word#@test=}; continue }
    [[ $word == @after=* ]] && { after=${word#@after=}; continue }
    [[ $word == @res=* ]] && { godot_args+=(--resolution ${word#@res=}); continue }
    [[ $word == @mobile ]] && { godot_args+=(--rendering-method mobile); continue }
    [[ $word == @fps=* ]] && { godot_args+=(--fixed-fps ${word#@fps=}); continue }
    if [[ $word == @public=* ]]; then
      word=${word#@public=}
      [[ -n $public && $word != no ]] && flight_args=(${flight_args:#${word%%=*}=*} $word)
      [[ -n $public && $word == --map=* ]] && flown=", on ${${word##*maps/}%.json}"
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
    return
  fi
  # (the map flown when none is named, torus_strapwork, isn't there: the first by name would be, the Earth)
  [[ -n $public && -z $script && -z ${flight_args[(r)--map=*]} ]] && flight_args+=(--map=res://maps/plane_penrose_frames.json)
  # (a window of one size on every PC, Godot's own: filling the screen, it'd be as big as each happens to have)
  [[ $where == mac && -n $pc ]] && flight_args+=(--window)
  profile=test_profile_regress_$name
  s=$SECONDS
  if [[ $where == mac && -n $script ]]; then
    # (a script of its own, no flight: headless, so no window)
    timeout $seconds $godot --headless --path ${here:h}/godot --script res://tests/$name.gd > $dir/log.txt 2> $dir.run
    code=$?
    log=$dir/log.txt
    errors_pattern='^(ERROR|SCRIPT ERROR|USER ERROR)'
  elif [[ $where == mac ]]; then
    # (a run that was stopped leaves its test's settings, which the next then starts with)
    rm -rf "$user_dir/$profile.json"{,.last} "$user_dir/${profile}_thumbnails"
    timeout $seconds $here/godot_test.sh $dir $godot_args -- $flight_args --test=res://tests/$test.gd --profile=user://$profile.json > $dir.run 2>&1 &
    print $! > $out/$name.pid
    wait $!
    code=$?
    rm -f $out/$name.pid
    log=$dir/log.txt
    rm -rf "$user_dir/$profile.json"{,.last} "$user_dir/${profile}_thumbnails"
    errors_pattern='^(ERROR|SCRIPT ERROR|USER ERROR)'
  elif [[ $where == standin ]]; then
    HANDS=${${(M)flight_args:#--vr}:+1} $here/stand_in_headset.sh $dir $seconds -- $flight_args --test=res://tests/$test.gd > $dir.run 2>&1 &
    print $! > $out/$name.pid
    wait $!
    code=$?
    rm -f $out/$name.pid
    # (up to its verdict: it's stopped after that, not closed. The one error is Godot's own, each start's)
    (( code == 143 )) && code=0
    sed -E '/^(XR|YOYO|PC)[A-Z ]* (PASS|FAIL)/q' $dir/log.txt | grep -v 'Condition "image_acquired" is true' > $dir/to_verdict.txt
    log=$dir/to_verdict.txt
    errors_pattern='^(ERROR:|SCRIPT ERROR|USER ERROR)'
  else
    $here/quest_test.sh $dir $seconds $flight_args --test=res://tests/$test.gd --profile=user://$profile.json > $dir.run 2>&1
    log=$dir/all.txt
    $A shell "run-as $P rm -rf files/$profile.json files/$profile.json.last files/${profile}_thumbnails"
    # (its end isn't seen, only its log: a crash there is the system's to say, or Godot's)
    errors_pattern='godot *: (ERROR|SCRIPT ERROR|USER ERROR)|Fatal signal|Program crashed with signal'
  fi
  took=$(( SECONDS - s ))
  # (the app's own lines: in the headset's log every process's are there, one's "WaitFor... FAIL" decided xr_earth's)
  own=$dir/own.txt
  if [[ $where != quest ]]; then cp $log $own 2>/dev/null; else grep -E 'godot *: ' $log 2>/dev/null | sed -E 's/^.*godot *: //' > $own; fi
  raw=$log; log=$own
  # (a test whose verdict is read off its pictures on the Mac: the tool's lines join the test's own)
  [[ -n $after ]] && { python3 $here/$after --verdict $dir/*.full.png(N) >> $own 2>&1 || print "AFTER FAIL: $after ended with an error" >> $own }
  # (a test whose verdict is DONE, or FAIL, as xr_inside's and xr_earth's: DONE a pass)
  passes=$(grep -cE '\bPASS|^[A-Z][A-Z ]+ DONE\b' $log 2>/dev/null)
  # (Godot's own leak notes as a test quits mid-frame aren't the flight's: "N RID allocations ... leaked at exit")
  fails=$(grep -cE '\bFAIL' $log 2>/dev/null)
  errors=$(grep -E "$errors_pattern" $raw 2>/dev/null | grep -vc 'leaked at exit')
  # How it ended, but for the ends a verdict comes with: by itself with 0, or with 1 after a FAIL
  ended=
  if grep -aq '^GODOT_TEST STUCK' $raw 2>/dev/null; then ended="stuck, and killed"
  elif (( code == 124 )); then ended="still running at its time limit, $seconds s"
  elif (( code == 70 )); then ended="a crash as it closed, or before"
  elif (( code > 128 )); then ended="a crash (it ended with $code, $(kill -l $(( code - 128 )) 2> /dev/null))"
  elif (( code )); then ended="it ended with $code"
  fi
  if (( ${fails:-0} > 0 )); then
    verdict="FAIL ($(grep -m1 -E '\bFAIL' $log | sed -E 's/^.*godot *: //' | cut -c1-140)$( (( code > 1 )) && print -r -- "; then $ended"))"
  elif (( ${passes:-0} > 0 )) && [[ -n $ended ]]; then
    verdict="FAIL (it said it had passed, and then: $ended)"
  elif (( ${passes:-0} > 0 )); then
    verdict="PASS"
  else
    verdict="NO VERDICT (${ended:-it ended without one}$(grep -m1 -E "$errors_pattern" $raw 2>/dev/null | sed -E 's/^.*godot *: //; s/^/: /' | cut -c1-140))"
  fi
  wrong=
  (( ${errors:-0} > 0 )) && wrong="$errors of Godot's in its log FAIL (the most: $(grep -E "$errors_pattern" $raw | grep -v 'leaked at exit' | sed -E 's/^.*godot *: //' | sort | uniq -c | sort -rn | head -1 | sed 's/^ *//' | cut -c1-120))"
  if [[ -n $others && ( $verdict != PASS || -n $wrong ) ]]; then
    print -r -- "$verdict${wrong:+, $wrong}, $took s" > $out/$name.beside
    rm -rf $out/$name.first; mv $dir $out/$name.first
    print -r -- "regress $name: not a pass beside others, flown again alone later: $(<$out/$name.beside)"
    return
  fi
  [[ -f $out/$name.beside ]] && flown+=", alone; beside others it wasn't a pass ($name.first): ${${$(<$out/$name.beside)//FAIL/fail}//NO VERDICT/no verdict}"
  say "regress $name: $verdict, $took s$flown"
  [[ -n $wrong ]] && say "regress $name errors: $wrong"
  return 0
}

# (alone first, on a Mac not yet warmed by several at once)
for line in $alone; do
  progress_step ${line%%|*}
  fly $line
done
again=()
# The tests given, flown so many ($1) at once
side_by_side() {
  local lanes=$1 waiting=("${@:2}") name job
  typeset -A flying began
  while (( $#waiting || $#flying )); do
    while (( $#waiting && $#flying < lanes )); do
      name=${waiting[1]%%|*}
      fly $waiting[1] $lanes &
      job=$!   # (by way of a name: straight into the array zsh puts the two characters)
      flying[$name]=$job began[$name]=$SECONDS
      shift waiting
      progress_beside $lanes ${(k)flying}
    done
    sleep 0.5
    for name in ${(k)flying}; do
      kill -0 $flying[$name] 2> /dev/null && continue
      unset "flying[$name]"
      progress_took $name $(( SECONDS - began[$name] ))
      if [[ -f $out/$name.beside ]]; then again+=(${(M)chosen:#$name\|*}); progress_more $name; fi
      progress_beside $lanes ${(k)flying}
    done
  done
}
(( $#beside )) && side_by_side $lanes $beside
# (two of the slow ones take little longer than one: much of their time is one core's. The first two starts of all, at
# once, get in each other's way making the folders the shaders are kept in: so one start alone before them)
if (( $#drawn )); then
  $here/godot_test.sh $out/first_start -- --map=res://maps/plane_2x2_strapwork.json --test=res://tests/quit.gd --window --profile=user://test_profile_regress_first.json > /dev/null
  rm -f "$user_dir/test_profile_regress_first.json"{,.last}
  side_by_side 2 $drawn
fi
for line in $again; do
  progress_step ${line%%|*}
  fly $line
done
progress_end
(( $#left_out )) && say "regress left out, needing what isn't public: $left_out"
(( $#slow )) && say "regress left out, slow ones (SLOW=1 flies them): $slow"
(( $#not_drawn )) && say "regress left out, not for a PC without a graphics chip: $not_drawn"
[[ $where == quest ]] && $A shell am force-stop $P
for line in $chosen; do
  grep -q "^regress ${line%%|*}: " $out/summary.txt || say "regress ${line%%|*}: FAIL (it was to be flown, and there's no word of it)"
done
only_alone=$(grep -c "beside others it wasn't a pass" $out/summary.txt)
say "regress done: $(grep -c ': PASS' $out/summary.txt) pass, $(grep -cE ': FAIL|FAIL \(' $out/summary.txt) fail lines, $(grep -c 'NO VERDICT' $out/summary.txt) without a verdict$( (( only_alone )) && print -r -- "; $only_alone passed or failed alone after going wrong beside others: look at each")"
# (not the first line, which has the newest commit's title)
! sed 1d $out/summary.txt | grep -qE 'FAIL|NO VERDICT' && grep -q '^regress [^ ]*: PASS' $out/summary.txt
