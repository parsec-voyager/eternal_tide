#!/bin/zsh
# A trial, not to be merged: both solid fractals built from a template of this repository's, in a real window
# (trial_window.py). trial.sh <profile> <out folder>
set -u
cd ${0:A:h:h}
B=${BLENDER:-/Applications/Blender.app/Contents/MacOS/Blender}
export BLENDER_USER_RESOURCES=$1 TOOLS=$PWD/tools
out=$2; mkdir -p $out
$B -b --factory-startup --python tools/make_template.py -- $out/eternal_return.blend > $out/template.txt 2>&1 || { tail -20 $out/template.txt; exit 1 }
for shape name in sierpinski Sierpinski gems Gems; do
    mkdir -p $out/$shape
    $B -b $out/eternal_return.blend --python-exit-code 1 --python tools/map_builds/build_fractal.py -- $out/$shape/$shape.blend --shape $shape --seed 5 > $out/$shape/build.txt 2>&1 || { tail -20 $out/$shape/build.txt; exit 1 }
    $B -b $out/$shape/$shape.blend --python-exit-code 1 --python tools/map_builds/make_flights.py -- $name $shape $out/$shape/flights > $out/$shape/flights.txt 2>&1 || { tail -20 $out/$shape/flights.txt; exit 1 }
    for what in light fly; do
        $B ${=ARGS:-} $out/$shape/$shape.blend --python tools/trial_window.py -- $what $out/$shape $out/$shape > $out/$shape/$what.txt 2>&1 || echo "$shape $what FAILED"
        grep -E "WINDOW|PICTURE|FLY|Error|error|Traceback|line " $out/$shape/$what.txt
    done
done
