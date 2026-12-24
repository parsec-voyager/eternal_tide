#!/bin/zsh
# quit_check.sh <out folder> [<map>...]: the app closed with work still under way. A line for each time; its status is 1
# if one of them crashed.
# - On Linux, without a window: right after a map's loaded, a little later, in a dive and just after another map's begun to
#   load. Godot takes the engine out of memory as it closes, and a thread still at work in it then falls: in the headset,
#   seldom, "Fatal signal 11 ... (er map let go)". Linux wouldn't let go of it by itself: tools/quit_check.c has it do so,
#   and names the threads that fall. The line says how long the app took to let go; it's a FAIL too if it never did.
# - On Linux with xvfb-run, or on a Mac, in a window: as a map's picture for the panel is read back from the graphics card,
#   and as it's saved. A script Godot still holds then, to call it, is let go after its scripts' language, which crashes.
#   tools/quit_check.sh /tmp/quits                               (the maps below that are there)
#   tools/quit_check.sh /tmp/quits res://maps/knot_smooth.json
# GODOT: Godot's program (default godot, the app's on a Mac); GODOT_PROJECT: the project (default this checkout's godot/).
set -u
out=${1:?the folder for its output}
shift
mkdir -p $out/home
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

failed=0
let_go() {
    local log=$out/${1:t:r}_$2.txt
    shift 2
    HOME=$out/home LD_PRELOAD=$out/quit_check.so timeout -s KILL 90 $godot --headless --max-fps 72 --path $project \
        --audio-driver Dummy -- --map=$map --test=res://tests/quit.gd --profile=$out/profile.json --tiles=synthetic "$@" > $log 2>&1
    # (numbered ones together: earth-fetch-10, earth-fetch-11, ...)
    local fell=(${(f)"$(sed -n 's/^FELL //p' $log | sed 's/-[0-9]*$//' | sort -u)"})
    local gone=$(awk '/^QUIT ASKED/ { asked = $3 } /^LIBRARY GONE/ { print $3 - asked " ms" } /^LIBRARY KEPT/ { print "kept" }' $log)
    local verdict=PASS
    if (( $#fell )) || [[ -z $gone ]]; then
        verdict=FAIL
        failed=1
    fi
    print "quit $log:t:r: $verdict, let go after ${gone:-(never: see $log)}${fell:+, FELL: ${(j:, :)fell}}"
}
if [[ -z $mac ]]; then
    cc -shared -fPIC -Wall -o $out/quit_check.so $here/quit_check.c -ldl || exit 1
    for map in $maps; do
        for after in 0 0.3 1 5; do let_go $map after_$after --after=$after; done
        let_go $map dive --after=4 --autopilot=60 --dive=8
        let_go $map then_another --after=0.2 --then=$maps[1]
    done
fi

in_window() {
    local log=$out/picture_$1.txt
    HOME=$out/home timeout -s KILL 90 $window $godot --path $project --rendering-method mobile --resolution 960x540 \
        --audio-driver Dummy -- --window --no-link --map=$here:h/vectors/maps/plane_penrose_frames.json \
        --test=res://tests/quit.gd --profile=$out/profile.json --picture=$1 > $log 2>&1
    local code=$?
    local verdict=PASS
    if (( code )) || grep -q "QUIT FAIL" $log || ! grep -q "^QUIT ASKED" $log; then
        verdict=FAIL
        failed=1
    fi
    print "quit picture_$1: $verdict, exit status $code"
}
window=()
[[ -z $mac ]] && window=(xvfb-run -a -s "-screen 0 960x540x24")
if [[ -n $mac ]] || whence xvfb-run > /dev/null; then
    for i in {1..3}; do
        in_window read
        in_window save
    done
else
    print "quit: no xvfb-run, so not as a map's picture is taken"
fi
exit $failed
