#!/bin/zsh
# quest_hold.sh on [hours] | off | status: the headset held awake as if worn for a working session, so it never sleeps
# and so never locks: unlocked once by the user, it stays unlocked on their head and on the table while their flights
# and the tests take turns (putting it on or taking it off doesn't end the hold). A session's length is the user's:
# told when 3 hours are up, they say whether to go on (`on` again) or stop (`off`). `off` as soon as the tests are done.
# A forgotten hold ends by itself, watched from the headset (a shell there, its files /data/local/tmp/er_hold*), so
# also with the Mac asleep or the cable out:
#   30 minutes after the last test ended (quest_test.sh sets the time in er_hold.idle, never within its own limit)
#   a minute without power
#   its battery at 52 degrees (held, it stays at 44 to 50)
#   8 hours after `on`, unless given
# Ended, the headset sleeps (and locks) after its own sleep timer, or goes on for whoever wears it; after heat or lost
# power, lying down, at once, the app stopped. `status` says why one ended. After those two quest_test.sh starts nothing
# until `on` or `off`: it would wake it again.
# (23 December 2026: left on after the last test, on a Mac running on its own battery. The Mac's ran empty, and the
# headset, still held awake, went from 44 to 70 degrees in 7 minutes and shut off. So `on` wants the Mac on its charger.)
A=~/Library/Android/sdk/platform-tools/adb
F=/data/local/tmp/er_hold
# (the headset off the Mac's cable, on a wall charger, isn't there for adb: every step then fails, and `off` said "hold
# off" with the hold running on to its safety stop, 21 December 2026; so a headset adb can't reach is said, not acted on)
if [[ $($A get-state 2>/dev/null) != device ]]; then
  echo "quest_hold.sh: adb doesn't reach the headset (off the Mac's cable?): nothing done; a hold on stays on to its safety stop" >&2
  exit 2
fi
# (kill -9: the headset's sh doesn't die of a TERM while it waits on its sleep)
stop_timer() { $A shell "kill -9 \$(cat $F.pid 2>/dev/null) 2>/dev/null; rm -f $F $F.pid $F.idle $F.ended" }
case $1 in
on)
  if ! pmset -g batt | grep -q "'AC Power'"; then
    echo "quest_hold.sh: the Mac isn't on its charger, and the headset's power comes from it: no hold started" >&2
    exit 3
  fi
  secs=$(printf %.0f $(( ${2:-8} * 3600.0 )))
  stop_timer
  # It ends only its own hold (the end time it was given still in $F): one left over from an earlier hold never ends a
  # later one. Its script is the same every time, so rewriting it under a running one changes nothing. Its clock is the
  # time since the headset started: its date can be days off until it has reached the network.
  $A shell "cat > $F.sh" <<'WATCH'
F=/data/local/tmp/er_hold
echo $$ > $F.pid
up() { read t rest < /proc/uptime; echo ${t%%.*}; }
stop=$(( $(up) + $1 )) unpowered=0 why=
while [ -z "$why" ]; do
  sleep 30
  [ "$(cat $F 2>/dev/null)" = "$2" ] || exit 0
  battery=$(dumpsys battery)
  degrees=$(echo "$battery" | sed -n 's/^ *temperature: \([0-9]*\)[0-9].*/\1/p')
  idle=$(cat $F.idle 2>/dev/null)
  case $battery in *"powered: true"*) unpowered=0;; *) unpowered=$((unpowered + 1));; esac
  [ $(up) -ge ${idle:-$stop} ] && why="no test for 30 minutes"
  [ $(up) -ge $stop ] && why="its safety stop"
  [ $unpowered -ge 2 ] && why="no power"
  [ ${degrees:-0} -ge 52 ] && why="too hot"
done
echo "$(date '+%d %B %H:%M'): $why, its battery at $degrees degrees" > $F.ended
am broadcast -a com.oculus.vrpowermanager.automation_disable > /dev/null
rm -f $F $F.pid $F.idle
sleep 5
# (the hold over, its sensor's last event is the real one again: off a face, nobody is flying)
case $why in "no power" | "too hot")
  if dumpsys vrpowermanager | grep -q "LastEvent: PROX_OFF"; then
    am force-stop org.eternaltide.flight
    input keyevent KEYCODE_SLEEP
  fi;;
esac
WATCH
  end=$(( $($A shell date +%s | tr -d '\r') + secs ))
  $A shell "echo $end > $F"
  $0 busy 0
  $A shell input keyevent KEYCODE_WAKEUP
  $A shell am broadcast -a com.oculus.vrpowermanager.prox_close > /dev/null
  $A shell "nohup sh $F.sh $secs $end > /dev/null 2>&1 &"
  $0 status
  ;;
off)
  stop_timer
  $A shell am broadcast -a com.oculus.vrpowermanager.automation_disable > /dev/null
  echo "hold off: the headset sleeps (and locks) after its own sleep timer"
  ;;
busy) # (quest_test.sh's: a test of so many seconds at most starts, or 0, one has ended)
  $A shell "[ -f $F ] && read t rest < /proc/uptime && echo \$(( \${t%%.*} + $2 + 1800 )) > $F.idle"
  ;;
status)
  until=$($A shell "kill -0 \$(cat $F.pid 2>/dev/null) 2>/dev/null && cat $F" | tr -d '\r')
  if [[ -n $until ]]; then
    left=$(( (until - $(date +%s)) / 60 ))
    echo "held: safety stop at $(date -r $until +%H:%M) ($(( left / 60 )) h $(( left % 60 )) min left)"
  else
    ended=$($A shell "cat $F.ended 2>/dev/null" | tr -d '\r')
    echo "no hold${ended:+ (the last ended by itself, $ended)}"
  fi
  $A shell dumpsys vrpowermanager | grep -E "Virtual proximity state|LastEvent"
  ;;
*)
  echo "usage: quest_hold.sh on [safety stop hours, 8] | off | status"; exit 1
  ;;
esac
