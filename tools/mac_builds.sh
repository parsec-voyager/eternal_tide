#!/bin/bash
# mac_builds.sh <what>: what the Mac flies and tests, the Godot extension and the Rust tests, without the Mac compiling
# them. The extension takes the MacBook Air 3 to 6 minutes and heats it, so a timed flight has to wait 2 to 4 more for it
# to cool, twice for a comparison; the tests take it 3 to 6 more (measured 23 December 2026).
#   build  on Linux, as GitHub does for main and wherever it's asked to (.github/workflows/mac_builds.yml): both
#          cross-built (pip install ziglang==0.17.1; rustup target add aarch64-apple-darwin), the extension with the
#          release profile, as the Mac builds it, the tests with the quick one, by cargo-nextest. Into target/mac-builds/.
#   fetch  on the Mac, in the checkout that wants them: GitHub's of the same Rust code, the extension put into
#          godot/bin/, the tests into target/. Found by the code, not the commit: a change to a script or a note needs no
#          new ones. Kept by GitHub for 14 days. Needs gh signed in. It fails, and changes nothing, if GitHub has none of
#          it (a pull request's are made when they're asked for: `gh workflow run mac_builds.yml --ref <branch>`, 6
#          minutes), or if the checkout's Rust code has changes of its own: then build them here, `cargo build --release
#          -p eternal_return_godot` and `cargo nextest run --cargo-profile quick`.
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
    # Apple's SDK isn't needed, nor its linker: rustc's own (rust-lld) links them, to the system's libraries as listed
    # here. zig has the C library's list and its headers, for ring's C; Objective-C's runtime (window.rs, syphon.rs) and
    # iconv are named by the functions called, and one missing fails the link by its name.
    # Every sine and logarithm is the Mac's own (measured 24 December 2026: 16 tests held to a Mac's math to the last bit
    # failed on Linux's build): the linker isn't zig, which puts its own C library's in a program, and rustc works none
    # out as it compiles (-disable-fp-call-folding), which it does with the math library of the machine it's on.
    own=$PWD/target/mac-builds
    zig=$(python3 -I -c 'import os, ziglang; print(os.path.dirname(ziglang.__file__))')
    lib=$own/sdk/usr/lib
    mkdir -p "$lib"
    sed 's/arm64e\.x1-/arm64e-/g; s/arm64e-macos/arm64-macos/g' "$zig/lib/libc/darwin/libSystem.tbd" > "$lib/libSystem.tbd"
    ln -sf libSystem.tbd "$lib/libc.tbd"
    ln -sf libSystem.tbd "$lib/libm.tbd"
    library_list() {
      printf -- '--- !tapi-tbd\ntbd-version: 4\ntargets: [ arm64-macos ]\ninstall-name: %s\nexports:\n' "$1"
      printf -- '  - targets: [ arm64-macos ]\n    symbols: [ %s ]\n...\n' "$2"
    }
    library_list /usr/lib/libiconv.2.dylib '_iconv, _iconv_close, _iconv_open' > "$lib/libiconv.tbd"
    library_list /usr/lib/libobjc.A.dylib '_class_getInstanceMethod, _method_setImplementation, _objc_autoreleasePoolPop,
      _objc_autoreleasePoolPush, _objc_getClass, _objc_msgSend, _objc_release, _objc_retain, _object_getClassName,
      _sel_registerName' > "$lib/libobjc.tbd"
    # (the C compiler: zig's, told the Mac's name in its own way and not in cc's)
    cat > "$own/cc" <<SH
#!/bin/bash
arguments=()
while (( \$# )); do
  case \$1 in
    -target|-isysroot|-arch) shift ;;
    --target=*|-mmacosx-version-min=*) ;;
    *) arguments+=("\$1") ;;
  esac
  shift
done
exec "$zig/zig" cc -target aarch64-macos.11.0 "\${arguments[@]}"
SH
    printf '#!/bin/sh\nexec "%s/zig" ar "$@"\n' "$zig" > "$own/ar"
    chmod +x "$own/cc" "$own/ar"
    export SDKROOT=$own/sdk CC_aarch64_apple_darwin=$own/cc AR_aarch64_apple_darwin=$own/ar CARGO_TARGET_DIR=$PWD/target
    export CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS="-C linker=rust-lld -C linker-flavor=ld64.lld -C llvm-args=-disable-fp-call-folding"
    cargo build --release -p eternal_return_godot --target aarch64-apple-darwin
    cp "target/aarch64-apple-darwin/release/$library" "$own/"
    ln -sfn "$PWD" "$folder"
    cargo-nextest nextest archive --cargo-profile quick --target aarch64-apple-darwin \
      --manifest-path "$folder/Cargo.toml" --archive-file "$own/$tests"
    rm "$folder"
    rustc --version > "$own/built.txt"
    ls -l "$own" ;;
  fetch)
    unchanged
    id=$(find_them) || { echo "GitHub has no $name: ask for it, gh workflow run mac_builds.yml --ref <the branch, pushed>, 6 minutes" >&2; exit 1; }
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
