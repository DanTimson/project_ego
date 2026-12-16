"""Genesis-only presentation closure, rebuilt from staged exports, not old copies."""
import json
import os
from pathlib import Path

from tools import build_demo as bundle
from tools import map_campaign_art

# Inspected CX-029/030/031/032 inputs. Fail closed even on a *valid* reassignment.
PINS = {
    "cx029-mapping.json": "13d2399a3c518bf51f3729d1152108b40bb44030c7de9dc3556d081c57de723c",
    "cx029-partial-mapping.json": "51d9ba71d84835c9e90e0b4ad66d532a7365599280781eb9b99912904c7343bc",
    "cx029-private/index.json": "151074e37ca9c8a326173908061e90a393fec68ab51c748aa44264fd058992b2",
    "cx029-private/mapping.json": "13d2399a3c518bf51f3729d1152108b40bb44030c7de9dc3556d081c57de723c",
    "cx030-sound/manifest.json": "4636a3d72c8b9c628dfb92c82bdc88944b58757c934dda085c7f409cfcf86f9f",
    "cx031-mapping.json": "92ad18f40fa2b095a83dbe210c4bc81fca9576e0313a541822e31bfdedf49482",
    "cx032-mapping.json": "b8eab072424c467da9123a4f5614fc5caacb373a214ca6266aad6aaaf7aa969b",
    "cx032-partial-mapping.json": "67ff973a7eb0f81d85350c4f976f2dcca7e6d6758ed095c1234b12b492e36268",
    "index.json": "2797e07df44eec1859a8cfb432eb54c32bc31c9693e1efb91b3c2cf45390cf70",
    "visual-index.json": "39b4b4b20e49a8ffabc9e59ea63d4ef30d910b71b4ae0175faa03e8255765015"
}
GENESIS_INDEX = "1f49bd2838a184c69e6b48b26e2bbcd2840cbe8b79ac4f7ec5e748569d7e4560"


def _regular(path: Path) -> Path:
    if ".." in path.parts or any(p.is_symlink() for p in (*reversed(path.parents), path)):
        raise ValueError(f"unsafe presentation path: {path}")
    if not path.is_file():
        raise ValueError(f"missing presentation input: {path}")
    return path


def _legacy():
    root = Path(os.environ.get("EGO_LEGACY_ART_ROOT", ""))
    if not root.is_absolute():
        raise ValueError("set EGO_LEGACY_ART_ROOT to the absolute historical art root")
    documents = {}
    for name, digest in PINS.items():
        source = _regular(root / name)
        if bundle.sha256_file(source) != digest:
            raise ValueError(f"historical presentation identity mismatch: {name}")
        documents[name] = bundle.load_json(source)
    return root, documents


def _references(documents):
    for name, doc in documents.items():
        # Never use the sound manifest's absolute root.
        for item in doc.get("assets", []):
            path = Path(name).parent / item["path"]
            key = item["key"] if "key" in item else "unit_sound:" + item["id"]
            yield path, key


def sources() -> dict[str, str]:
    root, documents = _legacy()
    hashes = PINS.copy()
    for path, _ in _references(documents):
        if path.as_posix() not in hashes:
            hashes[path.as_posix()] = bundle.sha256_file(_regular(root / path))
    return hashes


def _slots(mapping):
    bundle.mapping_references(mapping)
    slots = {}
    for category, section in mapping.items():
        if category != "version":
            groups = section if isinstance(section, dict) else {"": section}
            for group, rows in groups.items():
                for row in rows:
                    slots[category, group, row["id"]] = row["asset"]
    return slots


def _selection(documents):
    current = map_campaign_art.selection()
    if _slots(current) != _slots(documents["cx031-mapping.json"]):
        raise ValueError("map_campaign_art no longer matches CX-031")
    result = map_campaign_art.merge(documents["cx032-mapping.json"], current)
    slots = _slots(result)
    for name, mapping in documents.items():
        if name.endswith("mapping.json") and not _slots(mapping).items() <= slots.items():
            raise ValueError(f"assignment lost or changed: {name}")
    return result


def prepare(root: Path) -> dict:
    """Use only inside a fresh, unpublished Genesis staging tree."""
    legacy, docs = _legacy()
    if bundle.sha256_file(_regular(root / "index.json")) != GENESIS_INDEX:
        raise ValueError("presentation requires the audited Genesis index")
    for item in bundle.load_json(root / "index.json")["assets"]:
        _regular(root / item["path"])
    entries = bundle.load_source_index(root)
    checked = set()
    for relative, key in _references(docs):
        if (relative, key) in checked:
            continue
        old = _regular(legacy / relative)
        if key not in entries or bundle.sha256_file(old) != bundle.sha256_file(entries[key]["_source"]):
            raise ValueError(f"historical presentation payload differs from Genesis: {relative}")
        checked.add((relative, key))

    merged = _selection(docs)
    references = bundle.mapping_references(merged)
    visual = {item["key"] for item in docs["visual-index.json"]["assets"]}
    private = {item["key"] for item in docs["cx029-private/index.json"]["assets"]}
    if references - visual or private != bundle.mapping_references(docs["cx029-mapping.json"]):
        raise ValueError("historical visual coverage mismatch")

    runtime = root / "runtime"
    candidate = root / "merged-mapping.json"
    with candidate.open("x", encoding="utf-8") as file:
        json.dump(merged, file)
    try:
        bundle.prepare_minimal_asset_bundle(root, runtime, mapping_name=candidate.name)
    finally:
        candidate.unlink()
    with (runtime / "partial.json").open("x", encoding="utf-8") as file:
        json.dump(docs["cx032-partial-mapping.json"], file, indent=2, sort_keys=True)
        file.write("\n")
    return {"assignments": len(_slots(merged)), "images": len(references),
            "legacy_payloads": len(checked),
            "legacy_unit_sounds": len(docs["cx030-sound/manifest.json"]["assets"])}
