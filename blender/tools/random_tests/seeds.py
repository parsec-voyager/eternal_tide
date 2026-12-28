"""What the random tests share: each makes something up from a seed, the same from the same seed anywhere, and says what's
wrong with what the add-on makes of it. They take the first seed and how many after --, in the add-on's Blender:

    Blender -b --python tools/random_tests/edits.py -- 100000 200

A seed that fails is a line "seed <n>: ..." with what was done and what's wrong of it, and `-- <n> 1` is that one again,
for as long as the tests and the add-on's settings aren't changed. The exit code is 1 if any did. A seed is also said as
it starts, so the last one said is the one that a crash of Blender's came of. .github/workflows/random_blender.yml makes
new ones every night."""
import faulthandler
import os
import random
import sys
import traceback

import bpy

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "checks"))

# Seconds that one seed may take
LONGEST = 300


def run(name, test):
    """test(r, log) for each seed asked for: r its random numbers, log a list for what's done. It returns what's wrong, a
    list, or raises it"""
    first, count = (int(arg) for arg in sys.argv[sys.argv.index("--") + 1:][:2])
    failed = 0
    # (where in Python a crash of Blender's was)
    faulthandler.enable()
    for seed in range(first, first + count):
        print(name, seed, flush=True)
        faulthandler.dump_traceback_later(LONGEST, exit=True)
        log = []
        try:
            wrong = test(random.Random(seed), log)
        except Exception as error:
            place = traceback.extract_tb(error.__traceback__)[-1]
            wrong = [f"{type(error).__name__}: {error} ({os.path.basename(place.filename)}:{place.lineno})"]
        if wrong:
            failed += 1
            print(f"seed {seed}: {'; '.join(map(str, wrong[:3]))} | after {'; '.join(map(str, log[-12:]))}"
                  .replace("\n", " ")[:1500], flush=True)
    faulthandler.cancel_dump_traceback_later()
    print(f"{name}: {count} from {first} on, {failed} failed", flush=True)
    # (Blender's own exit, with its code: sys.exit() in a script is no failure to it without --python-exit-code)
    sys.stdout.flush()
    os._exit(1 if failed else 0)


def select(*objects):
    for obj in bpy.context.view_layer.objects:
        obj.select_set(obj in objects)
    bpy.context.view_layer.objects.active = objects[0]
    bpy.context.view_layer.update()


def step(message):
    """A step to undo, as every change made by hand is one"""
    bpy.ops.ed.undo_push(message=message)
