**Fly an FPV drone through space at infinite depth.** Dive at a surface and you shrink as you near it: the pattern below opens into a smaller one, and that into a smaller one again, for as long as you keep diving.

This is the second version of Eternal Tide to download, still an early test version: things will go wrong, and hearing about them is what it's for.

| For | Download |
| --- | --- |
| Windows 10 or 11 (64-bit) | `eternal-tide-0.1.1-windows.zip` |
| Mac with an Apple chip, macOS 13 or newer | `eternal-tide-0.1.1-mac.zip` |
| Linux (64-bit) | `eternal-tide-0.1.1-linux.zip` |
| Meta Quest 3 or 3S, on its own | `eternal-tide-0.1.1-quest.apk` |

Unzip it, open READ ME.txt, and start with the first lesson: about 3 minutes. Fly with a keyboard and mouse, a gamepad, an RC radio by USB, or the Quest's controllers. The file named "Source code" is the program's text, not the game.

**The first start takes an extra step**, because the game isn't signed with Microsoft or registered with Apple. Windows says it protected your PC: More info, then Run anyway. (If Smart App Control is on, Windows 11 may not offer that.) A Mac blocks it once: System Settings, Privacy & Security, Open Anyway, and it asks for your password. The Quest takes a free developer account with Meta and a computer. [The steps for each](https://github.com/parsec-voyager/eternal_tide/blob/game-v0.1.1/docs/playing.txt).

**You have 0.1.0?** Put this one in its place: your settings and your Google key stay. Windows and the Mac ask once more, as at the first start. On the Quest it goes over the old one.

## What's new since 0.1.0

The worlds are the same nine. What's changed is what went wrong:

- **Earth, by the settings:** "Fly to Earth", on the page that "Google Key for Earth" opens, gave an empty world. It flies there now.
- **What Earth may cost:** the game counts how often it starts Earth, which is what Google bills, and stops at 30 in 24 hours. That stays inside the 1,000 a month that are free. The key's page shows the count, and you can choose another number there.
- **Your Google key:** another one put in while Earth is flown is used from then on, not the old one. Tab in its field goes on to the next button. In a headset, the address for your phone ends in a number that only you see, so nobody else on your Wi-Fi can send a key.
- **Gamepad:** with its throttle on, and the keyboard or a radio picked in the menu, the drone kept thrusting by itself.
- **The Mandelbrot Set:** very deep down, near a small copy of the set, the ground turned into one flat color. It keeps its picture now, however deep.
- **The Globe:** deep down beside a big opening, the floor beyond its edge had bright and dim colors swapped, till you flew across.
- **The Menger Sponge:** with Auto Scale off, a drone that picked the sponge again right beside a wall got stuck there now and then.
- **Low over Earth:** as finer ground came in, the drone could end up under it, looking at it from below.
- **Follow a Pilot:** someone else on your network could crash the game that follows, or have it follow them. With a key that Google refuses, it asked for Earth again and again, without end. And it goes with the pilot to Earth as soon as you've put in a key that works.

## What hasn't been tried yet

- **Windows and Linux:** never flown on a real PC. Both start and fly on test machines without a graphics card, so nobody knows yet how fast it runs, or whether every graphics card draws it right.
- **VR on a PC:** only in a simulated headset.
- **Mac:** flown on one computer, a MacBook Air M1. No other Mac yet.
- **Quest:** flown on a Quest 3. Not on a Quest 3S.
- **Earth:** flown before with the maker's own Google key, on the Mac and the Quest 3. The page where you put in yours has only been tried on a computer, against a stand-in for Google, and never in a real headset.
- All sound is off at first. It's in the menu.

## The worlds in it

The Globe, The Knot, The Plain, The Forest, The Endless Rooms, The Mandelbrot Set, The Pyramid, The Menger Sponge and Earth. In the Quest, The Forest is drawn less sharply right beside its two biggest trees. The Menger Sponge asks a lot of a small graphics card.

**Earth** is Google's 3D photographs of the whole planet. It's locked until you put in a Google key of your own: [how to get one, what it costs and how to set a limit](https://github.com/parsec-voyager/eternal_tide/blob/game-v0.1.1/docs/google-key.md). It takes a Google account and a payment card. For most people it stays free. Google doesn't offer it to accounts billed in the European Economic Area. The other worlds need nothing.

## Something wrong?

[Tell us here](https://github.com/parsec-voyager/eternal_tide/issues/new/choose), with the version at the end of the menu's list. Everyone can read what you write there. The game sends nothing by itself.

The game is open source (MIT). The licenses of what it's made with are in THIRD_PARTY.txt, and in the settings under Credits and Licenses.
