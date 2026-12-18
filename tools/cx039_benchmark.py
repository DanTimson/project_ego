"""Sequential in-process samples; run with no workers/builds competing."""
import argparse
import json
from pathlib import Path
from statistics import median
import subprocess
import tempfile

from cx039_differential import LOCAL, ROOT, VERSION, digest, projects, run

PROGRAM = r"""extends SceneTree

func _initialize() -> void:
    var spec: Dictionary = JSON.parse_string(FileAccess.get_file_as_string("res://tests/scenarios/skirmish.json"))
    for n in [9, 24]:
        var field := Battlefield.new(n, n)
        var keys := field.tiles.keys()
        for i in keys.size():
            field.tile(keys[i]).move_cost = 1 + i % 3
        var goal: Vector2i = keys.back()
        for mode in MODES:
            if mode == "phase" and n != 9:
                continue
            var times := []
            for sweep in 8:
                var t := Time.get_ticks_usec()
                for i in (1 if mode == "phase" else 20):
                    if mode == "facade":
                        field.path(Vector2i.ZERO, goal)
                        field.reachable(Vector2i.ZERO, 12)
                    elif mode == "phase":
                        var session := ManualBattleSession.new(Scenario.new(spec))
                        var result := session.begin()
                        assert(result.ok)
                        CrimsonPolicy.run_phase(session)
                        session.end()
ADAPTER
                if sweep > 0:
                    times.append(Time.get_ticks_usec()-t)
            print("SAMPLES ", mode, n, " ", JSON.stringify(times))
    quit()
"""

ADAPTER = """                    else:
                        var data := field._projection()
                        var path := EgoGrid.path(data, Vector2i.ZERO, goal, false, -1)
                        var reach := EgoGrid.reachable(data, Vector2i.ZERO, 12, false)
                        assert(path.ok and reach.ok)"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    work = Path(tempfile.mkdtemp(dir=LOCAL, prefix="bench-"))
    measurements = {}

    def record(label, payload):
        samples = json.loads(payload)
        if len(samples) != 7 or min(samples) <= 0:
            raise ValueError(label)
        measurements[label] = dict(samples=samples, median=median(samples),
                                   min=min(samples), max=max(samples))

    direct = subprocess.check_output(["cargo", "run", "--locked", "--release", "--bin", "grid_time"],
                                     cwd=ROOT / "native/rust", text=True)
    for line in direct.splitlines():
        size, values = line.split(" ", 1)
        record("kernel" + size, values)
    for tag, root in projects(work):
        script = work / (tag + ".gd")
        modes = ["facade", "phase"]
        if tag == "candidate":
            modes.append("adapter")
        script.write_text(PROGRAM.replace("MODES", json.dumps(modes)).replace(
            "ADAPTER", ADAPTER if tag == "candidate" else ""))
        for line in run(root, "--script", script).splitlines():
            if line.startswith("SAMPLES "):
                _, name, values = line.split(" ", 2)
                record(tag + "_" + name, values)
    if len(measurements) != 10:
        raise RuntimeError("incomplete sweeps")
    report = dict(godot=VERSION, unit="us per 20 pairs or one phase", warmup=1,
                  skirmish=digest(ROOT / "tests/scenarios/skirmish.json"), results=measurements)
    args.output.write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
