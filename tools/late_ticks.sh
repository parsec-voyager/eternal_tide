#!/bin/zsh
# late_ticks.sh <out>: the floor's flight ten times over on GitHub's Mac. In each late tick: how long the game's thread
# worked and how long it only waited, and for what. (Never merged.)
here=${0:A:h}
out=${1:?a folder}
cat > $out/gaps.py <<'P'
import time
last = time.time()
while True:
    time.sleep(0.004)
    now = time.time()
    if now - last > 0.03: print(f"{last:.3f} {now:.3f}", flush=True)
    last = now
P
python3 - $here/../godot/tests/sub_floor_flight.gd <<'P'
import sys
p = sys.argv[1]
s = open(p).read()
a = """	var cost: Dictionary = main.map.tick_cost()
	var tick: float = cost["total"]
"""
assert s.count(a) == 1
s = s.replace(a, a + """	if tick > 25.0:
		print("LATE ", JSON.stringify({"t": flown, "clock": Time.get_unix_time_from_system(), "cost": cost}))
	most_near = maxf(most_near, cost.get("sub_near", 0.0))
	most_giant = maxf(most_giant, cost.get("frames_giant", 0.0))
	most_worked = maxf(most_worked, cost["worked"] if flown > 1.0 else 0.0)
""").replace("const TICK_MOST := 50.0", "const TICK_MOST := 50.0\nvar most_near := 0.0\nvar most_giant := 0.0\nvar most_worked := 0.0\nfunc _notification(what: int) -> void:\n\tif what == NOTIFICATION_PREDELETE: print(\"MOST near %.1f giant %.1f worked %.1f\" % [most_near, most_giant, most_worked])")
open(p, "w").write(s)
P
python3 $out/gaps.py > $out/gaps.txt &
one=$!
for i in {1..10}; do $here/regress.sh $out/run$i public sub_floor_flight; done
kill $one
python3 - $out <<'P'
import glob, json, re, sys
out = sys.argv[1]
gaps = [tuple(map(float, l.split())) for l in open(out + "/gaps.txt")]
for i in range(1, 11):
    text = open(f"{out}/run{i}/sub_floor_flight/log.txt", errors="replace").read()
    print("== flight", i, " | ".join(re.findall(r"FLOOR \d+ (?:frames )?ticks over.*", text)), *re.findall(r"MOST .*", text))
    for l in re.findall(r"LATE (\{.*\})", text):
        d = json.loads(l); c = d["cost"]
        if d["t"] <= 1.0: continue
        began, ended = d["clock"] - c["total"] / 1000, d["clock"]
        still = sum(max(0, min(b, ended) - max(a, began)) for a, b in gaps) * 1000
        parts = sorted(((v, k) for k, v in c.items() if isinstance(v, float) and k not in ("total", "worked") and not k.startswith("fly")), reverse=True)[:4]
        print(f"  t {d['t']:6.2f}: {c['total']:6.1f} ms, worked {c['worked']:5.1f}, meshes made {c['mesh_made']:5.1f}, uploads taken {c['upload_take']:5.1f}, all asleep {still:4.0f} |", ", ".join(f"{k} {v:.1f}" for v, k in parts))
P
exit 0
