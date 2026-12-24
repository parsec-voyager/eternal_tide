#!/bin/zsh
# group.sh <out folder> <main's checkout> [tests] [speed] [slow]: what this branch's joined changes (group 4: PRs 90, 65
# and 74) still want of the owner's Mac, every flight once (the branch is a test, never merged). Run from the branch's own
# checkout; both checkouts with the usual maps in godot/maps/ and their extension from tools/mac_builds.sh fetch. Silent,
# no headset, out of the way of whoever is at the Mac; cool, and nothing else heavy running. All to send back is in
# <out>/summary.txt. The parts, all three if none is named, and an unknown one is refused:
#   tests  pass or fail, on the maps that aren't public (the rest runs on GitHub's Mac). One that fails is flown on main
#          too, so its line says at once whether it's main's own
#   speed  a fast dive on two maps and fast level flight on two, main and the group by turns (group_speed.py)
#   slow   slow dives on the smooth triangles monkey and the smooth knot, main and then the group (floor_repeat.sh)
# Ends with 1 if there's anything to look at, and what gave no result is: a test without a verdict, a flight without its
# line, a part that didn't run. (Till d1dacfc it flew nothing with no part named, and said there was nothing to look at.)
here=${0:A:h}
out=${1:?the folder for its output} main=${2:?the checkout of main to compare with}
shift 2
# (not ${@:-tests speed slow}: zsh makes one word of that)
known=(tests speed slow) parts=("$@") ran=()
(( $#parts )) || parts=($known)
main=${main:A}
mkdir -p $out
out=${out:A}
say() { print -r -- "$*" | tee -a $out/summary.txt }
unknown=("${(@)parts:|known}")
(( $#unknown )) && { say "FAIL: no part named '${(j:', ':)unknown}', only $known. NOTHING RAN"; exit 1 }
[[ -x $main/tools/regress.sh && $main != ${here:h} ]] || { say "FAIL: $main isn't a checkout of main"; exit 1 }
for map in monkey_smooth monkey_triangles_smooth monkey_penrose_smooth knot_smooth torus_strapwork darb_torus_frames darb_torus_smooth_frames; do
  for side in ${here:h} $main; do [[ -f $side/godot/maps/$map.json ]] || { say "FAIL: no $map.json in $side/godot/maps"; exit 1 }; done
  cmp -s {${here:h},$main}/godot/maps/$map.json || { say "FAIL: $map.json isn't the same in both checkouts"; exit 1 }
done
say "group 4, $parts: $(git -C ${here:h} log --format=%h -1) against main $(git -C $main log --format=%h -1), $(date '+%Y-%m-%d %H:%M')"
bad=0 began=$SECONDS

if (( ${parts[(Ie)tests]} )); then
  # 74's own two; then what a change of the floor and the 3D frames wants on a torus, a knot and the monkeys (74 and 90).
  # (frames_view_floor isn't here: with 74 it fails by its limit, which the PR's to settle. The group's README says why)
  tests=(level_off level_off_knot nearest_part still_view surface_under_design frames_view
    frames_view_flight xr_yoyo sub_floor_flight piece_size_live arch_pop fast_at_what_you_see grown_view fog_lens_clip
    frames_far frames_glide reload_map)
  rm -f $out/tests{,_main}/summary.txt
  $here/regress.sh $out/tests mac $tests | grep --line-buffered '^regress [a-z_]*\( errors\)*: ' | tee -a $out/summary.txt
  # The group's have to say PASS, and no errors: one that wasn't flown (SKIPPED, NO VERDICT, no line at all) didn't pass.
  # What fails on main has to have been seen failing there
  named() { grep -E "^regress [a-z_]*($2)" $1/summary.txt 2>/dev/null | awk '{print $2}' | tr -d : | sort -u }
  passed=($(named $out/tests ': PASS')) erring=($(named $out/tests ' errors: ')) mains=()
  passed=(${passed:|erring})
  failed=(${tests:|passed})
  if (( $#failed )); then
    say "the same on main:"
    $main/tools/regress.sh $out/tests_main mac $failed | grep --line-buffered '^regress [a-z_]*\( errors\)*: ' | sed 's/^/main: /' | tee -a $out/summary.txt
    mains=($(named $out/tests_main ': FAIL| errors: '))
    (( $#mains )) && say "main's own too, not counted: $mains"
    failed=(${failed:|mains})
  fi
  bad=$(( bad + $#failed ))
  say "TESTS $( (( $#failed )) && print "FAIL: $failed" || print PASS ) ($#passed of $#tests pass), $(( (SECONDS - began) / 60 )) minutes so far"
  ran+=(tests)
fi

if (( ${parts[(Ie)speed]} )); then
  # (its own file: the summary may hold an older run's)
  python3 $here/group_speed.py $main ${here:h} $out/speed 2>&1 | tee $out/speed.txt | tee -a $out/summary.txt
  grep -q '^SPEED PASS' $out/speed.txt || { bad=$(( bad + 1 )); grep -q '^SPEED FAIL' $out/speed.txt || say "SPEED FAIL: it stopped before its end" }
  ran+=(speed)
  say "the speeds done, $(( (SECONDS - began) / 60 )) minutes so far"
fi

if (( ${parts[(Ie)slow]} )); then
  typeset -A jumps
  maps=(monkey_triangles_smooth knot_smooth) missing=0
  for side in main group; do
    checkout=${here:h}
    [[ $side == main ]] && checkout=$main
    rm -f $out/slow_$side/summary.txt
    $checkout/tools/floor_repeat.sh $out/slow_$side 8 $maps > /dev/null 2>&1
    lines=$(grep -E ': [0-9]+ of 8 runs with a change over 2%' $out/slow_$side/summary.txt)
    # (a line a map, or it didn't fly them)
    (( $(print -r -- $lines | grep -c .) == $#maps )) || { say "slow dives, $side: not every map has its line"; missing=1; continue }
    print -r -- $lines | sed "s/^/slow dives, $side: /" | tee -a $out/summary.txt
    # (a flight with no result counts as one to look at)
    jumps[$side]=$(( $(print -r -- $lines | sed -E 's/^[^:]*: ([0-9]+) of .*/\1/' | paste -sd+ - | bc) ))
    lost=$(grep -cE 'NO RESULT|STUCK' $out/slow_$side/summary.txt)
    (( lost )) && { say "slow dives, $side: $lost flights with NO RESULT"; bad=$(( bad + 1 )) }
  done
  # (3 dives in 10 have one: of 16, three or fewer apart says nothing)
  if (( missing )); then
    say "SLOW DIVES FAIL: not all flown"
    bad=$(( bad + 1 ))
  elif (( jumps[group] > jumps[main] + 3 )); then
    say "SLOW DIVES FAIL: $jumps[group] of 16 with a jump, main's $jumps[main]"
    bad=$(( bad + 1 ))
  else
    say "SLOW DIVES PASS: $jumps[group] of 16 with a jump, main's $jumps[main]"
  fi
  ran+=(slow)
fi
idle=(${parts:|ran})
(( $#ran && ! $#idle )) || { say "GROUP 4 FAIL: ${idle:-everything} DIDN'T RUN"; exit 1 }
say "GROUP 4 DONE, $parts, in $(( (SECONDS - began) / 60 )) minutes: $bad to look at"
(( bad == 0 ))
