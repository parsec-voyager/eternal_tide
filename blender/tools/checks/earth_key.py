"""A key in an Earth map's tile address: does it stay out of the exported map, and out of what the exporter prints? A
few seconds:

    Blender -b --python-exit-code 1 --python tools/checks/earth_key.py

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>). An Earth
map for each address below, exported by tools/export_earth.py. The hosts end in .invalid, which is no one's, and
"google" isn't among them, so nothing is asked of anybody. Until 25 December 2026 the whole address was written into the
map's file and printed.
Prints an EARTH KEY line an address, then EARTH KEY PASS or raises."""
import contextlib
import io
import json
import os
import runpy
import sys
import tempfile

import bpy

TOOLS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SECRET = "SECRET-123"
# The address on the map: the one in its file
ADDRESSES = {
    "https://tiles.invalid/earth/root.json": "https://tiles.invalid/earth/root.json",
    f"https://tiles.invalid/earth/root.json?key={SECRET}": "https://tiles.invalid/earth/root.json",
    f"https://tiles.invalid:8443/root.json?v=2&access_token={SECRET}#top": "https://tiles.invalid:8443/root.json",
    f"https://tiles.invalid/root.json?{SECRET}": "https://tiles.invalid/root.json",
    f"https://me:{SECRET}@tiles.invalid/root.json": "https://tiles.invalid/root.json",
    "/a/folder/tileset.json": "/a/folder/tileset.json",
}


def exported(address, folder):
    """The file and the printed lines of the open scene's Earth map with that address"""
    bpy.data.objects["earth"]["sphere"] = {"rho": 1.0, "tiles": address}
    sys.argv = ["blender", "--", folder, "mine", "--look", "45.97,7.65,6000"]
    printed = io.StringIO()
    with contextlib.redirect_stdout(printed):
        runpy.run_path(os.path.join(TOOLS, "export_earth.py"), run_name="__main__")
    with open(os.path.join(folder, "mine.earth.json")) as f:
        return f.read(), printed.getvalue()


def main():
    bpy.ops.er.add_to_scene()
    earth = bpy.data.objects.new("earth", None)
    earth["sphere_state"] = "0 1 0 0"
    bpy.context.collection.objects.link(earth)
    wrong = []
    with tempfile.TemporaryDirectory() as folder:
        for address, wanted in ADDRESSES.items():
            text, printed = exported(address, folder)
            tiles = json.loads(text)["tiles"]
            told = "LEFT OUT" in printed
            ok = tiles == wanted and SECRET not in text + printed and told == (address != wanted)
            print(f"EARTH KEY {'ok' if ok else 'WRONG'}: {address} -> {tiles}{', and says so' if told else ''}")
            if not ok:
                wrong.append(address)
    if wrong:
        raise SystemExit(f"EARTH KEY FAIL: {len(wrong)} of {len(ADDRESSES)}")
    print("EARTH KEY PASS")


main()
