"""Make THIRD_PARTY.txt: what the game's builds and the Blender wheel carry that isn't this project's, and the licenses
that have to go with it.

    python3 -I tools/third_party.py --godot=<Godot 4.7 program>     (written to THIRD_PARTY.txt)

- The Rust crates linked in, read from cargo (the platforms in TARGETS; build tools and macros left out, as nothing of
  theirs is in what's built), each with the license file it's published with.
- Godot and all it's made of, from Godot itself (Engine.get_copyright_info() and get_license_info()). It must be the
  version the game is exported with.
- The rest, by hand (PARTS): the headset's plugin, Android's libraries, Syphon, the MatCaps, Google's logo,
  NASA's picture.

Of a choice of licenses the first in CHOICE is taken. Run it again when Cargo.lock, Godot or a part changes:
python/tests/test_tools.py fails while the crates here aren't those linked in.
"""

import json
import os
import re
import subprocess
import sys
import tempfile
import textwrap

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "THIRD_PARTY.txt")
TARGETS = ("aarch64-linux-android", "aarch64-apple-darwin", "x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc",
           "aarch64-pc-windows-msvc")
CRATES = {"game": "eternal_return_godot", "Blender wheel": "eternal_return_core_python"}
CHOICE = ("MIT", "ISC", "Apache-2.0")
RULE = "=" * 100

# (name, license, where it's from, what of it is in which build)
PARTS = (
    ("Godot OpenXR Vendors plugin 5.2.0", "MIT", "https://github.com/GodotVR/godot_openxr_vendors",
     "Quest build. By the GodotVR project's contributors (its package has no copyright line). Made with Meta's "
     "OpenXR SDK: Copyright © Facebook Technologies, LLC and its affiliates. All rights reserved. Your use of this SDK or "
     "tool is subject to the Oculus SDK License Agreement, available at https://developer.oculus.com/licenses/oculussdk/"),
    ("OpenXR loader", "Apache-2.0", "https://github.com/KhronosGroup/OpenXR-SDK-Source",
     "Quest build. Copyright (c) The Khronos Group Inc."),
    ("AndroidX libraries, Kotlin's standard library and coroutines", "Apache-2.0",
     "https://developer.android.com/jetpack/androidx",
     "Quest build. Copyright (c) The Android Open Source Project; JetBrains s.r.o. and Kotlin contributors"),
    ("LLVM libc++ (libc++_shared.so, from the Android NDK)", "Apache-2.0 WITH LLVM-exception",
     "https://libcxx.llvm.org",
     "Quest build. Copyright (c) the LLVM Project's contributors"),
    ("Syphon", "BSD-3-Clause", "https://github.com/Syphon/Syphon-Framework",
     "Mac build. Copyright 2010 bangnoise (Tom Butterworth) & vade (Anton Marini)"),
    ("Rust standard library", "MIT", "https://github.com/rust-lang/rust",
     "every build, the Blender wheel too. Copyright: The Rust Project Developers (see https://thanks.rust-lang.org)"),
    ("Blender's MatCaps basic_bright and fullmetal", "CC0-1.0", "https://www.blender.org",
     "game. By Blender's community, no notice asked for; named here with thanks"),
    ("The Google Maps logo", "Google's trademark, not under this repo's license",
     "https://developers.google.com/maps/documentation/tile/policies",
     "game. Unchanged, as Google asks for beside its 3D tiles (Earth), and for nothing else"),
    ("The Blue Marble", "public domain", "https://visibleearth.nasa.gov/collection/1484/blue-marble",
     "game: Earth's picture in the menu. By NASA's Earth Observatory, no notice asked for; named here with thanks"),
)

LLVM_EXCEPTION = """---- LLVM Exceptions to the Apache 2.0 License ----

As an exception, if, as a result of your compiling your source code, portions of this Software are embedded into an
Object form of such source code, you may redistribute such embedded portions in such Object form without complying with
the conditions of Sections 4(a), 4(b) and 4(d) of the License.

In addition, if you combine or link compiled forms of this Software with software that is licensed under the GPLv2
("Combined Software") and if a court of competent jurisdiction determines that the patent provision (Section 3), the
indemnity provision (Section 9) or other Section of the License conflicts with the conditions of the GPLv2, you may
retroactively and prospectively choose to deem waived or otherwise exclude such Section(s) of the License, but only in
their entirety and only with respect to the Combined Software."""

SYPHON = """Copyright 2010 bangnoise (Tom Butterworth) & vade (Anton Marini).
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.

* Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.

* Neither the name of the Syphon Project nor the names of its contributors
may be used to endorse or promote products derived from this software
without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDERS BE LIABLE FOR ANY
DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND
ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE."""

ASK_GODOT = """extends SceneTree
func _init():
	var out := FileAccess.open(OS.get_cmdline_user_args()[0], FileAccess.WRITE)
	out.store_string(JSON.stringify({"version": Engine.get_version_info()["string"], "license": Engine.get_license_text(),
		"parts": Engine.get_copyright_info(), "texts": Engine.get_license_info()}))
	quit()
"""


def cargo(*args):
    # (its errors are left to be read)
    return subprocess.run(["cargo", *args, "--locked", "--quiet"], cwd=ROOT, check=True, stdout=subprocess.PIPE,
                          text=True).stdout


def linked(package):
    """{(name, version)} of the crates linked into package on any of TARGETS, this project's own left out"""
    targets = [a for t in TARGETS for a in ("--target", t)]
    tree = cargo("tree", "-p", package, "-e", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}", *targets)
    found = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    return {(name, version.removeprefix("v")) for name, version in found if not name.startswith("eternal_return_")}


def chosen(expression):
    """The license taken of a crate's expression: of a choice (OR) the first in CHOICE it has, else all of it"""
    options = [o.strip(" ()") for o in expression.split(" OR ")]
    return next((c for c in CHOICE if c in options), expression) if len(options) > 1 else expression


def license_text(package, license):
    """The license file(s) a crate is published with, for the license taken: "" if it has none"""
    folder = os.path.dirname(package["manifest_path"])
    files = sorted(f for f in os.listdir(folder) if re.match(r"(licen[cs]e|copying|notice)", f, re.I)
                   and os.path.isfile(os.path.join(folder, f)))
    word = license.split("-")[0].lower()
    named = [f for f in files if re.search(rf"[-_.]{word}\b", f, re.I)]
    # (what a crate says of others' code in it goes too)
    picked = named + [f for f in files if re.match("notice", f, re.I)] if named else files
    return "\n\n".join(open(os.path.join(folder, f), encoding="utf-8").read().strip() for f in picked)


def ask_godot(program):
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "project.godot"), "w") as f:
            f.write("config_version=5\n")
        with open(os.path.join(folder, "ask.gd"), "w") as f:
            f.write(ASK_GODOT)
        answer = os.path.join(folder, "answer.json")
        subprocess.run([program, "--headless", "--path", folder, "-s", "ask.gd", "--", answer], check=True,
                       capture_output=True, timeout=120)
        with open(answer, encoding="utf-8") as f:
            return json.load(f)


def main(argv):
    program = next((a.removeprefix("--godot=") for a in argv if a.startswith("--godot=")), None)
    if program is None:
        sys.exit(__doc__)
    engine = ask_godot(program)
    texts = engine["texts"]
    known = json.loads(cargo("metadata", "--format-version", "1"))["packages"]
    packages = {(p["name"], p["version"]): p for p in known}
    where = {}
    for build, package in CRATES.items():
        for crate in linked(package):
            where.setdefault(crate, []).append(build)

    lines = ["THIRD-PARTY NOTICES", "",
             "Eternal Tide is MIT licensed (see LICENSE). Its builds also carry the work of others, listed here with",
             "the licenses that work comes under. Made by tools/third_party.py.", "",
             "1. The Rust crates in the game and in the Blender add-on's wheel (eternal_return_core)",
             "2. The other parts of the game",
             "3. Godot Engine and what it's made of",
             "4. The license texts", "",
             "The source of every crate is at https://crates.io/crates/<name>/<version>, the unchanged source of the",
             "MPL-2.0 ones (godot, godot-cell, godot-core, godot-ffi) included.", "",
             RULE, "1. RUST CRATES", RULE, ""]
    bodies = {}     # a license's text -> the crates that come with it
    for (name, version), builds in sorted(where.items()):
        package = packages[name, version]
        license = chosen(package["license"])
        text = license_text(package, license)
        note = ""
        if not text or text.startswith("Following is the copy"):    # (dashu-int's notice, of the code it began from)
            # No license file of its own: the standard text, one that needs no copyright line of the crate's
            standard = "MPL-2.0" if "MPL-2.0" in package["license"] else "Apache-2.0"
            assert standard in package["license"], f"{name}: no license file, and {package['license']}"
            authors = ", ".join(re.sub(r" *<.*>", "", a) for a in package["authors"])
            license, note = standard, f", by {authors}" if authors else ""
        if text:
            bodies.setdefault(text, []).append(f"{name} {version}")
        lines.append(f"{name} {version}: {license}{note} ({', '.join(builds)})")
    lines += ["", RULE, "2. OTHER PARTS OF THE GAME", RULE, ""]
    for name, license, source, note in PARTS:
        note = textwrap.indent(textwrap.fill(note, 96, break_on_hyphens=False), "    ")
        lines += [f"{name}: {license}", f"    {source}", note, ""]
    lines += [RULE, f"3. GODOT ENGINE {engine['version']}", RULE, "", "https://godotengine.org", "",
              engine["license"].strip(), "", "Made of these, by Godot's own list (\"Expat\" is the MIT license):", ""]
    for part in engine["parts"]:
        for piece in part["parts"]:
            lines += [f"{part['name']}: {piece['license']}", *(f"    Copyright (c) {c}" for c in piece["copyright"])]
    lines += ["", RULE, "4. LICENSE TEXTS", RULE, ""]
    for text, crates in sorted(bodies.items(), key=lambda b: b[1]):
        lines += [f"---- {', '.join(crates)} ----", "", text, ""]
    lines += ["---- Syphon ----", "", SYPHON, "", LLVM_EXCEPTION, ""]
    for name, text in sorted(texts.items()):
        lines += [f"---- {name}, the standard text ----", "", text.strip(), ""]
    with open(OUT, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(line.rstrip() for line in "\n".join(lines).splitlines()) + "\n")
    print(f"{OUT}: {len(where)} crates, {len(engine['parts'])} parts of Godot {engine['version']}")


if __name__ == "__main__":
    main(sys.argv[1:])
