#!/bin/zsh
# quest_shape.sh <folder> <map> <out folder> [<name>...]: what each part of the Earth wrapped onto a shape costs the
# headset's GPU (tests/xr_shape_sky.gd; no network, no Google). <folder> has the shapes (tools/wrap_shape.py's
# <name>.shape) and the made-up planet (planet/, tools/made_up_planet.py), and if there's another_ground.gdshader or
# another_sky.gdshader in it that's timed too; <map> is any map the add-on exported, for the flight's settings. The app
# installed already, built from this checkout, the headset awake, on adb. Each shape is put in the app's user:// with its
# map and timed there, and the plain globe the same way (or only those named, "globe" the globe); then the GPU's time of
# each view as it is and with a part changed. About 5 minutes a shape, 3 the globe. What it put there it takes away.
A=~/Library/Android/sdk/platform-tools/adb
P=org.eternaltide.flight
here=${0:A:h}
(( $# >= 3 )) || { echo "usage: quest_shape.sh <folder> <map> <out folder> [<name>...]"; exit 1 }
folder=$1; map=$2; out=$3; shift 3
names=($@)
(( $# )) || names=($folder/*.shape(N:t:r) globe)
mkdir -p $out
sent=()
put() { sent+=files/$2;  $A shell "run-as $P sh -c 'mkdir -p files/${2:h} && cat > files/$2'" < $1 }
for file in $folder/planet/*(.N); do
  put $file planet/${file:t} || exit 1
done
other=()
for part in ground sky; do
  if [[ -f $folder/another_$part.gdshader ]]; then
    put $folder/another_$part.gdshader another_$part.gdshader || exit 1
    other+=(--other-$part=user://another_$part.gdshader)
  fi
done
for name in $names; do
  shape=none
  if [[ $name != globe ]]; then
    shape=user://$name.shape
    put $folder/$name.shape $name.shape || exit 1
  fi
  python3 $here/shape_map.py $map made-up:user://planet $shape $out/$name.earth.json || exit 1
  put $out/$name.earth.json $name.earth.json || exit 1
  $here/quest_test.sh $out/$name 700 --map=user://$name.earth.json --test=res://tests/xr_shape_sky.gd --profile=user://test_profile_b.json $( [[ $shape != none ]] && print -l -- $other )
  echo "== $name"
  grep -h "XR SHAPE" $out/$name/log.txt | sed 's/.*XR SHAPE/XR SHAPE/'
  python3 $here/gpu_segments.py $out/$name
done
$A shell "run-as $P rm -f $sent"
