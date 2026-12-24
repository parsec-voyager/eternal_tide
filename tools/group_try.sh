#!/bin/zsh
# group_try.sh <out folder>: a trial (this branch is never merged). On GitHub's Mac a fractal loaded again in place had
# Metal's fence time out once in each run (24 December 2026). When, is it main's too, and is it the group's?
group=${0:A:h:h}
out=${1:?the folder for its output}
mkdir -p $out
out=${out:A}
main=$out/main
app=/Applications/Godot.app/Contents/MacOS/Godot
user_dir="$HOME/Library/Application Support/Godot/app_userdata/Eternal Tide Drone Sim"
git -C $group fetch -q --depth 1 origin main
git -C $group worktree add -q --detach $main FETCH_HEAD || exit 1
print "main is $(git -C $main log --format=%h -1), the group $(git -C $group log --format=%h -1)"
(cd $main && $app --headless --path godot --import > $out/import.txt 2>&1; tools/mac_builds.sh fetch) || exit 1
python3 - $group $main <<'P' || exit 1
import json, sys, pathlib
group, main = map(pathlib.Path, sys.argv[1:])
flight = json.loads((group / "vectors/maps/plane_2x2_strapwork.json").read_text())
for top in (group, main):
    (top / "godot/maps").mkdir(exist_ok=True)
    (top / "godot/maps/plane_2x2_strapwork.json").write_text(json.dumps(flight, indent=1))
    for name, data in json.loads((group / "tools/group_maps.json").read_text()).items():
        if name in ("menger", "mandelbulb_near"):
            rig = dict(flight["rig"], drone_scale=1.0, camera_rotation=data.pop("camera_rotation"))
            data |= {key: flight[key] for key in ("sky", "config", "configs", "scene")} | {"rig": rig}
            (top / f"godot/maps/{name}.march.json").write_text(json.dumps(data, indent=1))
    # The test, telling at once when an error comes and which pictures were slow to have
    path = top / "godot/tests/reload_map.gd"
    text = path.read_text()
    for old, new in [
        ("\t\t\tfound.append(", "\t\t\tprint(\"AT %.2f s: %s\" % [Time.get_ticks_msec() / 1000.0, code + rationale])\n\t\t\tfound.append("),
        ("\tvar image := get_viewport().get_texture().get_image()\n",
         "\tvar asked := Time.get_ticks_msec()\n\tvar image := get_viewport().get_texture().get_image()\n"
         "\tif Time.get_ticks_msec() - asked > 100:\n\t\tprint(\"AT %.2f s: a picture took %d ms\" % [asked / 1000.0, Time.get_ticks_msec() - asked])\n"),
        ("\tprint(\"RELOAD MAP flown", "\tprint(\"AT %.2f s: the flight's begun\" % (Time.get_ticks_msec() / 1000.0))\n\tprint(\"RELOAD MAP flown"),
        ("\twrite(text)\n\tvar began := Time.get_ticks_msec()\n", "\twrite(text)\n\tvar began := Time.get_ticks_msec()\n\tprint(\"AT %.2f s: %s written\" % [began / 1000.0, step])\n"),
    ]:
        assert text.count(old) == 1, (top, old, text.count(old))
        text = text.replace(old, new)
    path.write_text(text)
P
# tried <name> <checkout> [Godot's options] -- <arguments>
tried() {
  local name=$1 top=$2 profile=test_profile_try_$1
  shift 2
  rm -f "$user_dir/$profile.json"
  timeout 200 $top/tools/godot_test.sh $out/$name --resolution 1280x720 "$@" --test=res://tests/reload_map.gd \
    --profile=user://$profile.json > /dev/null 2>&1
  print "== $name"
  grep -hE "^AT|^RELOAD MAP|^load held|stood|STUCK" $out/$name/log.txt | cut -c1-230
}
still=(--autopilot=200 --sticks=0,0,0,0)
tried group_menger $group -- --map=res://maps/menger.march.json $still
tried main_menger $main -- --map=res://maps/menger.march.json $still
tried group_bulb $group -- --map=res://maps/mandelbulb_near.march.json $still
tried main_bulb $main -- --map=res://maps/mandelbulb_near.march.json $still
tried group_plane $group -- --map=res://maps/plane_2x2_strapwork.json $still
tried group_menger_whole $group -- --map=res://maps/menger.march.json --resolution=1 $still
tried group_menger_again $group -- --map=res://maps/menger.march.json $still
tried main_menger_again $main -- --map=res://maps/menger.march.json $still
$group/tools/regress.sh $out/menu public menu_check | grep "^regress menu"
