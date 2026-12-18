"""Verify fatal legacy-facade refusals in disposable Godot subprocesses.

Default: also exercise real native grid/RNG refusals in the imported project.
--helper-only is a diagnostic on machines without the native library.
"""
import argparse
import os
from pathlib import Path
import resource
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
VERSION = "4.8.stable.official.6b1d9928d"
CONTINUED = "CX039_UNEXPECTED_CONTINUATION"
SUCCESS = "CX039_VALID_REPLY_PASS"
PREFIX = "ego_core/1 fatal native invariant: "

HELPER = '''extends SceneTree
const Reply = preload("res://native_reply.gd")

func path() -> Array[Vector2i]:
	return Reply.require({"ok": false, "error": "InvalidTile"})

func draw() -> int:
	return Reply.require({"ok": false, "error": "Overflow"})

func _initialize() -> void:
	match OS.get_cmdline_user_args()[0]:
		"success":
			if Reply.require({"ok": true, "value": 0}) != 0:
				quit(2)
				return
			print("CX039_VALID_REPLY_PASS")
			quit()
			return
		"path":
			print(path())
		"draw":
			print(draw())
		"malformed":
			print(Reply.require({"ok": true}))
	print("CX039_UNEXPECTED_CONTINUATION")
	quit()
'''

NATIVE = '''extends SceneTree

func _initialize() -> void:
	match OS.get_cmdline_user_args()[0]:
		"success":
			var field := Battlefield.new(2, 1)
			if field.path(Vector2i.ZERO, Vector2i.RIGHT) != [Vector2i.RIGHT] or LegacyRng.new(1).roll(2) != 1:
				quit(2)
				return
			print("CX039_VALID_REPLY_PASS")
			quit()
			return
		"path":
			var field := Battlefield.new(2, 1)
			field.tile(Vector2i.RIGHT).move_cost = -1
			var reply := EgoGrid.path(field._projection(), Vector2i.ZERO, Vector2i.RIGHT, false, -1)
			if reply.ok or reply.error != "InvalidTile":
				quit(2)
				return
			print(field.path(Vector2i.ZERO, Vector2i.RIGHT))
		"draw":
			var rng := LegacyRng.new(1)
			rng.restore({"state": 1, "calls": 9223372036854775807, "epoch": "review"})
			var reply := rng._native.below(2)
			if reply.ok or reply.error != "Overflow" or rng.calls != 9223372036854775807:
				quit(2)
				return
			print(rng.roll(2))
	print("CX039_UNEXPECTED_CONTINUATION")
	quit()
'''


def no_core_dump():
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))


def run_case(godot, root, script, case, expected=None):
    command = [godot, "--headless", "--disable-crash-handler", "--path", str(root),
               "--script", str(script), "--", case]
    result = subprocess.run(command, cwd=root, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True, errors="replace",
                            timeout=30, preexec_fn=no_core_dump)
    output = result.stdout
    if expected is None:
        ok = result.returncode == 0 and SUCCESS in output and "ERROR:" not in output
    else:
        ok = (result.returncode != 0 and PREFIX + expected in output
              and CONTINUED not in output)
    if not ok:
        raise RuntimeError(f"{case}: exit={result.returncode}\n{output}")
    print(f"PASS: {root.name}/{case} (exit {result.returncode})")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--helper-only", action="store_true")
    args = parser.parse_args()
    godot = os.environ.get("GODOT_BIN", "")
    if not godot or subprocess.check_output([godot, "--version"], text=True).strip() != VERSION:
        raise SystemExit("Set GODOT_BIN to pinned native Godot 4.8")
    # Keep crash probes away from the real project and its normal import/test script discovery.
    with tempfile.TemporaryDirectory(prefix="cx039-refusal-") as tmp:
        work = Path(tmp)
        helper = work / "helper"
        helper.mkdir()
        (helper / "project.godot").write_text("config_version=5\n")
        (helper / "native_reply.gd").write_bytes((ROOT / "core/native/native_reply.gd").read_bytes())
        script = helper / "probe.gd"
        script.write_text(HELPER)
        for case, expected in (("success", None), ("path", "InvalidTile"),
                               ("draw", "Overflow"), ("malformed", "malformed reply")):
            run_case(godot, helper, script, case, expected)
        if args.helper_only:
            print("PASS helper-only diagnostic; native facade gate NOT run")
            return
        script = work / "native_probe.gd"
        script.write_text(NATIVE)
        for case, expected in (("success", None), ("path", "InvalidTile"), ("draw", "Overflow")):
            run_case(godot, ROOT, script, case, expected)
    print("PASS: CX-039 fatal-refusal gate (helper and actual native facades)")


if __name__ == "__main__":
    main()
