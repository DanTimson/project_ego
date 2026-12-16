"""Run from the isolated CX-035 worktree. Never installs or repairs content."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from tools import content_prepare as corpus

BASE = "1ddb3111b0cc3ba3678c45795ac69f852cc2b116"
COMMANDS = """python3 -m pytest -q
python3 oracle/test_fixtures_current.py
python3 tools/check_oracle_scope.py --base 1ddb311 --task docs/codex/tasks/CX-035.md
python3 tools/check_oracle_scope.py
python3 tools/check_deliberations.py
python3 tools/check_public_lineage.py
python3 oracle/test_repository_hygiene.py
python3 tools/check_generated_bindings.py
python3 tools/run_godot_tests.py
git diff --check""".splitlines()


def preflight(mode):
    corpus.require(Path.cwd() == corpus.ROOT, "run at repository root")
    os.environ["GIT_OPTIONAL_LOCKS"] = "0"
    revisions = subprocess.check_output(["git", "rev-parse", "HEAD", "main"], text=True)
    corpus.require(revisions.splitlines() == [BASE, BASE], "expected CX-035 frozen HEAD/main")
    corpus.require((corpus.ROOT / ".git").is_file(), "expected linked isolated worktree")
    corpus.no_links(corpus.PACK)
    corpus.no_links(corpus.STORE)
    corpus.no_links(corpus.ROOT / ".godot")
    for key in ("EGO_ASSET_INDEX", "EGO_ASSET_ROOT", "EGO_ASSET_MAPPING"):
        os.environ.pop(key, None)
    if mode == "portable":
        corpus.require(not corpus.PACK.exists(), "portable run requires fresh unprovisioned worktree")
    else:
        for snapshot in corpus.SNAPSHOTS:
            if mode == "sources":
                corpus.inputs(snapshot)
            else:
                corpus.verify(snapshot)
            print(snapshot, mode, "checked")
        runtime = corpus.STORE / corpus.GENESIS / "runtime"
        os.environ.update(EGO_ASSET_ROOT=str(runtime), EGO_ASSET_INDEX=str(runtime / "index.json"),
                          EGO_ASSET_MAPPING=str(runtime / "mapping.json"))
    print("Godot configured:", bool(shutil.which(os.getenv("GODOT_BIN", "godot-ci"))))
    print("isolated worktree, frozen base and mode checked:", mode)


def run(mode):
    failed = []
    commands = list(COMMANDS)
    if mode == "content":
        commands.append("python3 -m pytest -q -m requires_pack")
    for cmd in commands:
        print("+", cmd, flush=True)
        result = subprocess.run(cmd.split(), stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                text=True, errors="replace")
        print(result.stdout, end="")
        bad = bool(result.returncode)
        if mode == "content" and cmd.endswith("requires_pack"):
            bad |= " skipped" in result.stdout or " passed" not in result.stdout
        if mode == "content" and cmd.endswith("run_godot_tests.py"):
            bad |= ("PASS requires-pack dependency discovery" not in result.stdout
                    or " skip=0 fail=0" not in result.stdout)
        if bad:
            failed.append(cmd)
    print("failed checks:", failed)
    return int(bool(failed))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("portable", "sources", "content"))
    parser.add_argument("--preflight", action="store_true", help="check prerequisites only")
    args = parser.parse_args()
    try:
        preflight(args.mode)
        if args.preflight or args.mode == "sources":
            return 0
        (corpus.ROOT / ".local").mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=corpus.ROOT / ".local") as temp:
            os.environ["TMPDIR"] = temp
            return run(args.mode)
    except (ValueError, KeyError, OSError, subprocess.SubprocessError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    sys.exit(main())
