"""Strict Genesis VAR discovery. Caller verifies archive identity and stages output."""

import json
from collections import defaultdict
from pathlib import Path

from tools.extract.build_pack import TABLES, runtime_payload
from tools.var import eador_var as E, options


def classify(table):
    if not table.warnings:
        return []
    ids = [r.index for r in table.records]
    q = table.declared
    allowed = []
    if (table.name in {"prefix.var", "Suffix.var", "credits.var"} and q
            and ids == list(range(1, q + 1))):
        allowed = ["Quantity="]  # one-based, no reserved zero
    elif table.name == "names.var" and q and ids == list(range(1, q + 1)) * 4:
        allowed = ["Quantity=", "record indices not monotonic", "duplicate record indices"]
    elif table.name == "landmark.var" and sorted(ids) == list(range(len(ids))):
        allowed = ["record indices not monotonic"]  # permutation, no duplicates
    for w in table.warnings:
        if not any(w.startswith(f"{table.name}: {kind}") for kind in allowed):
            raise ValueError(f"unexpected parser warning: {w}")
    return table.warnings


def validate(units, upgrades, descriptors):
    schedules = options.schedules(units, upgrades)
    numbers = {r.get("Number") for r in descriptors.records}
    if len(numbers) != len(descriptors.records) or any(type(n) is not int for n in numbers):
        raise ValueError("invalid or duplicate ability_num.Number")
    opcodes = refs = grants = weight = 0
    for record in upgrades.records:
        value = record.get("Upg Type")
        for opcode in value if isinstance(value, list) else [value]:
            if type(opcode) is not int or opcode not in numbers:
                raise ValueError(f"unit_upg /{record.index}: unknown ability_num.Number {opcode}")
            opcodes += 1
    targets = upgrades.by_index()
    for unit in units.records:
        if unit.get("Abilityes") != "":
            raise ValueError(f"unit /{unit.index}: invalid Abilityes marker")
        for _, uid in E.unit_ability_refs(unit):
            if uid not in targets:
                raise ValueError(f"unit /{unit.index}: missing ability unit_upg /{uid}")
            refs += 1
        # Independently fold source lines, not parsed values or schedule grants.
        expected = defaultdict(list)
        total = 0
        profile = []
        rows = [s.strip() for s in unit.raw.splitlines() if " upgrades:" in s]
        if len(rows) != options.MAX_LEVEL:
            raise ValueError(f"unit /{unit.index}: incomplete upgrade levels")
        for level, line in enumerate(rows, 1):
            key, _, raw = line.partition(":")
            if key != f"Lvl {level:02} upgrades":
                raise ValueError(f"unit /{unit.index}: unexpected level order")
            for pair in raw.strip().removesuffix(";").strip()[1:-1].split(";"):
                uid, w = map(int, pair.split(","))
                if uid:
                    expected[uid].append((level, w))
                    total += w
                    grants += 1
            profile.append(dict(level=level, distinct=len(expected), weight=total))
        weight += total
        schedule = schedules[str(unit.index)]
        actual = schedule["options"]
        if (schedule["profile"] != profile or len(actual) != len(expected)
                or {o["option"]: o["grants"] for o in actual} != expected
                or any(o["total_weight"] != sum(w for _, w in o["grants"]) for o in actual)):
            raise ValueError(f"unit /{unit.index}: schedule mismatch")
    return schedules, dict(unit_abilities=refs, upgrade_grants=grants, total_weight=weight,
                           upgrade_opcodes=opcodes, unresolved=0)


def prepare(source: Path, root: Path) -> dict:
    files = sorted(source.iterdir())
    names = {p.stem.casefold() for p in files}
    if len(files) != 59 or len(names) != len(files):
        raise ValueError("expected 59 distinct Genesis tables")
    tables = {}
    warnings = []
    for p in files:
        if p.is_symlink() or not p.is_file() or p.suffix != ".var":
            raise ValueError("unexpected VAR source entry")
        tables[p.stem] = table = E.parse(p)
        warnings.extend(classify(table))
    if set(TABLES) - tables.keys():
        raise ValueError("missing pack table")
    schedules, xref = validate(tables["unit"], tables["unit_upg"], tables["ability_num"])
    for folder in ("pack", "var"):
        (root / folder).mkdir()
    summary = {}
    for name, table in tables.items():
        payload = E.reference_payload(table)
        if name == "unit":
            payload["schedules"] = schedules
        path = f"var/{name}.json"
        summary[name] = dict(file=table.name, path=path, records=len(table.records),
                             warnings=table.warnings)
        with (root / path).open("x", encoding="utf-8") as out:
            json.dump(payload, out, ensure_ascii=False, allow_nan=False)
        if name in TABLES:
            with (root / "pack" / f"{name}.json").open("x", encoding="utf-8") as out:
                json.dump(runtime_payload(table), out, ensure_ascii=False, allow_nan=False)
    return dict(tables=summary, warnings=warnings, schedules=len(schedules), xref=xref)
