"""Run the same input program against actual frozen and production facades."""
import hashlib
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
LOCAL = ROOT / ".local/cx039"
SEED = 39009
VERSION = "4.8.stable.official.6b1d9928d"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(root, *args):
    godot = os.environ["GODOT_BIN"]
    result = subprocess.run([godot, "--headless", *args], cwd=root, text=True,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=240)
    if result.returncode or "ERROR:" in result.stdout:
        raise RuntimeError(result.stdout[-3000:])
    return result.stdout


def projects(work):
    if run(ROOT, "--version").strip() != VERSION:
        raise RuntimeError("expected " + VERSION)
    frozen = work / "control"
    shutil.copytree(os.environ["EGO_CX039_REFERENCE"], frozen)
    if digest(frozen / "core/rng.gd") == digest(ROOT / "core/rng.gd"):
        raise RuntimeError("reference is not frozen")
    for tag, root in (("frozen", frozen), ("candidate", ROOT)):
        run(root, "--import")
        yield tag, root


def inputs():
    rng = random.Random(SEED)
    fields = []
    for i in range(64):
        size = [1, 3, 5, 9, 9, 12, 16, 24][i % 8]
        cells = [[rng.choice([0, 1, 1, 2, 4, 17]), rng.randrange(5) == 0]
                 for _ in range(size * size)]
        queries = [[rng.randrange(-1, size * size), rng.randrange(size * size),
                    rng.choice([-9, -1, 0, 1, 5, 20, 90, 1 << 30]), bool(rng.randrange(2))]
                   for _ in range(16)]
        fields.append([size, cells, queries])
    draws = [[rng.randrange(10), rng.randrange(5), rng.randrange(11)] for _ in range(6000)]
    return [fields, draws]


PROGRAM = r"""extends SceneTree
var output: FileAccess

func emit(row: Array) -> void:
    output.store_line(Marshalls.raw_to_base64(var_to_bytes(row)))

func observe(field: Battlefield) -> Array:
    var result := []
    for h in field.tiles:
        var t := field.tile(h)
        result.append([h, t.hex, t.move_cost, t.occupant])
    return result

func grids(fields: Array) -> void:
    for spec in fields:
        var field := Battlefield.new(spec[0], spec[0])
        var keys := field.tiles.keys()
        for i in keys.size():
            var t := field.tile(keys[i])
            t.move_cost = int(spec[1][i][0])
            if spec[1][i][1]:
                t.occupant = i
        var before := observe(field)
        for q in spec[2]:
            var start: Vector2i = keys[int(q[0])] if q[0] >= 0 else Vector2i.LEFT
            var path := field.path(start, keys[int(q[1])], q[3], int(q[2]))
            var reach := field.reachable(start, int(q[2]), q[3])
            emit([path, reach.keys(), reach.values()])
            assert(observe(field) == before)

func streams(draws: Array) -> void:
    var seeds := [0, 1, -8, 4294967295, 4294967297, 42]
    var names := [&"", &"combat", &"⚔山", &"атака", &"é"]
    var bounds := [-27, 0, 1, 2, 30000, 30001, 300009, 300010, 9999999, 4294967296, 9223372036854775807]
    for s in seeds.size():
        var named := Rng.new(seeds[s])
        var legacy := LegacyRng.new(seeds[s])
        legacy.enable_trace()
        var saved := legacy.snapshot()
        for i in 1000:
            var q: Array = draws[1000*s+i]
            var stream: StringName = names[int(q[1])]
            var bound: int = bounds[int(q[2])]
            var a := named.roll(bound, stream)
            var b: Variant
            var count := legacy.trace.size()
            match int(q[0]):
                0: legacy.seed_strategic_turn(bound, i)
                1: b = legacy.seed_map_generation(bound)
                2:
                    legacy.restore(saved)
                    b = legacy.next_u15()
                3:
                    saved = legacy.snapshot()
                    legacy.seed_with(bound, String(stream))
                4, 5: b = legacy.weighted([1, 2, 1, null], [7, 0, i, 30001 if i%2 else 1], true)
                6, 7: b = legacy.below(bound)
                _: b = legacy.roll(bound, stream)
            emit([a, named._streams, named.calls, b, legacy.snapshot(), legacy.trace.slice(count)])

func _initialize() -> void:
    var args := OS.get_cmdline_user_args()
    var corpus: Array = JSON.parse_string(FileAccess.get_file_as_string(args[0]))
    output = FileAccess.open(args[1], FileAccess.WRITE)
    grids(corpus[0])
    streams(corpus[1])
    output.close()
    quit()
"""


def main():
    work = Path(tempfile.mkdtemp(dir=LOCAL, prefix="diff-"))
    source = work / "driver.gd"
    source.write_text(PROGRAM)
    corpus = work / "inputs.json"
    corpus.write_text(json.dumps(inputs()))
    print(f"seed={SEED} queries=2048 rng operations>=12000 input={digest(corpus)} "
          f"driver={digest(source)} dir={work.name}")
    for tag, root in projects(work):
        output = work / tag
        run(root, "--script", source, "--", corpus, output)
        rows = output.read_bytes().splitlines()
        print(tag, len(rows), digest(output))
        if len(rows) != 7024:
            raise RuntimeError("incomplete results")
        if tag == "frozen":
            expected = rows
        else:
            for i, (a, b) in enumerate(zip(expected, rows, strict=True)):
                if a != b:
                    raise RuntimeError(f"different result at zero-based row {i}")


if __name__ == "__main__":
    main()
