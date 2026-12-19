# CX-040 — Native tactical state review

Candidate against CX-039 `9411ce86cb0e4c1cc205a44a0e09f0a1fc2f1445`, under DELIB-0009. This changes runtime ownership, not gameplay design, oracle scope, evidence or original-game compatibility. Rollback is the accepted CX-039 sources and matched library, not a runtime switch. Use the existing [native build procedure](CX039_RUST_FOUNDATION.md) before import; no new dependencies or lock changes.

## Ownership and access contracts

| Scope | Native owner | GD responsibilities |
|---|---|---|
| Field | `Spatial` / `EgoSpatial`: ordered grid, terrain IDs, movement and stamina costs, occupancy tokens, search, geometry and planning | Battlefield, stable Tile proxies, axial/offset conversion and display helpers, token → Variant references |
| Unit | `Activation` / `EgoActivation`: remaining movement, steps, spent, stamina, forced rest, resting, ammo, limiter and transitions | Combatant properties, live definition, life, statuses, flags, resolved modifier and restriction inputs, formatting ordered report facts as Trace |
| Phase | `Schedule` / `EgoSchedule` and `EgoSidePass`: round, active side ID, pass flags, selection, initiative/ties, refresh and exhaustion | Side membership and identity, current living and speed inputs in roster order, RoundLoop logging and Scenario upkeep |
| Command | `command` / `EgoCommand`: ordered preflight and refusal codes, target, range/ammo, planning, move/approach and rest commit | Resolve names, membership, restrictions and action recipe inputs; format messages; invoke phase transition, strikes and effects |

* `tiles` is a read-only ordered dictionary. Mutate proxies, `place` or `remove_occupant`, not topology. Dimensions at construction define topology (minimum 1, maximum 262144 cells); changing exposed metadata does not rebuild it. A proxy uses its original key even if `hex` metadata changes. Tile and registry references keep native storage usable without retaining the parent field. Token zero means empty, not occupant integer zero. Equality is resolved against live Variants and native location order selects the first match, including null. Search directly reads the grid. `_projection` and stateless `EgoGrid` are diagnostics only. Negative movement costs still fail at search. Oversize radii are clipped to field bounds for enumeration.
* `ActionPoints` receives freshly resolved signed speed contributions, capability decisions and stamina suppression from existing providers. No provider cache. Activation reports carry ordered facts, not localized strings. Extra turns retain limiters, true rounds clear them. Duplicate grants share one staged activation per identity. Limiter membership uses StringName source keys; the native bridge owns the live Dictionary so external indexed writes and retained references are real. Core operations use transient ordered keys, not a second persistent copy. Direct field writes from damage, stamina, replacement, campaign and standalone setup are not interpreted as new rule transitions.
* Use distinct sides and units, two sides for normal battles; native packing bounds are 64 sides and 4096 units. Side IDs are values, not indexes. Phase planning determines whether refresh inputs are needed. The commit path rechecks live state and stages refreshes using the actual activation operation before publishing. Pass and automatic exhaustion are different triggers; neither introduces an additional status clock.
* GD resolves instance keys to the actual handles and supplies identity relationships. Tagged replies distinguish failure from ordinary refusal, no route and empty results. Live movement replans, checks the token, stages the checked resource update, then relocates before infallible resource assignment. Already-adjacent approach skips movement. Non-movement attack effects are not part of this transaction. Charge remains at command entry. Legacy invariant failures use `NativeReply.require`; downstream fatal lifecycle errors retain halt semantics. No query advances RNG or publishes observations.
* Inputs are signed integers, not a new unsigned domain. Direct resource helpers retain signed arithmetic (including negative deltas or caps); they are not user command validators. Normal command costs come from the grid. Operations reject checked overflow without partial mutation. Limiter operations check source length when used (4096 UTF-8 bytes); ignored sources have no such effect. Malformed bridge packets, overflow and impossible schedules are rejection tests, not frozen gameplay comparisons.

Damage, Pipeline, modifier semantics, auras, death/replacement, action execution, RNG streams, progression, campaign, AI and UI stay at their previous boundaries. Scenario preserves logs, ordered observations, facts and replay; the public ManualBattleSession, injected RNGs, checkpoints and presentation contracts do not change. No Python oracle expansion.

## Validation

Godot `4.8.stable.official.6b1d9928d`, Rust 1.100.1, godot 0.5.6 api-4-7. The owner native and candidate paths passed: locked fmt/clippy/tests, Linux and Windows builds, unchanged CX-039 differential (7024 rows) and fatal-refusal gate. Portable Python 430 pass/9 skip, GD 69/1; content Python 437/2, GD 70/0; requires-pack 1 passed. Relative to the prepared baseline that adds five GD tests with unchanged skips. Inherited lint debt remains; no increase by file/rule. The demo checks native spatial, unit and round operations before printing the smoke marker. Package acceptance requires the owner package driver against this exact inventory; its result is recorded in the execution ledger, not inferred from a local run. Owner interactive acceptance remains separate.

`python3 tools/cx040_differential.py --output .local/cx040/differential.json` uses the prepared `EGO_CX040_CONTROL` and the candidate. Exact ordered outputs matched: spatial 4962, activation 4488, round 1168 and command 2186. Inputs, raw outputs and commands (including seeds) are retained under the ignored differential run directory. Both profiles include live accepted and refused commands, query checks, RNG consumption, observations, logs and facts. Replay checks do not inflate counts. Normal end_phase is unconditional in a running battle; construction/halt guards are distinct. Malformed search cases use safe diagnostic replies or isolated fail-stop execution, not substitute expected values. Independent counterexamples include multi-unit late overflow, rejected relocation, proxy lifetime and isolation.

## Matched performance

`python3 tools/cx040_benchmark.py --output .local/cx040/benchmark.json` with no other workers or builds. One warmup, seven samples per workload. Medians in microseconds per workload; ratio is candidate/frozen (lower is better). See the ignored report for raw samples, ranges, input hashes and signatures.

| Workload | Frozen µs | Candidate µs | Ratio |
|---|---:|---:|---:|
| accessor24 | 16319 | 18256 | 1.12 |
| accessor9 | 1984 | 2313 | 1.17 |
| activation | 2733 | 6693 | 2.45 |
| approach24 | 65648 | 7791 | 0.12 |
| approach9 | 5929 | 2457 | 0.41 |
| facade24 | 25451 | 2815 | 0.11 |
| facade9 | 2737 | 734 | 0.27 |
| mutable24 | 474 | 932 | 1.97 |
| mutable9 | 437 | 824 | 1.89 |
| observation24 | 8435 | 15774 | 1.87 |
| observation9 | 871 | 1715 | 1.97 |
| phase9 | 3637 | 5667 | 1.56 |

Search and approach avoid repeated whole-field projection. The trade-off is real: individual reads and mutations cross the language boundary, and the packed observation workload still reads public tile fields before packing. Activation includes provider inputs, staging, checked replies and trace construction. The complete AI phase includes those costs too. These measurements do not isolate their individual contributions or demonstrate a whole-game speedup. Profile bulk observation and phase input transfer before any further optimization. No threshold or workload adjustment was made.

## Execution and review trail

A froze interfaces, access inventory and dependency order. B spatial and C activation ran separately alongside independent F comparison. D scheduling and command consumed those interfaces; timing used frozen public APIs. E integrated registration and smoke after comparator review. F boundaries independently exercised the combined interfaces. The first owner comparison caught 1010 activation differences: direct writes were lost in a snapshot. C retry `limiter` restored compatibility. E retry `seam` eliminated the reconciliation mirror and addressed stale dictionary aliases at phase commit. No fixture or comparator relaxation. The initial daemon restart required reconstructing the comparator's last edits from the persisted worker record; its completed run was not dispatched twice.

Ten isolated `deepseek/deepseek-v4-flash` high sessions, at most three concurrent. Root `openai-codex/gpt-6.3-astra` (high requested; actual effort not separately metered) owned architecture, review and acceptance. Reported message usage sums, not invoices; cached reads separate, elapsed seconds span first to last assistant event and include interruptions. Root totals include the earlier checkpoint and exclude final handoff/gate reporting. Costs and token counts are provider-specific; no efficiency comparison inferred. Private ledger: `.local/cx040/ledger.jsonl`, summary `state.md`, capsules and worker handoffs under `capsules/`.

| Session | Child ID | s | Input | Cached read | Output | Tools | USD |
|---|---|---:|---:|---:|---:|---:|---:|
| spatial | sub-51ef78e4 | 468 | 84244 | 7521536 | 76190 | 71 | 0.08092 |
| activation | sub-56a0bf87 | 620 | 120931 | 9972864 | 80339 | 75 | 0.09626 |
| comparison | sub-abe87491 | 629 | 129019 | 12618496 | 107491 | 99 | 0.1217 |
| schedule | sub-03e164ea | 629 | 106261 | 10494976 | 104930 | 76 | 0.11038 |
| command | sub-9769c0a8 | 643 | 102313 | 11094784 | 97719 | 83 | 0.10726 |
| timing | sub-c6cbf8d1 | 411 | 83894 | 5044480 | 85836 | 43 | 0.07922 |
| integration | sub-dda318e3 | 460 | 94689 | 6572672 | 47630 | 70 | 0.0625 |
| vectors | sub-5cf1fb8a | 300 | 95194 | 4143232 | 52760 | 46 | 0.05836 |
| limiter | sub-c4d5d49d | 460 | 92428 | 7911424 | 61391 | 72 | 0.07443 |
| seam | sub-f6ccbfbb | 350 | 120666 | 5857024 | 40983 | 54 | 0.06026 |
| root | root | 38397 | 1013633 | 3108198 | 23271 | 54 | 7.32039 |

## Corrective review — R1–R4

Sessions 11–12 (DeepSeek Flash high): `reproduce` added a separate exact comparison; `correct` implemented the corrections. The 48 additional rows exposed 28 pre-correction differences against CX-039:

| Boundary | Differences | Correction |
|---|---:|---|
| R1 | 6 | Explicit moves and approaches retain effective semantics and the flag fallback. |
| R2 | 4 | Evaluate the existing aura provider at the planned destination, without publishing a move before native commit. |
| R3 | 8 | Update the live limiter dictionary in place, retaining values, key order and references; explicit marks set true. |
| R4 | 10 | Native early checks and capability refusal precede operation-specific parsing. |

Malformed elements probe early refusals. Eligible controls use malformed outer shapes because CX-039 itself errors converting unsupported elements. The original four comparisons are unchanged. Timings and usage above are the pre-correction review snapshot. The matched rerun, final gate records and prior artifacts are in `.local/cx040/` (`benchmark.json`, `ledger.jsonl`, `pre-corrections/`). All 12 worker sessions are accounted for.

## Independent review and acceptance

Owner acceptance: 2026-12-19, following independent source review of the
corrected candidate and satisfactory interactive review. The reviewed patch
SHA-256 was `a2eb60bf1ad51f16e3b35b8b8e3de01efe0749ac661446c3fe314d2e6faa39d9`.
Owner-repeated candidate, benchmark and disposable package gates passed.
Portable Python 430 passed / 9 skipped, Godot 69/1; content Python 437/2,
Godot 70/0; requires-pack 1 passed. All 12,804 original differential rows
and 48 corrective rows matched the frozen control. The corrective row
SHA-256 was `e36d3100ee10888c942b986b2fcf26d6c911442dbf33f1e45c303c086228bf45`
for both sides. All twelve benchmark output signatures matched. Both review
ZIPs contained the same Windows DLL, SHA-256
`814725a34a1188df22f7d57057994fd6a6679e6dd086e7a12dcb931fb44485de`.
No release or expanded original-game compatibility is claimed.

Final owner benchmark medians (microseconds per workload): path/reach 24x24
21659 -> 2971, approach 24x24 33719 -> 6471, activation 3679 -> 5991, complete
AI phase 3806 -> 6475. These correspond to candidate/frozen ratios 0.137,
0.192, 1.628 and 1.701. The earlier table is historical, not the final run.
Retain boundary overhead as an optimization target; no overall game speedup
is established.

Accepted limitations, not blanket equivalence claims:
- Destination-aware aura evaluation preserves the built-in provider. Arbitrary
  custom environment callbacks and overrides are not guaranteed to preserve
  their previous movement-time behavior.
- Retained limiter dictionary references and values are preserved for ordinary
  per-unit ownership. Deliberately sharing one backing dictionary across
  distinct combatants can still change group-grant behavior under staging.

Neither limitation is an identified ordinary production gameplay path.
Revisit these extension/alias contracts during later ownership consolidation,
without expanding this migration or weakening accepted behavior silently.
Independent reviewer inspected source and supplied reports, but did not
execute the native candidate independently of the owner's host.
