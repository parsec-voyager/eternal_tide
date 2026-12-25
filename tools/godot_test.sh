#!/bin/zsh
# godot_test.sh <out folder> [Godot's own options] -- <the flight's arguments>: a test flight of the Godot project that
# stays out of the way of whoever is at the Mac. Launched without being brought forward (`open -g`), and since Godot
# brings itself forward as it starts all the same, a test (`--test=` among its arguments) hides the application (the
# extension's window.rs, main.gd's _ready()): its window is in front for a moment at most, and is seen again only by
# switching to Godot. Hidden, it's drawn and timed as a shown one (main.gd). `--show` among the flight's arguments
# leaves the window up, to watch a test. Nothing of it is played aloud either (Godot's Dummy audio driver: the sound is
# mixed all the same, so a test can measure it).
# Waits for the flight to end; its output is <out>/log.txt (its errors after its prints), and --out=<out> is given to
# the flight. Exits as the flight ended: 0 only if it closed by itself with 0. Any other end has a last line in the log,
# "GODOT_TEST ENDED ...", "GODOT_TEST STUCK ..." or "GODOT_TEST STOPPED ...", which the runners read (regress.sh, the
# batteries, soak.sh): a flight that crashed after its PASS was a pass till 25 December 2026.
#   tools/godot_test.sh /tmp/out -- --map=res://maps/torus_strapwork.json --test=res://tests/dive_cost.gd --autopilot=10
#   tools/godot_test.sh /tmp/out --rendering-method mobile -- --map=... --test=...
# GODOT_APP: the app (default /Applications/Godot.app); GODOT_PROJECT: the project (default this checkout's godot/).
# On Linux, and on Windows in MSYS2's zsh, it's for a machine nobody sits at (GitHub's: .github/workflows/game.yml): GODOT
# is Godot's program (default `godot`), its window is up on the screen there is, or on Linux on a made-up one if there's
# none (xvfb-run), and a stuck flight ends with the time limit of whoever runs this.
set -u
[[ $OSTYPE == linux* && -z ${DISPLAY:-} ]] && exec xvfb-run -a -s "-screen 0 1440x900x24" $0 "$@"
out=${1:?the folder for its output}
shift
mkdir -p "$out"
out=${out:A}
app=${GODOT_APP:-/Applications/Godot.app}
project=${GODOT_PROJECT:-${0:A:h:h}/godot}
own=()
while (( $# )) && [[ $1 != -- ]]; do
    own+=("$1")
    shift
done
(( $# )) && shift
# (open adds to the files it is given: a folder used again kept the last flight's output above this one's)
rm -f "$out/log.txt" "$out/errors.txt" "$out/stuck.txt"
gather() { [[ -s $out/errors.txt ]] && cat "$out/errors.txt" >> "$out/log.txt"; rm -f "$out/errors.txt" }
# Stopped from outside: its time was up
stopped() { gather; print "GODOT_TEST STOPPED: still running after $SECONDS s" >> "$out/log.txt"; exit 143 }
if [[ $OSTYPE != darwin* ]]; then
    "${GODOT:-godot}" --path "$project" --audio-driver Dummy "${own[@]}" -- "$@" --out="$out" \
        > "$out/log.txt" 2> "$out/errors.txt" &
    flight=$!
    # (given 5 s to go, then made to)
    trap 'kill $flight; for i in {1..50}; do kill -0 $flight 2> /dev/null || break; sleep 0.1; done; kill -9 $flight 2> /dev/null; stopped' TERM INT HUP
    wait $flight
    code=$?
    gather
    (( code )) && print "GODOT_TEST ENDED WITH $code$( (( code > 128 )) && print " ($(kill -l $(( code - 128 )) 2> /dev/null))")" >> "$out/log.txt"
    exit $code
fi
# Stopped (a `timeout` around this script, Ctrl-C), the flight is stopped too: Godot is LaunchServices' child, not in
# this script's process group, so a signal to the group reaches only open and this shell, and a test that never quit
# (a script error, a hang) went on hidden, on the GPU, under every later test's numbers. Found by its --out= (the
# last of its arguments, this flight's own folder). open runs in the background so the trap runs at once, not after it.
watcher=""
trap 'pkill -f -- "--out=$out\$"; [[ -n $watcher ]] && kill $watcher 2> /dev/null; stopped' TERM INT HUP
# (RUST_BACKTRACE handed to the app if it's set, and any ER_ variable, a diagnostic's switch: open gives it no
# environment of this shell's)
envs=()
[[ -n ${RUST_BACKTRACE:-} ]] && envs=(--env RUST_BACKTRACE=$RUST_BACKTRACE)
for name in ${(k)parameters[(I)ER_*]}; do envs+=(--env "$name=${(P)name}"); done
open -g -n -W -a "$app" "${envs[@]}" --stdout "$out/log.txt" --stderr "$out/errors.txt" --args --path "$project" --audio-driver Dummy "${own[@]}" -- "$@" --out="$out" &
flight=$!
# A flight that uses next to no CPU for GODOT_STUCK seconds (60) is stuck (a deadlock, a wait that never ends: a
# running one draws every frame, hidden or not, some tenths of a core; a stuck one's audio thread still runs, so not
# none): its threads are sampled into <out>/stuck.txt, it's killed, and the log says so.
# Asked to quit it wouldn't hear it, as Godot quits through its main loop, and would go on hidden under every later
# test. The app's own process, not open's (which waits on it, as idle as a stuck one). (A run that just stops mid-log
# with no STUCK line was stopped from outside: a shell watchdog that can't see Godot, outside the shell's processes,
# takes a batch of flights for idle unless told WATCHDOG_QUIET=0.)
stuck=${GODOT_STUCK:-60}
# (ended with the flight: watching for open, its own pid; the newest Godot of this --out, not a stale one's)
{
    seconds() { local t=(${(s.:.)1}) s=0 part; for part in $t; do (( s = s * 60 + part )); done; print $s; }
    last="" same=0
    while kill -0 $flight 2> /dev/null && sleep 10; do
        pid=$(pgrep -n -f -- "$app/Contents/MacOS/.*--out=$out\$")
        [[ -n $pid ]] || continue
        now=$(ps -o time= -p $pid 2> /dev/null | tr -d ' ')
        [[ -n $now ]] || continue
        now=$(seconds $now)
        # (under a hundredth of a core over the 10 s)
        if [[ -n $last ]] && (( now - last < 0.1 )); then
            (( (same += 10) >= stuck )) || { last=$now; continue; }
            sample $pid 5 -file "$out/stuck.txt"
            kill -9 $pid
            break
        fi
        last=$now same=0
    done
} > /dev/null 2>&1 &!
watcher=$!
wait $flight
code=$?
kill $watcher 2> /dev/null
gather
# (open waits for the app and says nothing of how it ended: 0 for one that crashed too. So the engine says it as Godot
# lets go of it, the last there is to close, crates/godot/src/lib.rs, and a flight without that word didn't get there)
if [[ -e $out/stuck.txt ]]; then
    print "GODOT_TEST STUCK: next to no CPU for ${stuck} s, killed; its threads in $out/stuck.txt" >> "$out/log.txt"
    code=124
elif (( ! code )) && ! grep -aq "^ErTest: closed" "$out/log.txt"; then
    print "GODOT_TEST ENDED without closing: a crash, or it was killed (or the extension in godot/bin/ is older than this script)" >> "$out/log.txt"
    code=70
elif (( code )); then
    print "GODOT_TEST ENDED WITH $code" >> "$out/log.txt"
fi
exit $code
