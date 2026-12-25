"""tools/make_planet.py run again into a planet's folder: is the planet that's there whole after a run that stops, and
the new one after a run that doesn't? A few seconds:

    Blender -b --factory-startup --python-exit-code 1 --python tools/checks/planet_again.py

A planet of two made-up images; then again with one image's name mistyped, with one that's no image, with one of another
size, and stopped in the middle of writing it: every file must be as it was. Then with other images: every file must be
as in a folder that had none. Until 25 December 2026 a mistyped name emptied the planet that was there, and an image too
low was taken, whatever was in memory for its missing rows.
Prints a PLANET AGAIN line a run, then PLANET AGAIN PASS or raises."""
import os
import sys
import tempfile

import bpy
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import make_planet  # noqa: E402


def image(folder, name, height=512):
    """A made-up image, 512 wide, in the folder: its path"""
    path = os.path.join(folder, name + ".png")
    made = bpy.data.images.new(name, 512, height)
    pixels = np.random.default_rng(len(bpy.data.images)).random((height, 512, 4), dtype=np.float32)
    made.pixels.foreach_set(pixels.ravel())
    made.file_format, made.filepath_raw = 'PNG', path
    made.save()
    return path


def files(folder):
    """What every file in the folder holds, by its path there"""
    held = {}
    for place, _folders, names in os.walk(folder):
        for name in names:
            with open(os.path.join(place, name), "rb") as f:
                held[os.path.relpath(os.path.join(place, name), folder)] = f.read()
    return held


def make(out, *images):
    """make_planet.py's planet of two images side by side: why it stopped, None if it didn't"""
    sys.argv = ["blender", "--", "--out", out, "--name", "made up", "--grid", "2x1", *images]
    try:
        make_planet.main()
    except (Exception, SystemExit) as error:
        return str(error) or type(error).__name__
    return None


def stopped(*_args):
    raise KeyError("stopped in the middle")


def main():
    wrong = []

    def judge(what, ok):
        print(f"PLANET AGAIN {'ok' if ok else 'WRONG'}: {what}")
        if not ok:
            wrong.append(what)

    with tempfile.TemporaryDirectory() as folder:
        a, b, c = (image(folder, name) for name in "abc")
        low = image(folder, "low", 500)
        text = os.path.join(folder, "text.png")
        with open(text, "w") as f:
            f.write("no image")
        out = os.path.join(folder, "planet")
        judge("a first planet", make(out, a, b) is None and "planet.json" in files(out))
        before = files(out)
        for what, second in (("a name mistyped", os.path.join(folder, "typo.png")), ("no image", text),
                             ("an image too low", low)):
            why = make(out, a, second)
            judge(f"{what}: stopped, and names it", why is not None and second in why)
            judge(f"{what}: the planet as it was", files(out) == before)
        whole, make_planet.write_level_from_mosaic = make_planet.write_level_from_mosaic, stopped
        judge("stopped in the middle", make(out, a, c) is not None)
        make_planet.write_level_from_mosaic = whole
        judge("stopped in the middle: the planet as it was", files(out) == before)
        fresh = os.path.join(folder, "fresh")
        judge("made of others", make(out, a, c) is None and make(fresh, a, c) is None)
        judge("made of others: as in a new folder", files(out) == files(fresh) != before)
        nowhere = os.path.join(folder, "nowhere")
        judge("a name mistyped, no planet there: nothing made",
              make(nowhere, a, os.path.join(folder, "typo.png")) is not None and not os.path.exists(nowhere))
    if wrong:
        raise SystemExit(f"PLANET AGAIN FAIL: {len(wrong)}")
    print("PLANET AGAIN PASS")


main()
