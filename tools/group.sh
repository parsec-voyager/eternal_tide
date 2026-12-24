#!/bin/zsh
# group.sh <out folder> <main's checkout> [engine] [game] [python]: the Mac's whole pass or fail run on this branch's
# joined changes (a group: finished pull requests in one branch, a test, never merged; its README says which). Run from
# the branch's own checkout. Both checkouts want their extension and tests from tools/mac_builds.sh fetch, the usual maps
# in godot/maps/ and the pilot's flights in flights/ (a link to the main checkout's will do); cargo-nextest and maturin
# are the Mac's. Silent, no headset, out of the way of whoever is at the Mac. All to send back is in <out>/summary.txt.
# The parts, all three if none is named, and an unknown one is refused:
#   engine  the Rust tests (tools/mac_builds.sh test)
#   game    every test of tools/regress_tests.txt that's the Mac's (tools/regress.sh)
#   python  the Python tests, on the Mac's own wheel, compiled here (tools/python_tests.sh)
# What fails in the first two is run on main too, so its line says at once whether it's main's own, which isn't counted.
# Ends with 1 if there's anything to look at, and what gave no result is: a test without a PASS of its own, a run that
# stopped before its end, a part that didn't run.
here=${0:A:h}
out=${1:?the folder for its output} main=${2:?the checkout of main to compare with}
shift 2
# (not ${@:-engine game python}: zsh makes one word of that, which flew nothing and passed, 24 December 2026)
known=(engine game python) parts=("$@") ran=() bad=0 began=$SECONDS
(( $#parts )) || parts=($known)
main=${main:A}
mkdir -p $out
out=${out:A}
say() { print -r -- "$*" | tee -a $out/summary.txt }
minutes() { print $(( (SECONDS - began) / 60 )) }
stop() { say "FAIL: $*. NOTHING RAN"; exit 1 }
unknown=("${(@)parts:|known}")
(( $#unknown )) && stop "no part named '${(j:', ':)unknown}', only $known"
[[ -x $main/tools/regress.sh && $main != ${here:h} ]] || stop "$main isn't a checkout of main"
for side in ${here:h} $main; do
  [[ -f $side/godot/bin/libeternal_return_godot.dylib ]] || stop "no extension in $side/godot/bin: tools/mac_builds.sh fetch"
done

# The game's: the Mac's in the list, with the maps and the recorded flights they fly, all there before the first starts
listed=("${(@f)$(grep -E '^[a-z_0-9]+ *\| *mac!? *\|' $here/regress_tests.txt)}")
tests=(${${listed%%|*}// /})
if (( ${parts[(Ie)game]} )); then
  (( $#tests > 50 )) || stop "only $#tests tests of the Mac's in tools/regress_tests.txt"
  maps=(${(u)${(f)"$(print -rl -- $listed | grep -oE 'maps/[a-z_0-9.]+\.json' | cut -c6-)"}})
  lost=()
  for map in $maps; do
    for side in ${here:h} $main; do
      # (one of the repo's own is copied there, but not through a link, into what the pilot has to pick from)
      own=${here:h}/vectors/maps/$map to=$side/godot/maps
      [[ ! -f $to/$map && -f $own && -d $to && ! -L $to ]] && cp $own $to/
      [[ -f $to/$map ]] || lost+=($to/$map)
    done
    cmp -s {${here:h},$main}/godot/maps/$map || lost+=("$map the same in both checkouts")
  done
  for map in ${(u)${(f)"$(print -rl -- $listed | grep -oE '@flight:[a-z_0-9.]+' | cut -c9-)"}}; do
    flights=(${here:h}/flights/*/*_$map.jsonl(N))
    (( $#flights )) || lost+=("a flight of $map in ${here:h}/flights")
  done
  (( $#lost )) && stop "there's no ${(j:, no :)lost}"
fi
say "the group, $parts: $(git -C ${here:h} log --format=%h -1) against main $(git -C $main log --format=%h -1), $(date '+%Y-%m-%d %H:%M')"

if (( ${parts[(Ie)engine]} )); then
  # A run's failures, by name (whatever nextest calls them), and its last line's count of those passed and of all run
  crashed() { grep -E '^ +(FAIL|LEAK-FAIL|TIMEOUT|ABORT|SIG[A-Z0-9]+) \[' $1 | awk '{print $NF}' | sort -u }
  counted() { grep -E '^ +Summary \[' $1 | tail -1 | grep -oE '[0-9]+ (tests? run|passed)' | awk '{print $1}' }
  tested() { (cd $1 && shift && NO_COLOR=1 tools/mac_builds.sh test --color never "$@" 2>&1) }
  tested ${here:h} > $out/engine.txt
  count=($(counted $out/engine.txt)) failed=($(crashed $out/engine.txt)) mains=()
  if (( $#failed )); then
    say "engine tests that failed, run on main too: $failed"
    tested $main $failed > $out/engine_main.txt
    (( $(counted $out/engine_main.txt | wc -l) == 2 )) && mains=($(crashed $out/engine_main.txt))
    mains=(${failed:*mains})
    (( $#mains )) && say "main's own too, not counted: $mains"
  fi
  left=(${failed:|mains})
  # (the names have to account for every test that didn't pass)
  if (( $#count != 2 || count[1] < 400 || count[1] - count[2] != $#failed )); then
    say "ENGINE FAIL: ${count[2]:-0} of ${count[1]:-0} passed, $#failed named as failed: see $out/engine.txt"
    bad=$(( bad + 1 ))
  elif (( $#left )); then
    say "ENGINE FAIL: $left"
    bad=$(( bad + $#left ))
  else
    say "ENGINE PASS: $count[2] of $count[1]"
  fi
  ran+=(engine)
  say "$(minutes) minutes so far"
fi

if (( ${parts[(Ie)game]} )); then
  rm -f $out/game{,_main}/summary.txt
  lines='^regress [a-z_0-9]*\( errors\)*: '
  $here/regress.sh $out/game mac | grep --line-buffered $lines | tee -a $out/summary.txt
  # The group's have to say PASS, with no error of Godot's, a script's or a shader's: one that wasn't flown (SKIPPED, NO
  # VERDICT, no line at all) didn't pass. What fails on main has to have been seen failing there
  named() { grep -E "^regress [a-z_0-9]*($2)" $1/summary.txt 2> /dev/null | awk '{print $2}' | tr -d : | sort -u }
  broken() { grep -lE 'SHADER ERROR|SCRIPT ERROR' $1/*/log.txt(N) /dev/null | awk -F/ '{print $(NF - 1)}' }
  passed=($(named $out/game ': PASS')) erring=($(named $out/game ' errors: ') $(broken $out/game)) mains=()
  # (one that went wrong beside others and was flown again alone keeps its first log as <name>.first)
  shaky=($(grep "beside others it wasn't a pass" $out/game/summary.txt 2> /dev/null | awk '{print $2}' | tr -d :))
  passed=(${passed:|erring})
  failed=(${tests:|passed})
  if (( $#failed )); then
    say "the same on main:"
    $main/tools/regress.sh $out/game_main mac $failed | grep --line-buffered $lines | sed 's/^/main: /' | tee -a $out/summary.txt
    mains=($(named $out/game_main ': FAIL| errors: '))
    mains=(${failed:*mains})
    (( $#mains )) && say "main's own too, not counted: $mains"
  fi
  left=(${failed:|mains})
  (( $#shaky )) && say "went wrong beside others, then flown alone (what it says alone counts): $shaky"
  if (( $#left )); then
    say "GAME FAIL: $left ($#passed of $#tests pass)"
    bad=$(( bad + $#left ))
  else
    say "GAME PASS: $#passed of $#tests"
  fi
  ran+=(game)
  say "$(minutes) minutes so far"
fi

if (( ${parts[(Ie)python]} )); then
  $here/python_tests.sh > $out/python.txt 2>&1
  tail -1 $out/python.txt | tee -a $out/summary.txt
  grep -q '^PYTHON TESTS PASS' $out/python.txt || { say "PYTHON FAIL: see $out/python.txt"; bad=$(( bad + 1 )) }
  ran+=(python)
fi
idle=(${parts:|ran})
(( $#ran && ! $#idle )) || { say "GROUP FAIL: ${idle:-everything} DIDN'T RUN"; exit 1 }
say "GROUP DONE, $parts, in $(minutes) minutes: $bad to look at"
(( bad == 0 ))
