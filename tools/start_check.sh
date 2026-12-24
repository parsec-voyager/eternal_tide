#!/bin/zsh
# start_check.sh <out folder>: what the game says where it can't run (godot/start.gd), on Linux, needing no graphics card,
# half a minute: with no Vulkan (Godot falls back on OpenGL), with its extension away, and with the processor drawing; and
# that a press of a key there then does as it says, that a computer with nothing missing goes straight to the game, and
# that a test does too with the processor drawing. A line for each, and a picture of the whole screen for you to look at;
# its status is 1 if one's wrong.
#   tools/start_check.sh /tmp/starts
# GODOT: Godot's program (default godot). Needs xvfb, xdotool, ImageMagick and Mesa's software drivers (mesa-vulkan-drivers).
set -u
out=${1:?the folder for its output}
mkdir -p $out
out=${out:A}
here=${0:A:h}

# start <name> <what it should print, or - for no message> <key> <playing|closed: what the key does> [NAME=value ...] [-- arguments]
start() {
    local own=$out/$1 says=$2 key=$3 then=$4
    shift 4
    local settings=()
    while (( $# )) && [[ $1 != -- ]]; do settings+=($1); shift; done
    mkdir -p $own/home
    env HOME=$own/home $settings xvfb-run -a -s "-screen 0 1280x720x24" zsh -c '
        own=$1; key=$2; project=$3; shift 3
        ${GODOT:-godot} --path $project --audio-driver Dummy --resolution 1280x720 "$@" > $own/log.txt 2>&1 &
        game=$!
        for i in {1..40}; do sleep 0.5; grep -q "^START\|^Vulkan\|^OpenGL" $own/log.txt && break; done
        sleep 4
        import -window root $own/screen.png
        xdotool key $key
        for i in {1..20}; do sleep 0.5; kill -0 $game 2>/dev/null || break; done
        import -window root $own/after.png
        kill $game 2>/dev/null && print playing > $own/then.txt || print closed > $own/then.txt
        wait $game' start $own $key $here:h/godot "$@" 2>/dev/null
    local said=$(sed -n 's/^START: \([^.]*\)\..*/\1/p' $own/log.txt) did=$(<$own/then.txt)
    if [[ ${said:--} == $says && $did == $then ]] && ! grep -q "SCRIPT ERROR\|Parse Error" $own/log.txt; then
        print "start $own:t: PASS"
    else
        print "start $own:t: FAIL, said \"$said\", then $did (see $own)"
    fi
}

none=/nonexistent.json
{
    start no_vulkan "This computer's graphics can't draw the game" a closed VK_ICD_FILENAMES=$none VK_DRIVER_FILES=$none &
    start no_extension "A part of the game is missing" a closed -- -- --start-as=extension &
    wait
    start processor "The game will be very slow here" a playing &
    start processor_esc "The game will be very slow here" Escape closed &
    wait
    start flight - F1 playing -- -- --map=res://no_such_map.json &
    wait
} | tee $out/summary.txt
! grep -q FAIL $out/summary.txt
