"""Build and seal immutable local reference snapshots. See docs/LOCAL_CONTENT.md."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
if __name__ == "__main__":
    sys.path.insert(0, str(ROOT))

STORE = ROOT / ".local/content"
PACK = ROOT / "packs/genesis/data"
GENESIS, NH = SNAPSHOTS = ("genesis-1.05.2", "nh-local-001")
ARCHIVES = {
    "GENESIS_DAT": "e61513053b1d8deb4228f56d8cff40a0f340045a3ae292a72c299c3d5d6a0a10",
    "GENESIS_VAR": "28560fa61212b49a34ef37142145451676fc658b05ed174c7e1de272f3089e3b",
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def no_links(path):
    require(path.is_absolute() and ".." not in path.parts, f"unsafe path: {path}")
    for component in (*reversed(path.parents), path):
        require(not component.is_symlink(), f"link not allowed: {component}")
    return path


def source(key):
    name = "EGO_" + key
    require(os.getenv(name), f"set {name} to the explicit local source")
    path = no_links(Path(os.environ[name]))
    require(not path.is_relative_to(ROOT) and not ROOT.is_relative_to(path),
            f"{name} overlaps the worktree")
    return path


def sha(data):
    return hashlib.sha256(data).hexdigest()


def digest(path):
    require(path.is_file(), f"missing or not a file: {path}")
    return sha(path.read_bytes())


def inventory(root):
    """Never take file paths from a manifest on faith. Enumerate without links."""
    no_links(root)
    files = {}
    def visit(directory):
        for path in sorted(directory.iterdir()):
            require(not path.is_symlink(), f"link not allowed: {path}")
            if path.is_dir():
                visit(path)
            else:
                files[path.relative_to(root).as_posix()] = digest(path)
    visit(root)
    return files


def compare(expected, actual, label):
    if expected != actual:
        bad = sorted(k for k in expected.keys() | actual.keys() if expected.get(k) != actual.get(k))
        raise ValueError(f"{label}: {len(bad)} missing, changed or unexpected; first: {bad[:3]}")


def check_zip(path, prefix, files):
    entries = {}
    with zipfile.ZipFile(path) as archive:
        for item in archive.infolist():
            if item.is_dir():
                continue
            name = item.filename
            require(name.startswith(prefix + "/") and name not in entries,
                    f"duplicate or unexpected zip member: {name}")
            entries[name] = sha(archive.read(item))
    compare({prefix + "/" + k: v for k, v in files.items()}, entries, prefix + " zip")


def inputs(snapshot):
    from tools import content_dat

    require(snapshot in SNAPSHOTS, "unknown snapshot")
    generators = ["content_prepare.py", "content_dat.py", "prepare_tactical_assets.py"]
    result = {"snapshot": snapshot}
    if snapshot == GENESIS:
        for key, pin in ARCHIVES.items():
            archive = source(key + "_ARCHIVE")
            require(digest(archive) == pin, f"wrong {key} archive identity")
            files = inventory(source(key))
            check_zip(archive, key.split("_")[-1].lower(), files)
            result[key] = {"archive": pin, "files": files}
        from tools import content_art
        source("LEGACY_ART_ROOT")
        result["legacy"] = content_art.sources()
        generators += ["build_demo.py", "content_var.py", "content_art.py", "map_campaign_art.py",
                       "var/eador_var.py", "var/options.py", "extract/build_pack.py"]
    else:
        result["NH_DAT"] = content_dat.sources(snapshot, source("NH_DAT"))
    source("GRABBER_SOURCE")
    result["extractor"] = content_dat.provenance()
    result["generators"] = {k: digest(no_links(ROOT / "tools" / k)) for k in generators}
    return result


def seal(snapshot):
    return no_links(STORE / (snapshot + ".sha256"))


def verify(snapshot):
    expected = inputs(snapshot)
    root = STORE / snapshot
    artifacts = inventory(root)
    checksum = artifacts.pop("manifest.json", None)
    require(checksum and seal(snapshot).read_text() == checksum + "\n",
            f"{snapshot}: incomplete or altered manifest")
    manifest = json.loads((root / "manifest.json").read_bytes())
    require(manifest["inputs"] == expected, f"{snapshot}: stale sources or generators")
    compare(manifest["artifacts"], artifacts, snapshot)
    if snapshot == GENESIS:
        compare(inventory(root / "pack"), inventory(PACK), "installed Genesis pack")
    return manifest


def prepare(snapshot):
    from tools import content_dat

    require(snapshot in SNAPSHOTS, "unknown snapshot")
    root = no_links(STORE / snapshot)
    existing = root.exists() or seal(snapshot).exists()
    if existing:
        verify(snapshot)
    elif snapshot == GENESIS:
        require(not no_links(PACK).exists(), "existing pack collision; will not overwrite")
    before = inputs(snapshot)
    STORE.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=STORE) as temp:
        stage = Path(temp) / snapshot
        stage.mkdir()
        origin = source("GENESIS_DAT" if snapshot == GENESIS else "NH_DAT")
        summary = {
            "dat": content_dat.prepare(snapshot, origin, stage),
            "exceptions": ["Three Site objects retained raw; decoding unresolved",
                           "Four malformed )GG labels retained; Ogg/Vorbis signature only"],
        }
        if snapshot == GENESIS:
            from tools import content_art, content_var
            summary["var"] = content_var.prepare(source("GENESIS_VAR"), stage)
            summary["art"] = content_art.prepare(stage)
            summary.update(release="1.05.2 target", available=["DAT", "VAR", "pack", "mapping"],
                           missing=["executable"])
        else:
            summary.update(release="unknown", available=["DAT"],
                           missing=["VAR", "executable", "pack", "mapping"])
        require(before == inputs(snapshot), "inputs changed during preparation")
        manifest = {"version": 1, "inputs": before, "summary": summary,
                    "artifacts": inventory(stage)}
        data = (json.dumps(manifest, sort_keys=True, indent=2) + "\n").encode()
        if existing:
            require(digest(root / "manifest.json") == sha(data), "non-reproducible rebuild")
        else:
            (stage / "manifest.json").write_bytes(data)
            stage.rename(root)
            if snapshot == GENESIS:
                install = Path(temp) / "install"
                shutil.copytree(root / "pack", install)
                install.rename(PACK)
            # Missing seal means incomplete even after an interrupted publish.
            with seal(snapshot).open("x") as out:
                out.write(sha(data) + "\n")
    return verify(snapshot)


def report(snapshot, manifest):
    return {"snapshot": snapshot, "manifest_sha256": seal(snapshot).read_text().strip(),
            "files": len(manifest["artifacts"]), "summary": manifest["summary"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("prepare", "verify"))
    parser.add_argument("--snapshot", required=True, choices=(*SNAPSHOTS, "all"))
    args = parser.parse_args()
    local = no_links(ROOT / ".local")
    local.mkdir(exist_ok=True)
    os.environ["TMPDIR"] = str(local)
    failed = False
    for snapshot in SNAPSHOTS if args.snapshot == "all" else (args.snapshot,):
        try:
            manifest = (prepare if args.command == "prepare" else verify)(snapshot)
            print(json.dumps(report(snapshot, manifest), sort_keys=True))
        except Exception as exc:
            print(f"{snapshot} {args.command} failed: {exc}", file=sys.stderr)
            failed = True
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
