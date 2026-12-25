#!/bin/zsh
# quit_check.sh <out folder> [<map>...]: the app closed with work still under way. A line for each quit; its status is 1
# if one didn't end well.
# - On Linux, without a window: right after a map's loaded, a little later, in a dive, just after another map's begun to
#   load, with a map's picture being saved and with much work of low priority waiting for a thread (Godot, left to
#   itself, then never closes). Godot takes the engine out of memory as it closes, and a thread still at
#   work in it then falls: in the headset, seldom, "Fatal signal 11 ... (er map let go)". Linux wouldn't let go of it by
#   itself: tools/quit_check.c has it do so, and names the threads that fall. The line says how long the app took to let
#   go; never is a FAIL too.
# - On Linux with xvfb-run, or on a Mac, in a window: with a map's picture being read back from the graphics card, and with
#   one being saved. If what Godot is to call then is a script's, it's let go after the scripts' language, a crash.
#   tools/quit_check.sh /tmp/quits                               (the maps below that are there)
#   tools/quit_check.sh /tmp/quits res://maps/knot_smooth.json
# GODOT: Godot's program (default godot, the app's on a Mac); GODOT_PROJECT: the project (default this checkout's godot/).
set -u
out=${1:?the folder for its output}
shift
mkdir -p $out
out=${out:A}
here=${0:A:h}
project=${GODOT_PROJECT:-$here:h/godot}
mac=
[[ $(uname) == Darwin ]] && mac=1
godot=${GODOT:-${${mac:+/Applications/Godot.app/Contents/MacOS/Godot}:-godot}}
maps=($@)
if (( ! $# )); then
    # A smooth chart's preparation and its long letting go; levels built on threads; the Earth's downloads; a planet's
    for map in darb_torus_smooth_frames plane_penrose_frames google_earth.earth sphere_cube.sphere sierpinski.fractal; do
        [[ -e $project/maps/$map.json ]] && maps+=(res://maps/$map.json)
    done
fi
[[ -n $mac ]] || cc -shared -fPIC -Wall -o $out/quit_check.so $here/quit_check.c -ldl || exit 1

failed=0
quit() {
    local log=$out/${1:t:r}_$2.txt
    shift 2
    HOME=$out/home LD_PRELOAD=$out/quit_check.so timeout -s KILL 90 $godot --headless --max-fps 72 --path $project \
        --audio-driver Dummy -- --map=$map --test=res://tests/quit.gd --profile=$out/profile.json --tiles=synthetic "$@" > $log 2>&1
    local ended=$?
    # (numbered ones together: earth-fetch-10, earth-fetch-11, ...)
    local fell=(${(f)"$(sed -n 's/^FELL //p' $log | sed 's/-[0-9]*$//' | sort -u)"})
    local gone=$(awk '/^QUIT ASKED/ { asked = $3 } /^LIBRARY GONE/ { print $3 - asked " ms" } /^LIBRARY KEPT/ { print "kept" }' $log)
    local verdict=PASS
    if (( $#fell || ended )) || [[ -z $gone ]]; then
        verdict=FAIL
        failed=1
    fi
    print "quit $log:t:r: $verdict, let go after ${gone:-(never: see $log)}${fell:+, FELL: ${(j:, :)fell}}$( (( ended )) && print ", ENDED with $ended")"
}
# (its first argument the line's name, then the test's)
in_window() {
    local log=$out/window_$1.txt name=$1
    shift
    HOME=$out/home timeout -s KILL 90 $window $godot --path $project --rendering-method mobile --resolution 960x540 \
        --audio-driver Dummy -- --window --no-link --map=$here:h/vectors/maps/plane_penrose_frames.json \
        --test=res://tests/quit.gd --profile=$out/profile.json "$@" > $log 2>&1
    local ended=$? verdict=PASS
    if (( ended )) || grep -q "QUIT FAIL" $log || ! grep -q "^QUIT ASKED" $log; then
        verdict=FAIL
        failed=1
    fi
    print "quit window_$name: $verdict, ended with $ended"
}
mkdir -p $out/home
if [[ -z $mac ]]; then
    for map in $maps; do
        for after in 0 0.3 1 5; do quit $map after_$after --after=$after; done
        quit $map dive --after=4 --autopilot=60 --dive=8
        quit $map picture --after=1 --picture
        quit $map busy --after=1 --busy
        quit $map then_another --after=0.2 --then=$maps[1]
    done
fi
window=()
[[ -n $mac ]] || window=(xvfb-run -a -s "-screen 0 960x540x24")
if [[ -n $mac ]] || whence xvfb-run > /dev/null; then
    for i in {1..3}; do
        in_window reading --reading
        in_window saving --picture
    done
else
    print "quit: no xvfb-run, so none with a map's picture being read"
fi
exit $failed
