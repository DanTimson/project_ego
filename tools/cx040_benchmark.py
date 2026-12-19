"""Sequential CX-040 frozen/candidate benchmark; no imports or source writes."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
from statistics import median
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
LOCAL = ROOT / ".local/cx040"
SCRIPT = ROOT / "tools/cx040_bench.gd"
VERSION = "4.8.stable.official.6b1d9928d"
ROUTES = [
    *(f"{route}{n}" for n in (9, 24)
      for route in ("facade", "approach", "mutable", "observation", "accessor")),
    "phase9",
    "activation",
]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def text_digest(value):
    return hashlib.sha256(value.encode()).hexdigest()


def run_godot(root, script, *args):
    godot = os.environ["GODOT_BIN"]
    result = subprocess.run(
        [godot, "--headless", "--script", str(script), "--", *map(str, args)],
        cwd=root, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        timeout=600)
    if result.returncode != 0 or "ERROR:" in result.stdout:
        raise RuntimeError(result.stdout[-3000:])
    return result.stdout


def scenario_source():
    for candidate in (ROOT / "tests/scenarios/skirmish.json",
                      ROOT / "scenarios/skirmish.json"):
        if candidate.is_file():
            return candidate
    raise RuntimeError("skirmish scenario not found")


def projection_structure(root):
    text = (root / "core/model/battlefield.gd").read_text()
    bodies = {}
    for name in ("path", "reachable"):
        match = re.search(rf"^func {name}\b.*?(?=^func |\Z)", text,
                          re.MULTILINE | re.DOTALL)
        bodies[name] = match.group(0) if match else ""
    return {
        "path_calls_projection": "_projection" in bodies["path"],
        "reachable_calls_projection": "_projection" in bodies["reachable"],
        "path_uses_egogrid": "EgoGrid" in bodies["path"],
        "reachable_uses_egogrid": "EgoGrid" in bodies["reachable"],
        "projection_defined": bool(re.search(r"^func _projection\b", text,
                                            re.MULTILINE)),
    }


def validate_payload(tag, payload):
    if payload.get("schema") != "cx040-godot-bench-1":
        raise RuntimeError(f"{tag}: bad schema")
    if not str(payload.get("godot", "")).startswith("4.8"):
        raise RuntimeError(f"{tag}: unexpected Godot {payload.get('godot')!r}")
    samples = payload.get("samples", {})
    signatures = payload.get("signatures", {})
    workload = payload.get("workload", {})
    if set(samples) != set(ROUTES) or set(signatures) != set(ROUTES):
        raise RuntimeError(f"{tag}: incomplete routes {sorted(samples)}")
    if set(workload) != set(ROUTES):
        raise RuntimeError(f"{tag}: incomplete workload metadata")
    for route in ROUTES:
        values = samples[route]
        if not isinstance(values, list) or len(values) != 7:
            raise RuntimeError(f"{tag}: {route} sample count")
        if any(type(v) is not int or v <= 0 for v in values):
            raise RuntimeError(f"{tag}: {route} invalid sample {values!r}")
        if not isinstance(signatures[route], str) or not signatures[route]:
            raise RuntimeError(f"{tag}: {route} empty signature")
    return samples, signatures, workload


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    control_env = os.environ.get("EGO_CX040_CONTROL")
    parser.add_argument("--control", type=Path,
                        default=Path(control_env) if control_env else None)
    parser.add_argument("--candidate", type=Path, default=ROOT)
    args = parser.parse_args()
    if args.control is None:
        raise RuntimeError("set EGO_CX040_CONTROL or pass --control")
    control = args.control.resolve()
    candidate = args.candidate.resolve()
    if control == candidate:
        raise RuntimeError("control and candidate must be distinct")
    godot = os.environ["GODOT_BIN"]
    version = subprocess.run([godot, "--version"], text=True,
                             stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                             timeout=60)
    if version.returncode or version.stdout.strip() != VERSION:
        raise RuntimeError(f"expected Godot {VERSION}: {version.stdout!r}")
    source = scenario_source()
    scenario_bytes = source.read_bytes()
    LOCAL.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(dir=LOCAL, prefix="bench-"))
    scenario = work / "skirmish.json"
    scenario.write_bytes(scenario_bytes)
    structure = {tag: projection_structure(root)
                 for tag, root in (("frozen", control),
                                   ("candidate", candidate))}
    if not (structure["frozen"]["path_calls_projection"]
            and structure["frozen"]["reachable_calls_projection"]):
        raise RuntimeError("control public search path does not project")
    if (structure["candidate"]["path_calls_projection"]
            or structure["candidate"]["reachable_calls_projection"]):
        raise RuntimeError("candidate public search path still projects")

    measured = {}
    for tag, prepared in (("frozen", control), ("candidate", candidate)):
        if not (prepared / "core/model/battlefield.gd").is_file():
            raise RuntimeError(f"{tag}: not a prepared project: {prepared}")
        output = work / f"{tag}.json"
        stdout = run_godot(prepared, SCRIPT, scenario, output)
        (work / f"{tag}.stdout").write_text(stdout)
        measured[tag] = json.loads(output.read_text())
    samples = {}
    signatures = {}
    workload = {}
    for tag in ("frozen", "candidate"):
        samples[tag], signatures[tag], workload[tag] = validate_payload(
            tag, measured[tag])
    if workload["frozen"] != workload["candidate"]:
        raise RuntimeError("workload metadata mismatch")
    for route in ROUTES:
        if signatures["frozen"][route] != signatures["candidate"][route]:
            raise RuntimeError(f"{route}: frozen/candidate result mismatch")

    results = {}
    for tag in ("frozen", "candidate"):
        for route in ROUTES:
            values = samples[tag][route]
            results[f"{tag}_{route}"] = {
                "samples": values,
                "median": median(values),
                "min": min(values),
                "max": max(values),
                "signature": signatures[tag][route],
            }
    report = {
        "schema": "cx040-benchmark-v1",
        "godot": VERSION,
        "unit": "microseconds per route workload",
        "warmup": 1,
        "samples_per_route": 7,
        "inputs": {
            "script_sha256": digest(SCRIPT),
            "scenario": str(source.relative_to(ROOT)),
            "scenario_sha256": hashlib.sha256(scenario_bytes).hexdigest(),
            "workload_sha256": text_digest(json.dumps(
                workload["frozen"], sort_keys=True)),
            "control": str(control),
            "candidate": str(candidate),
        },
        "structural": structure,
        "workload": workload["frozen"],
        "results": results,
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
