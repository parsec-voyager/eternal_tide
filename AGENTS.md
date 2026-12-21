# Eternal Tide: notes for AI agents

The working rules for every AI agent in this repo (Claude Code, GPT and any other), in one place so they all work
the same way. What's personal to the user or their machine (accounts, private folders) stays in each agent's own
global config. A rule that changes is changed here, in its own commit.

## The project

Eternal Tide ("Eternal Tide Drone Sim by Parsec Voyager") is an FPV drone simulator for flying across many orders of
magnitude: fractal-themed worlds (tilings, substitution floors, 3D fractals, the Earth in Google's 3D tiles) flown
into by changing the drone's scale. A major creative goal is live psychedelic visuals for an audience, the drone as
a VJ instrument. The user flies the Godot game on a MacBook Air M1 (fanless, 8 GB) and in a Quest 3 headset; keep the
engine useful for other kinds of flight too.

- `crates/`: the Rust engine, shared by both hosts. `engine` (floors, tilings, surfaces), `core` and `flight` (the
  drone's flight; `python` builds them as the Blender add-on's wheel), `earth` (Google's 3D tiles), `godot` (the
  Godot extension).
- `godot/`: the Godot project (scripts, maps, tests). `tools/`: the test and flight scripts. `README.md` and
  `spec/`: the architecture. `TODO.md`: the one to-do list (below).
- The Blender add-on is its own repo for now (`eternal_tide_blender`, with its own AGENTS.md). Blender is where maps
  are built, headlessly by an agent or by the user in their studio; it stays flyable, and gets the same changes as
  Godot unless the user says otherwise or there's a good reason (say which when skipping). The add-on moves in here as
  `blender/` once Blender runs on the Rust engine.
- `docs/`: how the project is built, tested and measured, for any agent: [docs/modules.md](docs/modules.md)
  (where things live), [docs/testing.md](docs/testing.md) (what to run for a change, the flight recorder, the test
  gaps), [docs/quest.md](docs/quest.md) (the headset's build, tests and measuring),
  [docs/pitfalls.md](docs/pitfalls.md) (Godot's, Rust's, CI's and the shell's traps),
  [docs/earth.md](docs/earth.md) (Google's 3D tiles), [docs/design.md](docs/design.md) (the user's design
  rules), [docs/maps.md](docs/maps.md) (particular maps and their lessons), [docs/research.md](docs/research.md)
  (prior art, designs studied). Keep them current like this file: a fact learned the hard way goes there the same day.
- Several agents and the user work here, all on `main`: look at `git status` and `git log` before starting, and
  expect changes you didn't make. A tree that's unexpectedly clean may be the user's `git stash -u` to fly the last
  commit: look in `git stash list` before assuming work is lost, and don't pop it unasked.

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
  arches, Godot matching Blender) are in [docs/design.md](docs/design.md).
- For flight experiments, tell recorded controller input from authored replay poses, native rendering from offline
  effects, and visual gates from collision geometry; check clearance and playback where practical. Earlier
  experiments live under `~/Movies/TideSessions/` (Slipstream introduced the ring course, whose peak speed and abrupt
  reversals made the geometry hard to read; Pelagic tried smoother lane transfers at 140 BPM), each with an isolated
  Godot project in `Studio/lab/`: check the current checkout before reusing those older copies.

## Working with the user

- The user doesn't read code: AI is their abstraction over it. You are your code's only reviewer: run the tests and
  flights and review your own diff before calling anything done, and say plainly what you verified and what you
  couldn't. Report behavior (what changed in flight and in the picture), not code.
- Changes to how the game or the add-on is designed to behave or look need the user's go. Keeping up better or running
  faster doesn't.
- Priorities for code: 1. frame rate, 2. elegance, generality, no bloat, 3. legibility. General mechanisms over
  per-map hacks: say whether a change helps every map on a shared engine; skip machinery only one map's design needs.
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
- Don't bring up TODO's "Blender on the Rust engine" or the add-on's move into this repo until the user does.
- Don't send the user's personal details (name, email, their projects) to outside services.

## Git

- `main` only, no branches. One local commit per fix, its numbers in the message, so any fix can be reverted alone.
  A fix's message says where the bug came from (its Origin, as TODO.md's below).
- The full suite and the push wait for the user's word that they're stepping away (to bed, to work). Then: the
  suite, every TODO.md item rechecked, `gh run list --limit 1` (wait while a run is in progress: a push cancels it),
  push, and watch CI to the end (`gh run watch <id> --exit-status`). A job cancelled after some 15 minutes with "not
  acquired by Runner" is GitHub's capacity, not the code: `gh run rerun <id> --failed`.
- The suite: on the Mac `tools/regress.sh <out> mac`, `tools/mac_battery.sh <out>` and its pilots
  (`PILOTS_ONLY=1 tools/mac_battery.sh <out> <maps>`), and `tools/floor_repeat.sh` dives when the floor or the frames
  changed (always with `monkey_triangles_smooth`); in the headset, when its code changed, the soak first on a cool
  headset (`tools/soak.sh <out> <smooth map> 15 quest`), then `tools/quest_battery.sh` and `tools/regress.sh <out>
  quest`. Godot errors in any test's log are a FAIL.
- A regression found: bisect the local commits with targeted runs, not full suites.
- Core releases, when verified work needs one (the suite passed, CI green): bump the version (`Cargo.toml`'s
  workspace and `pyproject.toml`), commit, tag `vX.Y.Z`, one push of main and the tag (the tag's CI run makes the
  release from the Linux and Windows wheels), then `tools/mac_wheel.sh vX.Y.Z` from the tag's checkout adds the
  Mac's. The add-on then takes the new wheels (its AGENTS.md). Add-on releases are GitHub drafts the user publishes.

## The to-do list (TODO.md)

- One list for everything (add-on, engine, game, headset), worked from the top, bugs first. A finished item is
  deleted, not ticked (git keeps it). Every item is a `### [ ]` or `### [~]` heading, so GitHub's outline shows them
  as a side panel.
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
- At push time a push of this repo is refused while the commits being pushed don't touch TODO.md, or any item above
  the code-review item has no `Last checked` line from the last two days (Claude's hook enforces it; every agent
  keeps it).

## Testing

What to run for each kind of change, how the tests run, and every gap they've had: [docs/testing.md](docs/testing.md).

- Run Godot only through `tools/godot_test.sh` or `tools/flights.sh` and the tools built on them (their windows stay
  hidden), never the bare binary.
- The Mac's extension: copy a new build in as `godot/bin/libeternal_return_godot.dylib.new`, then `mv` it over.
  Copied in place, Godot gets killed (Code Signature Invalid).
- No compiles or other heavy work on the Mac while a battery, suite or timing test runs: they skew its times.
- The Mac's timings swing 2 to 10 times with its heat and load. A/B timings only from a cool Mac, the builds flown by
  turns (A B A B), and a "bad" result rerun cool before it's called a regression. The headset's numbers count most.
- Measure what the user sees: the frames and the floor keeping up, in dives and climbs, at the pilot's speeds.
- Stop only processes you started.

## The headset (Quest 3)

- Use only the Android SDK's adb, `~/Library/Android/sdk/platform-tools/adb`. It reaches the headset only on the
  Mac's cable; a script stops when an adb read comes back empty (the headset may be on a wall charger).
- When the user unlocks it: run `tools/quest_hold.sh on` first (the headset stays awake; it has an 8-hour safety
  stop, run `on` again before it), and tell them at once that they can take it off. Never work around the lock
  screen or ask for the passcode.
- Once the user has given you work, the headset is yours to use: install or restart builds without asking, and say
  so. Describe each test ride before it starts (what it does, how long), flagging rough ones (fast dives): the user
  often rides along.
- Handing it back: `adb shell am force-stop org.eternaltide.flight`, `tools/quest_hold.sh off`, and tell the user.
  Let it cool when it's hot (a running app keeps it at 46 to 47 degrees); never suggest unplugging it while it's held.
- No drastic adb moves (reconnects, reboots, installs) while another agent is using it.
- Building, installing, testing and measuring in the headset: [docs/quest.md](docs/quest.md). The extension for
  Android is rebuilt before every export (the export packs whatever `.so` is there).
