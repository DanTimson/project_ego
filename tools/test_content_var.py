import pytest

from tools import content_var as C
from tools.var import eador_var as E, options


def parse(path, text):
    path.write_bytes(text.replace("\n", "\r\n").encode("cp1251"))
    return E.parse(path)


@pytest.mark.parametrize("pair", ["a,1", "1,b", "-1,2", "1,-2", "1,2.0", "1,,3",
                                  "0,5", "1,0", "0,0;1,1", "1,2;", "3", ""])
def test_bad_pair(tmp_path, pair):
    with pytest.raises(ValueError):
        parse(tmp_path / "unit.var", f"/0\nLvl 01 upgrades: ({pair})")


def test_source_fold(tmp_path):
    levels = ["0,0"] * 17 + ["8,2;9,5", "9,4", "8,7"]
    unit = parse(tmp_path / "unit.var", "/2\nAbilityes:\nX: 9\nX: 8;\n" + "".join(
        f"Lvl {i:02} upgrades: ({pair})\t\n" for i, pair in enumerate(levels, 1)))
    upgrades = parse(tmp_path / "upg", "/8\nUpg Type: 7\n/9\nUpg Type: 7\nUpg Type: 7")
    catalog = parse(tmp_path / "catalog", "/1\nNumber: 7")
    schedules, stats = C.validate(unit, upgrades, catalog)
    assert schedules["2"]["options"][0]["grants"] == [(18, 2), (20, 7)]
    assert stats == dict(unit_abilities=2, upgrade_grants=4, total_weight=18,
                         upgrade_opcodes=3, unresolved=0)
    assert options.level_rows(unit.records[0], 1) == []
    assert C.runtime_payload(unit)["records"][0]["Lvl 20 upgrades"] == ["(8", "7)"]
    catalog.records.clear()
    with pytest.raises(ValueError, match="ability_num.Number"):
        C.validate(unit, upgrades, catalog)
    duplicate_catalog = parse(tmp_path / "catalog_duplicate",
        "/1\nNumber: 7\n/2\nNumber: 7")
    with pytest.raises(ValueError):
        C.validate(unit, upgrades, duplicate_catalog)
    empty_level = E.Record(index=1, fields={"Lvl 01 upgrades": []})
    with pytest.raises(ValueError):
        options.level_rows(empty_level, 1)
    upgrades.records.pop()
    with pytest.raises(ValueError, match="missing unit_upg"):
        options.schedules(unit, upgrades)


def test_order(tmp_path):
    source = "A (x,y)\nK: 1\nB (x)\nK: 2\n/1\nKey: (a,b); Key: (c,d);\n/1\n"
    table = parse(tmp_path / "toy", source)
    data = E.reference_payload(table)
    assert [g["kind"] for g in data["ordered_globals"]] == ["section", "field"] * 2
    assert [e["key"] for e in table.records[0].entries] == ["Key", "Key"]
    assert source == "".join(e["raw"] for e in data["ordered_globals"] + data["ordered_records"])
    with pytest.raises(ValueError, match="warning"):
        C.classify(table)
    prefix = parse(tmp_path / "prefix.var", "Quantity: 2\n/1\nName: A;\n/2\nName: B;")
    assert prefix.warnings
    assert C.classify(prefix) == prefix.warnings
