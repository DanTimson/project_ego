# Project EGO

Project EGO is an independent, data-driven reimplementation and extension
platform for **Eador: Genesis** combat, campaign and content systems. Genesis and native
rules are executable profiles. New Horizons profile/content identity and routing
exist, but New Horizons rules compatibility is incomplete and Scenario
construction deliberately rejects that profile.

The project is built around a deterministic rules core rather than around copied
original code or bundled game data. Mechanics are recovered from published
descriptions, controlled observation, extracted local data, and inspection of
the original executable, then restated as new specifications, tests, oracle
logic, and Rust/GDScript implementation.

See [docs/PROVENANCE_AND_DATA_POLICY.md](docs/PROVENANCE_AND_DATA_POLICY.md) for
the evidence and data policy.

## Current state

The accepted development baseline is CX-042, with Godot 4.8 presentation
and Rust ownership of tactical simulation, including combat rules, battle
state, command execution and tactical AI. GDScript retains content composition,
campaign, progression, presentation and native adapters.
Python is a selective oracle.

See [current coverage](docs/STATUS.md) for implemented and unresolved
compatibility boundaries, the [documentation index](docs/README.md) for
navigation, and the [subsystem guide](docs/current/SUBSYSTEMS.md) for entry
points. Native gameplay does not establish original-game compatibility.
Milestone 0.2 is a historical release, not the current development baseline.

## Quick start

The repository root is the Godot project root. The accepted CX-038 runtime is
`4.8.stable.official.6b1d9928d`. Set `GODOT_BIN` to that executable, not a
system default. Godot 4.3 remains the historical CX-037 rollback reference.

CX-039 requires the native extension before import, tests or launch. Install
Rust 1.100.1 via rustup (Linux x86_64; Windows export additionally needs
`x86_64-pc-windows-gnu` and `x86_64-w64-mingw32-gcc`). Rebuild after Rust edits.
See [native ownership and validation](docs/CX039_RUST_FOUNDATION.md).
Launch the menu or a direct development scene:

```sh
export GODOT_BIN=/absolute/path/to/Godot_v4.8-stable_linux.x86_64
python3 tools/build_native.py --source-root "$PWD" --target linux
"$GODOT_BIN" --version
"$GODOT_BIN" --headless --path . --import
"$GODOT_BIN" --path .
# Standalone hot-seat tactical scene:
"$GODOT_BIN" --path . game/tactical/tactical_main.tscn
# Latest province exploration and hero mode:
"$GODOT_BIN" --path . game/campaign/province_main.tscn
```

The menu path for the latest mode is Strategic Campaign → Campaign → Province
exploration & heroes. Earlier campaign modes remain selectable; see the
[subsystem guide](docs/current/SUBSYSTEMS.md#strategic-campaigns) for checkpoint
boundaries and [the latest accepted playthrough](docs/history/milestones/CX034_PLAYTHROUGH.md).

The public repository is designed to remain runnable without redistributing
original Eador assets. Committed project-owned fallback visuals support the
portable tactical/demo path; locally extracted content and assets can be used by
the separate local-content tier where supported. Milestone 0.2 release commands,
Windows-backed WSL staging, reproducible timestamps, the public/private pair
manifest and fresh-clone acceptance are documented in
[docs/DEMO_RELEASE.md](docs/DEMO_RELEASE.md).

Run the main validation suites:

```sh
python3 tools/run_godot_tests.py
python3 -m pytest -q
python3 tools/check_deliberations.py
```

Full pytest collects the fixture-currency and index-hygiene checks.
Their standalone entrypoints remain available for focused diagnostics; do not
run them twice in the common gate set.

Individual GDScript tests remain independently runnable, for example:

```sh
"$GODOT_BIN" --headless --script tests/test_damage.gd
```

Tests that require locally generated pack data are explicitly marked and skip
when that data is unavailable:

```sh
python3 -m pytest -q -m requires_pack
"$GODOT_BIN" --headless --script tests/test_scenario_requires_pack.gd
```

Original content remains untracked and is never copied into portable fixtures.

## Architecture

The dependency direction is strict:

```text
tools / local data
        ↓
      packs
        ↓
 oracle ↔ core
          ↓
         game

tests exercise oracle, core, and integration boundaries
```

`core/` must never reference `game/`. The Python oracle is a permanent selective
compatibility/reference layer, not a second full production runtime by default
(DELIB-0008).

Repository map:

- `core/` — GDScript content, campaign, progression and native simulation adapters.
- `native/rust/` — authoritative tactical simulation and Godot extension.
- `oracle/` — Python reference implementation, deterministic scenario machinery,
  and oracle tests.
- `tests/` — headless GDScript parity, integration, UI, and tactical-slice tests.
- `tools/` — offline extraction, build, validation, release, and governance
  utilities.
- `packs/` — Project EGO pack metadata, bindings, overrides, and ignored local
  generated data.
- `scenarios/` — deterministic scenario inputs.
- `game/` — Godot presentation, tactical UI, demo, and developer tools.
- `docs/` — architecture, formulas, evidence, status, governance, and research
  checkpoints.
- `evidence/` — repository-side research-support material that is permitted to
  remain in the mixed research/prototype lineage.
- `eador_runtime.h` — schema-versioned Ghidra import/evidence header for the
  inspected 32-bit executable.

See [docs/LAYOUT.md](docs/LAYOUT.md) for ownership and placement rules.

## Compatibility and evidence

Project EGO separates three things that are easy to conflate:

1. what the original executable or data demonstrably does;
2. what has been independently observed or verified;
3. what the current Project EGO architecture chooses to expose.

Binary evidence is version-specific. Candidate names remain provisional until
supported by data or localization, and unresolved behavior stays explicitly
open rather than being filled in from architectural convenience.

Useful references (see [the categorized documentation index](docs/README.md) for the full inventory):

- [Architecture](docs/ARCHITECTURE.md)
- [Current status](docs/STATUS.md)
- [Formula and ordering reference](docs/FORMULAS.md)
- [Open questions](docs/OPEN_QUESTIONS.md)
- [Playable tactical slice](docs/PLAYABLE_TACTICAL_SLICE.md)
- [Demo/release workflow](docs/DEMO_RELEASE.md)
- [Content reference model](docs/CONTENT_REFERENCE_MODEL.md)
- [Reverse-engineering checkpoint](docs/REVERSE_ENGINEERING.md)
- [Function map](docs/FUNCTION_MAP.csv)
- [Compatibility test matrix](docs/COMPATIBILITY_TEST_MATRIX.md)
- [Provenance and data policy](docs/PROVENANCE_AND_DATA_POLICY.md)
- [Agent/contributor rules](AGENTS.md)

## Data and redistribution policy

Project EGO does **not** redistribute original game executables, assets,
localization corpora, or bulk `.var` content. Extraction and conversion tooling
operates on a user's local installation.

The repository may contain independently written schemas, bindings, tests,
traces, behavioral specifications, and narrowly necessary synthetic fixtures.
Recovered executable behavior is evidence for compatibility, not permission to
copy original code.

The repository is currently the mixed research/prototype lineage described in
[docs/PUBLIC_LINEAGE_GATE.md](docs/PUBLIC_LINEAGE_GATE.md); a separate
community/public implementation lineage has not been triggered.
