# CX-036 private document index

Use the launcher’s read-only EGO_GENESIS_DOCUMENTATION, EGO_NH_DOCUMENTATION
(ZIPs) and EGO_NH_DISTRIBUTION (directory). Every command checks both archives
and 41 Text hashes against [the pinned inventory](CX036_SOURCES.json). Keep
all results private, including query output. No browser, script execution,
asset extraction or version fallback.

```sh
python3 tools/reference_books.py prep
python3 tools/reference_books.py verify
python3 tools/reference_books.py query genesis-doc-1.05.1 eadoropedia/mechanics.html --anchor 1 --limit 20
python3 tools/reference_books.py query nh-doc-26.0620.f01 --search XP --limit 5
python3 tools/reference_books.py batch '[{"book":"nh-26.0620.f01","path":"Text/medal.txt","limit":2}]'
```

Find exact paths under `pages` in `.local/cx036/books/manifest.json`.
JSON results grouped by query: book, path, zero-based event index, one-based
source line, hierarchy (level and opening event), tag, value. Read surrounding
structure without search using `--offset` (matching events skipped). Section
runs from unique anchor to just before the next anchor, not necessarily a
whole topic. Search is case-insensitive within individual text events; markup
can split formulas. Up to 100 events/query, eight queries/batch, 128 KiB total.

HTML events preserve source order and explicit structure, not inferred closes,
layout or interactive filters. Heading levels use h1–h6 and treat niceheader as
level 1. Genesis/NH mechanics pages have 42/76 anchors; tips only in NH. Both
include heroes, abilities, units, upgrades, spells and medals with separate
`tables/` views. Treat mechanics and tips as likely editorial, tables as likely
generated and others as uncertain. Classification does not establish authority.
Documentation is STATED at most; applying Genesis 1.05.1 to 1.05.2 is provisional
(owner report). NH Text: 23,311 lines via Python splitlines; CP1251 assumed
(strict decode also for undeclared NH menu), no record boundaries inferred.

## Validation

First prep already present on resumption; verified before independent second
prep. Both verify runs returned 180 Genesis pages, 192 NH pages, 41 Text files,
manifest SHA-256 `442145dae7caca78b19782353b5761f26a0b9331b417727de2616caa4cc74242`.
Verify checks the local manifest and indexed files, not authenticated storage;
compare against independent prep to detect coordinated changes.

```sh
python3 -c "from tools import reference_books as b; b.BOOKS = b.BOOKS.with_name('books2'); b.main()" prep
python3 -c "from tools import reference_books as b; b.BOOKS = b.BOOKS.with_name('books2'); b.main()" verify
python3 -m pytest -q tests/test_reference_books.py
```

Three synthetic tests passed (structure, unsafe ZIP names, search and integrity).
Second verify command with `books_bad` replacing `books2` exited 1 with
`stale or corrupt` on a same-size copy of the first Genesis abilities index
(first byte changed, original manifest copied).
