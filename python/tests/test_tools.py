"""The tools' own checks tried on what they're to refuse (tools/earth_rim.py, tools/record_reference_features.py): made-up
pictures and a made-up Blender, so neither ffmpeg, Blender nor a headset is needed. Run: python -I python/tests/test_tools.py"""
import contextlib
import io
import json
import os
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "tools"))
import earth_rim
import record_reference_features as features

SPACE, AIR, GLOBE, WHITE = (0, 0, 0), (91, 153, 251), (238, 232, 255), (255, 255, 255)


def eye(left, right, globe=GLOBE):
    """An eye's row: space, the rim, the globe, the rim, space"""
    middle = [AIR] * left + [globe] * (1200 - left - right) + [AIR] * right
    return [SPACE] * 400 + middle + [SPACE] * (2064 - 400 - len(middle))


def rim_passes(left_eye, right_eye, rows=25):
    lines = [left_eye + right_eye] * rows + [[SPACE] * 4128] * (25 - rows)
    return not earth_rim.judge(earth_rim.measure(lines))


def test_rim():
    good = eye(3, 4)
    assert rim_passes(good, good)
    assert rim_passes(eye(4, 7), eye(4, 7)), "Google's tiles' rim"
    for bad, what in [([WHITE] * 2064, "all white"), ([SPACE] * 2064, "all black"), (eye(0, 0), "no air"),
                      (eye(0, 0, (120, 120, 120)), "a gray globe with no air"), (eye(0, 4), "no air on one side"),
                      (eye(0, 56), "the sky's planet beside the globe")]:
        assert not rim_passes(bad, bad), what
        assert not rim_passes(good, bad) and not rim_passes(bad, good), what + ", in one eye"
    assert not rim_passes(good, good, rows=12), "half a globe"


def test_recording():
    name, duration = "auto_scale_capped", 2.0
    whole = {"name": name, "dt": 0.01, "settings": {"loop": 1}, "initial": {"scale": 1.0}, "steps": [{}] * 200}
    real = features.subprocess.run
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, name + ".json")

        def flown(code, written):
            """The recording left at path after a Blender that exits with code, having written that; whether it failed"""
            with open(path, "w") as f:
                f.write("the old one")

            def blender(command, env, **_):
                assert command.index("--python-exit-code") < command.index("--python")
                if written is not None:
                    with open(env["FEATURES_VECTOR"], "w") as f:
                        f.write(written)
                return subprocess.CompletedProcess(command, code, "", "")

            features.subprocess.run = blender
            try:
                with contextlib.redirect_stdout(io.StringIO()):
                    features.fly("scene", "plan", folder, path, name, "", duration, moved=True)
                failed = False
            except SystemExit as error:
                failed = "FEATURES FAIL" in str(error.code)
            finally:
                features.subprocess.run = real
            assert os.listdir(folder) == [name + ".json"], "something left beside it"
            with open(path) as f:
                return f.read(), failed

        for code, written, what in [(9, None, "a failed Blender"), (9, json.dumps(whole), "failed after writing"),
                                    (0, None, "nothing written"), (0, "{", "half a file"),
                                    (0, json.dumps(dict(whole, steps=[])), "no ticks"),
                                    (0, json.dumps(dict(whole, name="scale_up")), "another scenario's")]:
            assert flown(code, written) == ("the old one", True), what
        text, failed = flown(0, json.dumps(whole))
        assert not failed and json.loads(text) == dict(whole, moved=True)

        # A scenario that isn't one: said, before Blender or the scene are touched
        features.subprocess.run = lambda *_, **__: (_ for _ in ()).throw(AssertionError("Blender run"))
        argv, sys.argv = sys.argv, ["record", folder, "auto_scale_caped"]
        try:
            features.main()
            raise AssertionError("a misspelled scenario passed")
        except SystemExit as error:
            assert "auto_scale_caped" in str(error.code)
        finally:
            sys.argv, features.subprocess.run = argv, real


if __name__ == "__main__":
    test_rim()
    test_recording()
    print("the tools' checks: ok")
