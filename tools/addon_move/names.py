#!/usr/bin/env python3
"""The internal names, from Eternal Return's to Eternal Tide's, once the add-on is in blender/: two steps, each a pull
request of its own, since the add-on can only take the engine's wheels by their new name once they're released under it.
Each changes the checkout it's run in and commits nothing.

    python3 tools/addon_move/names.py engine          the crates, the Python module and its wheels, the Godot extension
    python3 tools/addon_move/names.py addon <X.Y.Z>   the extension's id and folder, and the engine release X.Y.Z whose
                                                      wheels it takes
    python3 tools/addon_move/names.py carry <branch> <step> [<onto>]
        a branch begun before a step was merged, put on top of it: the step made on the commit it began from and on its
        end, and what's between the two put on <onto> (origin/main). Prints the new commit, or what conflicts: only
        what would have without the names. (<step>: engine, or "addon X.Y.Z".)

What keeps the old names, on purpose:
- what the user's maps and Blender remember: the operators (er.fly), the panels (ER_PT_...), the drone's mesh
  (_ER_Drone), a map's own keys (er_unit_log2 ...). A new name would lose shortcuts, close or open panels in every map
  and leave 60 maps to convert, for nothing anyone sees;
- eternal_return.blend, the user's template;
- vectors/, recorded data, and the scripts that recorded it by running Python the add-on no longer has (OLD_PYTHON):
  they run in a worktree of the commit they were written for;
- the words "Eternal Return" where the past is told.
"""

import os
import re
import subprocess
import sys
import tempfile

SKIPPED = ("vectors/", "tools/addon_move/", "TODO.md")
# A script in tools/ that reads or imports the add-on's old modules, by their package's name
OLD_PYTHON = re.compile(r"""["']eternal_return["']|["']eternal_return\.(?!blend)|inner eternal_return folder""")
ENGINE = [
    (r"eternal_return(?=_(?:core|engine|flight|surface|earth|godot|quest)|\.gdextension)", "eternal_tide"),
    (r"struct EternalReturn\b|for EternalReturn\b", lambda match: match.group().replace("Return", "Tide")),
    (r"(?<=\.config/)eternal_return\b", "eternal_tide"),
    (r'(?<=user_agent\(")eternal_return\b', "eternal_tide"),
]
# In blender/ the engine step touches only what's said of the crates: its wheels stay the last release's till its own
ENGINE_IN_ADDON = [(r"eternal_return(?=_(?:engine|flight|surface|earth|godot)\b)", "eternal_tide")]
ADDON = [
    (r"\beternal_return(?=_core\b|\b(?!\.blend\b))", "eternal_tide"),
    (r"\bEternalReturnPreferences\b", "EternalTidePreferences"),
]
MANIFEST = "blender/eternal_tide/blender_manifest.toml"
OLD_RELEASES = "https://github.com/parsec-voyager/eternal_tide_blender/releases"
RELEASES = "https://github.com/parsec-voyager/eternal_tide/releases"


def git(*command, cwd=None, env=None):
    done = subprocess.run(["git", *command], cwd=cwd, text=True, capture_output=True, env=env)
    if done.returncode:
        sys.exit(f"git {' '.join(command)}\n{done.stdout}{done.stderr}")
    return done.stdout.rstrip("\n")


def texts(repo):
    """(path, text) of the checkout's files a step may change"""
    for path in git("ls-files", cwd=repo).splitlines():
        full = os.path.join(repo, path)
        if path.startswith(SKIPPED) or os.path.islink(full) or not os.path.isfile(full):
            continue
        try:
            with open(full, encoding="utf-8", newline="") as file:
                text = file.read()
        except UnicodeDecodeError:
            continue
        if not (path.startswith("tools/") and OLD_PYTHON.search(text)):
            yield path, text


def rewrite(repo, path, text):
    with open(os.path.join(repo, path), "w", encoding="utf-8", newline="") as file:
        file.write(text)


def move(repo, old, new):
    """A file or folder under its new name (a branch from before it was there has none)"""
    if git("ls-files", old, cwd=repo):
        git("mv", old, new, cwd=repo)


def swap(repo, patterns):
    """The patterns made of every text: {path: patterns}'s, by a function of its path"""
    for path, text in list(texts(repo)):
        new = text
        for old, name in patterns(path):
            new = re.sub(old, name, new)
        if new != text:
            rewrite(repo, path, new)


def engine(repo):
    swap(repo, lambda path: ENGINE_IN_ADDON if path.startswith("blender/") else ENGINE)
    move(repo, "python/eternal_return_core", "python/eternal_tide_core")
    for end in ("", ".uid"):
        move(repo, f"godot/eternal_return.gdextension{end}", f"godot/eternal_tide.gdextension{end}")
    # (the shorter names let some lines close up, as rustfmt has them)
    subprocess.run(["cargo", "fmt", "--all"], cwd=repo, check=True)


def addon(repo, version):
    swap(repo, lambda path: ADDON)
    move(repo, "blender/eternal_return", "blender/eternal_tide")
    with open(os.path.join(repo, MANIFEST), encoding="utf-8") as file:
        manifest = file.read()
    rewrite(repo, MANIFEST, re.sub(r"(?<=/eternal_tide_core-)[\d.]+(?=-)", version, manifest))
    with open(os.path.join(repo, "blender/README.md"), encoding="utf-8", newline="") as file:
        readme = file.read()
    rewrite(repo, "blender/README.md", readme.replace(OLD_RELEASES, RELEASES))


STEPS = {"engine": engine, "addon": addon}


def step(repo, name, *arguments):
    STEPS[name](repo, *arguments)
    print(f"{name}: {git('diff', '--shortstat', 'HEAD', cwd=repo).strip()}")
    left = [f"{path}: {line.strip()[:150]}" for path, text in texts(repo) for line in text.splitlines()
            if re.search(r"eternal_return|EternalReturn", line)]
    if name == "engine":
        left = [line for line in left if not line.startswith("blender/")]
    print(f"still the old name ({len(left)}):", *left, sep="\n  ")


def stepped(repo, commit, name, arguments):
    """A commit's files after a step, as a commit of their own (no parents, on no branch)"""
    with tempfile.TemporaryDirectory() as folder:
        tree = os.path.join(folder, "tree")
        git("worktree", "add", "--quiet", "--detach", tree, commit, cwd=repo)
        try:
            STEPS[name](tree, *arguments)
            git("add", "--all", cwd=tree)
            return git("commit-tree", git("write-tree", cwd=tree), "-m", f"{commit} after the step {name}", cwd=tree)
        finally:
            git("worktree", "remove", "--force", tree, cwd=repo)


def carry(repo, branch, name, onto="origin/main"):
    name, *arguments = name.split()
    start = git("merge-base", branch, onto, cwd=repo)
    before, after = (stepped(repo, git("rev-parse", commit, cwd=repo), name, arguments) for commit in (start, branch))
    merged = subprocess.run(["git", "merge-tree", "--write-tree", "--name-only", f"--merge-base={before}", onto, after],
                            cwd=repo, text=True, capture_output=True)
    if merged.returncode > 1:
        sys.exit(merged.stderr)
    tree, *notes = merged.stdout.splitlines()
    if merged.returncode:
        print("conflicts:", *notes, sep="\n  ")
    message = git("log", "--reverse", "--format=%B", f"{start}..{branch}", cwd=repo)
    parent = git("rev-parse", onto, cwd=repo)
    print(f"{branch} on {onto}:", git("commit-tree", tree, "-p", parent, "-m", message, cwd=repo))


def main():
    arguments = sys.argv[1:]
    repo = git("rev-parse", "--show-toplevel")
    if arguments[:1] == ["carry"] and len(arguments) in (3, 4):
        carry(repo, *arguments[1:])
    elif re.fullmatch(r"engine|addon \d+\.\d+\.\d+", " ".join(arguments)):
        if git("status", "--porcelain", "--untracked-files=no", cwd=repo):
            sys.exit("the checkout has changes: commit them, or use a fresh one")
        step(repo, *arguments)
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
