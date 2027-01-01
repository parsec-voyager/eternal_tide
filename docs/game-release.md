# The game's download

The game on GitHub's releases page, for Windows, Linux, the Mac and the Quest: how a version of it is made. The engine's
releases beside it (tags `vX.Y.Z`, the add-on's wheels) are another matter: AGENTS.md, "Git".

- **Its version** is `config/version` in `godot/project.godot`, its own and not the engine's. The menu shows it at the end
  of its list, with the commit a build was made from; so do the logs, each flight's file, the read-me and the files' names.
- **Its tag** is `game-vX.Y.Z`. A tag that begins with `v` starts an engine release (`.github/workflows/release.yml`);
  this one starts nothing.
- **It's a pre-release** as long as it's a test version. GitHub then keeps the engine's newest as "Latest".
- **Its maps are the user's to pick**, each time: most aren't in git, and a release makes the ones in it public for good.
  Whoever has the file can take them out of it. Never Blender's monkey (`monkey*`, `vr_drone_simple`), a map with a
  downloaded mesh, or an Earth map but `google_earth`: that one is locked till the player puts in a Google key of their
  own (`docs/google-key.md`), and the notes say then whose the Earth is and what it takes. The first lesson is flown on
  `knot_smooth`: without that map the menu has no lesson. Each map wants a name in `godot/worlds.json` and a picture in
  `godot/worlds/`, and the game opens on the first of them in that file's order.
- **Nothing goes out without the user's yes**: what's made below is a draft, which nobody else sees.

## Making one

1. The version raised in `godot/project.godot`, and the notes (`docs/game-release-notes.md`) brought up to date, by a pull
   request. The notes say plainly what hasn't been tried.
2. What only the owner's Mac and headset can say, as before any release; the headset's is
   [quest.md](quest.md#before-a-release), "Before a release".
3. A run of everything on `main`'s newest commit, by hand (`gh workflow run game.yml --ref main`, half an hour): what
   `main` runs by itself after a merge often builds nothing, a group having passed. Once it has passed, on the owner's Mac,
   in a checkout of that commit:

   ```
   MAPS=~/workspaces/eternal_tide/godot/maps tools/game_release.sh <run> <out folder> <map> ...
   ```

   A map the repo has itself (`vectors/maps/`) is given by its path there: the owner's folder may have it no longer, or
   under another name (The Pyramid's, 1 January 2027).

   It takes the engine's libraries from that run, makes the four files, looks into each for the maps named and no others,
   the licenses and no key, flies the Mac's on every map, by the autopilot and as a player does (from the start menu, by
   keys and a radio's sticks: `godot/tests/flown_by_hand.gd`; the Earth isn't flown there, but has to be locked, and the
   owner's own Google key is kept from it), and makes the draft; one of that version from before is deleted once the new one
   is there. GitHub refuses a release from `gh` at a commit whose workflows aren't `main`'s
   ("workflow scope may be required"), so nothing that changes `.github/workflows` is merged from here till it's published.
4. The files tried as a stranger would, from the draft's page: the Mac's downloaded with a browser, so macOS blocks it, and
   allowed as `docs/playing.txt` says; the Quest's put on (`adb install`), beside the daily app.
5. The draft's tag looked at: a draft whose text was edited by hand had come out as `untagged-...` (26 December 2026).
6. On the user's yes: `gh release edit game-vX.Y.Z --draft=false`. The tag is made then, on the commit the files are from.

## The Quest's

It's the store's build (`docs/quest-store.md`) as an app of its own, `org.eternaltide.flight.test`, "Eternal Tide (test
version)": it touches neither the daily app nor, one day, the store's. It's signed with a key made for it on the owner's Mac
the first time (`tools/quest_build.sh`'s head), kept in `~/.config/eternal_tide/` and nowhere else, since a headset takes a
new version over the old one only from the same key.
