#!/bin/zsh
# flights.sh [pull [quest]|list|report [<flight>]|replay <flight> [mac|quest] [<out>] [<most seconds>] [<speed>]|movie <flight>
# [<out.mp4>]]: the flights the app logged (main.gd's flight log: every flight flown, the last 100 kept and 1 GB at
# most, in the app's user://flights), looked at, flown again and made into movies.
#   pull              the headset's flights copied to flights/quest/ here, the Mac app's own to flights/mac/, but for
#                     those that are there already; what has gone from the headset stays here (flights/ is not in git:
#                     a flight is where and how its pilot flew). Done each time the headset has been used for something
#                     (quest_hold.sh off does it), so no flight is lost. With quest the headset's alone: the Mac's have
#                     the log of a test that's flying there among them
#   list              those copied, each with its summary line
#   report [<flight>] a flight's report (tools/flight_report.py; the newest pulled if none is named; more after it
#                     goes to the report: --all, --around HH:MM:SS)
#   replay <flight> [mac|quest]   the flight followed again from its states (fly.gd's --spectator --replay-state), on
#                     the Mac in a window kept out of the way (tools/godot_test.sh) or in the headset (unlocked and
#                     held: tools/quest_test.sh), the builds the host's own as it follows: the replay's own flight log
#                     (--flight-log) is then reported beside the flight's, its frames a second and its floor and
#                     frames against the pilot's. Into <out>, default /tmp/er_replay, where only an earlier replay's own
#                     files are replaced. Exits with 0 only if it was followed to its end, closed by itself and left its
#                     log; else a "REPLAY FAIL" line says why.
#   movie <flight> [<out.mp4>] [--from=<s>] [--to=<s>] [--size=1920x1080] [--fps=60] [--hud]   the flight as a movie,
#                     from the drone's camera (tests/replay_movie.gd: as evenly as it was flown, each picture with all
#                     its builds in, however long it takes; --hud: the crosshairs and the velocity marker in it), made
#                     on the Mac. Beside the flight if no other place is named.
# The headset by adb (the app's files, through run-as); nothing there is changed but the replay's copy of the flight,
# removed after.
set -u
A=~/Library/Android/sdk/platform-tools/adb
P=org.eternaltide.flight
here=${0:A:h}
root=${here:h}
mac="$HOME/Library/Application Support/Godot/app_userdata/Eternal Tide Drone Sim/flights"
what=${1:-list}
(( $# )) && shift
newest() { ls -t $root/flights/*/*.jsonl 2>/dev/null | head -1 }
# Where a flight's map is in the project: godot/maps/, or godot/tests/maps/ for one that only tests fly now
map_path() { [[ -f $root/godot/maps/$1 || ! -f $root/godot/tests/maps/$1 ]] && print maps/$1 || print tests/maps/$1 }
# A replay's own log: the first of the flights there are now ($2) that's of its map ($1) and wasn't there before ($3). (It
# logs from its start: a later one is the pilot's, who may be flying meanwhile)
own_log() {
  local name before=(${(f)3})
  for name in ${(of)2}; do
    [[ $name == *_${1:r}.jsonl ]] && (( ! ${before[(Ie)$name]} )) && { print -r -- $name; return }
  done
}
# A file's bytes, 0 if there's none
bytes() { zstat +size $1 2>/dev/null || print 0 }
case $what in
  pull)
    zmodload -F zsh/stat b:zstat
    mkdir -p $root/flights/quest $root/flights/mac
    there=0 copied=0 cut=0
    # (a log only grows: one as long here as there is the same one, and one copied while it was still flown is copied
    # again. A copy counts only once it's whole: one the cable cut short used to take the place of a good one)
    if [[ $($A get-state 2>/dev/null) == device ]]; then
      for line in ${(f)"$($A shell "run-as $P sh -c 'wc -c files/flights/*.jsonl'" | tr -d '\r')"}; do
        read -r size f <<< $line
        [[ $f == *.jsonl ]] || continue
        there=$(( there + 1 ))
        to=$root/flights/quest/${f:t}
        (( $(bytes $to) == size )) && continue
        $A exec-out "run-as $P cat ${(qq)f}" > $to.part
        if (( $(bytes $to.part) >= size )); then
          mv $to.part $to
          copied=$(( copied + 1 ))
          print -r -- "$(bytes $to) quest/${f:t}"
        else
          rm $to.part
          cut=$(( cut + 1 ))
        fi
      done
      print "flights.sh: $copied of the headset's $there flights were new, now in $root/flights/quest"
    else
      print -u2 "flights.sh: adb doesn't reach the headset (off the Mac's cable, or asleep?): none of its flights copied"
    fi
    [[ ${1:-} == quest ]] || for f in "$mac"/*.jsonl(N); do
      to=$root/flights/mac/${f:t}
      (( $(bytes $to) == $(bytes $f) )) || { cp -p $f $to && print -r -- "$(bytes $to) mac/${f:t}" }
    done
    if (( cut )); then
      print -u2 "flights.sh: $cut of the headset's flights didn't come over whole: pull again"
      exit 1
    fi
    ;;
  list)
    for f in $(ls -t $root/flights/*/*.jsonl 2>/dev/null); do python3 $here/flight_report.py $f | head -3; done
    ;;
  report)
    flight=$(newest)
    if (( $# )) && [[ $1 != --* ]]; then flight=$1; shift; fi
    [[ -n $flight ]] || { print -u2 "flights.sh: no flight pulled (flights.sh pull)"; exit 1 }
    python3 $here/flight_report.py $flight "$@"
    ;;
  replay)
    flight=${1:?the flight to follow again}
    flight=${flight:A}
    where=${2:-mac}
    out=${3:-/tmp/er_replay}
    most=${4:-0}
    map=$(python3 -c "import json,sys; print(json.loads(open(sys.argv[1]).readline())['h']['map'])" $flight) || exit 1
    seconds=$(python3 -c "import sys; print(int(float([l[5:l.index(',')] for l in open(sys.argv[1]) if l.startswith('{\"t\":')][-1])) + 5)" $flight)
    # (only its first <most> seconds, if given: a battery's share of a flight of many minutes; and <speed> times as
    # fast as it was flown, a test of what the pilot's flight would ask at that speed)
    speed=${5:-1}
    extra=()
    if (( most > 0 && seconds > most )); then
      # (its busiest stretch of that length: the one with the most loops, by the flight's own seconds)
      # (FROM=<s>: that stretch instead, a moment to look at again)
      if [[ -n ${FROM:-} ]]; then from=$FROM; else from=$(python3 -c "
import json, re, sys
loops = []
for line in open(sys.argv[1]):
    if line.startswith('{\"t\":'):
        continue
    try:
        row = json.loads(line)
    except ValueError:
        continue
    found = re.search(r'\((\d+) loops', row.get('stats', ''))
    if 's' in row and found:
        loops.append((row['s'], int(found.group(1))))
most, best = float(sys.argv[2]), (0, 0.0)
for at, (s, n) in enumerate(loops):
    end = next((m for t, m in loops[at:] if t >= s + most), loops[-1][1] if loops else 0)
    best = max(best, (end - n, -s))
print(int(max(0.0, -best[1] - 2.0)))" $flight $most); fi
      seconds=$most
      extra+=(--replay-from=$from --replay-to=$(( from + most )))
      print "its busiest $most s, from $from s"
    fi
    if [[ $speed != 1 ]]; then extra+=(--replay-speed=$speed); seconds=$(( seconds / speed + 5 )); fi
    # (EXTRA_ARGS: more switches for the replay, a test's)
    [[ -n ${EXTRA_ARGS:-} ]] && extra+=(${=EXTRA_ARGS})
    # (what a replay leaves there, not the folder: any folder may be named)
    mkdir -p $out || exit 1
    [[ $flight -ef $out/replay.jsonl ]] && { print -u2 "flights.sh: $flight would be replaced by its own replay: name another folder"; exit 1 }
    rm -f $out/{log,errors,stuck,all,vrapi}.txt $out/replay.jsonl
    if [[ $where == quest ]]; then
      $A shell "run-as $P mkdir -p files/tests"
      $A push $flight /data/local/tmp/er_replay.jsonl > /dev/null
      $A shell "run-as $P cp /data/local/tmp/er_replay.jsonl files/tests/replay.jsonl; rm /data/local/tmp/er_replay.jsonl"
      before=$($A shell "run-as $P ls files/flights" | tr -d '\r')
      $here/quest_test.sh $out $(( seconds + 40 )) --map=res://maps/$map --spectator --no-link --replay-state=user://tests/replay.jsonl --flight-log --test=res://tests/replay_end.gd $extra > $out.run 2>&1
      code=$?
      # (the replay's own log taken and removed; never the pilot's)
      own=$(own_log $map "$($A shell "run-as $P ls files/flights" | tr -d '\r')" "$before")
      if [[ -n $own ]]; then
        $A exec-out run-as $P cat files/flights/$own > $out/replay.jsonl
        $A shell "run-as $P rm -f files/flights/$own"
      fi
      $A shell "am force-stop $P; run-as $P rm -f files/tests/replay.jsonl"
    else
      before=$(ls "$mac" 2>/dev/null)
      timeout $(( seconds + 120 )) $here/godot_test.sh $out --resolution 1280x720 -- --window --map=res://$(map_path $map) --spectator --no-link --replay-state=$flight --flight-log --test=res://tests/replay_end.gd $extra > /dev/null 2>&1
      code=$?
      own=$(own_log $map "$(ls "$mac" 2>/dev/null)" "$before")
      [[ -n $own ]] && mv "$mac/$own" $out/replay.jsonl
    fi
    # (its header, then its lines down to its numbers: a flight whose display's rate changed says so between them,
    # and the batteries' summaries take the first "frames a second" line for the pilot's, the second the replay's)
    print "the flight:"; python3 $here/flight_report.py $flight | sed -n '2,/frames a second/p'
    # (its numbers only where it was the whole flight: one that crashed on the way had some too, and read as a good one.
    # The runner's own end counts, the replay's word that it got to the flight's, and its log: 28 December 2026)
    why=
    if (( code )); then
      why="it ended with $code"
    elif ! grep -aq "^XR REPLAY DONE" $out/log.txt 2>/dev/null; then
      why="it never got to the flight's end"
    elif [[ ! -s $out/replay.jsonl ]]; then
      why="it left no flight log of its own"
    fi
    # (and the log's own word for it: the test's, the runner's, or Godot's first error)
    for told in "REPLAY FAIL" "^GODOT_TEST" "^(SCRIPT )?ERROR"; do
      told=$(grep -aE -m1 $told $out/log.txt 2>/dev/null) && break
    done
    [[ -n $why ]] && { print -r -- "REPLAY FAIL ($where): $why${told:+, \"$told\"} ($out/log.txt)"; exit 1 }
    print "followed again ($where):"; python3 $here/flight_report.py $out/replay.jsonl | tail -n +2
    ;;
  movie)
    flight=${1:?the flight to make a movie of}
    flight=${flight:A}
    shift
    movie=${flight:r}.mp4
    if (( $# )) && [[ $1 != --* ]]; then movie=${1:A}; shift; fi
    # (its full path: an app opened has none of this shell's)
    ffmpeg=$(whence -p ffmpeg) || { print -u2 "flights.sh: a movie needs ffmpeg (brew install ffmpeg)"; exit 1 }
    map=$(python3 -c "import json,sys; print(json.loads(open(sys.argv[1]).readline())['h']['map'])" $flight) || exit 1
    [[ -f $root/godot/$(map_path $map) ]] || { print -u2 "flights.sh: no map $map in godot/maps/"; exit 1 }
    extra=("${@/#--from=/--replay-from=}")
    extra=("${extra[@]/#--to=/--replay-to=}")
    out=$(mktemp -d /tmp/er_movie.XXXXXX)
    $here/godot_test.sh $out --resolution 1280x720 -- --window --map=res://$(map_path $map) --spectator --no-link \
      --replay-state=$flight --replay-smooth --replay-speed=0 --test=res://tests/replay_movie.gd \
      --movie=$movie --ffmpeg=$ffmpeg $extra > /dev/null 2>&1 &
    making=$!
    trap 'kill $making; exit 130' INT TERM
    said=""
    while kill -0 $making 2> /dev/null; do
      sleep 2
      now=$(grep '^MOVIE [0-9]' $out/log.txt 2> /dev/null | tail -1)
      [[ $now == $said ]] || print -r -- "${now#MOVIE }"
      said=$now
    done
    if ! grep '^MOVIE DONE' $out/log.txt; then
      print -u2 "flights.sh: no movie: $(grep -m1 -E '^MOVIE FAIL|ERROR' $out/log.txt) ($out/log.txt)"
      exit 1
    fi
    rm -rf $out
    print -r -- $movie
    ;;
  *) print -u2 "flights.sh: pull, list, report, replay or movie"; exit 2;;
esac
