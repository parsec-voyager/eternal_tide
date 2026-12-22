#!/bin/zsh
# stand_in_headset.sh <out folder> <timeout s> [Godot's own options] -- <the flight's arguments>: the Godot project run in
# a stand-in for a headset, on a Linux machine with no headset and no GPU (a cloud session's): OpenXR's open runtime,
# Monado, with a made-up headset whose head sways, and the frames drawn by the processor. The game takes it for the
# Quest: two eyes in one picture, the mobile renderer, OpenXR's own calls (what the vendors plugin does aside). It shows
# whether a thing is drawn, and where in each eye; never how fast. An eye is 128 pixels each way unless a test asks for
# more (OpenXRInterface.render_target_size_multiplier: xr_march.gd's --size=).
#   tools/stand_in_headset.sh /tmp/out 100 -- --map=res://maps/menger.march.json --test=res://tests/xr_march.gd \
#     --size=3 --region=0.88
# Once: apt-get install monado-service libopenxr1-monado libopenxr-loader1 mesa-vulkan-drivers xvfb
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
# A project folder of its own, all of it links to the real one: the two eyes' shaders are the headset's alone in the
# project's settings (an override.cfg turns them on), and OpenXR's start writes its action map beside them
scratch=$(mktemp -d)
mkdir -m 700 $scratch/run $scratch/home
mkdir $scratch/godot
ln -s $project/*(D) $scratch/godot/
printf '[xr]\nshaders/enabled=true\n' > $scratch/godot/override.cfg
export XDG_RUNTIME_DIR=$scratch/run HOME=$scratch/home XRT_COMPOSITOR_NULL=1 SIMULATED_ENABLE=1
export VK_ICD_FILENAMES=$(print -l /usr/share/vulkan/icd.d/lvp_icd*.json | head -1)
# (it reads its own input, and stops if there is none)
sleep $(( limit + 5 )) | monado-service > $out/runtime.txt 2>&1 &
service=$!
trap 'kill $service 2> /dev/null; rm -rf $scratch' EXIT
trap 'exit 143' TERM INT HUP
until [[ -S $scratch/run/monado_comp_ipc ]] || (( SECONDS > 10 )); do sleep 0.2; done
timeout $limit xvfb-run -a -s "-screen 0 1280x800x24" $GODOT --path $scratch/godot --xr-mode on \
    --rendering-method mobile --audio-driver Dummy "${own[@]}" -- --window --no-link \
    --profile=user://test_profile_headset.json "$@" --out=$out > $out/log.txt 2>&1
ended=$?
grep -aE "^XR |SCRIPT ERROR|^ERROR" $out/log.txt
exit $ended
