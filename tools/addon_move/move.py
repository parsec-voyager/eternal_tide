#!/usr/bin/env python3
"""The Blender add-on moved into this repo as blender/, its history with it: the move made from whatever both repos'
mains are that day, in a folder of its own. Nothing is pushed, and neither repo's checkout is touched. The steps
around it, and why it's done so, are in README.md beside this file.

    python3 tools/addon_move/move.py <new folder> [--engine <repo>] [--addon <repo>] [--end <file>] [--rehearsal]

--engine, --addon: a path or an address to take each repo's main from (GitHub's, if left out).
--end: a file whose text ends each commit message made here (an agent's own lines).
--rehearsal: go on though the add-on has open pull requests, or an edit no longer finds its text.

What it does:
1. The add-on's history written again as if it had always been in blender/, without the wheels it once kept (they're on
   PyPI and this repo's releases: 58 of its 75 MB), and put through the push hook's rule for folder names. Each
   commit's message ends with the commit it was, so `git log --grep=@df2f1fe` finds the add-on's old df2f1fe.
2. That history joined to main by one merge commit. Main's own commits stay as they are.
3. What has to know the new place is edited (EDITS, PATTERNS), as one commit, and the add-on's check on GitHub goes to
   the workflows' folder.
4. Checked: every old commit's files against the new one's, the add-on's files against its main's but for the edits,
   the push hook on all of it, and what still names the old repo.

Needs git-filter-repo (`pip install git-filter-repo`, or `brew install git-filter-repo`), and zsh for the push hook.
"""

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import textwrap

HERE = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
OWNER = "parsec-voyager"
ENGINE = f"https://github.com/{OWNER}/eternal_tide.git"
ADDON = f"https://github.com/{OWNER}/eternal_tide_blender.git"
WHEELS = "eternal_return/wheels/*.whl"
# The add-on's workflows, by what they're called beside the engine's (which has a mac.yml of its own)
WORKFLOW = ".github/workflows/addon.yml"
MAC = ".github/workflows/addon_mac.yml"
WORKFLOWS = {"addon.yml": WORKFLOW, "mac.yml": MAC}
# The push hook's rule for folder names (tools/git-hooks/pre-push), and the form it wants them in
PRIVATE = r"ProtonDrive-[^*/\"\[ ]*@[^/\" ]*-folder==>ProtonDrive-*-folder"

# git filter-repo's callback: a commit's message ends with the commit it was, beside the trailers if it has some; and
# #4 meant the add-on's own pull request
COMMIT = rb"""
text = re.sub(rb'(?<![\w/#&])#(\d+)\b', rb'OWNER/eternal_tide_blender#\1', commit.message.rstrip())
last = text.rsplit(b'\n\n', 1)
trailers = len(last) == 2 and all(re.match(rb'[A-Za-z][\w-]*: ', line) for line in last[1].split(b'\n'))
origin = b'Moved-from: OWNER/eternal_tide_blender@' + commit.original_id
commit.message = text + (b'\n' if trailers else b'\n\n') + origin + b'\n'
""".replace(b"OWNER", OWNER.encode()).decode()

# Everywhere but the to-do list and the extension's own folder, which stays as it is to the letter but for its website:
# (what's looked for, what it becomes)
PATTERNS = [
    (r"~/workspaces/eternal_tide_blender\b", "~/workspaces/eternal_tide/blender"),
    (r"\b(the|The)(\s+)(engine|core|add-on) repo's\b", r"\1\2\3's"),
]
EXTENSION = "blender/eternal_return/"
GUIDE = "godot/menu.gd"

# (file, the text there, the text it becomes): each must be found once. Spaces and line ends match any of each other, so
# a paragraph wrapped anew still matches; a text that has changed is reported, to be done by hand.
EDITS = [
    # The notes for agents
    ("AGENTS.md",
     "- The Blender add-on is its own repo for now (`eternal_tide_blender`, with its own AGENTS.md). Blender is "
     "where maps are built,",
     "- `blender/`: the Blender add-on, with its own AGENTS.md, README and license (GPL-3). Blender is where maps\n"
     "  are built,"),
    ("AGENTS.md",
     "the export is the link. The add-on moves in here as `blender/` once Blender runs on the Rust engine.",
     "the export is the link."),
    ("AGENTS.md",
     "- Don't bring up TODO's \"Blender on the Rust engine\" or the add-on's move into this repo until the user does.",
     "- Don't bring up TODO's \"Blender on the Rust engine\" until the user does."),
    ("AGENTS.md", "Both repos are public: nothing private goes into them,",
     "The repo is public:\n"
     "  nothing private goes into it,"),
    ("AGENTS.md",
     "`git config core.hooksPath \"$PWD/tools/git-hooks\"`, and the same folder by its full path in the add-on's "
     "checkout. There's no `.git/info/private_patterns` there either: write one in both, a pattern for each",
     "`git config core.hooksPath\n"
     "  \"$PWD/tools/git-hooks\"`. There's no `.git/info/private_patterns` there either: write one, a pattern for "
     "each"),
    ("AGENTS.md", "is always squashed when it's merged, in both repos: one commit on `main`, never a merge commit.",
     "is always squashed when it's merged: one commit on\n"
     "  `main`, never a merge commit."),
    ("AGENTS.md", "(the repos are public). Each repo sets its own commit identity; don't set a global one.",
     "(the repo is public). The repo sets its own commit identity; don't set a global one."),
    ("AGENTS.md", "- Rust is formatted with `cargo fmt --all`",
     "HISTORY\n"
     "- Licenses: `blender/` is GPL-3, the rest MIT. Code may go from the rest into `blender/` as it is; out of "
     "`blender/`\n"
     "  only what the user wrote (never DroneCam's, never another contributor's unless they agree).\n"
     "- Rust is formatted with `cargo fmt --all`"),
    ("AGENTS.md",
     "`git config core.hooksPath tools/git-hooks` (the add-on's checkout points at the same folder). Never",
     "`git config\n"
     "  core.hooksPath tools/git-hooks`. Never"),
    ("AGENTS.md", "Add-on releases are GitHub drafts the user publishes:",
     "Add-on releases (tags\n"
     "  `blender-vX.Y.Z`: a `v*` tag is the core's) are GitHub drafts the user publishes:"),
    # What people read first
    ("README.md", "[Eternal Tide add-on](https://github.com/parsec-voyager/eternal_tide_blender)",
     "[Eternal Tide add-on](blender/)"),
    ("README.md", "The engine and the Godot game (until December 2026 this was Eternal Return Core).",
     "The engine, the Godot game and the Blender add-on (`blender/`)."),
    ("README.md", "(from the Eternal Tide add-on)",
     "(from the\n"
     "add-on)"),
    ("README.md", "- `python/`: the pure-Python reference implementation",
     "- `blender/`: the Blender add-on, where the maps are built and exported ([its README](blender/README.md)).\n"
     "- `python/`: the pure-Python reference implementation"),
    ("README.md", "MIT, see [LICENSE](LICENSE).",
     "MIT, see [LICENSE](LICENSE), but for the Blender add-on: `blender/` is under the GNU GPL, version 3 or later, "
     "see\n"
     "[blender/LICENSE](blender/LICENSE). It runs on Blender's Python API, which is under Blender's own GPL, and it "
     "began\n"
     "as a fork of a GPL add-on, DroneCam."),
    ("TODO.md",
     "One list for the add-on (`eternal_tide_blender`) and the engine and Godot host (`eternal_tide`), in priority "
     "order:",
     "One list for the engine, the Godot game and the Blender add-on (`blender/`), in priority order:"),
    ("TODO.md", "### [ ] The add-on into this repo, and the internal names",
     "### [~] The internal names"),
    ("TODO.md",
     "Once section 6 is done: the add-on moved into this repo as `blender/`, its history kept and its own GPL-3 "
     "license beside the MIT of the rest; `eternal_tide_blender` archived. With it, the internal names: the "
     "extension id",
     "The add-on is in this repo (`blender/`); its names are still the old ones: the extension id"),
    ("CONTRIBUTING.md", "with the [Eternal Tide add-on](https://github.com/parsec-voyager/eternal_tide_blender).",
     "with the [Eternal Tide add-on](blender/)."),
    ("CONTRIBUTING.md",
     "``` cd .. git clone https://github.com/parsec-voyager/eternal_tide_blender cd eternal_tide_blender "
     "eternal_return/install.sh ```",
     "```\n"
     "cd blender\n"
     "eternal_return/install.sh\n"
     "```"),
    ("CONTRIBUTING.md", "../eternal_tide/godot/maps/my_torus.json cd ../eternal_tide godot --path godot",
     "../godot/maps/my_torus.json\n"
     "cd ..\n"
     "godot --path godot"),
    ("CONTRIBUTING.md", "(https://github.com/parsec-voyager/eternal_tide_blender#tile-selected-object)",
     "(blender/README.md#tile-selected-object)"),
    ("CONTRIBUTING.md",
     "the add-on's [docs/maps.md](https://github.com/parsec-voyager/eternal_tide_blender/blob/main/docs/maps.md)",
     "[blender/docs/maps.md](blender/docs/maps.md)"),
    ("CONTRIBUTING.md",
     "**Licenses:** this repo is [MIT](LICENSE), and the add-on is GPL 3 or later. What you send comes in under the "
     "license of the repo you send it to.",
     "**Licenses:** the add-on, `blender/`, is [GPL 3 or later](blender/LICENSE), and all the rest is "
     "[MIT](LICENSE). What you\n"
     "send comes in under the license of the folder it's for."),
    ("CONTRIBUTING.md", "- Don't copy the add-on's code into this repo unless you wrote it.",
     "- Don't copy code out of `blender/` into the rest unless you wrote it."),
    # The other notes
    ("docs/earth.md", "From the add-on's repo: `Blender -b",
     "From `blender/`: `Blender -b"),
    ("docs/maps.md", "in Blender in general is in the add-on repo's `docs/maps.md`;",
     "in Blender in general is in [blender/docs/maps.md](../blender/docs/maps.md);"),
    ("docs/pitfalls.md", "For Blender's, see the add-on repo's docs.",
     "For Blender's, see\n"
     "[blender/docs/testing.md](../blender/docs/testing.md)."),
    ("docs/modules.md", "## crates/python (the Blender add-on's binding)",
     "## blender (the add-on)\n"
     "\n"
     "Its own README, AGENTS.md and docs say what's where; each module's opening comment is the authority.\n"
     "\n"
     "## crates/python (the Blender add-on's binding)"),
    ("docs/testing.md",
     "a worktree of `eternal_tide_blender` at 876c361, its folder in `ETERNAL_RETURN`, and the core of that day "
     "(0.32.0).",
     "a worktree of the commit that was the add-on's 876c361 (`git log --grep=@876c361`), its `blender` folder in "
     "`ETERNAL_RETURN`, and the core of that day (0.32.0)."),
    ("docs/testing.md", "take the add-on's own flight: a worktree at f6fc22c in `ETERNAL_RETURN`.",
     "take the add-on's own flight: a worktree of what was its f6fc22c, the `blender` folder in `ETERNAL_RETURN`."),
    ("docs/testing.md",
     "The Blender add-on's lighter set is in its own repo's AGENTS.md; its checks and oracles are in that repo's "
     "`tools/checks/`.",
     "The Blender add-on's lighter set is in [blender/AGENTS.md](../blender/AGENTS.md); its checks and oracles are in "
     "`blender/tools/checks/`."),
    ("spec/vectors.md",
     "The add-on had that flight until f6fc22c (December 2026), and has flown by the core since: a new vector takes a "
     "checkout of it from then.",
     "The add-on had that flight until its f6fc22c (December 2026; `git log --grep=@f6fc22c`), and has flown by the "
     "core since: a new vector takes a checkout of it from then."),
    ("tools/git-hooks/pre-commit",
     "this repo's, and the add-on's, which # has no Rust (nothing staged in Rust, nothing run).",
     "this repo's\n"
     "# (nothing staged in Rust, nothing run)."),
    ("tools/git-hooks/pre-push", "this repo's, and the add-on's, which points here.", "this repo's."),
    # The game's one line: its link to the guide for making a world
    (GUIDE, "https://github.com/parsec-voyager/eternal_tide_blender#readme",
     "https://github.com/parsec-voyager/eternal_tide/tree/main/blender#readme"),
    # The add-on's own notes
    ("blender/AGENTS.md",
     "The working rules for every AI agent in this repo. The project's shared rules (working with the user, git, the "
     "to-do list, testing, the headset) are in the engine repo's `AGENTS.md`, `~/workspaces/eternal_tide/AGENTS.md`: "
     "they apply here too, and the one to-do list, `TODO.md`, lives there. What's personal to the user or their "
     "machine (private folders' paths) stays in each agent's own global config. This checkout's pushes go through "
     "the engine repo's `tools/git-hooks/pre-push` (`git config core.hooksPath "
     "~/workspaces/eternal_tide/tools/git-hooks`): its private-details check; never `git push --no-verify`.",
     "The working rules for every AI agent in this folder. The project's shared rules (working with the user, git, "
     "the to-do\n"
     "list, testing, the headset) are in [the repo's AGENTS.md](../AGENTS.md): they apply here too. What's personal "
     "to the\n"
     "user or their machine (private folders' paths) stays in each agent's own global config. Paths here (`tools/`, "
     "`docs/`)\n"
     "are this folder's, and its scripts are run from it."),
    ("blender/AGENTS.md", "- This repo is the user's FPV drone add-on",
     "- This folder is the user's FPV drone add-on"),
    ("blender/AGENTS.md", "Default to this repo for drone or add-on questions.",
     "Default to it for add-on questions."),
    ("blender/AGENTS.md", "folder; the repo root's `modifiers.py` is a loose bpy utility script.",
     "folder; `modifiers.py` beside it is a loose bpy utility script."),
    ("blender/AGENTS.md", "(the ids keep the old name until the add-on moves into `eternal_tide/blender/`)",
     '(the ids still have the old name: TODO.md, "The internal names")'),
    ("blender/AGENTS.md", "the `eternal_return_core` wheel built from `~/workspaces/eternal_tide`)",
     "the `eternal_return_core` wheel built from this\n"
     "  repo)"),
    ("blender/AGENTS.md", "(`gh release create vX.Y.Z --draft`,",
     "(`gh release create\n"
     "  blender-vX.Y.Z --draft --latest=false`,"),
    ("blender/README.md", "([eternal_tide](https://github.com/parsec-voyager/eternal_tide))",
     "([Eternal Tide](../README.md))"),
    ("blender/README.md",
     "The core's wheels come from its own repository's releases "
     "([eternal_return_core](https://github.com/parsec-voyager/eternal_tide), `tools/update_core_wheel.sh <tag>`).",
     "The core's wheels come from this repository's `v*` "
     "[releases](https://github.com/parsec-voyager/eternal_tide/releases) (`tools/update_core_wheel.sh <tag>`)."),
    ("blender/docs/maps.md", "into the engine repo's `godot/maps/` (git-ignored).",
     "into the game's `godot/maps/` (git-ignored)."),
    ("blender/docs/testing.md", "are in the engine repo's `docs/testing.md`; the summary",
     "are in [the game's](../../docs/testing.md); the summary"),
    ("blender/docs/testing.md", "Godot's are in the engine repo's `docs/testing.md`.",
     "Godot's are in\n"
     "[the game's](../../docs/testing.md)."),
    ("blender/docs/testing.md", "- **Every push:** the add-on's CI (compile,",
     "- **Every push that changes `blender/`:** the add-on's CI (compile,"),
    ("blender/docs/testing.md",
     "The label `mac` on a pull request runs it on one of GitHub's Macs instead (`.github/workflows/mac.yml`), put on",
     "The label `mac-addon` on a pull request runs it on one of GitHub's Macs instead (the repo's "
     "`.github/workflows/addon_mac.yml`), put on"),
    ("blender/docs/testing.md", "the engine's (the engine repo's `crates/surface` and `crates/engine`)",
     "the engine's (`crates/surface` and `crates/engine`)"),
    ("blender/docs/testing.md", "With `--baseline <repo>`, another checkout's flights must match exactly.",
     "With `--baseline <repo>`, the flights of another checkout (its `blender` folder) must match exactly."),
    ("blender/docs/testing.md", "- With `--own <repo>` (a worktree of `OWN_FLIGHT`), it",
     "- With `--own <repo>` (the `blender` folder of a worktree of `OWN_FLIGHT`), it"),
    ("blender/docs/testing.md",
     "`BLENDER=<it> CORE_REPO=<the engine repo, its binding built into python/eternal_return_core>",
     "`BLENDER=<it> CORE_REPO=<this repo, its binding built into python/eternal_return_core>"),
    ("blender/docs/bridge.md", "Then, from the add-on's checkout:", "Then, from the add-on's folder, `blender/`:"),
    ("blender/docs/testing.md", "(`git worktree add <scratch>/head HEAD`, running its own `tools/`)",
     "(`git worktree add <scratch>/head HEAD`,\n"
     "  running its own `blender/tools/`)"),
    # The add-on's code that knew where the engine was, or that a checkout is the add-on
    ("blender/eternal_return/blender_manifest.toml",
     'website = "https://github.com/parsec-voyager/eternal_tide_blender"',
     'website = "https://github.com/parsec-voyager/eternal_tide"'),
    ("blender/tools/core_flight_check.py", 'os.path.expanduser("~/workspaces/eternal_tide")',
     "os.path.dirname(REPO)"),
    ("blender/tools/core_flight_check.py",
     "<repo> is a checkout from before that (git worktree add <repo> <OWN_FLIGHT>, its wheels fetched). The two don't "
     "match to the bit: that flight's physics stepped a frame at a time (1/60 s), the core's steps 0.01 s at a time.",
     "<repo> is the blender folder of a checkout from before that (a worktree of the commit that\n"
     "git log --grep=@<OWN_FLIGHT> finds, its wheels fetched). The two don't match to the bit: that flight's physics\n"
     "stepped a frame at a time (1/60 s), the core's steps 0.01 s at a time."),
    ("blender/tools/core_flight_check.py", "# The last commit with the add-on's own flight (--own)",
     "# The last commit with the add-on's own flight (--own), by its name in the repo the add-on had then"),
    ("blender/tools/core_flight_check.py", "a checkout of {OWN_FLIGHT} or before,",
     "the add-on at {OWN_FLIGHT} or before,"),
    ("blender/tools/probes/core_flight.py",
     "it flies by the core repo's own build (CORE_NATIVE, default "
     "~/workspaces/eternal_tide/python/eternal_return_core/_native.abi3.so), loaded",
     "it flies by the core's own build (CORE_NATIVE, default this\n"
     "repo's python/eternal_return_core/_native.abi3.so), loaded"),
    ("blender/tools/probes/core_flight.py",
     'os.path.expanduser( "~/workspaces/eternal_tide/python/eternal_return_core/_native.abi3.so")',
     "os.path.join(\n"
     '    os.path.abspath(__file__).rsplit(os.sep, 4)[0], "python", "eternal_return_core", "_native.abi3.so")'),
    ("blender/tools/update_core_wheel.sh", "# Put the Eternal Tide core's wheels (~/workspaces/eternal_tide) into",
     "# Put the Eternal Tide core's wheels (this repo's) into"),
    ("blender/tools/update_core_wheel.sh", "core=~/workspaces/eternal_tide",
     "core=${0:A:h:h:h}"),
    ("blender/tools/same_flights.sh", "repo=${1:A}; out=${2:A}; shift 2",
     "repo=${1:A}; out=${2:A}; shift 2\n"
     "[[ -d $repo/blender ]] && repo=$repo/blender     # (a whole checkout: the add-on's folder in it)"),
    ("blender/tools/same_flights.sh", "tools/same_flights.sh . <out>/after",
     "tools/same_flights.sh .. <out>/after"),
    ("blender/tools/missing_pairs.sh", "out=${1:A}; base=${2:A}; changed=${3:A};",
     "out=${1:A}; base=${2:A}/blender; changed=${3:A}/blender;"),
    # Its check on GitHub, run for a change to the add-on alone, and the engine's not run for one
    (".github/workflows/wheels.yml",
     "# A change to nothing but notes, the game's scripts or the shell scripts builds nothing and runs nothing: no "
     "test here # reads those (the game's scripts are flown by game.yml; its shaders are read, by "
     "crates/godot/src/util.rs' tests). GitHub # doesn't apply path filters to tags, so a v* tag always builds its "
     "release.",
     "# A change to nothing but notes, the add-on, the game's scripts or the shell scripts builds nothing and runs\n"
     "# nothing: no test here reads those (the add-on's are addon.yml; the game's scripts are flown by game.yml; its\n"
     "# shaders are read, by crates/godot/src/util.rs' tests). GitHub doesn't apply path filters to tags, so a v* tag\n"
     "# always builds its release."),
    (MAC, "# Linux with a made-up screen.",
     "# Linux with a made-up screen. The engine's and the game's Mac tests are mac.yml's, with a label of their own.\n"
     "#"),
    (MAC, "the label `mac` (taken", "the label `mac-addon` (taken"),
    (MAC, "gh workflow run mac.yml --ref", "gh workflow run addon_mac.yml --ref"),
    (MAC, "name: mac on:",
     "name: mac add-on\n"
     "\n"
     "on:"),
    (MAC, "github.event.label.name || 'mac' }}", "github.event.label.name || 'mac-addon' }}"),
    (MAC, "github.event.label.name == 'mac'", "github.event.label.name == 'mac-addon'"),
    (MAC, "shell: zsh -e {0}",
     "shell: zsh -e {0}\n"
     "    working-directory: blender"),
    (WORKFLOW, "on: push: pull_request: workflow_dispatch:",
     "# (a change to its Markdown alone checks nothing)\n"
     "on:\n"
     "  push:\n"
     "    branches: [main]\n"
     '    paths: ["blender/**", ".github/workflows/addon.yml", "!**.md"]\n'
     "  pull_request:\n"
     '    paths: ["blender/**", ".github/workflows/addon.yml", "!**.md"]\n'
     "  workflow_dispatch:\n"
     "\n"
     "defaults:\n"
     "  run:\n"
     "    working-directory: blender"),
    (WORKFLOW,
     "# The add-on checked on every push, in Blender 5.2 headless on Linux: its wheels fetched as install.sh fetches "
     "them,",
     "# The add-on (blender/) checked on every push that changes it, in Blender 5.2 headless on Linux:\n"
     "# its wheels fetched as install.sh fetches them,"),
]
# Files that may not be there yet, and need no edit then
MAYBE = {"CONTRIBUTING.md"}
# What the game, the headset's app and the engine's wheels are built from: the move leaves it as it is, but for the
# game's link to the add-on's README
BUILT = ("crates", "godot", "python", "vectors", "Cargo.toml", "Cargo.lock", "pyproject.toml")
# What AGENTS.md says of the add-on's past ("HISTORY" above)
HISTORY = """\
- The add-on was its own repo, `eternal_tide_blender` (archived), until it moved in as `blender/` with its history, by
  the one merge commit made since squashing became the rule. So:
  - `git log --first-parent` is main's own line, and `git bisect start --first-parent` keeps a bisect on it: in the
    commits behind the merge there's nothing but `blender/`. Count commits with `--first-parent` too.
  - An add-on commit named in an older note (`add-on df2f1fe`) is found by `git log --grep=@df2f1fe`."""
# What the engine's workflows leave out: a change to the add-on alone builds none of them
IGNORED = (re.compile(r'(paths-ignore: (?:&\w+ )?\["\*\*\.md", )'),
           r'\1"blender/**", ".github/workflows/addon.yml", ".github/workflows/addon_mac.yml",'
           "\n                           ")
# A workflow that a change to the add-on alone doesn't start: it leaves blender/ out, or has a list of its own folders,
# or waits for a label
LEAVES_OUT = re.compile(r'"blender/\*\*"|^    paths: (?:&\w+ )?\["[^*]|^  pull_request:\n    types: \[labeled\]', re.M)
# Where the old repo is still named, on purpose: what's said of the past, and the add-on's one release so far
NAMED = {"AGENTS.md", "TODO.md", "blender/README.md", "tools/record_reference_flights.py"}


def run(*command, cwd=None, **options):
    done = subprocess.run(command, cwd=cwd, text=True, capture_output=True, **options)
    if done.returncode:
        sys.exit(f"{' '.join(command)[:200]}\n{done.stdout}{done.stderr}")
    return done.stdout.rstrip("\n")


def open_pulls():
    """The add-on's open pull requests, by GitHub's word"""
    out = run("gh", "api", f"repos/{OWNER}/eternal_tide_blender/pulls?state=open&per_page=100")
    return [f"#{pull['number']} {pull['title']}" for pull in json.loads(out)]


def files(repo, commit, under=""):
    """{path: its content's id} of a commit's files, those in a folder by their paths in it"""
    out = run("git", "ls-tree", "-r", f"{commit}:{under}" if under else commit, cwd=repo)
    return {path: entry.split()[2] for entry, path in (line.split("\t", 1) for line in out.splitlines())}


def rewritten(addon, work):
    """The add-on's main with its whole history moved to blender/, in a repo of its own"""
    old, new = os.path.join(work, "addon-before"), os.path.join(work, "addon-moved")
    for folder in (old, new):
        run("git", "clone", "--quiet", "--bare", "--no-local", "--single-branch", "--branch", "main", "--no-tags",
            addon, folder)
    swaps = os.path.join(work, "private-names.txt")
    with open(swaps, "w") as file:
        file.write(f"regex:{PRIVATE}\n")
    run("git", "filter-repo", "--force", "--path-glob", WHEELS, "--invert-paths", "--to-subdirectory-filter", "blender",
        "--prune-empty", "never", "--replace-text", swaps, "--replace-message", swaps,
        "--commit-callback", COMMIT, cwd=new)
    # Every commit against the one it was: the same files, but the wheels and the few with a name put back
    with open(os.path.join(new, "filter-repo", "commit-map")) as file:
        pairs = [line.split() for line in file.read().splitlines()[1:]]
    changed = set()
    for before, after in pairs:
        was = {path: blob for path, blob in files(old, before).items() if not path.endswith(".whl")}
        now = files(new, after, "blender")
        if was.keys() != now.keys():
            sys.exit(f"commit {before[:9]} has other files than {after[:9]}: {sorted(was.keys() ^ now.keys())[:5]}")
        changed |= {(path, was[path], now[path]) for path in was if was[path] != now[path]}
    for path, was, now in changed:
        a, b = (run("git", "cat-file", "blob", blob, cwd=repo).splitlines() for repo, blob in ((old, was), (new, now)))
        lines = [(x, y) for x, y in zip(a, b) if x != y]
        if len(a) != len(b) or any("ProtonDrive-*-folder" not in y for _x, y in lines):
            sys.exit(f"{path} changed in the history by more than the push hook's rule for folder names")
    head = run("git", "rev-parse", "main", cwd=old)
    if files(old, head) != files(new, "main", "blender"):
        sys.exit("the add-on's newest files changed in the rewriting")
    print(f"history: {len(pairs)} commits moved to blender/, each with the files it had but the wheels; "
          f"{len(changed)} changed by the push hook's rule for folder names")
    return new, head, len(pairs)


def flexible(text):
    """A pattern for a text whose spaces and line ends may be any of each other"""
    return re.compile(r"\s+".join(map(re.escape, text.split())))


def refilled(text, start, end):
    """The text with the paragraphs from start to end wrapped anew at 120, those that no longer fit"""
    lines, at, out, block = text.split("\n"), 0, [], []

    def close():
        if block and block[0][1] and any(len(line) > 120 for line, _in in block):
            first = block[0][0]
            mark = re.match(r"\s*(?:[-*] |\d+\. )?", first).group()
            rest = re.match(r"\s*", block[1][0]).group() if len(block) > 1 else " " * len(mark)
            words = " ".join(line.strip() for line, _in in block)[len(mark.strip()):].strip()
            out.extend(textwrap.wrap(words, 120, initial_indent=mark, subsequent_indent=rest, break_long_words=False,
                                     break_on_hyphens=False))
        else:
            out.extend(line for line, _in in block)
        block.clear()

    for line in lines:
        touched = at <= end and at + len(line) >= start
        at += len(line) + 1
        if not line.strip() or re.match(r"\s*([-*] |\d+\. |#|```)", line):
            close()
        block.append((line, touched or bool(block and block[0][1])))
        if touched:
            block[0] = (block[0][0], True)
        if not line.strip():
            close()
    close()
    return "\n".join(out)


def edit(repo):
    """The new place told to what has to know it; what couldn't be is returned"""
    failed = []
    for path in run("git", "ls-files", "blender/.github", cwd=repo).splitlines():
        if new := WORKFLOWS.get(os.path.relpath(path, "blender/.github/workflows")):
            run("git", "mv", path, new, cwd=repo)
        else:
            failed.append(f"{path}: GitHub reads it at the top alone; say in WORKFLOWS what it's called there")
    texts = {}

    def text(path):
        if path not in texts:
            try:
                with open(os.path.join(repo, path), encoding="utf-8", newline="") as file:
                    texts[path] = file.read()
            except (UnicodeDecodeError, FileNotFoundError):
                texts[path] = None
        return texts[path]

    for path, old, new in EDITS:
        if path in MAYBE and text(path) is None:
            continue
        found = len(flexible(old).findall(text(path) or ""))
        if found != 1:
            failed.append(f"{path}: found {found} times, not once: {old[:90]}")
            continue
        new = new.replace("HISTORY", HISTORY)
        match = flexible(old).search(text(path))
        texts[path] = text(path)[:match.start()] + new + text(path)[match.end():]
        # (the add-on's README has a line a paragraph)
        if path.endswith(".md") and path != "blender/README.md":
            texts[path] = refilled(texts[path], match.start(), match.start() + len(new))
    for path in run("git", "ls-files", cwd=repo).splitlines():
        if path == "TODO.md" or path.startswith(("vectors/", "tools/addon_move/", EXTENSION)):
            continue
        if os.path.islink(os.path.join(repo, path)) or text(path) is None:
            continue
        for old, new in PATTERNS:
            texts[path] = re.sub(old, new, texts[path])
        if path.startswith(".github/workflows/") and path not in WORKFLOWS.values():
            texts[path] = IGNORED[0].sub(IGNORED[1], texts[path])
            if re.search(r"^  (push|pull_request):", texts[path], re.M) and not LEAVES_OUT.search(texts[path]):
                failed.append(f"{path}: runs for a change to the add-on alone; leave blender/** out of its paths")
    for path, content in texts.items():
        if content is not None:
            with open(os.path.join(repo, path), "w", encoding="utf-8", newline="") as file:
                file.write(content)
    return failed


def leftovers(repo):
    """The lines that still name the old repo or its folder where nothing says they should"""
    names = (r"eternal_tide_blender|(engine|core|add-on('s)?) repo\b|its own repo\b|both repos|the repos\b"
             r"|add-on's checkout")
    found = subprocess.run(["git", "grep", "-nIE", names, "--", ":!tools/addon_move"], cwd=repo, text=True,
                           capture_output=True).stdout.splitlines()
    return [line[:200] for line in found if line.split(":", 1)[0] not in NAMED
            and (not line.startswith(EXTENSION) or "eternal_tide_blender" in line)]


def overlong(repo):
    """The lines the edits made longer than 120 (the add-on's README has a line a paragraph)"""
    diff = run("git", "diff", "--unified=0", "HEAD^", "--", ":!blender/README.md", cwd=repo).splitlines()
    path, before, long = "", 0, []
    for line in diff:
        if line.startswith("+++ "):
            path = line[6:]
        elif line.startswith("@@"):
            before = 0
        elif line.startswith("-"):
            before = max(before, len(line) - 1)
        elif line.startswith("+") and len(line) - 1 > max(before, 120):
            long.append(f"{path}: {len(line) - 1} long: {line[1:91]}")
    return long


def hook(repo, base):
    """What the push hook says of all that would be pushed (its to-do list part is for main alone)"""
    line = f"refs/heads/move {run('git', 'rev-parse', 'HEAD', cwd=repo)} refs/heads/move {base}\n"
    done = subprocess.run(["zsh", os.path.join(HERE, "tools", "git-hooks", "pre-push"), "origin", "x"], cwd=repo,
                          input=line, text=True, capture_output=True)
    return done.stderr.strip() if done.returncode else ""


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("work")
    parser.add_argument("--engine", default=ENGINE)
    parser.add_argument("--addon", default=ADDON)
    parser.add_argument("--end")
    parser.add_argument("--rehearsal", action="store_true")
    options = parser.parse_args()
    work = os.path.abspath(options.work)
    if os.path.exists(work):
        sys.exit(f"{work} is there already: give a new folder")
    for needed in ("git-filter-repo", "zsh"):
        if not shutil.which(needed):
            sys.exit(f"{needed} isn't installed (see the top of this file)")
    if not options.rehearsal and (pulls := open_pulls()):
        sys.exit("the add-on has open pull requests, to merge or close first:\n  " + "\n  ".join(pulls))
    end = ""
    if options.end:
        with open(options.end) as file:
            end = "\n\n" + file.read().strip()
    os.makedirs(work)

    moved, addon_head, count = rewritten(options.addon, work)
    repo = os.path.join(work, "eternal_tide")
    run("git", "clone", "--quiet", "--no-local", "--branch", "main", options.engine, repo)
    for key in ("user.name", "user.email"):
        run("git", "config", key, run("git", "config", key, cwd=HERE), cwd=repo)
    # (this checkout's own private patterns, which git doesn't track, so the hook knows them there too)
    patterns = os.path.join(HERE, run("git", "rev-parse", "--git-common-dir", cwd=HERE), "info", "private_patterns")
    if os.path.exists(patterns):
        shutil.copy(patterns, os.path.join(repo, ".git", "info", "private_patterns"))
    base = run("git", "rev-parse", "HEAD", cwd=repo)
    run("git", "switch", "--quiet", "--create", "addon-move", cwd=repo)

    run("git", "fetch", "--quiet", "--no-tags", moved, "main", cwd=repo)
    run("git", "merge", "--quiet", "--no-ff", "--allow-unrelated-histories", "-m",
        f"The Blender add-on's history joined to this one, as blender/\n\n{count} commits of "
        f"{OWNER}/eternal_tide_blender, up to its {addon_head[:9]}, as if they had always\nbeen in blender/. "
        f"Left out: the wheels it once kept. Each message ends with the commit it was.{end}", "FETCH_HEAD", cwd=repo)
    if files(repo, "HEAD", "blender") != files(os.path.join(work, "addon-before"), "main"):
        sys.exit("blender/ isn't the add-on's main")
    if (rest := {p: b for p, b in files(repo, "HEAD").items() if not p.startswith("blender/")}) != files(repo, base):
        sys.exit(f"the join changed something outside blender/ ({len(rest)} files)")
    print(f"join: blender/ is the add-on's main ({addon_head[:9]}), and nothing else changed on {base[:9]}")

    failed = edit(repo)
    run("git", "add", "--all", cwd=repo)
    run("git", "commit", "--quiet", "-m",
        "The add-on at home in blender/: its check on GitHub, the paths and the notes\n\nNothing of how it "
        f"flies or looks changes: in the extension itself only its website does.{end}", cwd=repo)
    print("edits:", run("git", "diff", "--shortstat", "HEAD^", cwd=repo).strip())
    shipped = run("git", "diff", "--unified=0", "HEAD^", "--", EXTENSION, cwd=repo).splitlines()
    shipped = [line for line in shipped if re.match(r"[+-](?![+-]{2} )", line)]
    if any(not line[1:].startswith("website = ") for line in shipped):
        sys.exit("the extension changed by more than its website:\n" + "\n".join(shipped))
    print("  the extension's own folder: the same to the letter but for its website")
    built = run("git", "diff", "--unified=0", base, "HEAD", "--", *BUILT, cwd=repo).splitlines()
    built = [line for line in built if re.match(r"[+-](?![+-]{2} )", line)]
    if len(built) != 2 or any(not line[1:].startswith("const GUIDE := ") for line in built):
        sys.exit("of what the game or the engine is built from, the move changed more than the game's link to the "
                 "guide:\n" + "\n".join(built))
    print("  the game, the engine and its wheels: the same to the letter but for the game's link to the guide")
    left = leftovers(repo)
    failed += overlong(repo)
    refused = hook(repo, base)
    for title, lines in (("TO DO BY HAND", failed), ("STILL NAMES THE OLD REPO", left),
                         ("THE PUSH HOOK", refused.splitlines())):
        if lines:
            print(f"{title}:\n  " + "\n  ".join(lines))
    commits = run("git", "rev-list", "--count", f"{base}..HEAD", cwd=repo)
    print(f"main {base[:9]} + {commits} commits: {repo}, branch addon-move")
    if (failed or left or refused) and not options.rehearsal:
        sys.exit("not ready: see above")
    print("MOVE ok" if not (failed or left or refused) else "MOVE made, with things to look at")


if __name__ == "__main__":
    main()
