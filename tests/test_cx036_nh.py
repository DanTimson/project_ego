import pytest

from tools import cx036_nh as nh


def test_lexical_records_keep_order_and_ambiguity():
    preamble, first, second = nh.scan("x\n/7\nK: A:B\nK: -1\n/7")
    assert preamble == {"index": None, "entries": [{"line": 1, "raw": "x"}]}
    assert first["index"] == second["index"] == 7
    assert [e["value"] for e in first["entries"][1:]] == ["A:B", "-1"]


def test_schedule_length_order_and_duplicates():
    records = nh.scan("/1\nLvl 01 upgrades: (3,1;3,7)\nLvl 02 upgrades: (0,0)")[1:]
    assert nh.schedules(records, {3}) == []
    assert records[0]["upgrades"] == [
        {"level": 1, "line": 2, "pairs": [[3, 1], [3, 7]]},
        {"level": 2, "line": 3, "pairs": [[0, 0]]},
    ]


@pytest.mark.parametrize("tail", ["02 upgrades: (3;1)", "02 upgrades: (4,1)",
                                  "03 upgrades: (3,1)", "02 upgrades: (0,0;3,1)"])
def test_no_partial_schedule(tail):
    records = nh.scan("/1\nLvl 01 upgrades: (3,1)\nLvl " + tail)[1:]
    assert nh.schedules(records, {3}) == [1]
    assert records[0]["upgrades"] is None


def test_unregistered_source_refused():
    with pytest.raises(ValueError, match="unregistered"):
        nh.inputs("../elsewhere")


def test_object_name_checked_before_extraction(monkeypatch, tmp_path):
    commands = []

    def list_only(argv, cwd):
        commands.append(argv[1])
        return "0 type=DATA name=../escape props=0"

    monkeypatch.setattr(nh.dat, "_run", list_only)
    with pytest.raises(ValueError, match="unsafe"):
        nh.dat._extract("dummy", "example", tmp_path / "out")
    assert commands == ["list"]
