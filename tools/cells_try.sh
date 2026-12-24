#!/bin/zsh
# cells_try.sh <out folder>: a trial on one of GitHub's Macs, taken out again before this merges: what a frame of the
# Cantor cubes and the Sierpinski costs with one shader or another (tools/cells_try/), by turns in one run of the game
set -u
here=${0:A:h}
out=${1:?the folder for its output}
mkdir -p $out
out=${out:A}
python3 $here/copies_map.py ${here:h}/vectors/maps/plane_2x2_strapwork.json cantor $out/cantor.copies.json
cp ${here:h}/vectors/maps/sierpinski.fractal.json $out/sierpinski.copies.json
for map shape in cantor cube sierpinski tetra; do
    timeout ${LIMIT:-240} $here/godot_test.sh $out/$map --disable-vsync --resolution 1376x838 -- --map=$out/$map.copies.json --drone \
        --test=$here/cells_try/try.gd --here=$here/cells_try --shape=$shape --view=${VIEW:-2752x1676} --turns=${TURNS:-2} \
        --ab=${AB:-old,new,olda,newa,old@20,newa@20,miss,missa,corners,none} --profile=user://test_profile_try_$map.json
    grep -hE "^TRY|ERROR" $out/$map/log.txt $out/$map/errors.txt | cut -c1-260
done
exit 0
