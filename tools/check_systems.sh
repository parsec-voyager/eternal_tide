#!/bin/bash
# check_systems.sh: does the Rust code compile for the systems this machine isn't, Windows, the Quest and the Mac? The
# engine, its tests and the game's extension are gone through by the compiler alone, on any machine, in 2 minutes the
# first time (`rustup target add` gets each system's part of Rust). What only the linker finds isn't found here. GitHub
# runs it for every pull request that changes the Rust code (.github/workflows/game.yml).
set -euo pipefail
cd "$(dirname "$0")/.."
systems=(x86_64-pc-windows-msvc aarch64-linux-android aarch64-apple-darwin)
rustup -q target add "${systems[@]}"
# One of the crates used, ring, has C in it, which would want each system's own C compiler. Nothing is linked here, so
# this stands in for them, and leaves an empty file for each they'd make.
stand_in=$(mktemp -d)
trap 'rm -r "$stand_in"' EXIT
cat > "$stand_in/cc" <<'SH'
#!/bin/bash
while (( $# )); do
  case $1 in
    -o) touch "$2"; shift ;;
    -Fo*) touch "${1#-Fo}" ;;
    -out:*) touch "${1#-out:}" ;;
    *.a) touch "$1" ;;
  esac
  shift
done
SH
chmod +x "$stand_in/cc"
targets=()
for system in "${systems[@]}"; do
  targets+=(--target "$system")
  export "CC_${system//-/_}=$stand_in/cc" "AR_${system//-/_}=$stand_in/cc"
done
cargo check "${targets[@]}" -p eternal_return_godot
cargo check --tests "${targets[@]}" -p eternal_return_core -p eternal_return_engine -p eternal_return_flight \
  -p eternal_return_earth -p eternal_return_surface
