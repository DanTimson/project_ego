"""Requires-pack discovery and provenance checks (not Python roster construction).

Fresh clones skip this declared tier because extracted pack tables are local.
Run explicitly with: python3 -m pytest -q -m requires_pack
"""
from __future__ import annotations

from pathlib import Path

import pytest

import content
import handlers

pytestmark = pytest.mark.requires_pack
ROOT = Path(__file__).parents[1]
PACK_DIR = ROOT / "packs" / "genesis"
TABLES = {"unit": "unit.json", "unit_upg": "unit_upg.json",
          "ability_num": "ability_num.json"}


def local_db():
    if not (PACK_DIR / "data" / "unit.json").is_file():
        pytest.skip(
            "requires-pack: packs/genesis/data is absent; generate it with "
            "python3 tools/extract/build_pack.py <path-to>/var genesis")
    registry = content.AbilityRegistry()
    handlers.register_all(registry)
    return content.ContentDb.load(
        "genesis", str(PACK_DIR), registry, TABLES, legacy_profile="genesis")


def test_local_pack_discovery_and_provenance():
    db = local_db()
    provenance = db.content_provenance()
    assert provenance["pack"] == "genesis"
    assert db.content_compatibility() == {
        "identity": "genesis", "source": "legacy_profile"}
    assert provenance["fingerprint"].startswith("sha256:")
    assert len(provenance["fingerprint"]) == 71
    # Same loaded snapshot must produce the same canonical fingerprint twice.
    assert db.content_provenance() == provenance

    assert db.pack.tables.get("unit"), "local unit table is empty or missing"
    assert db.index.ids("unit"), "local unit table exposes no canonical ids"
