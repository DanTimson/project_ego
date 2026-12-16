"""Read a verified local snapshot. All names except substring search are exact."""
import argparse
import json
import shlex
from pathlib import Path
import sys

if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from tools.content_prepare import STORE, ROOT, SNAPSHOTS, require, verify, seal


def page(items, args):
    return {"total": len(items), "offset": args.offset,
            "results": items[args.offset:args.offset + args.limit]}


def record(table, index):
    matches = [i for i, row in enumerate(table["records"]) if row["index"] == index]
    require(matches, f"record not found: {index}")
    require(len(matches) == 1, f"ambiguous index {index}; record offsets: {matches[:20]}")
    i = matches[0]
    data = {"record": table["records"][i], "source": table["ordered_records"][i]}
    if str(index) in table.get("schedules", {}):
        data["schedule"] = table["schedules"][str(index)]
    return data


def lookup(args, manifest=None):
    snapshot = args.snapshot
    root = STORE / snapshot
    if manifest is None:
        manifest = verify(snapshot)
    summary = manifest["summary"]
    command = args.command
    if command == "verify":
        return {"verified_files": len(manifest["artifacts"]), "dat": summary["dat"],
                "tables": len(summary.get("var", {}).get("tables", {})),
                "missing": summary.get("missing", [])}
    if command in ("assets", "asset"):
        discovery = json.loads((root / "assets.json").read_bytes())
        assets = discovery["assets"]
        if command == "asset":
            hits = [a for a in assets if a["key"] == args.key]
            require(len(hits) == 1, f"expected one exact asset key; found {len(hits)}")
        elif args.archive is not None:
            require(args.archive in discovery["archives"], "unknown archive")
            hits = [a for a in assets if a["archive"] == args.archive]
        else:
            require(args.search.strip(), "empty search")
            hits = [a for a in assets if args.search.casefold() in a["key"].casefold()]
        result = page(sorted(hits, key=lambda a: a["key"]), args)
        result["archives"] = {a["archive"]: discovery["archives"][a["archive"]]
                              for a in result["results"]}
        result["limitations"] = "Signatures and headers only; not decoder validation."
        return result
    require("var" in summary, "DAT-only snapshot; VAR unavailable")
    info = summary["var"]
    tables = info["tables"]
    result = {"xref": info["xref"], "limitations": "Limited reference checks; not gameplay semantics."}
    if command == "tables":
        return {**result, **page([dict(table=name, **meta) for name, meta in sorted(tables.items())], args)}
    require(args.table in tables, "unknown table (use exact filename stem)")
    meta = tables[args.table]
    table = json.loads((root / meta["path"]).read_bytes())
    result.update(meta)
    if command == "schema":
        result.update(schema=table["schema"], declared_quantity=table["declared_quantity"],
                      globals=page(table["ordered_globals"], args))
    else:
        result.update(record(table, args.id))
    return result


def make_parser(*, batch_allowed=True):
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    if batch_allowed:
        parser.add_argument("--snapshot", required=True, choices=SNAPSHOTS)
    subs = parser.add_subparsers(dest="command", required=True)
    subs.add_parser("verify")
    asset = subs.add_parser("asset")
    asset.add_argument("key")
    asset.set_defaults(limit=1, offset=0)
    rec = subs.add_parser("record")
    rec.add_argument("table")
    rec.add_argument("id", type=int)
    schema = subs.add_parser("schema")
    schema.add_argument("table")
    assets = subs.add_parser("assets")
    mode = assets.add_mutually_exclusive_group(required=True)
    mode.add_argument("--archive")
    mode.add_argument("--search")
    for sub in (subs.add_parser("tables"), assets, schema):
        sub.add_argument("--limit", type=int, default=20)
        sub.add_argument("--offset", type=int, default=0)
    if batch_allowed:
        batch = subs.add_parser("batch")
        batch.add_argument("--query", action="append", required=True)
    return parser


def check_page(args, parser):
    if not (1 <= getattr(args, "limit", 1) <= 100 and getattr(args, "offset", 0) >= 0):
        parser.error("limit 1..100 and non-negative offset required")


def execute(args):
    if args.command != "batch":
        return lookup(args)
    require(1 <= len(args.query) <= 32, "batch requires 1..32 queries")
    parser = make_parser(batch_allowed=False)
    commands = []
    for query in args.query:
        item = parser.parse_args(shlex.split(query))
        check_page(item, parser)
        item.snapshot = args.snapshot
        commands.append(item)
    manifest = verify(args.snapshot)
    return {"results": [lookup(item, manifest) for item in commands]}


def main():
    parser = make_parser()
    args = parser.parse_args()
    check_page(args, parser)
    try:
        data = execute(args)
        data.update(snapshot=args.snapshot, root=str((STORE / args.snapshot).relative_to(ROOT)),
                    manifest_sha256=seal(args.snapshot).read_text().strip())
        print(json.dumps(data, sort_keys=True, ensure_ascii=False))
    except Exception as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()
