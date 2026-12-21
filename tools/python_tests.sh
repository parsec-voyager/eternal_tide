#!/bin/zsh
# python_tests.sh: CI's Python tests (wheels.yml's "Python reference tests" and "Native wheel tests") run on the Mac:
# the core's wheel built from this checkout (maturin, into a scratch folder), its native module put in python/
# (where the tests import it from; git ignores it), then the vectors replayed by the reference and the native
# implementations, and the engine's tests through the binding. The Python replays read the vectors their own way: a
# new features vector's setting that the Rust replay read and test_engine.py didn't failed CI on three platforms
# (lens_clip_bounded_split, 21 December 2026). Prints PYTHON TESTS PASS, or FAIL and which, with their first errors.
#   tools/python_tests.sh
set -u
cd ${0:A:h:h}
tmp=$(mktemp -d)
if ! ~/.cargo/bin/maturin build --release -m crates/python/Cargo.toml -o $tmp > $tmp/build.log 2>&1; then
    tail -5 $tmp/build.log
    echo "PYTHON TESTS FAIL: the wheel didn't build ($tmp/build.log)"
    exit 1
fi
python3 -m zipfile -e $tmp/*.whl $tmp/x
# (in place by a move, as the Godot extension is: a library copied over in place can be killed as it loads)
cp $tmp/x/eternal_return_core/_native.abi3.so python/eternal_return_core/_native.abi3.so.new
mv -f python/eternal_return_core/_native.abi3.so.new python/eternal_return_core/_native.abi3.so
failed=()
ERC_IMPL=reference python3 -I python/tests/test_vectors.py > $tmp/reference.log 2>&1 || failed+=(reference)
ERC_IMPL=native python3 -I python/tests/test_vectors.py > $tmp/native.log 2>&1 || failed+=(native)
ERC_IMPL=native python3 -I python/tests/test_engine.py > $tmp/engine.log 2>&1 || failed+=(engine)
python3 -I python/tests/test_tools.py > $tmp/tools.log 2>&1 || failed+=(tools)
if (( ${#failed} )); then
    for name in $failed; do
        echo "== $name ($tmp/$name.log)"
        grep -E "Error|assert|FAIL|Traceback" $tmp/$name.log | head -5
    done
    echo "PYTHON TESTS FAIL: ${failed[*]}"
    exit 1
fi
echo "PYTHON TESTS PASS: the reference and native vectors, the engine's tests, the tools' checks"
