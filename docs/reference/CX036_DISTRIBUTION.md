# Identified NH: private distribution discovery (CX-036 B)

Use the launcher’s absolute `EGO_NH_DISTRIBUTION`, `EGO_NH_DISTRIBUTION_ARCHIVE`
and `EGO_GRABBER_SOURCE` with g++ from the project root. Only reviewed sources:
`CX036_SOURCES.json` → `nh_distribution` (archive hash plus exact extracted
inventory: 63 VAR, 49 DAT, 41 Text, config and executable; latter metadata
only). No distribution unpacking or game execution. For another compatible,
reviewed snapshot, register a new safe literal ID in `tools.cx036_nh.REGISTRY`,
manifest filename, environment key and SHA-256 of the distribution object
(serialized as Python `json.dumps` with `sort_keys=True`, UTF-8). Review
layout, dialect and extractor safety independently first. Generator hashes
include this registry: keep previous seals unchanged, use a fresh isolated
workspace when changing tools. No CX-035 generator or bundle changes.

```sh
python3 -m tools.cx036_nh prepare nh-26.0620.f01
python3 -m tools.cx036_nh verify nh-26.0620.f01
python3 -m tools.cx036_nh prepare nh-26.0620.f01
python3 -m tools.cx036_nh verify nh-26.0620.f01
python3 -m tools.cx036_nh check-corruption nh-26.0620.f01
python3 -m pytest -q tests/test_cx036_nh.py
```

Under `.local/cx036/nh-26.0620.f01`, inspect `tables.json` for counts,
repeated fields and ambiguous slash numbers. `var/<stem>.json` contains a
preamble then ordered slash-number segments (`index`), each with ordered
entries including CP1251-decoded raw lines and one-based source lines. Colon
splits are lexical aids only. Do not select ambiguous records (`names`,
`names_woman`) by number alone or collapse repeated fields: e.g. 226 of 905
`unit_upg` records repeat both `Upg Type` and `Quantity`. Compared with
Genesis 1.05.2's 59 VAR stems, adds `hero_bonus`, `names_woman`,
`unit_subtype` and `yuplay`; 292 unit records vs 72.

`unit.upgrades` here means syntax, not mechanics. 291 records have 20
sequential levels each (measured, not imposed). Each level has ordered
semicolon-separated numeric pairs (upgrade index, weight); 33 rows repeat
an index. Retain the 20 lone zero-pair rows without inferring behavior.
Schedule null for `unit.var` /290: line 23583 level 07 has a semicolon
instead of a pair comma. Unsupported pending independent evidence on how
NH handles this; do not repair, truncate or infer a cap. No effect bindings,
rules profile or cross-snapshot aliases implied by these IDs.

`index.json` uses the tactical asset schema. `assets.json` includes archive
and object identity, hashes and media hints: 8,298 objects (7,499 BMP,
747 Ogg, 52 opaque). This is discovery, not a runtime mapping or proof
of decoding. The pinned extractor checks names via the existing DAT
wrapper before extraction. No asset identity selects gameplay.

Manifest SHA-256 `1ab2dc632590b00acb2169ad141d012bc0bceea2839fe8176aed5cc62ab12ff3`
(8,413 output hashes); assets SHA-256
`adaa1e2160908cdbee837d58bd43933dd6a61763da7077ba9236faba4ffae87c`.
First prepare interrupted after sealing; verified existing outputs before
fresh independent extraction. Identical seal, both verifies passed, modified
`var/unit.json` copy rejected, 8 targeted tests passed. Preparation warns
about multipart `relative_to` (deprecated, avoid Python 3.14).
