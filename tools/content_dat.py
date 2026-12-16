"""Build local snapshot DAT indexes. Only for the inspected, pinned archives."""

from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

from tools import prepare_tactical_assets as tactical


# b52a3b4 writes paths from DAT names and does not check all writes. Never
# feed it unreviewed content; validate list before extraction, outputs after.
DAT = {
    "genesis-1.05.2": "ad71c50312de652f9dd776cb13246109f8c77dc4d4377c4f9a02b17bed8ece61",
    "nh-local-001": "ee98bbb76b4d399a42fb3063baa71bb1f6f03e7f2e5d8f1d7f7d873f34d2cdf6",
}
# Discovery covers every exported payload hash, including raw files for
# which a partial extractor write might otherwise go unnoticed.
DISCOVERY = {
    "genesis-1.05.2": "df8b9e49818f0b78984eba8a4ca25ce5be830b5f28ac22110422952969e05a82",
    "nh-local-001": "94e2a6200daf9373bb26b7ec459497a1e40bc3db4d1ec9be5676c2ff1208f481",
}
REVISION = "b52a3b4945e0b44cb23e9dfa27cd0c21d08e13a9"
SRC = "de79804a16d9a57192c1791d446bf7ce5a8ce504511465f03f08025b8eb261bd"
BUILD = ["g++", "-std=c++17", "-O2", "src/main.cpp", "-o", "eador_dat"]


def _hashes(root: Path) -> dict[str, str]:
    if ".." in root.parts or any(p.is_symlink() for p in reversed((root, *root.parents))):
        raise ValueError(f"unsafe directory: {root}")
    files = {}

    def visit(directory):
        for path in sorted(directory.iterdir()):
            if path.is_symlink():
                raise ValueError(f"unsafe symlink: {path}")
            if path.is_dir():
                visit(path)
            elif path.is_file():
                files[path.relative_to(root).as_posix()] = hashlib.sha256(path.read_bytes()).hexdigest()
            else:
                raise ValueError(f"unsafe file: {path}")

    visit(root)
    return files


def _digest(hashes: dict) -> str:
    return hashlib.sha256(json.dumps(hashes, sort_keys=True).encode()).hexdigest()


def sources(snapshot: str, source: Path) -> dict[str, str]:
    hashes = _hashes(source)
    if _digest(hashes) != DAT.get(snapshot):
        raise ValueError(f"unexpected DAT sources for {snapshot}: {_digest(hashes)}")
    return hashes


def _names(paths) -> dict[str, str]:
    names = {}
    seen = set()
    for path in paths:
        name = tactical.validate_archive_name(Path(path).stem)
        if Path(path).suffix.lower() != ".dat" or name.casefold() in seen:
            raise ValueError(f"invalid DAT or archive collision: {path}")
        seen.add(name.casefold())
        names[name] = path
    return names


def _run(command, cwd: Path) -> str:
    env = {**os.environ, "LC_ALL": "C"}
    if command[0] == BUILD[0] and "--version" not in command:
        env["TMPDIR"] = str(cwd.absolute())
    result = subprocess.run(command, cwd=cwd, capture_output=True, text=True, env=env)
    if result.returncode:
        raise ValueError(f"{command[0]} exited {result.returncode}: {result.stderr.strip()}")
    return result.stdout


def _grabber() -> Path:
    if not os.getenv("EGO_GRABBER_SOURCE"):
        raise ValueError("EGO_GRABBER_SOURCE required")
    return Path(os.environ["EGO_GRABBER_SOURCE"]).absolute()


def provenance() -> dict:
    hashes = _hashes(_grabber() / "src")
    if _digest(hashes) != SRC:
        raise ValueError(f"expected extractor source {REVISION}")
    return {"revision": REVISION, "source_files": hashes, "command": BUILD,
            "compiler": _run([BUILD[0], "--version"], Path.cwd()).splitlines()[0]}


def _listing(text: str) -> dict[str, str]:
    # Flat objects only in both snapshots. Preserve FOURCC spelling/spaces.
    objects = {}
    seen = set()
    for i, line in enumerate(text.splitlines()):
        match = re.fullmatch(rf"{i} type=([\w )]{{4}}) name=([\w .()\-]+) props=\d+", line)
        if not match or match[2].casefold() in seen or match[2] in (".", ".."):
            raise ValueError(f"unsafe, duplicate or unsupported object at {i}")
        seen.add(match[2].casefold())
        objects[match[2]] = match[1]
    return objects


def _extract(binary: Path, dat: Path, export: Path) -> tuple[dict, dict]:
    export.mkdir(parents=True)
    objects = _listing(_run([binary, "list", dat], export))
    # '.' is deliberate: no absolute root metadata in the manifest.
    _run([binary, "extract", dat, "."], export)
    files = _hashes(export)
    manifest = tactical.load_json(export / "manifest.json")
    if manifest.get("root") != ".":
        raise ValueError("unexpected manifest root")
    expected = {"manifest.json"}
    for entry in manifest["assets"]:
        name = entry["id"]
        if name not in objects:
            raise ValueError("unexpected object")
        if entry["type"] == "image":
            expected.add(f"images/{name}.bmp")
        else:
            expected.add(f"raw/{name}.{objects[name]}.bin")
    if files.keys() != expected or len(expected) != len(objects) + 1:
        raise ValueError("incomplete or unexpected exported files")
    return objects, files


def _describe(asset: dict, root: Path) -> dict:
    path = root / asset["path"]
    with path.open("rb") as stream:
        header = stream.read(64)
    info = {"size": path.stat().st_size, "signature": header[:8].hex(),
            "media_type": "application/octet-stream"}
    if asset["type"] == "image":
        dimensions = tactical.read_bmp_dimensions(path)
        if dimensions is None:
            raise ValueError(f"invalid BMP: {asset['key']}")
        info.update(media_type="image/bmp", width=dimensions[0], height=dimensions[1])
    elif header.startswith(b"OggS"):
        info.update(media_type="audio/ogg" if b"\x01vorbis" in header else "application/ogg")
    return info


def prepare(snapshot: str, source: Path, root: Path) -> dict:
    """Populate the caller's empty staging directory; never publish partial output."""
    if _hashes(root):
        raise ValueError("DAT staging directory not empty")
    hashes = sources(snapshot, source)
    names = _names(hashes)
    extractor = provenance()
    exports = [(name, root / "exports" / name) for name in sorted(names)]
    archives = {}
    objects = {}
    files = {}
    with tempfile.TemporaryDirectory(dir=root) as build:
        binary = Path(build).absolute() / "eador_dat"
        command = BUILD.copy()
        command[3] = str(_grabber() / command[3])
        _run(command, binary.parent)
        binary_hash = hashlib.sha256(binary.read_bytes()).hexdigest()
        for name, export in exports:
            path = names[name]
            try:
                objects[name], files[name] = _extract(binary, (source / path).absolute(), export)
            except (OSError, ValueError, KeyError, TypeError) as exc:
                raise ValueError(f"{snapshot}: {path}: {exc}") from exc
            archives[name] = {"path": path, "sha256": hashes[path], "objects": len(objects[name])}

    output = root / "index.json"
    runtime = tactical.build_index(exports, output)
    tactical.write_index(runtime, output)
    assets = []
    for asset in runtime["assets"]:
        name = asset["archive"]
        relative = Path(asset["path"]).relative_to("exports", name).as_posix()
        assets.append({**asset, **_describe(asset, root), "sha256": files[name][relative],
                       "fourcc": objects[name][asset["source_id"]]})
    discovery = {"snapshot": snapshot, "archives": archives, "assets": assets}
    tactical.write_index(discovery, root / "assets.json")
    if hashlib.sha256((root / "assets.json").read_bytes()).hexdigest() != DISCOVERY[snapshot]:
        raise ValueError(f"{snapshot}: extracted content differs from audited output")
    images = sum(asset["type"] == "image" for asset in assets)
    return {"extractor": extractor, "binary_sha256": binary_hash,
            "archives": len(names), "objects": len(assets), "images": images,
            "raw": len(assets) - images, "media": dict(Counter(x["media_type"] for x in assets))}
