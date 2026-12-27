"""What GitHub's checks of the game do for a change (.github/workflows/game.yml), printed as the first job's outputs:

  systems     the systems the extension is built for
  release     what's made of them as it ships: the exported games, started, the Quest's extension and its app
  rust        the game's Rust code tested, and checked for the other systems (check_systems.sh)
  tests       the game's tests by name, where not all those marked are flown
  new         those of them that are new, flown three times
  machines    the machines that share them
  draws       what each map draws counted (draw_limits.py)
  code        a name for the Rust code the extension is built from, the same as long as that is: one built earlier is
              found by it

A pull request's push does what its change can have broken: the tests as tests_for.py chooses them, on Linux, `rust` for
a change to the Rust code or a shader, `draws` for one to anything a map is drawn by, `release` for a change to how those
are made. Its change is what its merge would bring to main: the commit GitHub checks out for it, against its first
parent.
Everything is done for a group of pull requests (tools/group.sh), by hand, and on main after a merge, unless these very
files have passed in a group. By hand with tests named, those alone, on Linux and Windows.

By hand, for the newest commit of a checkout: `python3 tools/what_to_run.py pull_request`.

`what_to_run.py workflows` says instead of each workflow whether a pull request's change applies to it (checks.yml), 1 or
0: it does when a push of it to main would start the workflow, by the paths that one names.
"""
import hashlib
import json
import math
import os
import re
import subprocess
import sys

import tests_for
from tests_for import one_of

WORKFLOW = [".github/workflows/game.yml", "tools/what_to_run.py"]
CODE = ["crates/*", "Cargo.toml", "Cargo.lock"]
# (one of the Rust tests reads every shader)
RUST = WORKFLOW + CODE + ["tools/check_systems.sh", "godot/*.gdshader", "godot/*.gdshaderinc"]
RELEASE = WORKFLOW + ["tools/*_build.sh", "tools/game_copy.sh", "tools/fetch_godot_addons.sh",
                      "tools/quest_store_check.py", "godot/export_presets.cfg", "godot/project.godot",
                      "godot/*.gdextension", "docs/playing.txt", "THIRD_PARTY.txt"]

# What a map is drawn by, and of the tests' own scripts those that count it (draw_limits.py)
DRAWS = WORKFLOW + CODE + ["godot/*", "vectors/maps/*", "tools/draw_*", "tools/godot_test.sh"]
DRAWN_BY = ["godot/tests/draw_*", "godot/tests/made_scene.gd"]


def git(*command):
    return subprocess.run(["git", *command], capture_output=True, text=True, check=True).stdout


def applies(workflow, changed):
    """Whether a push of these files to main would start the workflow: its `paths`, of which the last that has a file
    counts, or its `paths-ignore`."""
    text = (tests_for.LIST.parent.parent / ".github/workflows" / workflow).read_text(encoding="utf-8")
    ignore, patterns = re.search(r"^    paths(-ignore)?: (\[.*?\])", text, re.M | re.S).groups()
    if ignore:
        return any(not one_of(file, json.loads(patterns)) for file in changed)
    last = [[pattern for pattern in json.loads(patterns) if one_of(file, [pattern.removeprefix("!")])][-1:]
            for file in changed]
    return any(found and not found[0].startswith("!") for found in last)


def draws(files):
    """Whether a change to these files can have a map draw more."""
    return any(one_of(file, DRAWS) and not one_of(file, ["crates/*/tests/*", "crates/python/*", "*.md", "*.uid"])
               and (not file.startswith("godot/tests/") or one_of(file, DRAWN_BY)) for file in files)


def passed_name():
    """What a group that passed with the newest commit's files is remembered by."""
    said = subprocess.run(["tools/group.sh", "name", "HEAD"], capture_output=True, text=True, check=True)
    return said.stdout.strip()


HEADSETS = tests_for.headset()
HEADSET = {"name": "linux-x64, the headset's", "system": "linux-x64", "slow": "", "part": "", "headset": "1"}


def machines(system, parts, slow=False):
    """The machines that share a system's tests (regress.sh's PART), each as the workflow's matrix has it."""
    name = f"{system}, the slow ones" if slow else system
    return [{"name": f"{name}, {part} of {parts}" if parts > 1 else name, "system": system, "slow": "1" if slow else "",
             "part": f"{part}/{parts}"} for part in range(1, parts + 1)]


def parts(tests):
    """How many machines so many tests are worth: one takes 2 minutes to get ready, and flies 30 in some 7."""
    return min(3, math.ceil(len(tests) / 30))


def shared_by(system, tests):
    """The machines for these of the system's tests. The headset's have one of their own: a made-up headset is there."""
    others = [test for test in tests if test not in HEADSETS]
    own = [HEADSET] if system == HEADSET["system"] and len(others) < len(tests) else []
    return machines(system, parts(others)) + own


def main():
    event, named = sys.argv[1], os.environ.get("TESTS", "").split()
    if event == "workflows":
        changed = git("diff", "--name-only", "--no-renames", "HEAD^1", "HEAD").splitlines()
        for name in ("game", "wheels", "addon"):
            print(f"{name}={int(applies(f'{name}.yml', changed))}")
        return
    systems, release, rust, tests, new, shared, counted = ["windows-x64", "linux-x64"], "1", "1", [], [], [], "1"
    if named:
        # (one spelt wrong was left out without a word, and the run passed by the others)
        if tests_for.unknown(named):
            sys.exit(f"no such test on GitHub: {', '.join(tests_for.unknown(named))}. They're named in tools/regress_tests.txt")
        release, rust, tests, counted = "", "", named, ""
        shared = shared_by("windows-x64", named) + shared_by("linux-x64", named)
    elif event == "pull_request":
        changed = git("diff", "--name-only", "--no-renames", "HEAD^1", "HEAD").splitlines()
        release = "1" if any(one_of(file, RELEASE) for file in changed) else ""
        rust = "1" if any(one_of(file, RUST) for file in changed) else ""
        tests, new = tests_for.since("HEAD^1", "HEAD")
        shared = shared_by("linux-x64", tests)
        counted = "1" if draws(changed) else ""
        systems = systems if release else ["linux-x64"] if tests or counted else []
    elif event == "push" and git("ls-remote", "origin", passed_name()):
        systems, release, rust, counted = [], "", "", ""
    else:
        shared = machines("windows-x64", 3) + machines("linux-x64", 3) + machines("linux-x64", 2, slow=True) + [HEADSET]
    # (the workflow is in it: it says how the extension is built. The crates' tests aren't)
    files = [line for line in git("ls-tree", "-r", "HEAD").splitlines()
             if one_of(line.split("\t")[1], CODE + WORKFLOW[:1]) and not one_of(line, ["*\tcrates/*/tests/*"])]
    print("systems=" + json.dumps(systems))
    print("release=" + release)
    print("rust=" + rust)
    print("tests=" + " ".join(tests))
    print("new=" + " ".join(new))
    print("machines=" + json.dumps(shared))
    print("draws=" + counted)
    print("code=" + hashlib.sha256("\n".join(files).encode()).hexdigest()[:16])


if __name__ == "__main__":
    main()
