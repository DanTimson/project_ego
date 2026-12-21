# Local content (mixed lineage only)

Use an isolated current-revision worktree, Python 3.12, g++ (C++17),
pytest and the configured Godot 4 (`GODOT_BIN`). Run from its root. This is not a
redistribution recipe. Never commit, upload or attach the sources, private logs,
query results or products. No downloads, implicit home lookup or shell edits.

## Inputs and preparation

Keep these launcher variables set for **all** operations, including queries.
Use absolute, link-free, read-only external paths. Only use the reviewed snapshots,
not untrusted inputs. Do not edit sources or run concurrent writers during use.

- Both: `EGO_GRABBER_SOURCE` = canonical b52a3b4 checkout containing `src/`.
- Genesis: `EGO_GENESIS_DAT_ARCHIVE`, `EGO_GENESIS_VAR_ARCHIVE` = pinned zip
  files; `EGO_GENESIS_DAT`, `EGO_GENESIS_VAR` = their respective **inner**
  dat and var directories (checked member for member); `EGO_LEGACY_ART_ROOT`
  = historical review root with original indexes, mappings, private conversion
  and sound manifest/payloads. Keep it intact; the original CX-035 handoff is
  available in Git (see [history](history/README.md)).
- NH: `EGO_NH_DAT` = exact recursive local DAT tree. No VAR, executable,
  established release number, pack, runtime mapping or gameplay support here.

```sh
python3 tools/content_prepare.py prepare --snapshot all
python3 tools/content_prepare.py verify --snapshot all
```

Preparation is optional when using a verified copied store. The owner keeps one
canonical prepared store at `.local/content/`, the identified NH store and
seal at `.local/cx036/`, and the eight-table pack at `packs/genesis/data/`.
Copy these into an isolated verification or execution checkout, including all
sibling seals. Source paths must be external to that checkout. Do not copy the
previous milestone's worktree or use its generated artifacts as canonical inputs.
The fixed-base CX-035 gate is historical; use current validation instructions
in [the subsystem guide](current/SUBSYSTEMS.md#validation-and-release).

CX-038 changed the POSIX executable mode handling in `tools/build_demo.py`,
which is a pinned Genesis generator. A pre-CX-038 Genesis seal is therefore
not valid against the new code even though generated content is unchanged.
Use the reproduced sealed Genesis snapshot from CX-038, or preserve the old
snapshot, seal and installed pack in a separate ignored backup and prepare
Genesis anew from the pinned external inputs. Verify the new seal; do not
edit the old manifest to suppress the mismatch. The CX-038 reproduction
record requires identical artifacts, summary and inputs except the expected
packager generator hash. NH was unaffected.

Use `--snapshot genesis-1.05.2` or `--snapshot nh-local-001` instead of `all`
to operate independently. Failure of either makes `all` fail. Each builds in a
fresh ignored staging tree. Relative paths below are under `.local/content/ID/`:

- `manifest.json`: pinned source identities and per-file hashes, generator and
  extractor provenance, categories, counts, exceptions, output SHA256 map.
  The sibling `ID.sha256` is written **last**. A missing or mismatched seal,
  changed input, missing/extra file or divergent installed pack invalidates it.
  Local checksums detect drift, not a malicious rewrite of both content and seal.
- `exports/ARCHIVE/`, `index.json` (runtime v1), `assets.json` (discovery).
  Recursive DAT relative path → exact basename stem, including Town children;
  reject collisions rather than rename. Object keys are `ARCHIVE:source_id`;
  always qualify by snapshot. Original names and types survive header inspection.
- Genesis `var/` is the reference view. `pack/` is the separate legacy eight-table
  serialization installed at `packs/genesis/data/`. `runtime/` is the presentation bundle.

Re-run prepare to independently rebuild and compare, **not** to overwrite.
Never run the engine against a failed publish. On collision, stale generator,
interruption or corruption retain the old outputs and logs for inspection and
use another clean isolated worktree. No external cleanup or migration is implicit.

## Bounded local discovery

```sh
q() { python3 tools/content_query.py --snapshot genesis-1.05.2 "$@"; }
q verify
q tables --limit 5 --offset 0
q schema CampDiff --limit 10
q record unit 0
q assets --archive Site --limit 3
q assets --search unicorn
q asset Site:053Unicorn
python3 tools/content_query.py --snapshot nh-local-001 assets --archive Site --limit 3
```

Each single query verifies the entire selected snapshot first. For related
lookups, batch up to 32 commands in one process with one full verification:

```sh
q batch --query "record unit 7" --query "schema spell" \
  --query "assets --archive Spells --limit 10"
```

The JSON `results` array follows query order. Each command uses the selected
snapshot and ordinary pagination rules; nested batches and snapshot overrides
are rejected. No persistent verification cache is used. Do not run concurrent
writers during a batch, just as for single queries. A failed lookup fails the
whole invocation without printing partial results. Use exact table stems,
slash-record indices (not opcodes), archive names and keys. Only substring
search ignores case. Lists default to 20 results (1–100, offset from zero).
`record names 1` is deliberately ambiguous; inspect the indicated offsets
locally, never pick the last by default. `schema` pages ordered preamble entries,
including sections and globals. `record` includes ordered entries and decoded
source, plus upgrade options and cumulative profiles for units. Treat repeated
fields and lexical values there as authoritative over flattened dictionaries.
The legacy inferred schema is a convenience, not strategic interpretation.

Only unit abilities, upgrade grants and upgrade opcodes have the reported
reference checks; see [namespaces](CONTENT_REFERENCE_MODEL.md). No inference of
eligibility, effects, prerequisites or release policy. Hooks remain hypotheses.

## Runtime selection and owner review

In a subshell after successful verification (use a native Godot with access to
these paths; Windows interop also needs path and environment translation):

```sh
export EGO_ASSET_ROOT="$PWD/.local/content/genesis-1.05.2/runtime"
export EGO_ASSET_INDEX="$EGO_ASSET_ROOT/index.json"
export EGO_ASSET_MAPPING="$EGO_ASSET_ROOT/mapping.json"
"$GODOT_BIN" --path "$PWD"
```

Repeat with `EGO_ASSET_MAPPING="$EGO_ASSET_ROOT/partial.json"` and then with both
index and mapping pointing at absent files. Check mapped controls, textures,
interaction sounds and fallback. To capture without writing inside the seal,
copy **only the new bundle** into a new ignored review directory:

```sh
review=$(mktemp -d "$PWD/.local/review.XXXXXXXX") || exit 1
cp -R "$EGO_ASSET_ROOT" "$review/bundle" || exit 1
EGO_ASSET_ROOT="$review/bundle" python3 tools/capture_castle_review.py \
  --asset-root "$review/bundle" --index-name index.json --mapping-name mapping.json
"$GODOT_BIN" --headless --path "$PWD" --script tools/capture_interaction.gd -- "$review" --rehearse
```

Review logs and rendered results locally. Gameplay interaction tones are synthetic;
original audio discovery is not a new game sound binding. Header checks cannot
prove complete decoding, presentation quality or audible playback.
