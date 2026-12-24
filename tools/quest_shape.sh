#!/bin/zsh
# quest_shape.sh <folder> <map> <out folder>: what the glow round the Earth wrapped onto a shape costs the headset's GPU
# (tests/xr_shape_sky.gd; no network, no Google). <folder> has the shapes (tools/wrap_shape.py's <name>.shape) and the
# made-up planet (planet/, tools/made_up_planet.py), and if there's another_sky.gdshader in it that's timed too; <map> is
# any map the add-on exported, for the flight's settings. The app installed already, built from this checkout, the headset
# awake, on adb. Each shape is put in the app's user:// with its map and timed there, and the plain globe the same way;
# then the GPU's time of each view, with the sky and without. About 3 minutes a shape. What it put there it takes away.
A=~/Library/Android/sdk/platform-tools/adb
P=org.eternaltide.flight
here=${0:A:h}
(( $# == 3 )) || { echo "usage: quest_shape.sh <folder> <map> <out folder>"; exit 1 }
folder=$1; map=$2; out=$3
mkdir -p $out
sent=()
put() { sent+=files/$2;  $A shell "run-as $P sh -c 'mkdir -p files/${2:h} && cat > files/$2'" < $1 }
for file in $folder/planet/*(.N); do
  put $file planet/${file:t} || exit 1
done
other=()
if [[ -f $folder/another_sky.gdshader ]]; then
  put $folder/another_sky.gdshader another_sky.gdshader || exit 1
  other=(--other-sky=user://another_sky.gdshader)
fi
for name in ${folder}/*.shape(N:t:r) globe; do
  shape=none
  if [[ $name != globe ]]; then
    shape=user://$name.shape
    put $folder/$name.shape $name.shape || exit 1
  fi
  python3 $here/shape_map.py $map made-up:user://planet $shape $out/$name.earth.json || exit 1
  put $out/$name.earth.json $name.earth.json || exit 1
  $here/quest_test.sh $out/$name 300 --map=user://$name.earth.json --test=res://tests/xr_shape_sky.gd --profile=user://test_profile_b.json $( [[ $shape != none ]] && print -l -- $other )
  echo "== $name"
  grep -h "XR GLOW" $out/$name/log.txt | sed 's/.*XR GLOW/XR GLOW/'
  python3 $here/gpu_segments.py $out/$name
done
$A shell "run-as $P rm -f $sent"
