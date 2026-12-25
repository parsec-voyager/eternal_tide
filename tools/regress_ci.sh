#!/bin/zsh
# regress_ci.sh <out> [name ...]: `tools/regress.sh <out> public` for GitHub's machines (.github/workflows/mac.yml,
# game.yml; WHERE=standin: `standin` in its place): the summary on the run's page, and of a test that fails its own
# words in the job's log, since what the job keeps (its whole log, its pictures) takes a download. On Linux and on a Mac
# the runners' verdicts are tried themselves first (regress_verdicts.sh, half a minute): a test that fails has to show.
here=${0:A:h}
out=${1:?the folder for its output}
shift
if [[ $OSTYPE == (linux|darwin)* ]]; then
  mkdir -p $out
  $here/regress_verdicts.sh $out/verdicts > $out/verdicts.txt 2>&1 || { cat $out/verdicts.txt; print "the runners' own verdicts are wrong: tools/regress_verdicts.sh"; exit 1 }
  tail -n 1 $out/verdicts.txt
fi
$here/regress.sh $out ${WHERE:-public} "$@"
code=$?
{ print '```'; cat $out/summary.txt; print '```' } >> ${GITHUB_STEP_SUMMARY:-/dev/null}
grep -qE ': PASS' $out/summary.txt || { print "nothing ran"; exit 1 }
grep -q '^regress done: ' $out/summary.txt || { print "the run was cut short"; exit 1 }
failed=($(sed 1d $out/summary.txt | grep -E 'FAIL|NO VERDICT' | awk '{print $2}' | tr -d : | sort -u))
for name in $failed; do
  [[ -f $out/$name/log.txt ]] || continue
  print "::group::$name"
  grep -E 'FAIL|WRONG| NOT|ERROR|panicked|STUCK' $out/$name/log.txt | cut -c1-400 | head -40
  print "the end of its log:"
  tail -n 15 $out/$name/log.txt | cut -c1-400
  print "::endgroup::"
done
(( ! $#failed && ! code ))
