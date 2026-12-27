#!/bin/zsh
# stand_in_headset.sh <out folder> <timeout s> [Godot's own options] -- <the flight's arguments>: the Godot project run in
# a stand-in for a headset, on a Linux machine with no headset and no GPU (a cloud session's): OpenXR's open runtime,
# Monado, with a made-up headset whose head sways, and the frames drawn by the processor. The game takes it for the
# Quest: two eyes in one picture, the mobile renderer, OpenXR's own calls (what the vendors plugin does aside). It shows
# whether a thing is drawn, and where in each eye; never how fast. An eye is 128 pixels each way unless a test asks for
# more (OpenXRInterface.render_target_size_multiplier: xr_march.gd's --size=). It ends some seconds after the test's
# verdict, 0 for a pass. The headset's tests that hold up in it, all of them: tools/regress.sh <out> standin.
#   tools/stand_in_headset.sh /tmp/out 100 -- --map=res://maps/menger.march.json --test=res://tests/xr_march.gd \
#     --size=3 --region=0.88
# Once: apt-get install monado-service libopenxr1-monado libopenxr-loader1 mesa-vulkan-drivers xvfb ffmpeg
# (ffmpeg: the pictures xr_sky and xr_stereo leave are read with it)
# With --vr among the flight's arguments the game takes it for a PC's headset instead (docs/pc-vr.md); then HANDS=1
# makes the made-up headset one whose head and Valve Index controllers a test moves (godot/tests/remote_hands.gd):
#   HANDS=1 tools/stand_in_headset.sh /tmp/out 110 -- --vr --menu --test=res://tests/pc_headset.gd
# GODOT: Godot's program (default godot); GODOT_PROJECT: the project (default this checkout's godot/).
set -u
out=${1:?the folder for its output}
limit=${2:?how many seconds it may take}
shift 2
mkdir -p $out
out=${out:A}
for needed in ${GODOT:=godot} monado-service xvfb-run; do
    whence $needed > /dev/null || { echo "stand_in_headset.sh: no $needed (its comment says what to install)" >&2; exit 1 }
done
project=${GODOT_PROJECT:-${0:A:h:h}/godot}
own=()
while (( $# )) && [[ $1 != -- ]]; do
    own+=("$1")
    shift
done
(( $# )) && shift
pc=0
[[ " $* " == *" --vr "* ]] && pc=1 || set -- --quest --profile=user://test_profile_headset.json "$@"
# A project folder of its own, all of it links to the real one: OpenXR's start writes its action map beside them, and the
# two eyes' shaders are the Quest's alone in the project's settings (an override.cfg turns them on; a PC's headset gets
# them by --xr-mode on, as when it's started so by a player)
scratch=$(mktemp -d)
mkdir -m 700 $scratch/run $scratch/home
mkdir $scratch/godot
ln -s $project/*(D) $scratch/godot/
(( pc )) || printf '[xr]\nshaders/enabled=true\n' > $scratch/godot/override.cfg
export XDG_RUNTIME_DIR=$scratch/run HOME=$scratch/home XRT_COMPOSITOR_NULL=1
# (GitHub's Linux machines name these folders themselves: Monado looked for its settings there, and had no hands)
unset XDG_CONFIG_HOME XDG_DATA_HOME XDG_CACHE_HOME XDG_STATE_HOME
if [[ -n ${HANDS:-} ]]; then
    mkdir -p $HOME/.config/monado
    print '{"active":"remote","remote":{"version":0,"port":4242}}' > $HOME/.config/monado/config_v0.json
else
    export SIMULATED_ENABLE=1
fi
export VK_ICD_FILENAMES=$(print -l /usr/share/vulkan/icd.d/lvp_icd*.json | head -1)
# (one starts at a time: Monado names the memory it shares with the game the same each time, /dev/shm/monado_shm, for the
# instant it takes to make it, and two started together got the same one now and then: one of the two crashed, 24
# December 2026)
zmodload zsh/system
starts=${TMPDIR:-/tmp}/stand_in_headset.lock
: >> $starts
zsystem flock -f starting $starts
# (it reads its own input, and stops if there is none)
sleep $(( limit + 5 )) | monado-service > $out/runtime.txt 2>&1 &
service=$!
trap 'kill $service 2> /dev/null; rm -rf $scratch' EXIT
trap 'exit 143' TERM INT HUP
by=$(( SECONDS + 10 ))
until [[ -S $scratch/run/monado_comp_ipc ]] || (( SECONDS > by )); do sleep 0.2; done
zsystem flock -u $starting
timeout $limit xvfb-run -a -s "-screen 0 1280x800x24" $GODOT --path $scratch/godot --xr-mode on \
    --rendering-method mobile --audio-driver Dummy "${own[@]}" -- --window --no-link \
    "$@" --out=$out > $out/log.txt 2>&1 &
flight=$!
trap 'kill $flight 2> /dev/null; exit 143' TERM INT HUP
# (as quest_test.sh's: over with its verdict, though many a test then flies on, its pictures left for a look)
verdict=
while kill -0 $flight 2> /dev/null; do
    sleep 0.5
    [[ -z $verdict ]] && verdict=$(grep -aoE '^(XR|YOYO|PC)[A-Z ]* (DONE|PASS|FAIL)\b' $out/log.txt | head -1) && ends=$(( SECONDS + 4 ))
    [[ -n $verdict ]] && (( SECONDS > ends )) && { kill $flight 2> /dev/null; break }
done
wait $flight
ended=$?
(( ended == 143 )) && [[ $verdict == *(PASS|DONE) ]] && ended=0
grep -aE "^XR |^PC HEADSET|SCRIPT ERROR|^ERROR" $out/log.txt
exit $ended
