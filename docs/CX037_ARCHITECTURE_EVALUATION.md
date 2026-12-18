# CX-037 architecture and runtime evaluation

**Hold production at 4.3.** Neither candidate passed the unchanged gates.
Both loaded the experimental extension. Pursue a measured grid-only option,
not a rewrite: first profile real play and price the simpler GDScript heap.
Do not ship the probe, enable a new profile, or infer executable parity.
Owner review required; see also [worker evaluation](codex/CX037_HARNESS_EVALUATION.md).

## Reproduction and toolchain

Frozen `41f24b30b83e9c4c4431d1ad56e81f7316996f72`, owner environment, native Linux x86_64,
Intel i5-7300HQ @ 2.50GHz, Linux-6.6.87.2-microsoft-standard-WSL2-x86_64-with-glibc2.39.
Run from root with owner paths and ignored Cargo target, two jobs. Public
source references as of evaluation 2026-12-17 (not remote version checks):
[Godot 4.3 CLI](https://docs.godotengine.org/en/4.3/tutorials/editor/command_line_tutorial.html),
[Godot GDExtension configuration](https://docs.godotengine.org/en/stable/tutorials/scripting/gdextension/gdextension_file.html),
[godot-rust 0.5.6 features](https://docs.rs/crate/godot/0.5.6/features),
[Rust 2024](https://doc.rust-lang.org/edition-guide/rust-2024/index.html),
[Cargo build flags](https://doc.rust-lang.org/cargo/commands/cargo-build.html).
Runtime IDs and compatibility below are measured, not inferred from documentation.

```sh
export CARGO_BUILD_JOBS=2
bash "$EGO_CX037_GATES" baseline
bash "$EGO_CX037_GATES" modern
# Initial lock creation only: cargo generate-lockfile --manifest-path experiments/cx037/rust/Cargo.toml
/usr/bin/time -f "seconds=%e peak_KiB=%M" cargo build --manifest-path experiments/cx037/rust/Cargo.toml --workspace --release --locked
bash "$EGO_CX037_GATES" prototype
python3 tools/cx037_validate.py
python3 tools/cx037_benchmark.py --output .local/cx037/benchmark.json
gdlint tools/cx037*.gd experiments/cx037/heap.gd experiments/cx037/godot_probe/probe.gd
git diff --check
```

Preflight SHA-256 verified (owner pins only):

```text
6e100966e49c69a2d4c163673f606eec1bafe54b4c6170eec5a6a2ee50756ddd Godot_v4.3-stable_linux.x86_64
8d106cbe6144c2dc7e881d61d2429c1a8a76e6b22ef48bd5e48dcf934953f71e Godot_v4.7.2-stable_linux.x86_64
282e94c68452b889e85f8ce42bc08ddc3bab8fce0633c567ddd4856c02e1942a Godot_v4.8-stable_linux.x86_64
Cargo.lock fea8892705b48fee966163fc1546550b805421f1a5fa4c1d63029f2c9c3747ab
```

Rust 1.100.1, edition 2024, resolver 3, 25 registry packages plus two workspace
crates. No Godot dependency in ego_core. cdylib uses exact godot 0.5.6,
default features off, api-4-7, no api-custom. First optimized workspace build
(before timing binary and final hardening) 85.91s, peak RSS 831636 KiB;
prototype including fmt check, locked all-target clippy -D warnings, tests
(2 passed, no failures or ignores), release, owner vectors and integration
134.30s peak 854736 KiB (GNU time, not aggregate RAM). Overlap with other
validation; not clean comparative build costs. Final incremental prototype
passed again (Cargo dev/test/release 1.01/3.18/4.29s).

### Unchanged production gates (pass/skip/fail)

|Runtime|Portable|Content|
|---|---|---|
|Python baseline|417/9/0|424/2/0|
|4.3 77dcf97d8|63/1/0|64/0/0|
|4.7.2 ed1daf0bf|59/1/4|60/0/4|
|4.8 6b1d9928d|59/1/4|60/0/4|

Baseline after owner metadata recovery passed, including sealed verification,
fixture/governance checks and requires_pack (1 passed, 425 deselected).
All editor scans passed. Modern wrapper records outcomes, not a green gate:
all four child exits 1 in separate owner archive copies. Keep .local/cx037/
modern-status.tsv and modern-*-*.log. Same explicit failures in all four,
not missing tests, probe failures or import errors:

* `test_scenario.gd`: 27 final-state assertion failures per suite. Comparator
  uses `str(a) != str(b)` on parsed JSON vs runtime. E.g. 25 vs 25.0 and
  integer vs decimal arrays including nested modifiers. Five-run log replay
  still passes. Strong formatting confound, not proof of missing mechanics
  or of complete equality. Separately test recursive field-wise equality
  with explicit integral schema, preserving exact array order and text.
* `test_castle_presentation.gd`: last card focus does not yield positive
  vertical scroll at check. Trace focus owner and layout completion before
  ensuring visibility, not arbitrary sleeps.
* `test_contested_presentation.gd`: after dialog push_input dispatch the
  current scene is not Main at assertion. Instrument deferred scene change,
  dispatch lifetime and frame boundary before adjusting navigation.
* `test_reference_layout.gd`: pointer picker targeting and focused-button
  Space pass fail repeatedly across sizes. Trace hit rects, consumed keys
  and viewport focus vs keyboard targeting. These are behavioral/test timing
  risks, not established causes. No fixes or changed expectations applied.

No measured basis for preferring 4.8 today or treating 4.7.2 as safe fallback.
Re-evaluate 4.8 first after separate fixes, require both suites, interactive
focus checks, export/package smoke and replay; test fallback under same bar.
Never run modern editor imports against the frozen tree.

## Grid differential and integration

`ego_query` follows task D exactly. UTF-8 JSON object up to 2 MiB, 1..64 each
axis, exact row-major pairs (integer 0..65535, bool), 1..4096 queries, axial
i32 in bounds, budgets 0..2147483647, max_cost same or -1. Reject unknown
fields/ops, fractional representations, shape errors, clamped dimensions,
outside endpoints and other negatives rather than mimic permissive defaults.
No arbitrary large costs or sentinel collisions: 4096 × 65535 < 2^30.
Validated indices and neighbor arithmetic stay inside tiny bounded ranges;
checked dimensions, sequence and cost accumulation. No partial execution on
invalid batches; structured error and CLI status 1. Worst-case output can
still be millions of rows; not a public untrusted service. Cap aggregate
response/work before deployment.

Zero blocks entry, not departure. Offset (c,r) maps to (c−floor(r/2),r).
Fixed six-neighbor order, destination cost, strict improvements, insertion
counter unique within cost (sort stability not required), occupied path goal
exception only, no start in paths; reachable includes start, sorted by q,r.
Sorted Rust sorts and removes first each pop; heap uses reversed key.
Shared Rust solver means equality alone is insufficient.

4.3 imports byte copies of Battlefield and experimental comparator. Ordered
paths checked against all seven fixture paths converted from offset and two
explicit edge batches including ties, blocked entry, high cost and occupied
goal; reachable fixture counts retained, full rows compared to running GD.
Fixture SHA-256 83879593589a0ca2b0f27e48d725acc088ed321bef60e3f1ab7a69ce02614431.
Generated 32 × 32 alternating queries from seeds 37001..37032 plus 64²,
9² and 24² samples. Replay, GD tile/request immutability and Rust immutable
borrow/replay checks. No Python solver. 46 batches, 1188 queries; default,
heap and sorted plus 23 malformed requests, twice: **322/322** on CLI and
**322/322 each** on both actual RefCounted bridges. Full structural checks,
not hash matching. Standalone and prototype validation passed.

```text
corpus aea994fbbe31d5d74c02f9116faa5f913148240826a0f1ab20865286d420eb9e
results c44947133e4217ad488d23147d4d885d5d60c2741df4b89ae44bb38516626bcd
```

Initial probe `--editor --quit` failed before requests despite initialization
banner on both; exit cause unresolved (val1.out, validation-pd_f3leg). A manual
probe without its input hit JSON parsing and was stopped. Stage extension_list.cfg
in fresh ignored probe cache, not production; runtime script constructs class
and calls run_json. This demonstrates headless runtime, not editor lifecycle.
Reproduce by validator; mismatch indices refer to generated batch/mode order.

## Timing

Frozen smoke before measurement. Seed 37001, exact generation in
`tools/cx037_validate.py`: 9² × 128 mixed queries and 24² × 16 scaling stress,
not a claim about play frequency. GDScript 4.3 headless editor build (debug
checks), Rust release. `actions.json` seed 909 (two abilities), `skirmish.json`
seed 20260726 (5×3, four units); action and battle time fresh Scenario+run,
whole scripted sequence not necessarily victory. Choose reuses live initial
session. Phase includes fresh construction, begin, CrimsonPolicy.run_phase
and end. Results replay checked; initial smoke caught unstable RefCounted IDs,
now fingerprint observations via to_dict. Second smoke caught GD JSON parsed
floats rejected on re-encoding; restore integral benchmark inputs before
timing, do not relax wire contract (diag.out, smoke2.out, smoke3.out).

```text
9x9 input eec8a57450c539ea541692f335a020aac494f1311b07a4785600f1d51277a547 output a44b6054aa6ace985ddd40650c81b51d314422d2b14055ad19a0af804ae80780
24x24 input 540043e7dc683e46396e58ae2b978c0d63cd3cc2b1d33ef747c48d86d386cbf5 output 059d12cc64cccf6ccc28a17d51406a33cf66acd094f90edfc48ef48e848a9fe1
scenario inputs 8258fc1e132bffcc43d052b95b7c1305b7be8d92e1e63517a96017e3500a3890
action 1c603fe283163bfc1da4196f2afc2afc3f30b71d9cf60ae9634e36f89591f858
battle ea7ddaa34d9a95657a5e61f35504a18dd13b7099f61788050c9ba997c80f859a
choose c5db88149b9fce0c0b610f090d160a764258da76f536db7ae1e138446e01d6ff
phase 8b9effe9e9115aeb42340fb6230ed87865d87f3ca6d01c7d4a4d533032846315
```

Isolated after builds, gates and workers. Rotate modes per sweep within each
process, fixed cross-process order GD/47/48/Rust; no affinity or frequency
control. One warm sweep then seven ≥105ms per mode, monotonic wall (ticks_usec,
Instant), including loop/timer; exclude process launch and staging from rows.
Harness envelope 35.183s wall, 35.518s combined child user+system including
checks and startup after staging; not per-mode CPU. Raw counts, times, inputs
and digests in ignored benchmark.json. Each line: size, runtime, mode,
iterations per measured sweep range, **min / median / max µs per workload**.

```text
9  43   sorted     2–2  61132.00 / 67522.00 / 89849.00
9  43   heap       1–3  54069.50 / 59780.00 / 105926.00
9  43   convert    20–48  2246.08 / 2961.81 / 5382.70
9  43   gd_json    1–2  72218.50 / 76801.00 / 131705.00
9  43   action     28–57  1844.84 / 2579.73 / 3953.50
9  43   battle     19–33  3192.97 / 4501.25 / 5599.53
9  43   choose     118–156  676.94 / 791.39 / 904.80
9  43   phase      13–21  5196.43 / 6409.82 / 9206.62
9  43   setup      167–348  302.25 / 318.73 / 630.49
9  rust json       77–110  956.01 / 1296.73 / 1368.03
9  rust encode     941–1391  75.50 / 79.39 / 111.60
9  rust parse      921–1358  77.37 / 94.14 / 114.03
9  rust sorted     83–127  834.07 / 956.27 / 1277.82
9  rust heap       88–129  816.34 / 907.10 / 1194.66
9  47   singles    37–43  2442.47 / 2537.38 / 2891.78
9  47   roundtrip  27–34  3122.68 / 3234.79 / 3908.44
9  47   batch      78–96  1098.69 / 1133.83 / 1373.65
9  48   singles    38–42  2515.29 / 2675.32 / 2784.76
9  48   roundtrip  29–36  2989.19 / 3451.65 / 3676.24
9  48   batch      83–91  1161.10 / 1205.01 / 1276.60
24 43   sorted     1–1  117877.00 / 131861.00 / 261558.00
24 43   heap       2–3  40259.33 / 47388.00 / 65450.00
24 43   convert    23–61  1733.70 / 1818.76 / 4701.74
24 43   gd_json    1–1  127416.00 / 137142.00 / 325133.00
24 43   setup      18–43  2461.00 / 2778.68 / 6062.33
24 rust json       134–166  632.72 / 644.23 / 788.46
24 rust encode     1710–1892  55.50 / 57.03 / 61.41
24 rust parse      2798–3148  33.36 / 35.51 / 37.54
24 rust sorted     94–102  1031.18 / 1054.85 / 1120.98
24 rust heap       176–195  542.46 / 559.87 / 597.97
24 47   singles    58–68  1559.19 / 1673.35 / 1829.91
24 47   roundtrip  48–51  2087.51 / 2218.58 / 2231.23
24 47   batch      130–138  761.59 / 780.79 / 810.61
24 48   singles    29–67  1575.25 / 1649.27 / 3814.45
24 48   roundtrip  31–56  1889.41 / 2098.76 / 3431.71
24 48   batch      122–141  749.04 / 774.61 / 866.52
```

GD setup builds Battlefield, sorted/heap query prebuilt field, convert maps
results to ordered arrays; gd_json parses, builds, queries and serializes.
Rust parse validates, encode serializes, kernels include canonical rows,
json covers both plus heap. Candidate batch uses prebuilt JSON, singles
repeats grid per query (128 calls cost 2537/2675 µs median, ~19.8/20.9 µs
per call on 47/48), roundtrip adds caller stringify and reply parse. Class
setup outside loop. Small batch on 47: 1134 µs vs 3235 with caller conversion;
Rust-only json 1297, so subtracting medians to infer FFI cost would even
suggest negative overhead. Compare ranges, not additive cost models.

Stress heap vs sorted improves both GD (132→47 ms median) and Rust
(1055→560 µs); small grid Rust ranges overlap. The sorted comparison still
favors Rust here, but contiguous arrays vs Dictionaries, compiler/build,
canonicalization and GD queue implementation also differ. Not a pure language
factor. High spread (e.g. GD stress JSON max 325 ms; 48 singles max 3814 µs).
No Rust battle or AI measurement. One 4.3 phase median 6.41 ms already costs
less than this synthetic small GD batch; neither game-wide savings nor frame
impact follows from these numbers.

## Runtime audit and migration order

At the frozen revision, 98 .gd files under core and game, including stubs.
Inventory: directory, scripts, physical lines including comments, outgoing
cross-directory references. Lexical scan stripped # tails; 54 class_name
symbols matched as whole tokens outside double quotes (220 distinct file
pairs, inferred use including type hints), union with 36 literal res:// .gd
file pairs including preload/load (256 total). Not a call graph: scene wiring,
reflected strings, resources, injected capabilities and autoload lifetime can
add edges, and token collisions/dead branches can overcount.

```text
core                    4   245  -
core/battle            11  2479  core, core/content, core/model, core/rules, core/rules/handlers
core/battle/ai          2    84  core/battle, core/model
core/campaign           9  3089  core/battle, core/battle/ai, core/content, core/model
core/content            9  1438  core/battle, core/model
core/model              7  1177  core
core/progression       11  1540  core/battle, core/battle/ai, core/content, core/model, core/rules
core/rules             12  1670  core, core/battle, core/content, core/model
core/rules/handlers     5   433  core, core/battle, core/content, core/model, core/rules
game/autoload           3    82  -
game/battle             2     2  -
game/campaign           9  2003  core/campaign, game/presentation, game/tactical
game/demo               2   368  core/campaign, game/presentation, game/tactical
game/devtools           1   103  -
game/presentation       5   358  core/battle, core/model, game/tactical
game/progression        1   327  core/battle, core/progression, game/presentation
game/tactical           5  1818  core/battle, core/battle/ai, core/content, core/model, core/rules, game/presentation
```

34 game→core pairs, **no direct core→game pair** or observed UI node access
in core. Real coupling is via data and timing: axial Vector2i and Combatant
identity consumed by tactical adapters; ManualBattleSession returns events,
reasons, observations and log strings for playback. Presentation relies on
ordering and even string representations. Do not lose that contract by
substituting display labels for definition IDs or instance IDs. RefCounted,
Variant, Dictionary, Array, StringName, Callable and FileAccess are engine
constraints even without scene dependencies. AI chooses through session queries;
policy sorts instance IDs, issues commands up to its cap and ends the phase.

Two multi-script strongly connected groups in this approximation:
ContentDb.resolve_definition builds via Roster which retains a typed ContentDb;
province_campaign extends ContestedCampaign whose factory dynamically loads
province_campaign, with province_checkpoint restoring via ContestedCampaign.create
and ProvinceValidation preloaded by province_campaign. Also dynamic self-load.
Break construction cycles with a read-only definition index and external
campaign factory/codec; not evidence of infinite recursion. Directory-level
battle↔rules/content arrows need not be script cycles. Scenario calls provider
content_provenance/resolve_definition and injected composition; attack charge
and recipe primitives use Callables. Those dynamic targets require explicit
capability lists and negative tests, not automatic port by name.

### Proposal only (DELIB-0001/3/4/6/7/8 and CX-035/036 remain binding)

Godot UI → optional cdylib translating owned batches → pure Rust library;
no dependency back. Keep Godot for scenes, focus, effects, asset and save IO.
Never send Nodes, mutable dictionaries or raw provider objects across threads.
Main thread validates sizes and decodes typed data; snapshots immutable with
revision and rules/content identity. Worker queries may run concurrently;
merge by request order, drop stale revisions. Exactly one writer per route;
validate commands before commit, return stable error category and position,
no partial updates on rejection. Preserve distinct fatal runtime stops and
existing refusal/log semantics. No engine callbacks under locks. Prefer a
single command/phase with observation batch, not per-tile or per-hit crossings.

1. **Grid, low state risk.** Profile query frequency first. If heap GD meets
   budget avoid native packaging. Otherwise batch current immutable terrain
   and occupancy, keep battle owned in GD. Require exact differential paths,
   costs, ties, reachable iteration at consumers (wire order is not gameplay
   order), memory limits, packaged-platform smoke, and real session improvement.
   Stop here unless more benefit is demonstrated.
2. **Content and numeric leaves, medium.** Separate ContentPack file validation
   from ContentDb injection. CX-035 prepared sources stay external; bind immutable
   IDs, schema, pack/version and provenance once. Freeze modifier hook order,
   numeric opcodes, action composer ownership, parameters and validation errors;
   require roster, binding, recipe, modifier and content gates. Use checked
   intermediates and specified division order, explicit wrapping only for defined
   RNG/hash transitions. Trace Genesis LegacyRng seed epochs, roll count/order,
   modulo and snapshot restore separately from native named streams. Require
   known vectors and identical draw traces, not just final damage.
3. **Battle aggregate, high.** Move Combatant, Battlefield occupancy, BattleState,
   RoundLoop, pipeline and command execution together behind one session, then
   policy. Keep Scenario composition explicit: native/genesis rules independent
   of pack, reject missing/unsupported profile and incomplete new_horizons.
   Keep speed provider, capability restrictions (not prevents_action), resolver
   load modes, death/side mutation and facts under their existing owners.
   Differential every command including refusals, lifecycle, ordered log,
   observations, state, RNG and AI replay. Benefit: fewer crossings and less
   shared mutation; do not assume speedup.
4. **Campaign/progression last, highest persistence risk.** Return immutable
   battle facts to roster/ProgressionRun; advancement queue and decisions remain
   single-owner. Freeze DocumentedProfile.identity including resolution,
   strict/enhanced medal preset and limits (strict per battle 1), thresholds,
   route, decision IDs and effective configuration; do not normalize into one
   balance. Keep CheckpointStore in game, validate value-only data, version
   (province v4), provenance and invariants before swapping state. No format
   change here. Future explicit versioned migrations on copies with backup,
   round-trip, corruption, resume/retry, old-save and changed-config rejection
   gates. Defer absent maintenance gains.

At each step shadow only offline against frozen GD + independent vectors and
both standing suites, review mismatches before cutover. Owner accepts unit,
then remove its GD implementation from active production, retain archived
vectors and prior release rollback, not selectable duplicate engines.

## Independent evidence disposition (proposal only)

All 23 ORACLE_SCOPE.csv entries unchanged. A = retain independent algorithm;
V = prioritize evidence-backed vectors over mirror logic; T = retain tooling;
M = eventual redundant mirror candidate. O2 remains capability-bounded and
mandatory. Last column is dependency and minimum replacement/retirement gate,
**in addition** to owner decision, preserved reproducible fixtures, no remaining
callers and DELIB-0008 supersession where required. Rust testing itself never
retires evidence. No new Python mechanics (PYTHON_ORACLE: NOT_REQUIRED).

|Module|Current/proposal|Reason and required replacement before retirement|
|---|---|---|
|actions|O3 V|Definition catalogue feeds tactical composition; preserve ID/parameter/source vectors and unknown-action refusals.|
|action_execution|O3 M|Command orchestration duplicates route; require action cost, target failure and ordered effect transcripts.|
|auras|O2 A|Stacking and projection interact with ticks; independent aura/poison and expiry traces.|
|battlefield|O2 A|Independent tie and occupancy reference; retain route, weighted cost, range and line vectors beyond this probe.|
|bind_blockers|O4 T|Binding provenance; archive only after reproducible binding report and claim chain.|
|charge|O1 V|Recovered arithmetic; preserve independently derived command-entry distance and rounding edges.|
|combat|O2 A|Damage/order crosses handlers; independent ranged, melee, stamina and draw-by-draw scenarios.|
|content|O3 M|Pack plumbing; sealed positive and malformed loader/provenance checks plus equivalent fixture generation.|
|content_actions|O3 V|Pack mappings drive grants; retain binding, unresolved opcode and composition vectors.|
|counterattack|O2 A|Response ordering affects deaths; first-strike, suppression and lethal retaliation traces.|
|death_lifecycle|O3 M|Shared orchestration; require trigger, transfer, cleanup and duplicate-death state traces.|
|death_replacement|O3 V|Resolution evidence matters; preserve strict/permissive missing-definition and replacement vectors.|
|declarative_action_recipe|O3 M|Recipe validation mirrors runtime; require malformed recipe and operation-order tests.|
|handlers|O3 V|Numeric dispatch semantics; preserve hook mapping, ordering and refusal vectors.|
|identity|O3 M|Index bookkeeping; collision, namespace and duplicate-instance lookup tests.|
|legacy_rng|O1 A|Independent sequence arithmetic; known seeds, epochs, modulo, restore and weighted draw vectors.|
|make_fixtures|O4 T|Reproduction authority; only replace with independently reviewed byte-identical regeneration.|
|modifier|O2 A|Stack resolution changes scenario totals; independent ordering and integer edge matrix.|
|modifier_semantic|O2 A|Semantic boundary drives modifier interpretation; independent ID, operand and unsupported-case checks.|
|roster|O3 M|Definition-to-instance glue; equivalent roster builds, ownership isolation and bad-ID tests.|
|scenario|O2 A|Independent integration/replay driver; require separate full log, state and draw comparator across curated cases.|
|statuses|O2 A|Stack/tick/decay ordering; independent refresh, restrictions and expiry traces.|
|turn|O2 A|Round and initiative ordering; require independent phase, death-skip and extra-turn replays.|


## Independent review and closeout

18 December 2026. Accepted as an investigation, not production adoption.
The review candidate (23 paths) had SHA-256
`676319cbe4e91a1e835c11b8abac15c0bef4cf626b834a794a7bcbc70283c5d3`.
Independent source review matched all 23 ledger file hashes, checked the
frozen task and scope, and found no required implementation correction.
Repository hygiene, deliberation, oracle scope and lineage checks passed
(the four pre-existing classification notices remain). Benchmark summary
statistics were independently recalculated from the supplied raw samples.

The owner ran the independent prototype, baseline and benchmark sequence.
The supplied terminal excerpt confirms the requires-pack test (1 passed,
425 deselected), Godot 4.3 standing gates, benchmark correctness and output
at `.local/cx037/reviewer-benchmark.json` (33.72204060499644 seconds total),
and the original 23-path scope check. The prototype was upstream in the
fail-fast sequence; its full output was not supplied to the reviewer.
The independent benchmark's per-mode timings have not been compared with
the executor's timings, so the numbers above remain executor measurements.
No source, oracle, runtime or experimental code change is made at closeout.

### Reviewer recommendation for the next architecture work

The executor's grid-only recommendation is preserved as the original
evaluation conclusion. The reviewer favors a staged pure-Rust simulation
core as a prospective foundation for new computational workloads, not
merely as a pathfinding accelerator. Future strategic AI, reproducible
headless simulations, parallel hypothetical-action evaluation and balance
exploration warrant evaluating the architecture independently of current
frame-time bottlenecks. The measured grid speedups do not establish whole
game acceleration or prove that every subsystem benefits from a port.

Suggested sequence (requires owner authorization and separate contracts):

1. CX-038: modern Godot compatibility; investigate and resolve the four
   production regression scripts with unchanged gameplay expectations,
   then require portable, content, interactive and packaging checks.
   Prefer evaluating 4.8 first; keep 4.3 production until cutover acceptance.
2. CX-039: production Rust foundation and one bounded migration after
   the runtime and interface are accepted. Keep Godot for presentation,
   with an explicit batched adapter and a Godot-independent simulation
   crate. Require deterministic replay, error handling, aggregate
   resource bounds and independent differential and packaging gates.
3. CX-040 and later: migrate coherent simulation ownership boundaries
   incrementally. Retain independent evidence and retire redundant
   implementations only with explicit replacement and governance approval.

These are reviewer proposals, not a supersession of DELIB-0008 or other
standing decisions. A production migration requires an explicit owner
decision and separate acceptance. The experimental sources remain isolated.
