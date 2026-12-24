#!/bin/zsh
# (For one look on GitHub's Mac, not to be merged: spectator_switch by turns with this branch's project and main's; one
# still running after 40 s has its threads sampled)
out=${1:?the folder for its output}
here=${0:A:h:h}
git -C $here fetch -q --depth 1 origin main
git -C $here worktree add -q --detach $out/main FETCH_HEAD
cp -R $here/godot/bin $here/godot/.godot $out/main/godot/
for project in $here $out/main; do mkdir -p $project/godot/maps; cp $here/vectors/maps/plane_2x2_strapwork.json $project/godot/maps/; done
hung=0
for turn in {1..12}; do
  for tree in branch main; do
    project=$here; [[ $tree == main ]] && project=$out/main
    folder=$out/${tree}_$turn
    profile=test_profile_switch_${tree}_$turn
    s=$SECONDS
    GODOT_PROJECT=$project/godot $here/tools/godot_test.sh $folder --resolution 1280x720 -- --window --map=res://maps/plane_2x2_strapwork.json --test=res://tests/spectator_switch.gd --profile=user://$profile.json > $folder.run 2>&1 &
    flight=$!
    while kill -0 $flight 2> /dev/null && (( SECONDS - s < 40 )); do sleep 0.5; done
    if kill -0 $flight 2> /dev/null; then
      pid=$(pgrep -n -f -- "Godot.app/Contents/MacOS/.*--out=$folder\$")
      print "$tree $turn: STILL RUNNING after 40 s, process $pid, CPU $(ps -o time=,%cpu=,state= -p $pid)"
      tail -4 $folder/log.txt | cut -c1-200
      (( hung += 1 ))
      if (( hung <= 3 )); then
        sample $pid 3 -file $folder/stuck.txt > /dev/null 2>&1
        sed -n '/^Call graph/,/^Total number/p' $folder/stuck.txt | cut -c1-230 | head -220
      fi
      kill -9 $pid; wait $flight
    else
      print "$tree $turn: $(grep -h 'SWITCH PASS\|SWITCH FAIL\|SWITCH NOT' $folder/log.txt | tr '\n' ' ') $(( SECONDS - s )) s"
    fi
  done
done
exit 0
