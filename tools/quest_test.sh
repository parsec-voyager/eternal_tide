#!/bin/zsh
# quest_test.sh <out folder> <timeout s> <arg>...: the args written to the app's user://launch_args, the app restarted in the
# headset (with --follow instead of args: the app left running as it is, the user where they are), its log followed: each "XR SHOT <name>" line a picture (<out>/<name>.png, the left eye's half), every line
# with XR or godot errors kept in <out>/log.txt, VrApi lines in <out>/vrapi.txt; ends at XR ... DONE/PASS/FAIL, with the app, or at the timeout.
# Each picture three ways: <name>.full.png the headset's whole picture (its two eyes side by side, each turned: the
# displays are canted), <name>.eye.png its middle (the inner half of each eye) and <name>.png that made small.
# A test's app is then restarted plain (the log before that is in <out>/all.txt): left running, the user flew on in it
# with the test's args, a test profile among them, and what they set there went into that, not their own.
# Off a face (its proximity sensor's last event PROX_OFF: on a table, no one need wear it) the headset is woken and held
# awake as if worn for the test (quest_hold.sh's hold, no longer than the test, so its watch on the headset ends it if
# this can't); under a session's hold (quest_hold.sh) it is already awake and stays held. Lying still
# since it woke, it never starts tracking (its log says "Device is static" each second), so it has no boundary, and the
# boundary's setup screen blocks every launch ("a Guardian dialog is currently showing"): then the boundary is paused
# for the test, as it is with the boundary's dialog in front. Tracking (worn, or put down after), it is left on, unless
# the app then never starts in 20 s or draws nothing in 25 (the launch held for a boundary it can't find): then it's
# paused too and the app launched again with the same args, three launches at most. All undone when this ends, however
# it ends but a kill -9: a headset this woke then sleeps. (Held, the headset no longer says whether it is worn: tracking
# tells.)
# (taken here: in a function $0 is the function's name)
here=${0:A:h}
A=~/Library/Android/sdk/platform-tools/adb
P=org.eternaltide.flight
out=$1; limit=$2; shift 2
mkdir -p $out
held=0; woke=0; paused=-
# Whether the headset is still held for this test, or was never to be (worn)
holds() { (( ! held && ! woke )) || [[ $($here/quest_hold.sh status 2>/dev/null) == held* ]] }
restore() {
  [[ $paused != - ]] && $A shell setprop debug.oculus.guardian_pause ${paused:-0}
  # (a hold that ended by itself keeps its reason, which stops the next test: not `off`)
  (( woke )) && holds && $here/quest_hold.sh off test > /dev/null
  (( held )) && $here/quest_hold.sh busy 0
  (( woke || held )) && echo "headset: $( [[ $paused != - ]] && echo "boundary back as it was, " )$( (( held )) && echo "still held" || echo "left to sleep")"
  true
}
trap restore EXIT
trap 'exit 1' INT TERM HUP
hold=$($here/quest_hold.sh status 2>/dev/null)
if [[ $hold == *(too hot|no power|heat unknown)* ]]; then
  echo "quest_test.sh: $(head -1 <<< $hold): nothing started. Its charger and its heat looked at, quest_hold.sh on or off"
  trap - EXIT
  exit 3
fi
if [[ $hold == held* ]]; then
  $here/quest_hold.sh busy $limit
  (( $? == 3 )) && { trap - EXIT; exit 3 }
  held=1
fi
if (( ! held )) && $A shell dumpsys vrpowermanager | grep -q "LastEvent: PROX_OFF"; then
  # (a hold of the test's own length, so it ends by itself too if the Mac doesn't live to end it)
  $here/quest_hold.sh on $(( (limit + 900) / 3600.0 )) > /dev/null || { trap - EXIT; exit 3 }
  woke=1
  $here/quest_hold.sh busy $limit
fi
now=$($A shell 'date +"%m-%d %H:%M:%S.000"' | tr -d '\r')
# (or its dialog up: it blocks every launch)
if $A shell dumpsys activity activities | grep -q "topResumedActivity=.*GuardianDialogActivity" || timeout 4 $A logcat -T "$now" -e "Device is static" -m 1 > /dev/null 2>&1; then
  paused=$($A shell getprop debug.oculus.guardian_pause | tr -d '\r')
  $A shell setprop debug.oculus.guardian_pause 1
fi
(( woke || held )) && echo "headset: $( (( held )) && echo "held (quest_hold.sh)" || echo "woken, held awake"), $( [[ $paused != - ]] && echo "lying still: its boundary paused for the test" || echo "tracking: its boundary left on")"
follow=0
if [[ $1 == --follow ]]; then
  follow=1
  $A logcat -c
else
  printf '%s\n' "$@" | $A shell "run-as $P sh -c 'cat > files/launch_args'"
  $A shell am force-stop $P
  # (the log's ring is 256 KiB as the headset starts: with its controllers asleep the runtime writes thousands of
  # lines a second about them, and a test's first half minute was gone from the log before it ended. 16 MiB till
  # the headset restarts)
  $A logcat -G 16M
  $A logcat -c
  $A shell am start -n $P/com.godot.game.GodotAppLauncher > /dev/null
fi
start=$(date +%s)
ran=
seen=0
tries=1
: > $out/log.txt
# (an earlier test's, in the same folder: read below as this one's app having run)
: > $out/all.txt
while (( $(date +%s) - start < limit )); do
  sleep 1
  PID=$($A shell pidof $P | tr -d '\r')
  ended=0
  if [[ -z $PID ]]; then
    # The app gone again as it started: launched too soon after an install or a stop, the headset has no surface for
    # it yet ("Couldn't create Android Surface", "Unable to create DisplayServer") and the engine gives up. Launched
    # again after a moment, three times at most (10 December 2026: five tests of a day ended with no result so)
    if (( ! follow && tries < 3 && $(date +%s) - start > 3 )) && $A logcat -d -t 600 2>/dev/null | grep -q "Unable to create DisplayServer"; then
      again=display
    # (never started at all: the launch held before the app has a process; one that ran and
    # is gone has crashed, and isn't tried again)
    elif (( ! follow && tries < 3 && $(date +%s) - start > 20 )) && ! grep -qsE "godot\s*:" $out/all.txt; then
      again=held
    else
      again=
    fi
    if [[ -n $again ]]; then
      holds || break
      tries=$((tries + 1))
      if [[ $again == held ]]; then
        [[ $paused == - ]] && paused=$($A shell getprop debug.oculus.guardian_pause | tr -d '\r')
        $A shell setprop debug.oculus.guardian_pause 1
        echo "headset: the app never started in 20 s (its launch held): boundary paused, launched again ($tries)"
      else
        echo "headset: the app didn't start (no surface yet): launched again ($tries)"
      fi
      $A shell am force-stop $P
      sleep 3
      $A logcat -c
      printf '%s\n' "$@" | $A shell "run-as $P sh -c 'cat > files/launch_args'"
      $A shell am start -n $P/com.godot.game.GodotAppLauncher > /dev/null
      start=$(date +%s)
      ran=
    fi
    { [[ -n $ran ]] && (( ! follow && $(date +%s) - start > 3 )) } || continue
    # The test over and the app gone since the last look: what it said last, its verdict above all, is still in the log
    # (22 December 2026: two tests that quit as they said it were waited for to the limit, and read as without one)
    PID=$ran
    ended=1
  fi
  ran=$PID
  $A logcat -d --pid=$PID 2>/dev/null > $out/all.txt
  # The app running but its engine never started: the system holding the launch (13 December 2026: the headset just
  # put down on a table, tracking, so its boundary left on, found no boundary to keep, "ANCHOR_QUERY_FAILED", and the
  # app sat 4 minutes with no frame drawn and nothing logged). Its boundary paused and the app launched again
  if (( ! follow && tries < 3 && $(date +%s) - start > 25 )) && ! grep -qE "godot\s*:" $out/all.txt; then
    holds || break
    tries=$((tries + 1))
    [[ $paused == - ]] && paused=$($A shell getprop debug.oculus.guardian_pause | tr -d '\r')
    $A shell setprop debug.oculus.guardian_pause 1
    echo "headset: the app drew nothing in 25 s (the launch held by its boundary): boundary paused, launched again ($tries)"
    $A shell am force-stop $P
    sleep 3
    $A logcat -c
    printf '%s\n' "$@" | $A shell "run-as $P sh -c 'cat > files/launch_args'"
    $A shell am start -n $P/com.godot.game.GodotAppLauncher > /dev/null
    start=$(date +%s)
    ran=
    continue
  fi
  grep -E "godot\s*:" $out/all.txt | grep -E "XR |ERROR|SCRIPT|launch args|ErScene|ErSurfaceMap|ErEarth|xr:" | sed 's/^.*godot *: //' > $out/log.txt
  grep "VrApi" $out/all.txt | grep "FPS=" > $out/vrapi.txt
  n=$(grep -c "^XR SHOT" $out/log.txt)
  while (( seen < n )); do
    seen=$((seen + 1))
    name=$(grep "^XR SHOT" $out/log.txt | sed -n "${seen}p" | sed 's/^XR SHOT //' | tr -d '\r' | tr ' /' '__')
    $A exec-out screencap -p > $out/$name.full.png 2>/dev/null
    sips -c 2208 2064 --cropOffset 0 0 $out/$name.full.png --out $out/$name.eye.png > /dev/null 2>&1
    sips -Z 800 $out/$name.eye.png --out $out/$name.png > /dev/null 2>&1
  done
  (( ended )) && break
  grep -qE "^XR [A-Z]+ (DONE|PASS|FAIL)" $out/log.txt && break
done
if (( ! follow )); then
  $A shell am force-stop $P
  # (the test's arguments, if the app never started to read and delete them: the plain start below would run the test
  # again with nobody watching, the review of 18 December 2026)
  $A shell "run-as $P rm -f files/launch_args" 2> /dev/null
  # (not on a headset whose hold ended meanwhile, for its heat or its power: it sleeps)
  holds && $A shell am start -n $P/com.godot.game.GodotAppLauncher > /dev/null
fi
cat $out/log.txt
