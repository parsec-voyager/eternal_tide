"""What GitHub's checks of the game do for a change (.github/workflows/game.yml), printed as the first job's outputs.

  release=1   what's made as it ships: the extension for Windows and the Quest, the exported games, started, and the
              Quest's app. On main and by hand always, for a pull request only if it changes how they're made
  rust=1      the game's Rust code tested, and checked for the other systems (check_systems.sh): for a change to any of
              the Rust code or to a shader
  code=...    a name for the Rust code the extension is built from, the same as long as that is: an extension built
              earlier is found by it

A pull request's change is what its merge would bring to main: the commit GitHub checks out for it, against its first
parent. By hand, for the newest commit of a checkout: `python3 tools/what_to_run.py pull_request`.
"""
import fnmatch
import hashlib
import subprocess
import sys

WORKFLOW = [".github/workflows/game.yml", "tools/what_to_run.py"]
CODE = ["crates/*", "Cargo.toml", "Cargo.lock"]
# (one of the Rust tests reads every shader)
RUST = WORKFLOW + CODE + ["tools/check_systems.sh", "godot/*.gdshader", "godot/*.gdshaderinc"]
RELEASE = WORKFLOW + ["tools/*_build.sh", "tools/game_copy.sh", "tools/fetch_godot_addons.sh",
                      "tools/quest_store_check.py", "godot/export_presets.cfg", "godot/project.godot",
                      "godot/*.gdextension", "docs/playing.txt", "THIRD_PARTY.txt"]


def git(*command):
    return subprocess.run(["git", *command], capture_output=True, text=True, check=True).stdout.splitlines()


def one_of(file, patterns):
    return any(fnmatch.fnmatch(file, pattern) for pattern in patterns)


def main():
    pull_request = sys.argv[1] == "pull_request"
    changed = git("diff", "--name-only", "--no-renames", "HEAD^1", "HEAD")
    for output, patterns in (("release", RELEASE), ("rust", RUST)):
        print(f"{output}={1 if not pull_request or any(one_of(file, patterns) for file in changed) else ''}")
    # (the workflow too: it says how it's built. The crates' tests aren't in it)
    files = [line for line in git("ls-tree", "-r", "HEAD")
             if one_of(line.split("\t")[1], CODE + WORKFLOW[:1]) and not one_of(line, ["*\tcrates/*/tests/*"])]
    print("code=" + hashlib.sha256("\n".join(files).encode()).hexdigest()[:16])


main()
