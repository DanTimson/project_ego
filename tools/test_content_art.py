"""Synthetic checks for the local presentation boundary."""
import pytest

from tools import content_art as art


def test_union_refuses_silent_reassignment():
    previous = art.map_campaign_art.selection()
    current = art.map_campaign_art.selection()
    previous["ui"] = [{"id": "extra", "asset": "Example:one"}]
    docs = {"cx031-mapping.json": current, "cx032-mapping.json": previous}
    merged = art._selection(docs)
    assert art._slots(merged).items() == art._slots(current).items() | art._slots(previous).items()
    previous["ui"][0]["id"] = current["ui"][0]["id"]
    with pytest.raises(ValueError, match="assignment"):
        art._selection(docs)


def test_legacy_rejects_drift_and_symlink(tmp_path, monkeypatch):
    source = tmp_path / "art"
    source.mkdir()
    path = source / "mapping.json"
    path.write_text("{}")
    pins = {"art/mapping.json": art.bundle.sha256_file(path)}
    monkeypatch.setattr(art, "PINS", pins)
    monkeypatch.setenv("EGO_LEGACY_ART_ROOT", str(tmp_path))
    assert art.sources() == pins
    path.write_text('{"version": 2}')
    with pytest.raises(ValueError, match="identity"):
        art.sources()
    target = source.rename(tmp_path / "other")
    source.symlink_to(target, target_is_directory=True)
    with pytest.raises(ValueError, match="unsafe"):
        art.sources()
