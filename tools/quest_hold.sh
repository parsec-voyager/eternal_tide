#!/bin/zsh
# quest_hold.sh on [hours] | off | status: the headset held awake as if worn for a working session, so it never sleeps
# and so never locks: unlocked once by the user, it stays unlocked on their head and on the table while their flights
# and the tests take turns (putting it on or taking it off doesn't end the hold). A session's length is the user's:
# told when 3 hours are up, they say whether to go on (`on` again) or stop (`off`). `off` as soon as the tests are done:
# it copies the pilot's new flights to the Mac first (flights.sh pull), the headset still awake and nothing being timed.
# A forgotten hold ends by itself, watched from the headset (a shell there, its files /data/local/tmp/er_hold*), so
# also with the Mac asleep or the cable out:
#   30 minutes after the last test ended (quest_test.sh sets the time in er_hold.idle, never within its own limit)
#   a minute without power, or without a word of its battery
#   its battery at 52 degrees (held, it stays at 44 to 50)
#   8 hours after `on`, unless given
# And if the watch itself is gone, killed by the headset or never started, the hold has nobody to renew it: it's asked
# for 3 minutes at a time (prox_close's `duration`, as Meta's own command line sends it, "auto-reenables after"), by the
# watch alone, never from here.
# Ended, the headset sleeps (and locks) after its own sleep timer, or goes on for whoever wears it; after heat or lost
# power, lying down, at once, the app stopped. `status` says why one ended. After those two quest_test.sh starts nothing
# until `on` or `off`: it would wake it again.
# (23 December 2026: left on after the last test, on a Mac running on its own battery. The Mac's ran empty, and the
# headset, still held awake, went from 44 to 70 degrees in 7 minutes and shut off. So `on` wants the Mac on its charger,
# and so does each test.)
A=~/Library/Android/sdk/platform-tools/adb
F=/data/local/tmp/er_hold
# (the headset off the Mac's cable, on a wall charger, isn't there for adb: every step then fails, and `off` said "hold
# off" with the hold running on to its safety stop, 21 December 2026; so a headset adb can't reach is said, not acted on)
if [[ $($A get-state 2>/dev/null) != device ]]; then
  echo "quest_hold.sh: adb doesn't reach the headset (off the Mac's cable?): nothing done; a hold still on ends by itself (without power in a minute)" >&2
  exit 2
fi
# (the watch, if it's running: by its name too, its number may be another's since the headset restarted. kill -9: the
# headset's sh doesn't die of a TERM while it waits on its sleep)
WATCH="p=\$(cat $F.pid 2>/dev/null); [ -n \"\$p\" ] && grep -q er_hold.sh /proc/\$p/cmdline 2>/dev/null"
charged() {
  pmset -g batt | grep -q "'AC Power'" && return
  echo "quest_hold.sh: the Mac isn't on its charger, and the headset's power comes from it: $1" >&2
  exit 3
}
case $1 in
on)
  charged "no hold started"
  secs=$(printf %.0f $(( ${2:-8} * 3600.0 )))
  # (a file of its own put in the old one's place: an earlier hold's watch may still be reading that)
  $A shell "cat > $F.new && mv $F.new $F.sh" <<'WATCH'
# er_hold.sh <seconds at most> <its end, by the headset's date>
F=/data/local/tmp/er_hold
# Its clock is the time since the headset started: its date can be days off until it has reached the network
up() { read t rest < /proc/uptime; echo ${t%%.*}; }
hold() { am broadcast -a com.oculus.vrpowermanager.prox_close --ei duration 180000 > /dev/null; }
# (an earlier hold's watch goes only now that this one runs: never a hold without one)
old=$(cat $F.pid 2>/dev/null)
[ -n "$old" ] && grep -q er_hold.sh /proc/$old/cmdline 2>/dev/null && kill -9 $old
rm -f $F.ended
echo $(( $(up) + 1800 )) > $F.idle
echo $2 > $F
echo $$ > $F.pid
hold
stop=$(( $(up) + $1 )) unpowered=0 unread=0 looks=0 why=
while [ -z "$why" ]; do
  sleep 30
  # (another hold's watch has taken over. Its files gone is no such thing: then the hold ends)
  owner=$(cat $F.pid 2>/dev/null)
  [ -n "$owner" ] && [ "$owner" != $$ ] && exit 0
  [ -z "$owner" ] && why="its files gone"
  battery=$(dumpsys battery)
  degrees=$(echo "$battery" | sed -n 's/^ *temperature: \([0-9]*\)[0-9].*/\1/p')
  idle=$(cat $F.idle 2>/dev/null)
  case $battery in *"powered: true"*) unpowered=0;; *) unpowered=$((unpowered + 1));; esac
  [ -n "$degrees" ] && unread=0 || unread=$((unread + 1))
  [ $(up) -ge ${idle:-$stop} ] && why="no test for 30 minutes"
  [ $(up) -ge $stop ] && why="its safety stop"
  [ $unread -ge 2 ] && why="its heat unknown"
  [ $unpowered -ge 2 ] && why="no power"
  [ ${degrees:-0} -ge 52 ] && why="too hot"
  # (renewed once a minute; not while it's asleep, put to sleep by its button: that might wake it)
  looks=$((looks + 1))
  if [ -z "$why" ] && [ $((looks % 2)) = 0 ]; then
    case $(dumpsys power) in *mWakefulness=Asleep*) ;; *) hold;; esac
  fi
done
echo "$(date '+%d %B %H:%M'): $why, its battery at ${degrees:-?} degrees" > $F.ended
am broadcast -a com.oculus.vrpowermanager.automation_disable > /dev/null
rm -f $F $F.pid $F.idle
sleep 5
# (the hold over, its sensor's last event is the real one again: off a face, nobody is
# flying. Unless a new hold has begun meanwhile)
case $why in "no power" | "too hot" | "its heat unknown")
  if [ ! -f $F ] && dumpsys vrpowermanager | grep -q "LastEvent: PROX_OFF"; then
    am force-stop org.eternaltide.flight
    input keyevent KEYCODE_SLEEP
  fi;;
esac
WATCH
  end=$(( $($A shell date +%s | tr -d '\r') + secs ))
  $A shell input keyevent KEYCODE_WAKEUP
  $A shell "nohup sh $F.sh $secs $end > /dev/null 2>&1 &"
  sleep 2
  now=$($0 status)
  print -r -- $now
  [[ $now == held* ]] || { echo "quest_hold.sh: its watch didn't start: no hold" >&2; exit 4 }
  ;;
off)
  # (in one go: cut short after the watch is gone, the hold runs out by itself)
  let_go() {
    $A shell "$WATCH && kill -9 \$p; rm -f $F $F.pid $F.idle $F.ended; am broadcast -a com.oculus.vrpowermanager.automation_disable > /dev/null"
    echo "hold off: the headset sleeps (and locks) after its own sleep timer"
  }
  # (however the copying goes, the hold ends: stopped by a signal in the middle of it too, so it's waited for in the
  # background, where a signal is heard at once)
  trap let_go EXIT
  trap 'kill $copying 2> /dev/null; exit 1' INT TERM HUP
  # (`off test` is quest_test.sh's, whose test's own log may still be among the flights. And the headset's alone: a test
  # flying on the Mac meanwhile has its log among the Mac's)
  if [[ ${2:-} != test ]]; then
    timeout 300 ${0:A:h}/flights.sh pull quest &
    copying=$!
    wait $copying || echo "quest_hold.sh: not all of the pilot's new flights are on the Mac: tools/flights.sh pull quest, with the headset awake" >&2
  fi
  ;;
busy) # (quest_test.sh's: a test of so many seconds at most starts, or 0, one has ended)
  (( $2 )) && charged "no test started"
  $A shell "[ -f $F ] && read t rest < /proc/uptime && echo \$(( \${t%%.*} + $2 + 1800 )) > $F.idle"
  ;;
status)
  until=$($A shell "$WATCH && cat $F" | tr -d '\r')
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
