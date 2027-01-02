**Fly an FPV drone through space at infinite depth.** Dive at a surface and you shrink as you near it: the pattern below opens into a smaller one, and that into a smaller one again, for as long as you keep diving.

This is the third version of Eternal Tide to download, still an early test version: things will go wrong, and hearing about them is what it's for.

| For | Download |
| --- | --- |
| Windows 10 or 11 (64-bit) | `eternal-tide-0.1.2-windows.zip` |
| Mac with an Apple chip, macOS 13 or newer | `eternal-tide-0.1.2-mac.zip` |
| Linux (64-bit) | `eternal-tide-0.1.2-linux.zip` |
| Meta Quest 3 or 3S, on its own | `eternal-tide-0.1.2-quest.apk` |

Unzip it, open READ ME.txt, and start with the first lesson: about 3 minutes. Fly with a keyboard and mouse, a gamepad, an RC radio by USB, or the Quest's controllers. The file named "Source code" is the program's text, not the game.

**The first start takes an extra step**, because the game isn't signed with Microsoft or registered with Apple. Windows says it protected your PC: More info, then Run anyway. (If Smart App Control is on, Windows 11 may not offer that.) A Mac blocks it once: System Settings, Privacy & Security, Open Anyway, and it asks for your password. The Quest takes a free developer account with Meta and a computer. [The steps for each](https://github.com/parsec-voyager/eternal_tide/blob/game-v0.1.2/docs/playing.txt).

**You have 0.1.0 or 0.1.1?** Put this one in its place: your settings and your Google key stay. Windows and the Mac ask once more, as at the first start. On the Quest it goes over the old one.

## What's new since 0.1.1

The worlds are the same nine. What's changed is what went wrong:

- **Radio in the headset:** about every quarter of an hour the Quest announces a connected radio all over again, and the game took that for your switches and throttle being let go. What you had picked was let go of in the middle of a flight. Now it stays picked, and the throttle stays where you have it.
- **Picking near the horizon:** on The Globe, The Mandelbrot Set and Earth, a click just under the horizon counted as one at the sky. The world was let go of, and you stopped shrinking as you came closer. Now it picks the world.
- **A fast climb with a grown drone:** on The Knot and The Plain, with the drone made some 15 times bigger than usual by hand, the world could be gone for seconds on the way up from a deep dive. It stays in view now.
- **High over The Knot:** the further out you climbed, the harder the game had to work to find the ground below you, which could cost a Quest some of its frames. It takes a sixth of the time now.
- **The Menger Sponge in the Quest:** it dropped frames for its first second or two. Now it's black for a short moment, and smooth from the first picture on. Every surface world also faces the right way from its first picture.
- **Follow a Pilot:** the pilot's head turned, and the view switched, a moment before the drone was where it happened. They go together now. And when the connection was gone for a few seconds of a dive, the ground was missing or wrong for half a second after it came back.
- **What Earth may cost:** the limit on starts of Earth in 24 hours didn't hold with a full disk, or with two copies of the game open. Now a start that can't be written down isn't made, and the key's page says why.
- **Your Google key:** leaving its page right after opening it could hold the picture still for up to a second, in the headset too.
- **Two copies of the game on one computer:** when both saved their settings at the same moment, one could lose what you had just changed.
- **The files of your flights**, which help us when you report something: one begun within a second of the last took its place, and following a pilot wrote the pilot's flight into yours. Each has its own now. They also hold how you moved the sticks, and the game keeps the last 100, not 12, in 1 GB at most. They stay on your device, as before.

And there's one new option, off at first:

- **Ahead First**, in the settings under Scaling: your size goes by what you fly straight at, and only slowly by what you fly past. Without it you shrink and grow for everything that goes by, which makes a flight through The Pyramid uneven. Things go by closer with it. The slider below it, Side Smoothing, says how slowly.

## What hasn't been tried yet

- **Windows and Linux:** never flown on a real PC. Both start and fly on test machines without a graphics card, so nobody knows yet how fast it runs, or whether every graphics card draws it right.
- **VR on a PC:** only in a simulated headset.
- **Mac:** flown on one computer, a MacBook Air M1. No other Mac yet.
- **Quest:** flown on a Quest 3. Not on a Quest 3S.
- **Earth:** flown before with the maker's own Google key, on the Mac and the Quest 3. The page where you put in yours has only been tried on a computer, against a stand-in for Google, and never in a real headset.
- **The radio's mend in the headset:** tried on a computer with a made-up radio, not yet with a real one in a Quest.
- **Ahead First:** flown by test programs on a computer, not yet by a person, nor in a headset.
- All sound is off at first. It's in the menu.

## The worlds in it

The Globe, The Knot, The Plain, The Forest, The Endless Rooms, The Mandelbrot Set, The Pyramid, The Menger Sponge and Earth. In the Quest, The Forest is drawn less sharply right beside its two biggest trees. The Menger Sponge asks a lot of a small graphics card.

**Earth** is Google's 3D photographs of the whole planet. It's locked until you put in a Google key of your own: [how to get one, what it costs and how to set a limit](https://github.com/parsec-voyager/eternal_tide/blob/game-v0.1.2/docs/google-key.md). It takes a Google account and a payment card. For most people it stays free. Google doesn't offer it to accounts billed in the European Economic Area. The other worlds need nothing.

## Something wrong?

[Tell us here](https://github.com/parsec-voyager/eternal_tide/issues/new/choose), with the version at the end of the menu's list. Everyone can read what you write there. The game sends nothing by itself.

The game is open source (MIT). The licenses of what it's made with are in THIRD_PARTY.txt, and in the settings under Credits and Licenses.
