#!/bin/zsh
# quit_check.sh <out folder> [<map>...]: the app closed with work still under way, on Linux: right after a map's loaded, a
# little later, in a dive, just after another map's begun to load and with a map's picture being saved. Godot takes the engine out of memory as it closes,
# and a thread still at work in it then falls: in the headset, seldom, "Fatal signal 11 ... (er map let go)". Linux
# wouldn't let go of it by itself: tools/quit_check.c has it do so, and names the threads that fall. A line for each
# quit, with how long the app took to let go; its status is 1 if a thread fell, if the engine wasn't let go of, or if
# the app didn't end well.
#   tools/quit_check.sh /tmp/quits                               (the maps below that are there)
#   tools/quit_check.sh /tmp/quits res://maps/knot_smooth.json
# GODOT: Godot's program (default godot); GODOT_PROJECT: the project (default this checkout's godot/).
set -u
out=${1:?the folder for its output}
shift
mkdir -p $out
out=${out:A}
here=${0:A:h}
project=${GODOT_PROJECT:-$here:h/godot}
maps=($@)
if (( ! $# )); then
    # A smooth chart's preparation and its long letting go; levels built on threads; the Earth's downloads; a planet's
    for map in darb_torus_smooth_frames plane_penrose_frames google_earth.earth sphere_cube.sphere sierpinski.fractal; do
        [[ -e $project/maps/$map.json ]] && maps+=(res://maps/$map.json)
    done
fi
cc -shared -fPIC -Wall -o $out/quit_check.so $here/quit_check.c -ldl || exit 1

failed=0
quit() {
    local log=$out/${1:t:r}_$2.txt
    shift 2
    HOME=$out/home LD_PRELOAD=$out/quit_check.so timeout -s KILL 90 ${GODOT:-godot} --headless --max-fps 72 --path $project \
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
mkdir -p $out/home
for map in $maps; do
    for after in 0 0.3 1 5; do quit $map after_$after --after=$after; done
    quit $map dive --after=4 --autopilot=60 --dive=8
    quit $map picture --after=1 --picture
    quit $map then_another --after=0.2 --then=$maps[1]
done
exit $failed
