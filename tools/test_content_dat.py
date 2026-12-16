import json

import pytest

from tools import content_dat as dat


def test_recursive_pin_and_namespace(tmp_path, monkeypatch):
    town = tmp_path / "Town"
    town.mkdir()
    source = town / "Town1.dat"
    source.write_bytes(b"first")
    monkeypatch.setitem(dat.DAT, "fixture", dat._digest(dat._hashes(tmp_path)))
    assert dat._names(dat.sources("fixture", tmp_path)) == {"Town1": "Town/Town1.dat"}
    source.write_bytes(b"other")
    with pytest.raises(ValueError, match="unexpected DAT"):
        dat.sources("fixture", tmp_path)
    with pytest.raises(ValueError, match="collision"):
        dat._names(["Town/Town1.dat", "town1.DAT"])
    (tmp_path / "link").symlink_to(town)
    with pytest.raises(ValueError, match="symlink"):
        dat.sources("fixture", tmp_path)


def test_list_and_signature_not_suffix(tmp_path):
    assert dat._listing("0 type=)GG  name=A props=1") == {"A": ")GG "}
    with pytest.raises(ValueError, match="unsafe"):
        dat._listing("0 type=info name=../A props=1")
    asset = {"type": "raw", "path": "raw.bin"}
    (tmp_path / asset["path"]).write_bytes(b"OggS...\x01vorbis")
    assert dat._describe(asset, tmp_path)["media_type"] == "audio/ogg"


def test_manifest_must_cover_all_exports(tmp_path, monkeypatch):
    def run(command, cwd):
        if command[1] == "list":
            return "0 type=info name=A props=1"
        (cwd / "manifest.json").write_text(json.dumps({"root": ".", "assets": []}))

    monkeypatch.setattr(dat, "_run", run)
    with pytest.raises(ValueError, match="incomplete"):
        dat._extract("fake", "input", tmp_path / "exports")
