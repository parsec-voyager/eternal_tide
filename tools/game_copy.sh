# game_copy.sh: what the scripts that build the game for others share (desktop_build.sh, quest_build.sh), sourced by
# them and not run: Godot and its export templates, the copy of the project a build is made from, the export itself.
#
# The project is copied first, only what git tracks with the extension and the maps named: nothing else of this
# checkout's (other maps, a test's leftovers) can end up in a build. The maps are files of godot/maps/ as they're named
# there (without .json too), or paths. Of the Earth maps only google_earth: it's locked till the player puts in a Google
# key of their own (docs/google-key.md), and no key is ever in a build.
# Builds with the user's maps are made off GitHub: they aren't in git, and what GitHub keeps of a public repo's builds
# anyone can download.
#
# GODOT: Godot's program (default the Mac's app, else `godot`).
VERSION=4.7.2
TEMPLATES_SHA512=ca4d71c4d7b81dfc15d1a98baa07534aa95b03fdda78a0075b06672e1648d2e5f40980c9adc28d23e1b92e732ee7bf3461997aa804af74ec2fcd7a93ccb84079
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
project=$work/godot
# The game's version, as the menu shows it and the builds' files are named
version=$(sed -n 's/^config\/version="\(.*\)"$/\1/p' "$root/godot/project.godot")
[[ -n $version ]] || { echo "no config/version in godot/project.godot"; exit 1; }
if [[ $(uname) == Darwin ]]; then
  own=libeternal_return_godot.dylib
  templates="$HOME/Library/Application Support/Godot/export_templates/$VERSION.stable"
else
  own=libeternal_return_godot.so
  templates=${XDG_DATA_HOME:-$HOME/.local/share}/godot/export_templates/$VERSION.stable
fi

# A script's opening comment, up to its `set`, for one run without what it needs
usage() { sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p;}' "$0"; exit 2; }

# The Rust code of this checkout, as it lies here, by the name its extension has in it (crates/godot/build.rs works out
# the same): every file of crates/ but the tests, the Python binding and a system's own (.DS_Store)
code_name() {
  local file
  (cd "$root"
    { printf '%s\n' Cargo.toml Cargo.lock
      find crates -type f ! -path 'crates/python/*' ! -path 'crates/*/tests/*' ! -name '.*' | LC_ALL=C sort; } |
      while IFS= read -r file; do echo "$file"; cat "$file"; done | cksum | sed 's/ /-/')
}

# The files of godot/bin/ a build needs. This machine's own extension is always one ($own): without it the scripts
# that name its classes don't parse. Those that go into the build have to be built from this checkout's Rust code: git
# doesn't track the folder, so an old one there would go out under this commit's name without a word
need_extension() {
  local needed from code
  for needed in "$own" "$@"; do
    [[ -f $root/godot/bin/$needed ]] ||
      { echo "no godot/bin/$needed: build it, or take GitHub's (see $(basename "$0")'s head)"; exit 1; }
  done
  code="eternal_tide_code=$(code_name);"
  for needed in "$@"; do
    from=$(LC_ALL=C grep -a -o 'eternal_tide_code=[0-9-]*;' "$root/godot/bin/$needed" | head -n 1) || true
    [[ $from == "$code" ]] && continue
    echo "godot/bin/$needed isn't built from the Rust code of this checkout (${from:-an old one: nothing in it}, and here" \
      "it's $code): build it again, or take GitHub's of this very code (see $(basename "$0")'s head)"
    exit 1
  done
}

find_godot() {
  godot=${GODOT:-/Applications/Godot.app/Contents/MacOS/Godot}
  [[ -x $godot ]] || godot=$(command -v godot) || { echo "no Godot: set GODOT"; exit 1; }
  [[ $("$godot" --version) == $VERSION.stable.* ]] ||
    { echo "Godot $("$godot" --version): this builds with $VERSION"; exit 1; }
}

# fetch_templates <file>...: these of Godot's export templates put where Godot looks for them, the first time (out of
# an archive of 1.2 GB)
fetch_templates() {
  local file missing=
  for file in "$@"; do [[ -f $templates/$file ]] || missing=1; done
  [[ -n $missing ]] || return 0
  echo "fetching Godot $VERSION's export templates"
  local archive=$work/templates.tpz
  curl -sSfL --retry 3 -o "$archive" \
    "https://github.com/godotengine/godot/releases/download/$VERSION-stable/Godot_v$VERSION-stable_export_templates.tpz"
  [[ $( (sha512sum "$archive" 2>/dev/null || shasum -a 512 "$archive") | cut -d' ' -f1) == "$TEMPLATES_SHA512" ]] ||
    { echo "the templates' archive isn't the one expected"; exit 1; }
  mkdir -p "$templates"
  unzip -qoj "$archive" "${@/#/templates/}" -d "$templates"
  rm "$archive"
}

# copy_game <map>...: the project's copy ($project): what git tracks, the licenses, and the maps named. The commit is
# written into it, for the menu to show beside the version
copy_game() {
  mkdir -p "$project/maps"
  (cd "$root/godot" && git ls-files -z | tar -cf - --null -T -) | tar -xf - -C "$project"
  sed -i.before "s/^config\/version=.*/&\\
config\/build=\"$(build_commit)\"/" "$project/project.godot"
  rm "$project/project.godot.before"
  local map file
  for map in "$@"; do
    file=$map
    [[ -f $file ]] || file=$root/godot/maps/${map%.json}.json
    [[ -f $file ]] || { echo "no map $map"; exit 1; }
    case $file in
      # (the Earth asks for its tiles with the player's own key; on a shape it's the user's alone, not for others' builds)
      *.earth.json) cmp -s "$file" "$root/vectors/maps/google_earth.earth.json" ||
        { echo "$map: of the Earth maps only vectors/maps/google_earth is for others' builds"; exit 1; } ;;
      *.scene.json) echo "$map: a scene's own files (.glb, .triangles) aren't taken along yet"; exit 1 ;;
    esac
    if grep -q '"~/' "$file"; then echo "$map: it reads files of this computer's (a planet's tiles)"; exit 1; fi
    cp "$file" "$project/maps/"
  done
  # (the licenses, for the menu's Credits)
  cp "$root/THIRD_PARTY.txt" "$project/"
  # (the start menu's picture of a map, worlds/<map>.jpg, goes with its map alone: <map>.json, or with its kind too,
  # <map>.sphere.json; "Gem Galaxy" is Cantor Cubes' old name and "Google Earth" is Earth's file, ui.gd's RENAMED)
  for file in "$project"/worlds/*.jpg; do
    map=$project/maps/$(basename "$file" .jpg)
    compgen -G "$map.json" > /dev/null || compgen -G "$map.*.json" > /dev/null ||
      { [[ $map == */cantor_cubes ]] && compgen -G "$project/maps/gem_galaxy.*json" > /dev/null; } ||
      { [[ $map == */earth ]] && [[ -f $project/maps/google_earth.earth.json ]]; } ||
      rm -f "$file" "$file.import"
  done
}

# export_game <preset> <out file> <log> <library> ...: the copy exported as a release, with these libraries of godot/
# (files, or a folder of them), and this machine's own extension to parse the scripts by
export_game() {
  local preset=$1 to=$2 log=$3 needed
  shift 3
  # (the pictures imported first, without the libraries there: with one, Godot 4.7.2 aborts as it ends a project's first
  # import, on Linux at least, in its own code. That it misses them then is all this run's errors say)
  "$godot" --headless --path "$project" --import > "$log" 2>&1 || { cat "$log"; exit 1; }
  for needed in "bin/$own" "$@"; do
    mkdir -p "$(dirname "$project/$needed")"
    cp -R "$root/godot/$needed" "$project/$needed"
  done
  "$godot" --headless --path "$project" --export-release "$preset" "$to" > "$log" 2>&1 || { cat "$log"; exit 1; }
  # (Godot's export ends well with a script that doesn't parse or a library it didn't find: said only in what it prints)
  if grep -E "SCRIPT ERROR|Parse Error|^ERROR" "$log"; then
    echo "FAIL: errors in the export: $log"
    exit 1
  fi
}

# The commit a build is made from
build_commit() {
  local commit
  commit=$(git -C "$root" rev-parse --short HEAD)
  git -C "$root" diff --quiet HEAD -- godot crates || commit="$commit and changes"
  echo "$commit"
}
