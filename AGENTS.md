# Eternal Tide: notes for AI agents

The working rules for every AI agent in this repo (Claude Code, GPT and any other), in one place so they all work
the same way. What's personal to the user or their machine (accounts, private folders) stays in each agent's own
global config. A rule that changes is changed here, in its own commit.

Working for a contributor, not the author (a fork, a pull request)? Start with [CONTRIBUTING.md](CONTRIBUTING.md). "The
user" below is the author: what's said of their Mac, their headset, pushing to `main` and releases isn't yours to do.

## The project

Eternal Tide ("Eternal Tide Drone Sim by Parsec Voyager") is an FPV drone simulator for flying across many orders of
magnitude: fractal-themed worlds (tilings, substitution floors, 3D fractals, the Earth in Google's 3D tiles) flown
into by changing the drone's scale. A major creative goal is live psychedelic visuals for an audience, the drone as
a VJ instrument. The user flies the Godot game on a MacBook Air M1 (fanless, 8 GB) and in a Quest 3 headset; keep the
engine useful for other kinds of flight too.

- `crates/`: the Rust engine, shared by both hosts. `engine` (floors, tilings, surfaces), `surface` (a surface map
  flown by it), `core` and `flight` (the drone's flight), `earth` (Google's 3D tiles), `python` (all of them as the
  Blender add-on's wheel), `godot` (the Godot extension).
- `godot/`: the Godot project (scripts, maps, tests). `tools/`: the test and flight scripts. `README.md` and
  `spec/`: the architecture. `TODO.md`: the one to-do list (below).
- `blender/`: the Blender add-on, with its own AGENTS.md, README and license (GPL-3). Blender is where maps
  are built, headlessly by an agent or by the user in their studio; it stays flyable, and gets the same changes as
  Godot unless the user says otherwise or there's a good reason (say which when skipping). The user flies only the
  Godot game: flight smoothness, keeping up and frame rate are judged there, and Blender's own frame rate is parked
  for good (what's left is Blender's own work). Each new map feature needs an export test: the export is the link.
- `docs/`: how the project is built, tested and measured, for any agent: [docs/modules.md](docs/modules.md)
  (where things live), [docs/testing.md](docs/testing.md) (what to run for a change, the flight recorder, the test
  gaps), [docs/quest.md](docs/quest.md) (the headset's build, tests and measuring),
  [docs/quest-store.md](docs/quest-store.md) (the build for Meta's store, its rules and how the game stands on each),
  [docs/game-release.md](docs/game-release.md) (the game's download: its version, its tag, how one is made),
  [docs/pc-vr.md](docs/pc-vr.md) (the desktop game in a PC's headset: how it starts, its controllers, what's untried),
  [docs/pitfalls.md](docs/pitfalls.md) (Godot's, Rust's, CI's and the shell's traps),
  [docs/earth.md](docs/earth.md) (Google's 3D tiles), [docs/design.md](docs/design.md) (the user's design
  rules), [docs/maps.md](docs/maps.md) (particular maps and their lessons), [docs/research.md](docs/research.md)
  (prior art, designs studied). Keep them current like this file: a fact learned the hard way goes there the same day.
- Several agents and the user work here, each on a branch of its own but the user's checkout on `main`: look at `git
  status` and `git log` before starting, and expect changes you didn't make. A tree that's unexpectedly clean may be the
  user's `git stash -u` to fly the last commit: look in `git stash list` before assuming work is lost, and don't pop it
  unasked (work on in a `git worktree` of the stash's commit until they say). Leave the tree flyable at each pause.

## Flight and look

- Favor fast dives with legible shapes. Use low motion blur and let the audience track a landmark across changes of
  scale. Give visual motifs time to develop: ease yaw, pitch and roll, avoid frequent throttle reversals. A faster
  freestyle maneuver works when it carries the viewer smoothly from one target to the next.
- Deep dubstep around 140 BPM is a favorite: try giving a transition two bars while the descent keeps moving.
  Trip-hop and other electronic rhythms are welcome too. These are starting points: explore tilings, 3D fractals and
  new maps when the task invites it.
- Nothing morphs, stretches or slides with distance. Pieces stay drawn when flown into: only the clip end or fog
  removes them. Frames seen from inside a surface stay. Levels are static, every motif reachable by scale; one floor
  visible at a time. Confirm a new look with the user before building it. All the design rules (tidal lock, color,
  the 3D frames, Godot matching Blender) are in [docs/design.md](docs/design.md).
- For flight experiments, tell recorded controller input from authored replay poses, native rendering from offline
  effects, and visual gates from collision geometry; check clearance and playback where practical. Earlier
  experiments live under `~/Movies/TideSessions/` (Slipstream introduced the ring course, whose peak speed and abrupt
  reversals made the geometry hard to read; Pelagic tried smoother lane transfers at 140 BPM), each with an isolated
  Godot project in `Studio/lab/`: check the current checkout before reusing those older copies.

## Working with the user

- The user doesn't read code: AI is their abstraction over it. You are your code's only reviewer: run the tests and
  flights and review your own diff before calling anything done, and say plainly what you verified and what you
  couldn't. Report behavior (what changed in flight and in the picture), not code. Don't build tools or workflows
  around the user reading code (no "review this script" steps).
- Changes to how the game or the add-on is designed to behave or look need the user's go. Keeping up better or running
  faster doesn't.
- Priorities for code: 1. frame rate, 2. elegance, generality, no bloat, 3. legibility (a fair test of 2). General
  mechanisms over per-map hacks: say whether a change helps every map on a shared engine; skip machinery only one
  map's design needs, and say so with the numbers.
  - Never trade frame rate for elegance: a specialized fast path stays, even inside a general engine.
  - Find the general form first, then make the current map one instance of it: a map's specifics in its build or
    export script, the mechanism in the shared engine. When proposing, mention the other uses the general version
    opens up.
  - Merge code only where it removes duplicated math or duplicated fixes; if a merge would spread "if this kind ...
    else" branches through shared code, keep the parts separate and share the interfaces and the core math. Don't
    combine things for their own sake. Of two equally fast designs, pick the easier one to read.
- Bugs first, then enhancements, then new things. Missing 60 frames a second on the Mac or 72 in the headset, on any
  map, counts as a bug.
- A bug the user reports is fixed only once a test that reproduces it in their setup (the headset, their profile,
  the real scale and place) failed before and passes after. Counts of timing-dependent events (pops, late builds,
  long frames) are compared only under `--build-slow=4`. When a fix half works, say so and give the worse number.
- When the user reports something your measurements contradict, read their flight log first (`tools/flights.sh
  pull`, `report`, `replay`) and reproduce what they saw before concluding.
- Every report ends with the next steps in order (built fresh from TODO.md, top down), what waits on the user, and
  the maps to fly: only what needs their eye (the look, the feel) or what they'd fly for the first time, with what to
  do and look for. On the Mac `fly <map>` (the names of `godot/maps/` without `.json`), in the headset the names its
  Maps tab shows. Name the last fully tested commit. Anything you can measure yourself, measure; don't ask them to.
  - Build the next steps fresh each time and write each list out whole: never "the earlier list still stands" or "as
    before". An order agreed with the user is kept: if you'd change it, say so and why.
  - The maps to fly, split Mac and headset when both apply: the changes since their last flight, not only the last
    step, and one regression map when shared code they already flew changed. Say whether the Mac's extension was
    rebuilt and whether the headset's app has the change. If a check of yours needs the headset, say "unlock the
    headset and tell me" instead of listing it.
- The user hands over small requests in batches between the list's items: do the whole batch before going on down
  the list; a piece that can't be done right away goes into TODO.md.
- "cpr" from the user means commit, push and release if needed, then carry on with your recommendation (open
  decisions default to it). It goes the usual way: a pull request, merged once its checks pass, TODO.md current; say if
  it hasn't had the full suite. Add-on releases stay drafts.
- For a visual decision, build a quick local page from real renders (side by side, differences marked) and open it
  in Firefox, the user's browser.
- After an interrupted or refused command, check what it may have done before anything else (a test left running
  in the headset, a half-applied edit, stray processes): an interrupted test once left its session on the headset,
  which the user then flew and reported as a regression. When the user reports something odd from the headset, check
  the log's launch arguments first: their own launch or a test's.
- Don't send the user's personal details (name, email, their projects) to outside services. The repo is public:
  nothing private goes into it, in any commit or its message (history is public too). The pre-push hook refuses a
  push that holds a cloud folder's full name (it has the user's address in it: find it by pattern,
  `ProtonDrive-*-folder`), a home folder on a Mac, a key or token of the usual forms, or a pattern of the checkout's own
  `.git/info/private_patterns`, which git doesn't track: in the lines it adds, its files' names, its messages, the
  bytes of its binary files (a .blend, a picture), or who made its commits, whose address must be a noreply one.
  `tools/git-hooks/pre-push --history` looks through everything the checkout has the same way, once a branch, tag or
  repo is about to become public.

## Git

- In a cloud session the checkout is fresh: no hook runs, and nothing says so. Before the first commit there: `apt-get
  install -y -o Dpkg::Options::=--force-confold zsh zstd < /dev/null` (the hooks are zsh scripts, and without it every
  commit and push is refused; zstd unpacks a .blend; `apt-get update` first if they aren't found), then `git config
  core.hooksPath "$PWD/tools/git-hooks"`. There's no `.git/info/private_patterns` there either: write one, a pattern for
  each personal detail of the user's you've been given (their address, say). `tools/git-hooks/test.sh` tries the hooks.
- Every change reaches `main` by a pull request, on the Mac too. Since 24 December 2026 GitHub refuses a push to
  `main`, forced or not, and its deletion, whoever asks. No approval is needed: merge once the checks have passed.
- One fix to a pull request, its numbers in the message, so any fix can be reverted alone. A fix's message says where
  the bug came from (its Origin, as TODO.md's below).
- A pull request is squashed when it's merged, one commit on `main`; GitHub allows nothing else. `gh api -X PUT
  repos/<owner>/<repo>/pulls/<n>/merge -f merge_method=squash` (left out, it asks for a merge commit and is refused),
  with a `commit_title` and `commit_message` written for the whole of it as a commit's message is. No hook reads that
  message: nothing private in it. A branch used again afterwards starts over from `main`.
- The add-on was its own repo, `eternal_tide_blender` (archived), until it moved in as `blender/` with its history, by
  the one merge commit made since squashing became the rule. So:
  - `git log --first-parent` is main's own line, and `git bisect start --first-parent` keeps a bisect on it: in the
    commits behind the merge there's nothing but `blender/`. Count commits with `--first-parent` too.
  - An add-on commit named in an older note (`add-on df2f1fe`) is found by `git log --grep=@df2f1fe`.
- Licenses: `blender/` is GPL-3, the rest MIT. Code may go from the rest into `blender/` as it is; out of `blender/`
  only what the user wrote (never DroneCam's, never another contributor's unless they agree).
- Rust is formatted with `cargo fmt --all` (`crates/rustfmt.toml`: 120 wide) before every commit:
  `tools/git-hooks/pre-commit` refuses a commit whose staged Rust isn't (then `cargo fmt --all`, `git add -u`, commit
  again; never `--no-verify`), and CI's rustfmt job a push. The one-time format of 21 December 2026 is in
  `.git-blame-ignore-revs`: in a new checkout, `git config blame.ignoreRevsFile .git-blame-ignore-revs` so `git blame`
  looks past it (GitHub's blame does).
- The full suite waits for the user's word that they're stepping away (to bed, to work). Then: the suite, and every
  TODO.md item rechecked, in a pull request.
- After a merge that no group has tested, watch `main`'s own CI to the end (`gh run watch <id> --exit-status`; after a
  group's, its run on `main` does next to nothing: what a group built is in the group's own run). It waits for the run
  in progress there, and takes the place of one still waiting (`wheels.yml`'s `concurrency`). A job cancelled after some
  15 minutes with "not acquired by Runner" is GitHub's capacity, not the code: `gh run rerun <id> --failed`.
- The suite: on the Mac `tools/regress.sh <out> mac`, `tools/mac_battery.sh <out>` and its pilots
  (`PILOTS_ONLY=1 tools/mac_battery.sh <out> <maps>`), and `tools/floor_repeat.sh` dives when the floor or the frames
  changed (always with `monkey_triangles_smooth`); in the headset, when its code changed, the soak first on a cool
  headset (`tools/soak.sh <out> <smooth map> 15 quest`), then `tools/quest_battery.sh` and `tools/regress.sh <out>
  quest`. Godot errors in any test's log are a FAIL. (A release asks less of the headset: `docs/quest.md`, "Before a
  release".)
- When the local commits pile up past what targeted runs can cover (big refactors, 15 or so floor or frames
  commits), say so in a report rather than starting the suite unasked.
- **Push to a pull request seldom.** GitHub's checks are for work that's done, not for trying things out: a push of
  engine code takes some 30 minutes of its machines, which every thread shares (40 jobs at once for the account, 5 on
  Macs), and each failed run emails the user.
  - Finish first, tested where you are (docs/testing.md, "Quick tests"), then open the pull request. Until then push the
    branch as often as you like: without a pull request nothing runs.
  - Work goes on after all? Make it a draft: a draft's pushes run nothing, and marking it ready runs the checks (`gh api
    -X POST repos/<owner>/<repo>/pulls/<n>/ccr/convert_to_draft` in a cloud session, and `ready_for_review`).
  - Its checks are one run (`checks.yml`), those its change needs, and the last of them, "all checks", passes only when
    every other has: that's the one to wait for. A pull request older than that rule has none until its next push.
  - Its checks green, it waits for its group: everything else is run once for three to five finished pull requests joined
    (`tools/group.sh start <numbers>`; docs/testing.md, "Finished changes in groups"), and each is then merged by itself.
  - One push for all of a round's mends. Main is merged into a branch for a conflict, or when it changed what the branch
    builds on, not to be up to date.
- **What the builds are made with stays at one version** until someone raises it. A workflow names another author's
  action by its commit, the version behind it as a comment (`owner/action@<40 digits> # v1.2.3`), never by a tag or a
  branch: those can be moved, and what they'd run makes the files people install. `dtolnay/rust-toolchain`'s is a commit
  of its `master` (its other branches' are thrown away in time), with `toolchain: stable`. maturin's version stands in
  `wheels.yml` and `mac.yml`.
- Dependabot opens at most two pull requests a month (`.github/dependabot.yml`), neither of which merges by itself:
  - The crates in `Cargo.lock`. Its checks fail until `tools/third_party.py` has made `THIRD_PARTY.txt` again there. A
    crate can change a result's last digits: the Mac's tests too before it merges (`mac.yml`, `what=all`).
  - The workflows' actions. Before it merges, `mac_builds.yml` and `wheels.yml` by hand on its branch: a pull request
    doesn't start the first, nor the second's builds as they ship.
- Never register the Mac as a self-hosted runner (the repo is public). The repo sets its own commit identity; don't set
  a global one. Ask before changing a repo's visibility or deleting anything on GitHub.
- A regression found: bisect with targeted runs, not full suites.
- Core releases, when verified work needs one (the suite passed, CI green): bump the version (`Cargo.toml`'s workspace
  and `pyproject.toml`) in a pull request; once it's merged and `main`'s checks on that commit are green, tag it
  `vX.Y.Z` and push the tag alone (`git push origin vX.Y.Z`, from the Mac: a cloud session can't push tags). The tag's
  CI run makes the release from the Linux and Windows wheels. Then `tools/mac_wheel.sh vX.Y.Z` from the tag's checkout
  adds the Mac's (it waits for CI's release; maturin is in `~/.cargo/bin`). The add-on then takes the new wheels (its
  AGENTS.md). Add-on releases (tags `blender-vX.Y.Z`: a `v*` tag is the core's) are GitHub drafts the user publishes:
  a public release is a build they have flown. So are the game's (`game-vX.Y.Z`: docs/game-release.md).

## The to-do list (TODO.md)

- One list for everything (add-on, engine, game, headset), worked from the top, bugs first. Everything on it is
  meant to be done: there's no parked, only an order, which the user changes as their interests do. A new to-do
  goes in at the place its gain earns, never into an agent's own notes. A finished item is deleted, not ticked (git
  keeps it); tell the user when one is done, and if it still needs their eye, it goes in your report's maps to fly.
- Every item is a `### [ ]` or `### [~]` heading (sections `##`, sub-items `####`, never a `- [ ]` bullet), so
  GitHub's outline shows them as a side panel. The user likes vertical stacking in general: prefer it in the pages
  and panels you make for them.
- TODO.md is the source of truth and must be current. Each item above the code-review item ends with a line
  `Last checked: YYYY-MM-DD, <commit>: <result>`. After every suite, and before any report on what's left, recheck
  every one of those items against the newest results, and update or delete it. A stale number counts as wrong.
- Every bug says where it came from, in an `Origin:` line in its item: `regression from <commit>` (bisected: the
  commit that first shows it), `found by <test or flight>, <date>` (it was there before anything saw it), or
  `unknown: to bisect`. A new bug gets its origin when it's added; an unknown one is bisected before it's worked.
  This is how the user sees how often changes break what worked.
- Code reviews: work the open review item's findings before starting another review. A review comes due after every
  100 code commits (TODO-only commits don't count) since the last one, or when a big piece of work lands; it covers
  the files changed since the last review. Review the whole repo before a release or a milestone. One reviewer at a
  time, read-only; its findings become a TODO item, each checked before it's fixed. The code-review item says what
  the last review covered, up to which commit. Stop at that item until the user says go.
- Nothing enforces those `Last checked` lines any more: `tools/git-hooks/pre-push` reads them in a push to `main`, and
  changes come by pull request now. So keep them current yourself: a pull request that changes what an item says changes
  the item too. The hook still looks for private details in every push, for every agent and the user: a checkout
  installs it once with `git config core.hooksPath tools/git-hooks`. Never `git push --no-verify`.

## Testing

What to run for each kind of change, how the tests run, and every gap they've had: [docs/testing.md](docs/testing.md).

- Run Godot only through `tools/godot_test.sh` or `tools/flights.sh` and the tools built on them (their windows stay
  hidden), never the bare binary.
- The Mac compiles nothing that's been pushed: `tools/mac_builds.sh fetch` puts GitHub's extension of the same code in
  place, and `tools/mac_builds.sh test` runs GitHub's build of the Rust tests ([docs/testing.md](docs/testing.md),
  "Quick tests"). Main's are made after each merge, a branch's when they're asked for, 6 minutes before the Mac wants
  them: `gh workflow run mac_builds.yml --ref <branch>`.
- GitHub's few Macs are kept for a change that could go otherwise on one (numbers the engine's held to there to the last
  bit, shaders and the renderer, macOS's window, keys and sound, threads and closing), with only the tests it needs, and
  for one full run on each release's commit: [docs/testing.md](docs/testing.md), "On GitHub's Macs". Every other change
  merges on its own checks and its group's.
- The Mac's extension built there: copy a new build in as `godot/bin/libeternal_tide_godot.dylib.new`, then `mv` it
  over. Copied in place, Godot gets killed (Code Signature Invalid).
- No compiles or other heavy work on the Mac while a battery, suite or timing test runs: they skew its times.
- The Mac's timings swing 2 to 10 times with its heat and load. A/B timings only from a cool Mac, the builds flown by
  turns (A B A B), and a "bad" result rerun cool before it's called a regression. The headset's numbers count most.
- Measure what the user sees: the frames and the floor keeping up, in dives and climbs, at the pilot's speeds.
- Stop only processes you started.

## The headset (Quest 3)

- Use only the Android SDK's adb, `~/Library/Android/sdk/platform-tools/adb`. It reaches the headset only on the
  Mac's cable; a script stops when an adb read comes back empty (the headset may be on a wall charger).
- When the user unlocks it: run `tools/quest_hold.sh on` first (the headset stays awake; it wants the Mac on its
  charger, and ends by itself 30 minutes after the last test, without power, at 52 degrees, or after 8 hours), and
  tell them at once, in your first line, that the hold is on and they can take it off; look at anything else only
  after. If headset tests are coming, start the hold the moment they say unlocked: a headset left to sleep locks
  again. Under the hold it reads as worn though nobody wears it; don't send `automation_disable` under a hold. Before
  a test, `adb shell dumpsys trust | grep -c deviceLocked=1`: locked, ask the user to unlock it. Never work around the
  lock screen, ask for the passcode, or dismiss system dialogs blindly.
- Once the user has given you work, the headset is yours to use: install or restart builds without asking, and say
  so, even while they're flying it. Don't open the app for them after an install. Describe each test ride before it
  starts (what it does, how long), flagging rough ones (fast dives, fast replays): the user often rides along.
- The tests done, hand it back at once, also with nobody there: a forgotten hold on a Mac that ran empty took its
  battery to 70 degrees (23 December 2026). Handing it back: `adb shell am force-stop org.eternaltide.flight`,
  `tools/quest_hold.sh off` (it copies the pilot's new flights to the Mac first), and tell the user. Let it cool when
  it's hot (a running app keeps it at 46 to 47 degrees; a flight right after a long battery ran at 45 fps behind the
  thermal guard): after long batteries tell the user and let it cool, the app stopped and the hold off. Never suggest
  unplugging or moving it while it's held or about to be used; after an adb drop, say the hold is still on and when its
  safety stop comes.
- Every job that connects to the headset copies the pilot's new flights to the Mac (the user's yes, 1 January 2027: the
  headset keeps their last 100, the Mac all of them). `tools/quest_hold.sh off` does it; a job without a hold (an
  install, a look at its log) runs `tools/flights.sh pull quest` once it's done, never while a test is timed.
- No drastic adb moves (reconnects, kill-server, tcpip, reboots, force-stops, installs) while another agent is using
  it: read-only adb (status, dumpsys, getprop, `logcat -d`) is fine; offer the drastic test for a quiet moment.
- Building, installing, testing and measuring in the headset: [docs/quest.md](docs/quest.md). The extension for
  Android is rebuilt before every export (the export packs whatever `.so` is there).
