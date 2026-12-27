#!/bin/zsh
# regress_ci.sh <out> [name ...]: `tools/regress.sh <out> public` for GitHub's machines (.github/workflows/mac.yml,
# game.yml; WHERE=standin: `standin` in its place): the summary on the run's page, and of a test that fails its own
# words in the job's log, since what the job keeps (its whole log, its pictures) takes a download. On Linux and on a Mac
# the runners' verdicts are tried themselves first (regress_verdicts.sh, half a minute): a test that fails has to show.
# The tests named in NEW too, a pull request's new ones, are flown three times, and pass if they do each time.
here=${0:A:h}
out=${1:?the folder for its output}
shift
if [[ $OSTYPE == (linux|darwin)* ]]; then
  mkdir -p $out
  $here/regress_verdicts.sh $out/verdicts > $out/verdicts.txt 2>&1 || { cat $out/verdicts.txt; print "the runners' own verdicts are wrong: tools/regress_verdicts.sh"; exit 1 }
  tail -n 1 $out/verdicts.txt
fi
summed() { { print '```'; cat $1/summary.txt; print '```' } >> ${GITHUB_STEP_SUMMARY:-/dev/null} }
whole() { grep -q '^regress done: ' $1/summary.txt || { print "the run was cut short"; exit 1 } }
$here/regress.sh $out ${WHERE:-public} "$@"
code=$?
summed $out
grep -qE ': PASS' $out/summary.txt || { print "nothing ran"; exit 1 }
whole $out
# (a new test that passed, twice more: one that passes now and then would fail later, in anybody's pull request)
runs=($out)
new=()
for name in ${=NEW:-}; do grep -q "^regress $name: PASS" $out/summary.txt && new+=($name); done
if (( $#new )); then
  for nth in second third; do
    print "the new tests a $nth time"
    PART= $here/regress.sh $out/$nth ${WHERE:-public} $new || code=1
    summed $out/$nth
    whole $out/$nth
    runs+=($out/$nth)
  done
fi
for run in $runs; do
  failed=($(sed 1d $run/summary.txt | grep -E 'FAIL|NO VERDICT' | awk '{print $2}' | tr -d : | sort -u))
  # (a new one that failed beside others and then passed alone is one that passes now and then: its first flight's words)
  for name in $new; do
    grep -q "^regress $name: PASS.*; beside others it wasn't a pass" $run/summary.txt || continue
    print "$name is new, and failed beside others: a fault of its own, or its mark is @pc=headless, not @pc=beside"
    failed+=($name.first)
  done
  (( $#failed )) && code=1
  for name in $failed; do
    [[ -f $run/$name/log.txt ]] || continue
    print "::group::$name$([[ $run == $out ]] || print ", the ${run:t} time")"
    grep -E 'FAIL|WRONG| NOT|ERROR|panicked|STUCK' $run/$name/log.txt | cut -c1-400 | head -40
    print "the end of its log:"
    tail -n 15 $run/$name/log.txt | cut -c1-400
    print "::endgroup::"
  done
done
exit $code
