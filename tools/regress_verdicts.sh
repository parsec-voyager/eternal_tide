#!/bin/zsh
# regress_verdicts.sh [<folder>]: whether the runners of the game's tests tell a pass from what isn't one: regress.sh,
# regress_ci.sh, godot_test.sh, soak.sh and flights.sh's replay, tried in half a minute on a made-up Godot, on Linux or a
# Mac (and flights.sh's pull on a made-up headset). It passes, fails, crashes before its verdict and after it, says
# nothing, or hangs, by the test's name, and each has to come out as what it is. (A flight that crashed right after its PASS was a pass, a name spelt wrong was dropped without
# a word, and a soak that fell in its first minute passed too, on the log of the one before: 25 December 2026.)
# A copy of the tools in a folder of its own, with a list of tests of its own. Exits with 1 if one comes out wrong.
# regress_ci.sh runs it before the game's tests, on GitHub.
set -u
setopt null_glob
here=${0:A:h}
out=${1:-$(mktemp -d)}
mkdir -p $out
out=${out:A}
rm -rf $out/repo $out/runs $out/home $out/headset
mkdir -p $out/repo/godot/tests $out/runs $out/home
cp -R $here $out/repo/tools
tools=$out/repo/tools
mac=
[[ $OSTYPE == darwin* ]] && mac=1
# The flight's logs are looked for where a Mac's Godot leaves them, on either
flights="$out/home/Library/Application Support/Godot/app_userdata/Eternal Tide Drone Sim/flights"
mkdir -p $flights

# ----- the made-up Godot: what it does goes by the test's name, or by $ER_DOES (a variable open hands on) -----
app=$out/Godot.app
mkdir -p $app/Contents/MacOS
cat > $app/Contents/Info.plist <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>CFBundleExecutable</key><string>Godot</string>
<key>CFBundleIdentifier</key><string>org.eternaltide.madeup</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>
PLIST
cat > $app/Contents/MacOS/Godot <<'GODOT'
#!/bin/zsh
does=${ER_DOES:-}
for word in "$@"; do
  [[ $word == (--test=|)res://tests/*.gd ]] && [[ -z $does ]] && does=${${word##*/}%.gd}
done
closes() { print "ErTest: closed"; exit $1 }
# (on a Mac killed: a real crash there opens a window of the system's each time, "Godot quit unexpectedly", 21 of them on
# the user's in two minutes, 1 January 2027. open says no more of the one than of the other)
falls() { zmodload zsh/zselect; [[ $OSTYPE == darwin* ]] && kill -KILL $$; kill -SEGV $$; zselect -t 500 }
round() { print "YOYO round $1: down to n 16 of 16 and back, the longest frame so far 20 ms, 0 over 50 ms" }
# (a second of the flight's log as the game writes it: its names in the order of the alphabet, "s" among them)
flies() { print '{"draws_most":86,"fps":72.0,"s":'$1'.25,"stats":"n 4","worst":{"tick":{}},"worst_ms":15.5}' >> "$ER_FLIGHTS/${ER_LOG:-a_map.jsonl}" }
case $does in
  passes*) print "MADE UP PASS"; closes 0 ;;
  fails) print "MADE UP FAIL: a thing isn't so"; closes 1 ;;
  now_and_then)
    if [[ -e $ER_FLIGHTS/flown ]]; then print "MADE UP FAIL: not this time"; closes 1; fi
    touch "$ER_FLIGHTS/flown"; print "MADE UP PASS"; closes 0 ;;
  clashes)
    if [[ -e $ER_FLIGHTS/clashed ]]; then print "MADE UP PASS"; closes 0; fi
    touch "$ER_FLIGHTS/clashed"; print "MADE UP FAIL: another in its way"; closes 1 ;;
  falls_after) print "MADE UP PASS"; falls ;;
  falls_before) print "MADE UP begun"; falls ;;
  says_nothing) print "MADE UP begun"; closes 0 ;;
  hangs_after) print "MADE UP PASS"; sleep 15 ;;
  hangs) print "MADE UP begun"; print -u2 "ERROR: the thing it hangs on"; sleep 15 ;;
  has_errors) print "MADE UP PASS"; print -u2 "ERROR: a thing of Godot's"; closes 0 ;;
  sees_maps) if [[ -f $ER_MAPS/lent.json ]]; then print "MADE UP PASS"; closes 0; fi; print "MADE UP FAIL: no map"; closes 1 ;;
  writes_map) print "a pilot's" > $ER_MAPS/lent.json; print "MADE UP PASS"; closes 0 ;;
  soaks) round 1; flies 59; round 2; print "YOYO PASS: 0 long frames after the first round, the longest of the flight 20 ms"; closes 0 ;;
  soak_unsaid) round 1; flies 61; round 2; closes 0 ;;
  soak_short) round 1; flies 20; round 2; closes 0 ;;
  soak_falls) round 1; flies 20; round 2; falls ;;
  soak_falls_at_once) falls ;;
  replays) flies 9; print "XR REPLAY DONE"; closes 0 ;;
  replays_beside) flies 9; print '{}' > "$ER_FLIGHTS/20260101-000005_a_map.jsonl"; print "XR REPLAY DONE"; closes 0 ;;
  replay_refused) print "REPLAY FAIL: no states to follow"; print "XR REPLAY FAIL"; closes 70 ;;
  replay_falls) flies 9; falls ;;
  replay_cut) flies 9; closes 0 ;;
  replay_unlogged) print '{}' > "$ER_FLIGHTS/20260102-000000_another.jsonl"; print "XR REPLAY DONE"; closes 0 ;;
  *) print "no such thing: $does"; closes 1 ;;
esac
GODOT
chmod +x $app/Contents/MacOS/Godot
export GODOT=$app/Contents/MacOS/Godot GODOT_APP=$app ER_FLIGHTS=$flights ER_MAPS=$out/repo/godot/maps
# (what the run it's part of is told is not for these: GitHub's third of three machines flew a third of them)
unset PART SLOW WHERE LANES NEW GODOT_PROJECT GODOT_STUCK ROUNDS_A_MINUTE XDG_DATA_HOME
# (no window's made up for it)
[[ -n $mac ]] || export DISPLAY=${DISPLAY:-:0}

wrong=0
# What was said ($2) has each of these in it ($3 on, as they're written); is nothing, with none given
so() {
  local what=$1 said=$2 missing=() piece
  shift 2
  for piece in "$@"; do [[ $said == *"$piece"* ]] || missing+=("\"$piece\""); done
  (( $# )) || [[ -z $said ]] || missing=("nothing said")
  if (( ! $#missing )); then print "ok: $what"; else print -r -- "NOT: $what: no $missing in: $said"; wrong=1; fi
}

# ----- regress.sh -----
{
  for name in passes passes_beside fails falls_after falls_before says_nothing hangs_after hangs has_errors; do
    print "$name | mac | $( [[ $name == hangs* ]] && print ${${mac:+6}:-1} || print 20) | $( [[ $name == *_beside ]] && print @beside @pc=beside)"
  done
  print "script_passes | mac | 20 | @test=passes"
  print "passes_alone | mac | 20 | @script"
  print "far_off | quest | 20 |"
  print "now_and_then | mac | 20 |"
  print "clashes | mac | 20 | @beside @pc=beside"
} > $tools/regress_tests.txt
run() { ER_DOES= HOME=$out/home $tools/regress.sh $out/runs/$1 mac "${@:2}" > /dev/null 2>&1; code=$? }
line() { grep "^regress $2[ :]" $out/runs/$1/summary.txt }
run all
so "a run with fails exits with 1" "exit $code" "exit 1"
so "a pass is one" "$(line all passes)" "regress passes: PASS, "
so "and one flown beside others" "$(line all passes_beside)" ": PASS, "
so "or by another's script" "$(line all script_passes)" ": PASS, "
so "or a script alone" "$(line all passes_alone)" ": PASS, "
so "a fail is one, with its words" "$(line all fails)" ": FAIL (MADE UP FAIL: a thing isn't so), "
so "a crash after the PASS is a FAIL" "$(line all falls_after)" ": FAIL (it said it had passed, and then: a crash"
so "a crash before one is no verdict, and said" "$(line all falls_before)" ": NO VERDICT (a crash"
so "nothing said is no verdict" "$(line all says_nothing)" ": NO VERDICT (it ended without one)"
so "a hang after the PASS is a FAIL" "$(line all hangs_after)" ": FAIL (it said it had passed, and then: still running at its time limit"
so "a hang is no verdict, with the errors before it" "$(line all hangs)" ": NO VERDICT (still running at its time limit" "s: ERROR: the thing it hangs on)"
so "Godot's errors are a FAIL" "$(line all has_errors)" "regress has_errors errors: 1 of Godot's in its log FAIL"
so "the headset's isn't flown here" "$(line all far_off)"
so "and the run's end is said" "$(line all done)" "regress done: 7 pass, "
run good passes script_passes
so "a run where all pass exits with 0" "exit $code" "exit 0"
run named passes pases far_off
so "a name spelt wrong is a FAIL" "$(line named pases)" "regress pases: FAIL (no test of that name"
so "one that's flown elsewhere is said" "$(line named not)" ": far_off"
so "and the run exits with 1" "exit $code" "exit 1"

# The maps it lends: one that's the repo's alone, and one the pilot has a file of their own by the name of
mkdir -p $out/repo/vectors/maps $ER_MAPS
print "the repo's" | tee $out/repo/vectors/maps/lent.json > $out/repo/vectors/maps/had.json
print "a pilot's" > $ER_MAPS/had.json
print "sees_maps | mac | 20 |\nwrites_map | mac | 20 |" >> $tools/regress_tests.txt
there() { (cd $ER_MAPS; for map in *; do print -n "$map: $(<$map), "; done) }
run maps sees_maps passes passes_beside
so "a map the pilot hasn't is there for the tests" "$(line maps sees_maps)" ": PASS, "
so "and is taken back, theirs left as it was" "$(there)end" "had.json: a pilot's, end"
ER_DOES= HOME=$out/home $tools/regress.sh $out/runs/stopped mac hangs > /dev/null 2>&1 &
stopped=$!
for i in {1..100}; do [[ -f $out/runs/stopped/hangs.pid && -f $ER_MAPS/lent.json ]] && break; sleep 0.05; done
so "a run on its way has lent it" "$(there)" "lent.json: the repo's"
kill -TERM $stopped; wait $stopped
so "and takes it back when it's stopped" "exit $?, $(there)end" "exit 143, had.json: a pilot's, end"
run written writes_map
so "one written there meanwhile stays" "$(there)end" "had.json: a pilot's, lent.json: a pilot's, end"
rm -r $ER_MAPS $out/repo/vectors

# ----- godot_test.sh, regress_ci.sh -----
$tools/godot_test.sh $out/runs/falls -- --test=res://tests/falls_after.gd > /dev/null 2>&1
(( $? )) || so "godot_test.sh exits as the flight ended" "exit 0" "a crash's"
so "godot_test.sh's log says how the flight ended" "$(tail -n 1 $out/runs/falls/log.txt)" "GODOT_TEST ENDED"
# (without the tries in it, which are these)
print '#!/bin/zsh\nprint tried' > $tools/regress_verdicts.sh
ci() { ER_DOES= HOME=$out/home WHERE=mac GITHUB_STEP_SUMMARY=/dev/null $tools/regress_ci.sh $out/runs/$1 "${@:2}" > $out/runs/$1.txt 2>&1; code=$? }
ci ci_good passes; so "on GitHub a run where all pass is green" "exit $code" "exit 0"
ci ci_falls passes falls_after; so "a crash after the PASS is red" "exit $code" "exit 1"
ci ci_misspelt passes pases; so "a name spelt wrong is red" "exit $code" "exit 1"
export NEW="passes elsewhere"
ci ci_new passes script_passes; so "a new test is flown three times" "exit $code: $(grep -hc ': PASS' $out/runs/ci_new/{,second/,third/}summary.txt | xargs)" "exit 0: 2 1 1"
NEW=now_and_then; rm $ER_FLIGHTS/flown
ci ci_now passes now_and_then; so "one that passes the first time alone is red" "exit $code: $(<$out/runs/ci_now.txt)" "exit 1" "::group::now_and_then, the second time" "not this time"
rm $ER_FLIGHTS/clashed; export NEW=
ci ci_old passes_beside clashes; so "one that fails beside others and passes alone is green" "exit $code" "exit 0"
rm $ER_FLIGHTS/clashed; NEW=clashes
ci ci_clash passes_beside clashes; so "but red while it's new" "exit $code: $(<$out/runs/ci_clash.txt)" "exit 1" "clashes is new, and failed beside others" "::group::clashes.first" "another in its way"
unset NEW
cp $tools/regress.sh $tools/regress_whole.sh
print '#!/bin/zsh\nprint "regress run: now\\nregress passes: PASS, 1 s" > $1/summary.txt' > $tools/regress.sh
ci ci_cut passes; so "a run cut short is red" "exit $code: $(tail -n 1 $out/runs/ci_cut.txt)" "exit 1: the run was cut short"
mv $tools/regress_whole.sh $tools/regress.sh

# ----- soak.sh, its report a made-up one: its flight log is a line -----
print 'print("  held (first quarter\x27s median to the last\x27s): mem 100 to 100 MB")' > $tools/flight_report.py
soak() { said="$(ER_DOES=$1 HOME=$out/home $tools/soak.sh $out/runs/soak a_map 1 2>&1), exit $?" }
soak soaks
so "a soak that flies its minute passes" "$said" "SOAK PASS" "exit 0"
soak soak_unsaid
so "one that ends before its verdict, its minute flown, is judged by its rounds" "$said" "SOAK PASS" "by its 2 rounds" "exit 0"
soak soak_short
so "one that ends before both fails" "$said" "SOAK FAIL (it ended by itself, after 20 s of its 60)" "exit 1"
soak soak_falls
so "one that crashes after 20 s fails, and says when" "$said" "SOAK FAIL (a crash, after 20 s of its 60)" "exit 1"
soak soak_falls_at_once
so "one that crashes at once fails, not judged by the log of the one before" "$said" "NO FLIGHT LOG FAIL (a crash)" "exit 1"

# ----- flights.sh replay, the report a made-up one: a flight's file by name -----
print 'import sys; print("a header"); print("  72.0 frames a second of", sys.argv[1].rsplit("/", 1)[-1])' > $tools/flight_report.py
rm -f $flights/*
flight=$out/runs/20260101-000000_a_map.jsonl
print '{"h":{"map":"a_map.json"}}\n{"t":0.5,"state":{}}' > $flight
cp $flight $flights/
# (into a folder that has a file of someone's in it, and an earlier replay's log)
theirs=$out/runs/theirs
mkdir -p $theirs/photos
replay() {
  print kept > $theirs/photos/one; print kept > $theirs/notes.txt; print '{}' > $theirs/replay.jsonl
  rm -f $flights/*_a_map.jsonl(N) $flights/a_map.jsonl $flights/*_another.jsonl(N); cp $flight $flights/
  said="$(ER_DOES=$1 ER_LOG=20260101-000001_a_map.jsonl HOME=$out/home $tools/flights.sh replay $flight mac $theirs 2>&1), exit $?"
}
again="72.0 frames a second of replay.jsonl"
replay replays
so "a replay that got to its end is reported" "$said" "$again" "exit 0"
so "and leaves what else is in its folder" "$(cat $theirs/photos/one $theirs/notes.txt | xargs)" "kept kept"
so "and the pilot's flight where it was" "$(ls $flights)" "${flight:t}"
replay replays_beside
so "a flight the pilot began on that map meanwhile is left too" "$(ls $flights | xargs), $said" "${flight:t} 20260101-000005_a_map.jsonl" "$again" "exit 0"
cp $flight $theirs/replay.jsonl
said="$(ER_DOES=replays ER_LOG=20260101-000001_a_map.jsonl HOME=$out/home $tools/flights.sh replay $theirs/replay.jsonl mac $theirs 2>&1), exit $?"
so "a replay's own log isn't replaced by its replay" "$said, $(wc -l < $theirs/replay.jsonl | xargs)" "name another folder" "exit 1, 2"
for how in "refused:no states to follow" "falls:it ended with" "cut:it never got to the flight's end" "unlogged:it left no flight log of its own"; do
  replay replay_${how%%:*}
  so "one that ${how%%:*} fails, and says why" "$said" "REPLAY FAIL (mac)" "${how#*:}" "exit 1"
  [[ $said == *$again* ]] && so "with no numbers of its own" "$said"
done

# ----- flights.sh pull and quest_hold.sh off, a made-up adb with the app's files in a folder here; its calls kept -----
headset=$out/headset
adb=$out/home/Library/Android/sdk/platform-tools/adb
mkdir -p $headset/files/flights ${adb:h}
export ER_HEADSET=$headset
cat > $adb <<'ADB'
#!/bin/zsh
print -r -- "$*" >> $ER_HEADSET/calls
[[ -e $ER_HEADSET/away ]] && { print -u2 "adb: no devices/emulators found"; exit 1 }
what=$1; shift
case $what in
  get-state) print device ;;
  # (the headset's shell: one string; the app's folder is where run-as begins)
  shell|exec-out)
    said="$(cd $ER_HEADSET && sh -c "run_as() { shift; \"\$@\"; }; ${*/run-as/run_as}"; print x)"
    said=${said%x}
    [[ $what == exec-out && -e $ER_HEADSET/slow ]] && sleep 20
    [[ $what == exec-out && -e $ER_HEADSET/cable_out ]] && said=${said[1,20]}
    print -rn -- $said ;;
esac
ADB
chmod +x $adb
pull() { said="$(HOME=$out/home $tools/flights.sh pull 2>&1), exit $?"; }
on_mac=$out/repo/flights
rm -f $flights/*; rm -rf $on_mac
pull
so "a headset without a flight has none copied" "$said" "0 of the headset's 0 flights were new" "exit 0"
for k in 1 2 "3 with a space"; do print -r -- "flight $k, as the headset has it" > "$headset/files/flights/2027010$k.jsonl"; done
print "not a flight" > $headset/files/flights/notes.txt
print "the Mac's own" > $flights/20270104.jsonl
pull
so "the headset's flights are copied, and the Mac's" "$said" "3 of the headset's 3 flights were new" "mac/20270104.jsonl" "exit 0"
so "each as it is there, and nothing else" "$(diff -r -x notes.txt $headset/files/flights $on_mac/quest 2>&1; ls $on_mac/quest/notes.txt 2> /dev/null)"
rm $headset/files/flights/20270101.jsonl $headset/calls
print "and flown on" >> $headset/files/flights/20270102.jsonl
pull
so "then only one that has grown, and the one it let go of stays" "$said, $(grep -c exec-out $headset/calls), $(ls $on_mac/quest | wc -l | xargs)" "1 of the headset's 2 flights were new" "exit 0, 1, 3"
so "whole" "$(cmp $headset/files/flights/20270102.jsonl $on_mac/quest/20270102.jsonl)"
print "further" >> $headset/files/flights/20270102.jsonl
touch $headset/cable_out
pull
so "one that's cut short leaves the copy there was, and says so" "$said, $(tail -n 1 $on_mac/quest/20270102.jsonl), $(ls $on_mac/quest | wc -l | xargs)" "1 of the headset's flights didn't come over whole" "exit 1, and flown on, 3"
rm $headset/cable_out $headset/calls
HOME=$out/home $tools/quest_hold.sh off test > /dev/null 2>&1
so "a test's own hold that ends copies nothing" "$(grep -c exec-out $headset/calls)" "0"
print "a test's own, still flying" > $flights/20270106.jsonl
HOME=$out/home $tools/quest_hold.sh off > /dev/null 2>&1
so "a session's that ends copies first, then lets go" "$(grep -oE 'exec-out|automation_disable' $headset/calls | xargs), $(tail -n 1 $on_mac/quest/20270102.jsonl)" "automation_disable exec-out automation_disable, further"
so "and none of the Mac's, where a test may be flying" "$(ls $on_mac/mac/20270106.jsonl 2> /dev/null)"
rm $flights/20270106.jsonl $headset/calls
print "once more" >> $headset/files/flights/20270102.jsonl
touch $headset/slow
HOME=$out/home $tools/quest_hold.sh off > $out/stopped.txt 2>&1 &
stopping=$!
for k in {1..50}; do grep -qs exec-out $headset/calls && break; sleep 0.1; done
kill $stopping; wait $stopping
so "one that's stopped as it copies lets go at once all the same" "$(grep -oE 'exec-out|automation_disable' $headset/calls | xargs), $(<$out/stopped.txt), $(tail -n 1 $on_mac/quest/20270102.jsonl)" "exec-out automation_disable" "hold off" ", further"
rm $headset/slow
touch $headset/cable_out
so "and one whose copying is cut short says so, and lets go" "$(HOME=$out/home $tools/quest_hold.sh off 2>&1)" "not all of the pilot's new flights are on the Mac" "hold off"
rm $headset/cable_out
touch $headset/away; print "a newer one" > $flights/20270105.jsonl
pull
so "with no headset there the Mac's are copied still" "$said" "adb doesn't reach the headset" "mac/20270105.jsonl" "exit 0"

(( wrong )) && print "VERDICTS FAIL: their logs are in $out" || print "VERDICTS PASS"
exit $wrong
