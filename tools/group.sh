#!/bin/zsh
# group.sh <out folder> <main's checkout> [tests] [speed] [slow]: what this branch's joined changes (group 4: PRs 90, 65
# and 74) still want of the owner's Mac, every flight once (the branch is a test, never merged). Run from the branch's own
# checkout; both checkouts with the usual maps in godot/maps/ and their extension from tools/mac_builds.sh fetch. Silent,
# no headset, out of the way of whoever is at the Mac; cool, and nothing else heavy running. All to send back is in
# <out>/summary.txt. The parts, all three if none is named:
#   tests  pass or fail, on the maps that aren't public (the rest runs on GitHub's Mac). One that fails is flown on main
#          too, so its line says at once whether it's main's own
#   speed  a fast dive on two maps and fast level flight on two, main and the group by turns (group_speed.py)
#   slow   slow dives on the smooth triangles monkey and the smooth knot, main and then the group (floor_repeat.sh)
# Ends with 1 if there's anything to look at.
here=${0:A:h}
out=${1:?the folder for its output} main=${2:?the checkout of main to compare with}
shift 2
parts=(${@:-tests speed slow})
main=${main:A}
mkdir -p $out
out=${out:A}
say() { print -r -- "$*" | tee -a $out/summary.txt }
[[ -x $main/tools/regress.sh && $main != ${here:h} ]] || { say "FAIL: $main isn't a checkout of main"; exit 1 }
for map in monkey_smooth monkey_triangles_smooth monkey_penrose_smooth knot_smooth torus_strapwork darb_torus_frames darb_torus_smooth_frames; do
  for side in ${here:h} $main; do [[ -f $side/godot/maps/$map.json ]] || { say "FAIL: no $map.json in $side/godot/maps"; exit 1 }; done
  cmp -s {${here:h},$main}/godot/maps/$map.json || { say "FAIL: $map.json isn't the same in both checkouts"; exit 1 }
done
say "group 4, $parts: $(git -C ${here:h} log --format=%h -1) against main $(git -C $main log --format=%h -1), $(date '+%Y-%m-%d %H:%M')"
bad=0 began=$SECONDS

if (( ${parts[(Ie)tests]} )); then
  # 74's own two; then what a change of the floor and the 3D frames wants on a torus, a knot and the monkeys (74 and 90;
  # frames_view_floor: 37's bars out of view, on a mesh of several parts, whose floor 74 puts on every part)
  tests=(level_off level_off_knot nearest_part still_view surface_under_design frames_view_floor frames_view
    frames_view_flight xr_yoyo sub_floor_flight piece_size_live arch_pop fast_at_what_you_see grown_view fog_lens_clip fog_match
    frames_far frames_glide drone_shift reload_map)
  $here/regress.sh $out/tests mac $tests | grep --line-buffered '^regress [a-z_]*\( errors\)*: ' | tee -a $out/summary.txt
  failing() { print -r -- ${(u)${(f)"$(grep -E ': (FAIL|NO VERDICT)| errors: ' $1/summary.txt | awk '{print $2}' | tr -d :)"}} }
  failed=(${=$(failing $out/tests)}) mains=()
  if (( $#failed )); then
    say "the same on main:"
    $main/tools/regress.sh $out/tests_main mac $failed | grep --line-buffered '^regress [a-z_]*\( errors\)*: ' | sed 's/^/main: /' | tee -a $out/summary.txt
    mains=(${=$(failing $out/tests_main)})
    (( $#mains )) && say "main's own too, not counted: $mains"
    failed=(${failed:|mains})
  fi
  bad=$(( bad + $#failed ))
  say "TESTS $( (( $#failed )) && print "FAIL: $failed" || print PASS ) ($#tests flown), $(( (SECONDS - began) / 60 )) minutes so far"
fi

if (( ${parts[(Ie)speed]} )); then
  python3 $here/group_speed.py $main ${here:h} $out/speed 2>&1 | tee -a $out/summary.txt
  grep -q '^SPEED PASS' $out/summary.txt || bad=$(( bad + 1 ))
  say "the speeds done, $(( (SECONDS - began) / 60 )) minutes so far"
fi

if (( ${parts[(Ie)slow]} )); then
  typeset -A jumps
  for side in main group; do
    checkout=${here:h}
    [[ $side == main ]] && checkout=$main
    $checkout/tools/floor_repeat.sh $out/slow_$side 8 monkey_triangles_smooth knot_smooth > /dev/null 2>&1
    lines=$(grep ' runs with a change over 2%' $out/slow_$side/summary.txt)
    print -r -- $lines | sed "s/^/slow dives, $side: /" | tee -a $out/summary.txt
    # (a flight with no result counts as one to look at)
    jumps[$side]=$(( $(print -r -- $lines | sed -E 's/^[^:]*: ([0-9]+) of .*/\1/' | paste -sd+ - | bc) ))
    lost=$(grep -cE 'NO RESULT|STUCK' $out/slow_$side/summary.txt)
    (( lost )) && { say "slow dives, $side: $lost flights with NO RESULT"; bad=$(( bad + 1 )) }
  done
  # (3 dives in 10 have one: of 16, three or fewer apart says nothing)
  if (( jumps[group] > jumps[main] + 3 )); then
    say "SLOW DIVES FAIL: $jumps[group] of 16 with a jump, main's $jumps[main]"
    bad=$(( bad + 1 ))
  else
    say "SLOW DIVES PASS: $jumps[group] of 16 with a jump, main's $jumps[main]"
  fi
fi
say "GROUP 4 DONE, $parts, in $(( (SECONDS - began) / 60 )) minutes: $bad to look at"
(( bad == 0 ))
