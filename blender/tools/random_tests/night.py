"""A random test's seeds shared out to several Blenders, as each night does (.github/workflows/random_blender.yml):

    BLENDER=<Blender> python3 tools/random_tests/night.py edits 100000 4000 [<seeds to a Blender>]

(the add-on installed, BLENDER_USER_RESOURCES=<its profile>). Says each seed that failed, with those that Blender
crashed at: they're made again alone, and the rest of the crashed one's go on in another Blender. (One that crashed in
undo, "but not alone", may be Blender's own fault: its undo does so now and then without the add-on too, none in 8,500
seeds of the edits on 28 December 2026.) What it found is added to $GITHUB_STEP_SUMMARY, the run's own page, if that's
set. The exit code is 1 if any failed."""
import concurrent.futures
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SEEDS = 50


def blender(test, first, count):
    """One Blender's seeds: (what it said, whether it got to their end)"""
    done = subprocess.run(
        [os.environ["BLENDER"], "-b", "--python", os.path.join(HERE, test + ".py"), "--", str(first), str(count)],
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
    return done.stdout, re.search(rf"^{test}: {count} from {first} on, \d+ failed$", done.stdout, re.M) is not None


def errors(test, said):
    """The lines of the seeds with an error that Blender prints and goes on from: a handler's, a timer's or a panel's"""
    lines, found, seed = said.splitlines(), {}, "?"
    for k, line in enumerate(lines):
        if started := re.fullmatch(rf"{test} (\d+)", line):
            seed = started[1]
        elif re.match(r"Error in bpy\.app\.|Traceback \(most recent call last\)", line) and seed not in found:
            found[seed] = f"seed {seed}: an error on the way | {' / '.join(lines[k:k + 12])}"
    return list(found.values())


def failures(test, first, count):
    """The lines of the seeds from first on that failed"""
    found, end = [], first + count
    while first < end:
        said, ended = blender(test, first, end - first)
        found += re.findall(r"^seed \d+: .*", said, re.M) + errors(test, said)
        if ended:
            break
        started = re.findall(rf"^{test} (\d+)$", said, re.M)
        if not started:
            found.append(f"seed {first}: Blender didn't start its test: {said[-1500:]!r}")
            break
        seed = int(started[-1])
        again = "and again alone" if not blender(test, seed, 1)[1] else "but not alone"
        stack = said[said.rfind(f"\n{test} {seed}\n"):]
        found.append(f"seed {seed}: Blender crashed, {again} (its Blender's first was {first}) | {stack[-1500:]!r}")
        first = seed + 1
    return found


def main(test, first, count, each=SEEDS):
    batches = [(test, at, min(each, first + count - at)) for at in range(first, first + count, each)]
    found = []
    with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
        for lines in pool.map(lambda batch: failures(*batch), batches):
            for line in lines:
                print(line, flush=True)
            found += lines
    if found:
        said = (f"### {len(found)} of the random {test} failed ({count} from {first} on)\n"
                f"One of them again: `Blender -b --python tools/random_tests/{test}.py -- <seed> 1`, in `blender/`\n\n"
                "```\n" + "\n".join(line[:1000] for line in found[:100]) + "\n```\n")
    else:
        said = f"### All the random {test} passed ({count} from {first} on)\n"
    print(said)
    if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(summary, "a") as file:
            file.write(said)
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1], *map(int, sys.argv[2:])))
