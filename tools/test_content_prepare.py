"""Synthetic boundary tests; no installed snapshots required."""
import json
from zipfile import ZipFile

import pytest
from tools import content_prepare as prep, content_query as query


def test_exact_zip_tree(tmp_path):
    z = tmp_path / "input.zip"
    with ZipFile(z, "w") as archive:
        archive.writestr("var/f.var", b"ok")
    prep.check_zip(z, "var", {"f.var": prep.sha(b"ok")})
    for wrong in ({}, {"f.var": prep.sha(b"bad")}, {"other": prep.sha(b"ok")}):
        with pytest.raises(ValueError):
            prep.check_zip(z, "var", wrong)


def test_no_links(tmp_path):
    link = tmp_path / "alias"
    link.symlink_to(tmp_path)
    with pytest.raises(ValueError):
        prep.inventory(tmp_path)
    with pytest.raises(ValueError):
        prep.inventory(link / "other")


def test_seal(tmp_path, monkeypatch):
    monkeypatch.setattr(prep, "STORE", tmp_path)
    monkeypatch.setattr(prep, "inputs", lambda snapshot: {})
    root = tmp_path / prep.NH
    root.mkdir()
    payload = root / "assets.json"
    payload.write_text("{}")
    manifest = root / "manifest.json"
    manifest.write_text(json.dumps({"inputs": {}, "artifacts": prep.inventory(root)}))
    with pytest.raises(FileNotFoundError):
        prep.verify(prep.NH)
    prep.seal(prep.NH).write_text(prep.digest(manifest) + "\n")
    prep.verify(prep.NH)
    payload.write_text("[]")
    with pytest.raises(ValueError):
        prep.verify(prep.NH)
    payload.unlink()
    with pytest.raises(ValueError):
        prep.verify(prep.NH)
    manifest.write_text("{}")
    with pytest.raises(ValueError, match="manifest"):
        prep.verify(prep.NH)


def test_ambiguous():
    table = {"records": [{"index": 1}, {"index": 1}]}
    with pytest.raises(ValueError, match="ambiguous"):
        query.record(table, 1)
    with pytest.raises(ValueError, match="not found"):
        query.record(table, 2)
