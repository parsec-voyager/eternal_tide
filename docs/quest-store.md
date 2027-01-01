# The Quest store's version

The game as Meta's store would take it, and how it stands against each of Meta's rules. Nothing has been uploaded, and
there's no account yet. The rules were read at
[Meta's own list](https://developers.meta.com/horizon/resources/publish-quest-req) and its pages on 23 December 2026;
they change, so read them again before an upload.

## Building it

`tools/quest_build.sh <out folder> <map> ...` makes `<out>/eternal-tide-<version>-quest.apk` and checks it against every
rule the file itself can tell (`tools/quest_store_check.py`, which also reads a build made earlier). GitHub does both
for each group of finished pull requests, after a merge that no group has tested, and in a pull request that changes how
it's built (`.github/workflows/game.yml`, "Quest app, by the store's rules"), with flat Penrose alone, from the repo's
own maps. A build with the user's maps is made on their Mac. Blender's monkey isn't published (the user's word, 23
December 2026): the check fails a build with one of its maps, or with `vr_drone_simple`, which has a small one in it.

It's the daily app ([quest.md](quest.md)) but for this:
- a release build, with only the maps named and none of the tests;
- made for Android 14 (level 34), the one target the store takes: Godot's own default, 36, is refused;
- for the Quest 3 and 3S alone (nobody has flown it on a Quest Pro);
- a loading picture, the app's icon, from the moment it's opened, which Meta's own shell draws till the game does;
- kept out of Android's own list of recent apps, and a network security configuration that lets nothing go unencrypted;
- marked as a VR app outright: Godot and the plugin ask for head tracking as something the game could do without, which
  the store takes for a flat app's;
- no permission to follow the eyes, which the plugin asks for by itself (for foveation) and a Quest 3 or 3S can't do;
- the game's own license in it, beside the others' ([THIRD_PARTY.txt](../THIRD_PARTY.txt), the menu's Credits).

A release build can't be reached with `run-as`, so `tools/quest_test.sh` and the batteries don't work on it: they stay
the daily app's. It's looked at through `adb logcat` and `adb shell screenrecord`.

## The key

The store takes a new version of an app only if it's signed with the same key as the first. A lost key means a new app,
without the old one's players. So the user makes it, once, before the first upload, and nobody else holds it:

```
mkdir -p ~/.config/eternal_tide
/opt/homebrew/opt/openjdk@17/bin/keytool -genkeypair -keystore ~/.config/eternal_tide/quest-store.keystore \
  -alias eternal-tide -keyalg RSA -keysize 4096 -validity 10000 -dname "CN=Eternal Tide"
```

It asks for a password. The file and the password both go somewhere safe besides the Mac (a password manager holds
both). Never in the repo, in GitHub's settings or in a chat. A build for the store is then made on the Mac with
`GODOT_ANDROID_KEYSTORE_RELEASE_PATH`, `_USER` (`eternal-tide`) and `_PASSWORD` set for that one command.

Without them `quest_build.sh` signs with a key it makes and throws away, and calls the app
`org.eternaltide.flight.check`, "Eternal Tide (store check)": it sits beside the daily app and touches nothing of it.
The one on GitHub's releases page is a third, with a key of its own ([game-release.md](game-release.md)).

To settle before the first upload, since the app's name can't change after it: the daily app is `org.eternaltide.flight`
too, and Android won't put the store's over it (another key) without the daily one, its settings and its flights being
removed first. The way out is to rename the daily app, its files carried over as on 12 December.

## The rules

**Yes**: seen in a build or in the game. **By design**: how the game is made says so, not yet tried in the headset as
Meta tests it. Recommended rules can be missed; the others can't.

| Rule | What it asks | Today |
|---|---|---|
| Packaging.1 to .6 | The build's manifest, signature, parts, size (under 1 GB), 64-bit | Yes, in GitHub's build (99 MB with one map; the user's own add to that), and in one made on the Mac and run in the headset (24 December) |
| Security.2 | The fewest permissions | Yes: the internet, for Send to Spectators, and OpenXR's own two |
| Performance.1 | 60 fps or more for 45 minutes | **Not yet.** The longest run is some 20 minutes (71 fps on average, 21 December). A hot headset has held the game to 45. Each map that ships needs its 45 minutes |
| Performance.3 | Something to see within 4 seconds of opening it | Yes: the loading picture comes at once and stays 5 to 7 seconds, then the game's own (24 December). The headset blanks a recording for 6 seconds after it, by its log not what's worn ([quest.md](quest.md), Captures): to see worn |
| Functional.1 | 45 minutes without a crash or a freeze | To fly, with the run above |
| Functional.2 | The flight pauses when the Quest's menu opens | By design (24 December): it stands still, and goes on once the pilot shuts the panel that's open after. Seen in the made-up headset, its focus taken away and given back. To see worn |
| Input.4 | Under that menu it goes on drawing, shows no hands or controllers and takes no input | By design (24 December). Seen in the made-up headset too: drawn on, no beam, no panel, and no button does anything. To see worn |
| Functional.3 | Nobody gets stuck | By design: the start menu, the first lesson and the Easy controls (23 December). To see with someone who has never flown it |
| Functional.4 | Nothing of the user's is lost | By design: settings are saved as they're changed |
| Functional.5 | The view follows leaning and stepping, not only turning | By design |
| Functional.6 | No other maker's headsets or controllers in it | Yes: the game names none |
| Functional.9 | Holding the Meta button turns the view to face ahead again | To try in the headset |
| Functional.12 | It works for a second person's account on the same headset | To try, with a second account |
| Functional.14 | Passthrough while loading | Doesn't apply: the game has no passthrough |
| Input.7, Input.8 | Switching between hands and controllers | Doesn't apply: controllers only |
| Tracking.1 | Playable as said on its page: sitting, standing or room-scale | By design, sitting: the sticks turn the drone |
| Tracking.2 | Everything done with the kind of input named on its page | By design, with the Quest's controllers alone |
| Privacy.1 to .5 | A privacy policy on a web page, and Meta's data questions | **Not yet**: see below |
| Assets, Content, Publishing | Pictures, trailer, texts, a website, terms of service | **Not yet**: the store page's own work |

Recommended:

| Rule | What it asks | Today |
|---|---|---|
| Performance.4 | Drawn at 85% of full resolution or more, most of the time | At light load it's some 88%; a heavy dive goes under |
| Security.1 | A check that whoever plays got it from the store | Left out: it takes Meta's own closed library, and the game is open source |
| Functional.7 | Says so when the internet is missing | Nothing in it needs the internet while the Earth is left out |
| Functional.10 | No menu stuck to the head | Yes: the HUD turns with the drone, the panel and the menu stay where they're put, the lesson's words follow the head a little behind |
| Functional.13 | The headset's language, else English | English |
| Input.1, .2 | The menu button opens the menu, the grip picks things up | Yes: the settings panel, and dragging it |
| Audio.1 | Sound that comes from somewhere | No: the wind and the drone's sound, both off at first, are the pilot's own and the same in both ears |

## What the game keeps, for the privacy policy

In the app's own folder in the headset, gone when it's removed:
- `profile.json`, the settings (and `profile.json.last`, as they were a session before; `profile.lock`, empty), and a picture of each map
  flown;
- `flights/`, the last 100 flights, 1 GB at most: how the drone flew and the head was turned, how long each frame took,
  the headset's model;
- `controllers.txt` and `radio_panel.txt`: the names of the gamepads and radios connected, and how a radio's sticks read.

Godot's log isn't kept there (its default on Android).

Nothing is sent anywhere by itself. With Send to Spectators switched on, which it isn't at first, the flight as it's
flown, with the way the head is turned, goes to copies of the game on the same network. The Earth would change this:
its tiles come from Google, asked for with a key the player puts in and the game keeps in a file of its own
(`google_maps_key`, [earth.md](earth.md)), and beside it the times it was started in the last 24 hours (`google_starts`).
Without the Earth among its maps nothing in the game asks for one.
Whether a store's build may have it isn't settled, so the check refuses it there, and lets it into the download's
(`DOWNLOAD=1`).

[Meta's Cloud Backup](https://developers.meta.com/horizon/documentation/native/ps-cloud-backup/) copies what every app
saves to Meta's servers, unless the app says no. This one does: `android:allowBackup` is false in its manifest, and the
check fails a build where it isn't. Meta's page says its backup is Android's own, which that switches off, but doesn't
name the switch, so the one in the developer dashboard goes off too (below). It costs a player their settings on a new
headset; letting `profile.json` alone through would take a list in the manifest (Android's `dataExtractionRules`).

## What only the user can do

- The key, above, and a safe place for it.
- Meta's developer account, with a photo ID and maybe a selfie, and its questions about data and age.
- In its dashboard, before the first upload: Development, Cloud Storage, Enable Automatic Cloud Backup off.
- The daily app's name, above; free or paid; which maps ship.
- A flight wearing the headset for what no test can press: the Meta button (the menu, and held), a second account.
