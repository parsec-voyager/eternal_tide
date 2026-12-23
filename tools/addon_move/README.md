# The add-on's move into this repo

How `eternal_tide_blender` becomes `blender/` here, and the internal names change from Eternal Return to Eternal Tide
(TODO.md, section 7). Prepared and tried on copies on 23 December 2026; nothing of it is done yet. This folder isn't
merged: run it from a checkout of its branch, and close its pull request once the move is over.

- `move.py`: step 1, the move, made again from whatever both mains are that day.
- `names.py`: steps 2 and 3, the names, and open branches carried over them.
- `mac.sh`: the Mac's part. Each prints what it does, and nothing is deleted. `settings.py` is its helper in Blender.

## When

All of these first:

- The add-on's open pull requests merged or closed (3, 5, 6, 7 and 8 on 23 December), then the Earth's half and the
  surface maps. `move.py` stops while one is open. After the move a patch made for the old repo still goes in, with
  `git apply --directory=blender`, but its commits don't.
- The user's test flight of "Fly by the Core" in Blender, and the old flight code out.
- No thread at work in the add-on or on the Mac's checkouts, and no timed flights running.

The three steps are three pull requests. Step 1 can stand alone for as long as wanted. Steps 2 and 3 belong on one day:
between them the add-on's notes on trying an engine change in Blender don't work, as the engine builds a wheel by a name
the add-on doesn't ask for yet.

## The history

The user chose on 23 December: kept, with one real merge, an exception to "always squashed" for this pull request alone.
What was measured on copies of that day's mains:

| | One real merge (chosen) | Squashed | Git's plain subtree merge |
|---|---|---|---|
| `git log -- blender/<file>` | every change of it (45 for one file tried) | 1 commit | 1 commit |
| `git blame` on the add-on | the commit that wrote each line | the move, for every line | every line's commit |
| This repo's size | 16 to 20 MB | 16 to 18 MB | 16 to 91 MB |
| Main's own line, `git log --first-parent` | 1 commit more | 1 commit more | 1 commit more |

- The size: 58 of the add-on's 75 MB are old wheels, which PyPI or this repo's releases have. `move.py` leaves them out
  of the moved history, and nothing else.
- The hashes change, as they must for the files to have always been in `blender/`. Each message ends with the commit it
  was, so `git log --grep=@876c361` finds the add-on's old 876c361. `#4` in an old message says whose 4 it was.
- The moved history goes through the push hook's rule for folder names, so the hook passes all of it.
- With a merge in main, a bisect needs `git bisect start --first-parent`, or it wanders into 229 commits with no engine
  in them. Step 1 writes this into AGENTS.md.
- Merging this one by habit, squashed, loses the history and can't be mended without rewriting main. The command is
  below; on GitHub's page it's "Create a merge commit".

## Step 1: the move

Anywhere with git-filter-repo (`pip install git-filter-repo`, `brew install git-filter-repo`) and zsh. About a minute.

1. `python3 tools/addon_move/move.py <new folder>`, with `--end <file>` for an agent's own last lines of a message. It
   must end with `MOVE ok`. If an edit no longer finds its text, it says which: bring EDITS up to date and run it again
   in another new folder. (`--rehearsal` goes on regardless, to see everything at once.)
2. Read `git show` of the newest commit in `<new folder>/eternal_tide`: the edits, some 150 lines. All else is the
   history.
3. Push its branch `addon-move` (the hook has passed it already) and open a pull request.
4. The checks below. If main moves meanwhile, run it again rather than merge main in; it's a minute.
5. Merge with a real merge, not squashed:
   `gh api -X PUT repos/parsec-voyager/eternal_tide/pulls/<number>/merge -f merge_method=merge`
6. On the Mac: `mac.sh look` lists what's only in the old checkout, to be committed, pushed or put away. Then
   `git pull` in `~/workspaces/eternal_tide`, and `mac.sh swap`. The old checkout becomes
   `eternal_tide_blender_before_the_move`. A folder of links takes its place, so the user's map scripts and aliases that
   name the old folder work on. `mac.sh undo` takes it back.

**Checks before the merge:**

- [ ] `MOVE ok`. It has then checked every old commit's files against the new one's, that the extension differs from
      the add-on's main by its website line alone, that nothing the game or the engine is built from changed, that no
      note still names the old repo, and the push hook on all of it.
- [ ] GitHub's checks, the add-on's among them: it runs from this repo for the first time.
- [ ] On the Mac, in a worktree of the branch: `blender/tools/install_test.sh <profile>`, and the smoke flight of
      `blender/AGENTS.md`. The add-on is the same to the letter, so no full suite.

**After it:**

- [ ] Main's checks on GitHub. Then a change to a file in `blender/` alone runs only the add-on's check, and one to the
      engine alone doesn't run it.
- [ ] `git log --first-parent -3` on main shows the move as one commit.
- [ ] One of the user's map scripts through the links, on a copy of a map.

**Going back:** `git revert -m 1 <the merge>`, then `mac.sh undo`. The old repo is whole until it's archived, and
archiving can be undone.

## Step 2: the engine's names

The crates, the Python module and wheel (`eternal_tide_core`), the Godot extension, and the Google key's folder. Kept
on purpose: what the user's maps and Blender remember, the `er.` operators and keys saved in maps among them. `names.py`
begins with the list and why.

1. On a branch from main: `python3 <this folder>/names.py engine`. Read what it lists as still having the old name; on
   23 December those were the add-on's folder (step 3) and the user's template, whose name stays.
2. The checks, the merge (squashed, as always), `git pull` on the Mac, then `mac.sh key`. Build the extension again, for
   the Mac and the headset: its file has a new name, and the old one lying there isn't loaded.
3. An engine release, with the Mac's wheel (`tools/mac_wheel.sh`). Step 3 needs every platform's.

**Checks before the merge:** a rename can't change a flight, but it can break a build or a path.

- [ ] GitHub's checks, the wheels' and the game's.
- [ ] On the Mac: `cargo test --release`, `tools/python_tests.sh`, and `tools/regress.sh <out> mac`.
- [ ] On the Mac: the game opened from Godot's editor and the way the user opens it. The Google key is where the new
      name looks: `test -s ~/.config/eternal_tide/google_maps_key`. Opening the Earth map starts a session Google
      counts, so that's left to the user's next flight there.
- [ ] The headset: the app built, installed over the old one with its settings still there, and one dive.

## Step 3: the add-on's names

The extension's folder and id (`eternal_tide`), and the release of step 2 as its wheels.

1. On a branch from main: `python3 <this folder>/names.py addon X.Y.Z`.
2. The checks, the merge (squashed), `git pull` on the Mac.
3. With no Blender open, `mac.sh settings`. To Blender a new id is another extension with fresh preferences, and taking
   out the old one drops its own. So this saves the old one's to a file, installs the new one, gives them back, and has
   another Blender read them again. Shortcuts and what's in a map don't depend on the id. If it stops halfway it prints
   how to go back; the preferences as they were stay beside Blender's, in `before-eternal-tide`.

**Checks before the merge:**

- [ ] GitHub's checks.
- [ ] On the Mac: `blender/tools/install_test.sh <profile>`, the smoke flight, and `tools/keeping_up.sh` for the new
      wheel, as with any engine release.
- [ ] `mac.sh settings` on a copy of the user's Blender profile (`BLENDER_USER_RESOURCES=<copy>`), before the real one.

**After it:** the user opens one of their maps in Blender, flies it, and looks at the add-on's panel and their controls.

## Branches open at the time

Any open branch on this repo merges over step 1 as over any other change. Over a rename it would conflict wherever it
touches a renamed file. For those: `python3 <this folder>/names.py carry <branch> engine` (or `"addon X.Y.Z"`) prints a
commit with the branch's changes on top of the renamed main. Tried on six open branches that day (24, 25, 37, 49, 51,
52): none had a conflict in code; three had one in the notes, by hand in a minute.

## What the user does at GitHub

Agents don't do these.

1. After step 1: archive the old repo. github.com/parsec-voyager/eternal_tide_blender, Settings, at the bottom "Danger
   Zone", "Archive this repository". It stays readable, and it can be unarchived. Let an agent put a line on top of its
   README first ("This has moved to eternal_tide, folder blender/"), as an archived repo takes no more changes.
2. To choose: make the old repo private instead of archiving it, as its history is here now. The add-on's one release,
   v0.1.0, would go from public view with it.
3. This repo's description (the gear beside "About"), to say that the Blender add-on is here too.
4. To choose: Settings, General, "Pull Requests", untick "Allow merge commits" and "Allow rebase merging" after step 1,
   so that all else can only be squashed.
5. The add-on's next release: the draft an agent makes is published by the user, as before. Its tag is `blender-vX.Y.Z`,
   because both repos have a `v0.1.0`, and a `v` tag here starts an engine release.
6. In the Claude project's settings, take the old repo off the list of repositories.

## Other places that name the old repo

- The user's own config repo and the project's memory. The list is in the project's memory, "The add-on's move into the
  main repo".
- The user's map scripts in `~/blender_tests` and `~/blender_scripts` need nothing, thanks to the links. One probe
  there, `build_gap.py`, imports the extension by its id, and needs the new one after step 3.
- `CONTRIBUTING.md` (PR 61) is in `move.py`'s list: the clone step goes, paths and license change.

## What was tried, and what wasn't

On copies, on Linux, 23 December:

- `move.py` with that day's mains; with the add-on's PRs 3, 5, 6, 7 and 8 and this repo's 54, 55, 57, 59 and 61 merged;
  and with the Earth's half and the surface maps too. `MOVE ok` each time. No relative link in the notes broke.
- The add-on's GitHub check, run by hand in Blender 5.2.3: passes before the move, after it and after both renames.
- After step 2: every Rust and Python test passes but `level_bars`, which fails off a Mac on main too. The game loads
  and dives 36 loops.
- `mac.sh`, all five, on a copy with a made-up profile: 106 settings carried over and read back.

Not tried: the Mac itself, the headset, Windows, GitHub running the moved check, and the user's own Blender profile.

## Later

- The ten or so scripts in `tools/` that import Blender's `bpy` are MIT, while Blender asks for the GPL on scripts
  shared that use its API. Moved into `blender/tools/`, they'd be under it.
- The add-on's check could fly this commit's own engine wheel, not the last release's, now that both are in one repo.
