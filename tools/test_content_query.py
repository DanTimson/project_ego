"""Bounded batch discovery, using synthetic verified metadata only."""
from unittest.mock import Mock

import pytest
from tools import content_query as query


def args(*queries):
    return query.make_parser().parse_args([
        "--snapshot", query.SNAPSHOTS[0], "batch",
        *[value for item in queries for value in ("--query", item)],
    ])


def test_batch_one_verification(monkeypatch):
    manifest = {"summary": {"dat": {}, "var": {"tables": {}, "xref": {}}}, "artifacts": {}}
    verify = Mock(return_value=manifest)
    monkeypatch.setattr(query, "verify", verify)
    result = query.execute(args("verify", "tables --limit 3"))
    assert result["results"][0]["verified_files"] == 0
    assert result["results"][1]["total"] == 0
    verify.assert_called_once_with(query.SNAPSHOTS[0])
    query.execute(query.make_parser().parse_args(["--snapshot", query.SNAPSHOTS[0], "verify"]))
    assert verify.call_count == 2


@pytest.mark.parametrize("commands", [("batch --query verify",), ("tables --limit 101",),
    ("--snapshot nh-local-001 verify",), ("verify",) * 33])
def test_invalid_batch_before_verification(monkeypatch, commands):
    verify = Mock()
    monkeypatch.setattr(query, "verify", verify)
    with pytest.raises((SystemExit, ValueError)):
        query.execute(args(*commands))
    verify.assert_not_called()


def test_corruption_rejects_batch(monkeypatch):
    monkeypatch.setattr(query, "verify", Mock(side_effect=ValueError("corruption")))
    with pytest.raises(ValueError, match="corruption"):
        query.execute(args("verify", "tables"))
