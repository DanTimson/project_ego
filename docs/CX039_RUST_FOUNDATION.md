# CX-039 — Rust simulation foundation

Implementation candidate against CX-038 `0791dddf1fd965e3075f6e0aa84463c1f1c8771b`.
DELIB-0009 changes ownership, not accepted behavior or compatibility evidence.

## Build and boundary

From the project root on Linux x86_64 with rustup Rust 1.100.1, install target
`x86_64-pc-windows-gnu` and `x86_64-w64-mingw32-gcc` for export. Use
`python3 tools/build_native.py --source-root "$PWD" --target all` (or `linux`
for local use) **before** `"$GODOT_BIN" --headless --import` on pinned Godot
4.8. The ignored target defaults to native/rust/target unless CARGO_TARGET_DIR
is set. Locked release builds atomically install checked ELF/PE libraries in
native/bin. Godot 0.5.6 api-4-7, minimal features, uses the CX-037 bridge ABI.
Only registration is unsafe. No alternate engine, callback or shared simulation
state. Rebuild if missing or mismatched; rollback is CX-038 plus its snapshot.

`EgoGrid.identity()` returns `ego_core/1`. Godot adapters take typed inputs;
fallible operations return `{ok,value}` or `{ok:false,error}`. Inspect these
tagged native replies for recoverable invalid input; the existing weighted
selection refusal contract is unchanged. The legacy typed GD search/draw
contracts cannot encode internal invariant failures: `NativeReply.require`
logs and deliberately terminates the process on refusal or malformed status
instead of permitting script unwinding to yield an empty array or zero.
Ordinary valid commands and no-route/zero-draw results are unaffected.
This is a transitional fail-stop boundary, not a general invalid-input
handling policy. Future command-owned result boundaries should propagate
recoverable failures without terminating the process.

Run `python3 tools/cx039_failure_gate.py` with the pinned GODOT_BIN after
native build/import. It checks valid results, helper refusals and actual
Battlefield/LegacyRng refusals in separate processes with core dumps disabled.
The `--helper-only` diagnostic is not a native facade gate pass.
Rust `ego_core` owns all search and draw arithmetic. Serde/serde_json are for
the bounded tooling protocol, not game calls. From native/rust try:

```sh
echo '{"op":"named","seed":42,"stream":"attack","bound":100}' | cargo run --locked --bin ego_query
```

One request (1 MiB maximum); strict fields, nonzero on errors. See ego_query.rs
for identity, path, reachable, named, legacy and weighted schemas. Response
cardinality bounded by input and tile limit, no recursive batch or unbounded runs.

## Domain and ownership

- Battlefield still clamps each dimension to at least one, owns tiles, hex
  geometry and occupants. One projection per ordinary call: packed signed i64
  records `[axial x, y, destination cost, occupied 0/1]`, keyed by actual tile
  Dictionary coordinates, i32 components with Vector2i neighbor wrapping. No
  stale cache. Limit 262144 unique tiles; reject negatives and checked sum
  overflow. Zero is impassable. `_BIG` (2^30) remains an exclusive sentinel.
  Stable heap by cost then push sequence, fixed six offsets, strict relaxation.
  At most six neighbor checks per settled vertex plus possible external origin.
  Paths exclude start, empty for absent endpoints, same endpoint or no route;
  negative limits unlimited. Blocked starts may leave; occupied goal allowed,
  impassable goal not. Reach includes even outside start first at zero, may
  enter from outside, and with negative budget returns only start. Return
  costs in first discovery order, not heap-pop or sorted order.
- Rng delegates to one EgoNamed per instance. UTF-8 FNV-1a, low 32 seed bits
  mixed with 2654435761, masked 31-bit LCG; bounds <=1 do not initialize or
  advance. Counts and streams are readable snapshot dictionaries. Existing
  overridden roll calls remain virtual. LegacyRng delegates to EgoLegacy with
  one shared CRT sequence per instance, decimal extension strictly above 30000,
  uint32 accumulation, original modulo bias. roll <=0 skips; below(1) consumes,
  below(0) skips. Epoch, map zero substitution (111), wrapping turn reseed and
  restore preserve the profile distinction. GD builds traces, maps indices to
  Variants and removes duplicates by value. Integer weights (including integral
  fixture floats) only; malformed/negative, zero total and overflow refused
  without advances. No new interpretation of unrecovered behavior. Limit 65536
  weights, 4096 named streams, 4096 UTF-8 bytes per name/epoch. Snapshot state
  masks to uint32; negative counts refused, advances checked against i64 max.
- GDScript retains Scenario, command validation, AI, replay, campaign,
  progression, content and UI. Existing O2 fixtures and permanent Python oracle
  remain independent and unchanged. Next consider an owned tactical command and
  observation boundary under separate contracts with replay and checkpoint
  differential gates before transferring authority; no parallel engine.

## Packaging and evidence

Tracked HEAD staging compiles both targets before cache validation. Strip,
remap source paths, fix epoch and suppress Windows linker timestamps; preserve
leak checks. Godot exports one `ego_gdext.dll` at ZIP root. Compare against
staged output and cache metadata, include in pair v2 inventory and identity.
Require actual fallback/private asset markers and `NATIVE_SMOKE PASS ego_core/1`
after production path, reachability, named and legacy vectors. Owner refresh
passed with only builder hash changed; old snapshot preserved.

`python3 tools/cx039_differential.py` using EGO_CX039_REFERENCE and GODOT_BIN:
seed 39009, 64 fields (including 9 and 24), 2048 path/reachable queries with
ordered keys/values and immutability checks, 6000 paired named/legacy steps
including UTF-8, snapshots and trace deltas. Real frozen and candidate 4.8
outputs identical across 7024 rows. Input SHA-256
`0e8d160019ac95ef307b0c50285b34da0efab98ee95ee05f0c3153d2d3a644b2`;
output `7666260e451f6cba20ee3e3be3b003318c6d850b7fac0064ab16efe5b58a0a09`.

`python3 tools/cx039_benchmark.py --output .local/cx039/benchmark.json`
ran alone: one warmup, seven samples, microseconds per 20 corner path + budget
12 reach pairs on cyclic costs 1–3, or one skirmish session including AI phase.
Kernel uses prebuilt grid, typed adapter shares one packed projection per pair,
facade projects twice to preserve live mutations. Raw samples in ignored JSON.

| route and side | median | min–max |
|---|---:|---:|
| kernel9 | 550 | 516–675 |
| kernel24 | 3138 | 2730–3615 |
| frozen_facade9 | 26055 | 25477–28727 |
| frozen_phase9 | 3812 | 3601–4464 |
| frozen_facade24 | 295779 | 280523–434364 |
| candidate_facade9 | 2639 | 2387–4756 |
| candidate_phase9 | 3077 | 2967–3972 |
| candidate_adapter9 | 1705 | 1622–2525 |
| candidate_facade24 | 20429 | 15855–23768 |
| candidate_adapter24 | 10399 | 9656–13039 |

Projection and crossing costs are material, especially at 24. Both full grid
facades improved over frozen sorts here. AI ranges overlap; no general game
speedup claim. Interactive movement, targeting, playback, save/resume and both
package launches remain independent owner review items.

## Executor handoff — REVIEW

Native fmt, strict Clippy, workspace tests and locked Linux/Windows builds
passed. Owner candidate gate passed including frozen comparison, oracle and
repository checks. Portable: Python 430 passed / 9 skipped, Godot 64 / 1.
With content: Python 437 / 2, Godot 65 / 0. Required-pack selection: one pass,
no skips. Two existing GDScript class-order lint findings, no increase.
Both Windows executable smokes passed in the owner disposable package gate;
both ZIPs carried a single identical DLL (SHA-256
`3f87e100c7d1b16a13ea6998f8f9ac2db2e4f44216358c2ef68582aaa0f1bede`).
These are review builds, not a release. Worker telemetry, recovery details and
commands are in the ignored `.local/cx039/state.md` ledger.

## Independent review and acceptance

Accepted 2026-12-19. The reviewer applied the exact 46-path executor patch
(SHA-256 `5dfe5c539bf49478cd0204c9ad8127e81226241539a852cbe6687f41d4b8845b`)
to the reconstructed CX-038 source, verified scope/frozen task and decision,
fixture identity, oracle scope, hygiene, public lineage and generated
bindings, and reviewed numerical state, heap order, typed projection,
differential driver and source-only packaging. The independent review found
a GDScript error-path defect: assertion unwinding could yield an empty array
or zero despite native refusal. The three-file reviewer correction
(SHA-256 `726c0f5c5163d69a70576e184518862523b98c3d6984dc9e22bf95da6751b8ba`)
introduces the explicitly documented fatal invariant boundary and isolated
failure gate, unchanged native kernels and unchanged content generator. The
reviewer independently reproduced the old continuation and confirmed corrected
helper success/refusal/malformed-reply behavior. Corrected scope: 47 paths.

The owner reran the corrected candidate gate, real native facade failure gate,
package gate, and benchmark in sequence. The reported final standing counts
were 430 passed/9 skipped portable Python and 437/2 with content, with eight
subtests and one pre-existing warning in each; Godot 64/1/0 and 65/0/0
passes/skips/failures respectively. The corrected package pair gate passed
actual Windows executable smokes and DLL identity. The owner reported
interactive behavior satisfactory. Review packages remain disposable, not
released. The final package pair produced the following SHA-256 values:

- public ZIP: `44adc8c0de8d48d9a9e7ebd33022f431ce7abed9a4616eb9c9bf96714062e6a0`
- private ZIP: `a67f71490e0ffe87b9c5724eb07eb61ef116dae745d51d8d3cfb9ed1267352c7`
- DLL (both ZIPs; also identical to executor and preceding owner build):
  `3f87e100c7d1b16a13ea6998f8f9ac2db2e4f44216358c2ef68582aaa0f1bede`

Owner repeat benchmark, same Godot build, workload and seven-sample method,
one warmup; microseconds per 20 pairs or one phase:

| route and side | median | min–max |
|---|---:|---:|
| kernel9 | 824 | 584–1314 |
| kernel24 | 3074 | 3015–5417 |
| frozen_facade9 | 28993 | 27751–30345 |
| frozen_phase9 | 4561 | 4305–7209 |
| frozen_facade24 | 320633 | 303242–373811 |
| candidate_facade9 | 2831 | 2593–3019 |
| candidate_phase9 | 3719 | 3328–4132 |
| candidate_adapter9 | 2098 | 1723–2164 |
| candidate_facade24 | 19599 | 17963–21522 |
| candidate_adapter24 | 12453 | 10542–13601 |

The repeated production facade speedups are about 10.24x (9x9) and 16.36x
(24x24), versus 9.87x and 14.48x in the initial run. The phase median fell
18.5% in the repeat; the initial phase ranges overlapped. These measured
workloads are not claims of whole-game acceleration. Projection cost
remains material and is a motivation for subsequent state-ownership
migration rather than a cross-language caching obligation.

Two independent DeepSeek V4 Flash high workers produced the grid and RNG
modules; root reviewed and integrated them. Nominal reported combined worker
cost was USD 0.023289102; root overhead was unavailable, so no total-cost or
causal harness-efficiency comparison is established. The owner intends
broader bounded DeepSeek workstream ownership, independent validation and
narrower Astra orchestration/review in CX-040. This is a prospective process
change, not a result of a controlled harness comparison.

DELIB-0009 remains approved; CX-039 transfers only the two stated runtime
responsibilities. The existing oracle and fixtures, other GDScript state
ownership, evidence boundaries and prepared source identity remain binding.
