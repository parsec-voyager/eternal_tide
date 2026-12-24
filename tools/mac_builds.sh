#!/bin/bash
# mac_builds.sh <what>: what the Mac flies and tests, the Godot extension and the Rust tests, without the Mac compiling
# them. The extension takes the MacBook Air 3 to 6 minutes and heats it, so a timed flight has to wait 2 to 4 more for it
# to cool, twice for a comparison; the tests take it 3 to 6 more (measured 23 December 2026).
#   build  on Linux, as GitHub does for every push that changes the Rust code (.github/workflows/mac_builds.yml): both
#          cross-built by cargo-zigbuild (pip install cargo-zigbuild==0.25.1 ziglang==0.17.1), the extension with the
#          release profile, as the Mac builds it, the tests with the quick one, by cargo-nextest. Into target/mac-builds/.
#   fetch  on the Mac, in the checkout that wants them: GitHub's of the same Rust code, the extension put into
#          godot/bin/, the tests into target/. Found by the code, not the commit: a change to a script or a note needs no
#          new ones. Kept by GitHub for 14 days. Needs gh signed in. It fails, and changes nothing, if the checkout's Rust
#          code has changes of its own or GitHub has none of it (not pushed, not built yet): then build them here,
#          `cargo build --release -p eternal_return_godot` and `cargo nextest run --cargo-profile quick`.
#   test   on the Mac: the Rust tests fetched, run (brew install cargo-nextest). What follows is nextest's: a test's name,
#          `--no-capture`, ...
#   find   GitHub's number for those of this Rust code, or a failure; name: what they're called there.
# A comparison of speeds takes both sides from here (by the same rustc: fetch says which), or builds both: never one of
# each.
set -euo pipefail
cd "$(dirname "$0")/.."
what=${1:?build, fetch, test, find or name}
shift
library=libeternal_return_godot.dylib
tests=mac-tests.tar.zst
# What they're made from: the crates, the versions of what they use, and this script
code=(crates Cargo.toml Cargo.lock tools/mac_builds.sh)
name=mac-builds-$(for path in "${code[@]}"; do git rev-parse "HEAD:$path"; done | git hash-object --stdin | cut -c1-16)
repo=$(git remote get-url origin | sed -E 's#^.*github\.com[:/]##; s#\.git$##')
# The tests know the folder of the crate they were built in by its full name, and read vectors/ from there. So they're
# built under this one, a link to the checkout, and on the Mac it's a link to the one they're run in.
folder=/tmp/$name
# (by a run of this repo's own: a stranger's pull request is built too, and could leave anything under this name)
find_them() {
  gh api "repos/$repo/actions/artifacts?name=$name&per_page=100" -q 'first(.artifacts[]
    | select((.expired | not) and .workflow_run.head_repository_id == .workflow_run.repository_id) | .id)' | grep .
}
unchanged() {
  [ -z "$(git status --porcelain -- "${code[@]}")" ] || { echo "the Rust code here has changes that aren't committed: build it here" >&2; exit 1; }
}
case $what in
  name)
    echo "$name" ;;
  find)
    find_them ;;
  build)
    # Apple's SDK isn't needed: the library asks the system for its C library, which zig knows, and for Objective-C's
    # runtime (window.rs, syphon.rs), whose functions are named here. One missing fails the link by its name.
    own=$PWD/target/mac-builds
    mkdir -p "$own"
    cat > "$own/libobjc.tbd" <<'TBD'
--- !tapi-tbd
tbd-version: 4
targets: [ arm64-macos ]
install-name: '/usr/lib/libobjc.A.dylib'
exports:
  - targets: [ arm64-macos ]
    symbols: [ _class_getInstanceMethod, _method_setImplementation, _objc_autoreleasePoolPop,
               _objc_autoreleasePoolPush, _objc_getClass, _objc_msgSend, _objc_release, _objc_retain,
               _object_getClassName, _sel_registerName ]
...
TBD
    # (nextest asks cargo to build the tests: that one call goes to cargo-zigbuild)
    cat > "$own/cargo" <<'SH'
#!/bin/sh
cargo=$REAL_CARGO
export CARGO="$cargo"
case " $* " in
  *" test "*"--no-run"*) while [ "$1" != test ]; do shift; done; exec cargo-zigbuild "$@" ;;
esac
exec "$cargo" "$@"
SH
    chmod +x "$own/cargo"
    export CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS="-L native=$own" CARGO_TARGET_DIR=$PWD/target
    cargo zigbuild --release -p eternal_return_godot --target aarch64-apple-darwin
    cp "target/aarch64-apple-darwin/release/$library" "$own/"
    ln -sfn "$PWD" "$folder"
    REAL_CARGO=$(command -v cargo) CARGO=$own/cargo cargo-nextest nextest archive --cargo-profile quick \
      --target aarch64-apple-darwin --manifest-path "$folder/Cargo.toml" --archive-file "$own/$tests"
    rm "$folder"
    rustc --version > "$own/built.txt"
    ls -l "$own" ;;
  fetch)
    unchanged
    id=$(find_them) || { echo "GitHub has no $name (not pushed, not built yet, or over 14 days old): build it here" >&2; exit 1; }
    mkdir -p godot/bin target
    new=$(mktemp -d target/mac-builds.XXXXXX)
    trap 'rm -rf "$new"' EXIT
    gh api "repos/$repo/actions/artifacts/$id/zip" > "$new/it.zip"
    unzip -q "$new/it.zip" -d "$new"
    # (moved over the old one, never copied into it: macOS kills Godot as it loads a file changed in place)
    mv -f "$new/$library" "godot/bin/$library"
    mv -f "$new/$tests" "target/$tests"
    echo "$name" > "target/$tests.name"
    echo "godot/bin/$library and target/$tests are GitHub's $name, by $(cat "$new/built.txt")" ;;
  test)
    unchanged
    [ "$(cat "target/$tests.name" 2> /dev/null)" = "$name" ] || { echo "target/$tests isn't of this Rust code: tools/mac_builds.sh fetch" >&2; exit 1; }
    ln -sfn "$PWD" "$folder"
    trap 'rm -f "$folder"' EXIT
    cargo-nextest nextest run --archive-file "target/$tests" --workspace-remap . "$@" ;;
  *)
    echo "build, fetch, test, find or name, not $what" >&2; exit 2 ;;
esac
