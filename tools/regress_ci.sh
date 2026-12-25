#!/bin/zsh
# regress_ci.sh <out> [name ...]: `tools/regress.sh <out> public` for GitHub's machines (.github/workflows/mac.yml,
# game.yml; WHERE=standin: `standin` in its place): the summary on the run's page, and of a test that fails its own
# words in the job's log, since what the job keeps (its whole log, its pictures) takes a download.
here=${0:A:h}
out=${1:?the folder for its output}
shift
$here/regress.sh $out ${WHERE:-public} "$@"
{ print '```'; cat $out/summary.txt; print '```' } >> ${GITHUB_STEP_SUMMARY:-/dev/null}
grep -qE ': PASS' $out/summary.txt || { print "nothing ran"; exit 1 }
failed=($(grep -E 'FAIL|NO VERDICT' $out/summary.txt | awk '{print $2}' | tr -d : | sort -u))
for name in $failed; do
  [[ -f $out/$name/log.txt ]] || continue
  print "::group::$name"
  grep -E 'FAIL|WRONG| NOT|ERROR|panicked|STUCK' $out/$name/log.txt | cut -c1-400 | head -40
  print "the end of its log:"
  tail -n 15 $out/$name/log.txt | cut -c1-400
  print "::endgroup::"
done
(( ! $#failed ))
