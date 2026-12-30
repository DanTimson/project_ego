# CX-044 testing guide

Retained methodology and operational reference from CX-044. Mutation testing is optional, not a gate; do not add
dependencies, wrappers, CI changes or panel archives. Canonical content (`packs/genesis/data`, `.local/content`,
`.local/cx036`) is read-only: never move, rename, delete, overwrite or link through it. Ordinary commands and procedures
only: no converter, lock parser, patch applier/restorer, process manager or cleanup utility; future automation needs its
own validation.

## 1. Routine validation

Pinned environment: Python 3.12.15, pytest 9.1.1, gdtoolkit 4.5.0, radon 6.0.1; Rust/Cargo 1.100.1 (edition 2024,
resolver 3, locked); Godot `4.8.stable.official.6b1d9928d` via `GODOT_BIN`; gcc/g++ 15.2.0; optional isolated
cargo-mutants 27.1.0 under `.local/cx044/quality-tools/bin`. Use `CARGO_BUILD_JOBS=8`, `--test-threads=1`,
`CARGO_PROFILE_TEST_DEBUG=0` for mutation builds, locked/offline builds and private absolute targets; never use or share
the canonical `CARGO_TARGET_DIR`. Set `RUST_TEST_THREADS=1` and `--test-threads=1` explicitly.

Run standing gates only in the authorized clean Git checkout with genuine `.git`; archives and exports lack `.git` and
can skip Git-aware or repository-hygiene checks, so export results are not interchangeable with checkout gates. Full
pytest collects fixture-currency and index-hygiene checks; do not rerun them standalone. Use private scratch outside the
checkout, isolated runtime directories and verified `GODOT_BIN`. `CARGO_NET_OFFLINE=true` makes `tools/build_native.py`
offline: its arguments are `--source-root <absolute project>` and `--target linux`; it passes `--locked` but not
`--offline`, and installs `native/bin/libego_gdext.so` into that root. The Godot runner does its own clean import and
needs that extension. On first failure preserve logs/scratch; do not delete.

```bash
set -euo pipefail
umask 077
export GIT_OPTIONAL_LOCKS=0 PYTHONDONTWRITEBYTECODE=1 PYTHONHASHSEED=0 TZ=UTC LC_ALL=C.UTF-8
export CARGO_BUILD_JOBS=8 RUST_TEST_THREADS=1 CARGO_NET_OFFLINE=true
repo=$(git rev-parse --show-toplevel)
work=$(mktemp -d "${HOME:?}/cx044-gates.XXXXXXXX"); work=$(realpath -e -- "$work")
export XDG_DATA_HOME="$work/xdg/data" XDG_CONFIG_HOME="$work/xdg/config" XDG_CACHE_HOME="$work/xdg/cache"
"$GODOT_BIN" --version   # must print 4.8.stable.official.6b1d9928d
(cd native/rust && \
  CARGO_TARGET_DIR="$work/target-gates" cargo fmt --all -- --check && \
  CARGO_TARGET_DIR="$work/target-gates" cargo clippy --locked --offline --workspace --all-targets -- -D warnings && \
  CARGO_TARGET_DIR="$work/target-gates" cargo test --locked --offline --workspace --no-fail-fast -j8 -- --test-threads=1)
CARGO_TARGET_DIR="$work/target-gates" python3 -B tools/build_native.py --source-root "$repo" --target linux
CARGO_TARGET_DIR="$work/target-gates" python3 -B -m pytest -p no:cacheprovider -q -rs
GODOT_BIN="$GODOT_BIN" python3 -B tools/run_godot_tests.py
python3 -B tools/check_oracle_scope.py
python3 -B tools/check_deliberations.py
python3 -B tools/check_public_lineage.py
python3 -B tools/check_generated_bindings.py
git diff --check
```

`tools/cx039_failure_gate.py` is additional only when owner native scope requires it; packaging and smoke remain owner
decisions. After gates use a new private target for focused/mutation commands; focused Rust uses a fresh private target,
and `CARGO_PROFILE_TEST_DEBUG=0` is for fast iterations, not a gate replacement. Prebuild with `--lib --tests --no-run`
to separate build from test time. Read complete failure sets, never a truncated summary.

```bash
target_focus="$work/target-focus"
(cd native/rust && CARGO_TARGET_DIR="$target_focus" CARGO_PROFILE_TEST_DEBUG=0 \
  cargo test --locked --offline -p ego_core -j8 --test cx042_rules ranged_damage_branches -- --test-threads=1)
(cd native/rust && CARGO_TARGET_DIR="$target_focus" CARGO_PROFILE_TEST_DEBUG=0 \
  cargo test --locked --offline -p ego_core --test cx042_battle -- --test-threads=1)
(cd native/rust && CARGO_TARGET_DIR="$target_focus" CARGO_PROFILE_TEST_DEBUG=0 \
  cargo test --locked --offline -p ego_core --test cx043_progression_migration -- --test-threads=1)
(cd native/rust && CARGO_TARGET_DIR="$target_focus" CARGO_PROFILE_TEST_DEBUG=0 \
  cargo test --locked --offline -p ego_core --test cx043_campaign_foundation -- --test-threads=1)
python3 -B -c 'import sys; compile(open(sys.argv[1], encoding="utf-8").read(), sys.argv[1], "exec")' tools/content_var.py
python3 -B -m pytest -p no:cacheprovider -q tools/test_content_var.py oracle/test_var_dialect.py
```

Focused GDScript tests run only in a separately prepared disposable export whose own release extension is installed and
cleanly imported as in section 2. Touched GDScript files compare `gdlint` on the same file list at base and candidate;
require no new finding.

## 2. Isolated experimental environments

Portable has no held pack data (`packs/genesis/data`, `.local/content`, `.local/cx036` absent); provisioned has approved
read-only copies. Canonical content is never moved, modified, relocated or auto-restored. The owner prepares separate
disposable portable and provisioned environments outside the checkout: a fresh export of the frozen commit in a fresh
empty directory outside, e.g. `git archive <frozen-commit> | tar -x -C <owner-chosen-empty-directory>`, recording its
canonical real path; it has no `.git`, symlinks, hardlinks or `.godot`. Portable copies no private content. Provisioned
copies only approved files from the owner-verified reproduction root (for example
`.local/cx044/content-reproduction-path`); portable needs no content, and without a verified source provisioned
validation is blocked, not skipped. Sources and copies must be canonical regular single-link files without
symlink components; destinations must be fresh inside the verified export. Use only the approved copies described above; never link into canonical content or write to the source
or mapped paths.

For exact CX-044 replay, provisioned exports must verify these fourteen fingerprints, including manifests and pack files.
For later campaigns, freeze the owner-approved content identities and fingerprints before scoring; do not require
obsolete CX-044 hashes for changed content.

| Content path | SHA-256 |
|---|---|
| `packs/genesis/data/ability_num.json` | `521fcf1298be22f01ed66bfd8e38cc821f3730b900fd91698b9798bf376aeca7` |
| `packs/genesis/data/bf_object.json` | `2fe163c7f493c632e904f0de2888e334559f4572f68032b3060eb2b56bf06282` |
| `packs/genesis/data/medal.json` | `d751e343dfbc1756025437cb5a01d34b22771925534d43eb88a53b15fc491d62` |
| `packs/genesis/data/spell.json` | `a47c0ef52cd27d1946589bb67c74e048ccd226ad6858bb9e3f14bfea50d3cf09` |
| `packs/genesis/data/terrain.json` | `3043108a7bf28d28c452d6e9debb674880285222273e1d7d04d852bae867af32` |
| `packs/genesis/data/unit.json` | `c786a2f0fbb0e2a2dffba738378cc97e00b058807831bfa706b036f5971d73ac` |
| `packs/genesis/data/unit_class.json` | `659a7a4954bda2f34494d96332014f3a10e036e8bd744b80e77974d7d1eee04d` |
| `packs/genesis/data/unit_upg.json` | `f2b367282989d27de33a2cd1bb716563e975b32873f4e95f6ed172b53462a7e2` |
| `.local/content/genesis-1.05.2/manifest.json` | `6f9b2d52ee0945835a63481989653fdba3fc965bda4b4decde821e49c2b40009` |
| `.local/content/genesis-1.05.2/var/unit.json` | `80b0095049ae49313af0683dc683e155b02d3193378769c2f22972005199d137` |
| `.local/content/genesis-1.05.2/var/unit_upg.json` | `6f48f1592e8646d904bd325d3207058e4a8f0a7c6862638649ab649323041b3d` |
| `.local/cx036/nh-26.0620.f01/manifest.json` | `989e10796ca9cb1dc5914a64a7525e20c5148c7ea4d07f2db772a81072e19483` |
| `.local/cx036/nh-26.0620.f01/var/unit.json` | `c4a8b2846555826179a9b3651e1599f6c8cb0bc1efe44c3d5b75411608f441e5` |
| `.local/cx036/nh-26.0620.f01/var/unit_upg.json` | `c3e01710a7e3f1e56441ee0181681e95c5b560563d1972e6f59f1ed555703161` |

Each export has an independently sealed complete manifest; retain its SHA-256 separately and verify that identity before
trusting rows, since checking only present rows is insufficient. Use standard commands, not a custom parser: set
`manifest` to its absolute path before changing directory, compare `sha256sum -- "$manifest"` with the retained digest,
and require every path to pass `sha256sum --check --strict "$manifest"`. Check modes with `stat -c '%a %n'`, export real
path, no `.git`/`.godot`/links, and tier content presence/fingerprints. On failure prepare a fresh export; do not delete
or repair an uncertain one.

Each fresh export tier requires its own locked/offline native release install with a fresh private target before import
or test, even without Rust edits; an extension installed elsewhere does not satisfy this. The export's own builder
installs and validates `native/bin/libego_gdext.so` inside it:

```bash
export CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=8 RUST_TEST_THREADS=1
export XDG_DATA_HOME="$work/xdg/data" XDG_CONFIG_HOME="$work/xdg/config" XDG_CACHE_HOME="$work/xdg/cache"
CARGO_TARGET_DIR="$work/target-export" python3 -B "$export_dir/tools/build_native.py" \
  --source-root "$export_dir" --target linux
test -f "$export_dir/native/bin/libego_gdext.so"
```

For focused Godot scripts use an export with no existing `.godot`, install its own artifact, then clean import and run
bounded scripts. Use owner-verified absolute export and fresh private scratch paths, with no symlink components,
existing log files or links into the checkout. The following is a focused command example, not an acceptance runner:

```bash
(
  set -euo pipefail
  set -C
  timeout --kill-after=5s 120s "$GODOT_BIN" --headless --path "$export_dir" --import > "$work/import.log" 2>&1
  test -s "$export_dir/.godot/global_script_class_cache.cfg"
  if grep -Ei 'ERROR:|scan thread aborted' "$work/import.log"; then
    exit 1
  else
    test "$?" -eq 1
  fi
  timeout --kill-after=5s 60s "$GODOT_BIN" --headless --path "$export_dir" \
    --script tests/test_cx042_integration.gd > "$work/integration.log" 2>&1
)
```

Require exit 0 for build, import and script. Import succeeds only with nonempty class cache, no `ERROR:` line and no
`scan thread aborted`; import `ERROR:` markers or aborted scans never count as successful imports. Require the script
marker (`CX042_INTEGRATION_PASS`, or `Expedition failures: 0` / `Expedition history failures: 0`) and no
parse/compile/script error, failed script load or explicit `FAIL`/`FAILED` marker. Nonzero status, timeout or missing
marker is failure.

For full tier lanes use the existing runner after the export's own release install; `tools/run_godot_tests.py` does its
clean import and rejects import errors, aborted scans, missing cache and unexpected skips:

```bash
(cd "$export_dir" && CARGO_TARGET_DIR="$work/target" python3 -B -m pytest -p no:cacheprovider -q -rs)
(cd "$export_dir" && GODOT_BIN="$GODOT_BIN" python3 -B tools/run_godot_tests.py)
```

Portable missing-pack skips in `oracle/test_scenario_requires_pack.py` and `tests/test_scenario_requires_pack.gd` are
expected, not content validation; content-gated branches need a provisioned export with matching fingerprints. Record
content IDs/fingerprints, not bytes. Never point a mutated checkout at the active project. After timeout or unexpected
exit, inspect `ps -eo pid,ppid,pgid,sid,args` for processes tied to the unique export/log; stop and leave export/scratch
intact for owner cleanup if any remain or state is uncertain.

## 3. Mutation experiment protocol

Mutation testing is an explicit experiment, not a gate. Use a fresh disposable export per variant, one active mutant,
and local receipts; fresh experiments must not depend on ignored Q1 records. Choose one behavioral contract and two
contrasting states: a valid clean control expected green (or its documented baseline) and one frozen fault patch
expected to change that contract. Never add tests to fit a fault or score a clean failure as detection. Enumerate
approved Rust candidates only with `cargo mutants --list --json` using the pinned cargo-mutants 27.1.0; for Python V use one-token comparison, boolean
or arithmetic edits. Freeze concrete patch identity before scoring: repository POSIX path, exact `base_sha256`, exact
`new_sha256`, ordered half-open byte edits (`start`, `end`, `replacement`) and patch digest; never replace or resample a
case after scoring starts.

```json
{"files": [{"path": "core/battle/scenario.gd", "base_sha256": "<sha256>", "new_sha256": "<sha256>",
            "edits": [{"start": 100, "end": 100, "replacement": "replacement text"}]}]}
```

Prepare clean-control, fault and clean-reset variants as separately verified exports, each with an independently sealed
complete manifest verified by section 2's standard commands. Never treat a patched export as a clean reset. Temporary
patch operations are procedures, not commands supplied here:

1. Prepare each fresh export from frozen base and allowed overlay, verify its manifest, record a clean-control receipt.
2. Apply frozen ordered non-overlapping edits only inside a verified disposable export, never the active checkout: check
every preimage hash and edit bound; reject missing, linked, traversal, non-regular or stale paths and existing pristine
copies before the first write; verify resulting hashes; never use Python `assert` operationally. Keep one active fault;
sequential apply/run/restore needs a deliberate verified reset, else use a fresh verified clean-reset export. Any future
automation for these operations requires its own validation; this guide is not that automation.
3. Install each fresh Godot export's own locked/offline release extension with a private target before import, even without
Rust edits; rebuild after any Rust byte change; cleanly import and reject `ERROR:` markers or aborted scans as in section 2. Use isolated XDG/TMP and the
settings from sections 1-2 (private target, locked/offline, one thread, `CARGO_PROFILE_TEST_DEBUG=0` for mutation
builds).
4. Run lanes with existing runners where possible and bounded phase limits. Preserve frozen lane order/timeouts: Rust
mutation build 90 s (`cargo test --locked --offline -p ego_core --lib --tests --no-run -j8`), test 30 s (`--no-fail-fast
... -- --test-threads=1`); Python V syntax check then pytest 30 s; Godot import 120 s, script 60 s, release build 420 s.
Use `timeout --kill-after=5s <seconds> <command> >"<log>" 2>&1` per phase, one active mutant, no concurrent builds or
Godot runs, private absolute `CARGO_TARGET_DIR` per variant. Timeout is failure and does not prove descendant
termination.
5. Require a positive fault control and clean reset per lane before scoring. Prove changed code loaded and reached
through selected tests, unique labels/markers and differential behavior against clean control; record the complete
failing witness set.
6. Prove causality: restore pristine bytes by deliberate verified reset or fresh verified clean-reset export, verify the
reset manifest, rerun the clean control and confirm the failure disappears. If interrupted or a complete verified reset
is impossible, stop, discard the export for owner cleanup and use a fresh verified clean-reset export; never perform
automatic recovery or generic deletion. Check stale `.pyc`, `.so`, `.godot` or processes before the next variant.

On timeout record phase, duration and last output; inspect `ps -eo pid,ppid,pgid,sid,args` and leave uncertain
export/scratch intact for owner cleanup. One diagnostic repeat with clean control and 2x limit inside the stage budget
distinguishes reproducible liveness hang from a kill or pass. Bound scratch to 20 GiB, monitor RSS, keep receipts
compact (50 MiB goal), never use background jobs, never mutate the active checkout or canonical content; the owner may
remove verified disposable trees after evidence collection.

Each run produces one receipt v1 JSON object per command/attempt plus a summary: schema, stage, variant, base, file
hashes, complete manifest digest/path, panel hash or locked base/spec digest, mutant ID and patch digest (or clean),
dependency lock/tool versions, tier/content IDs/fingerprints, resources, seed/path, cwd, argv,
selected/discovered/entered/skipped tests and unique labels, timing/RSS, exit/signal/timeout phase, build/import status,
reach evidence, outcome, complete failing witness set, retries, log digest, limitations, changed files, worker status
and `owner_acceptance: null`. Validate unique keys `(variant,id,lane,attempt,phase)`, expected rows, prerequisites,
hashes and summaries; nonzero or incomplete runs are never success because a wrapper exited 0. Keep receipts local until
independent review.

## 4. Replacing and retiring tests

Before proposing retirement, record the old check, exact inputs, evidence origin, boundary, positive/negative controls
and proposed survivor. Retirement needs owner authorization and semantic decision and stays confined to disposable
experiment copies until accepted; never remove active tests to raise a metric. Preserve matched comparisons: compare `A`
with `A-minus` on the original A baseline, and `B` with `B-minus` on the strengthened suite (or `C` with `C-minus` on
the consolidated candidate), removing only the candidate check under the same base/overlay scope. Do not compare
`A-minus` against the current candidate as replacement evidence. If fail-fast hides witnesses, isolate cases and repeat;
preserve the complete failure set and individual boundary probes. Re-run the combined candidate because two individually
redundant checks can be jointly essential.

Use focused unscored discrimination challenges at the affected boundary: Action suppression property; broken historical
continuation checkpoint; inert private `_route` member versus corrupting next-route behavior (inert must not fail solely
by name); `damage_received` omitted only from the post-run final-state cache versus retained control; empty
`Scenario.final_state()`; and partial-information-loss probes such as partial projection rather than only an empty
result. Include a known healthy alternate configuration and preserve retained-value, partial-projection and lossless
post-run public transport controls, populated damage histories, live public projections, externally anchored command
effects and detached-result isolation.

Expectations must be independent of current implementation output: sealed vectors/fixtures, accepted specifications,
external anchors, metamorphic relations and consumer-observable behavior (e.g. sealed vectors, branch labels with
unchanged damage vectors, next native encounter after detached edits, NH vector `(20,1)->4`, lossless post-run
transport). Prefer supported behavioral witnesses; when no accepted specification defines a contract (e.g. T12), record
`DESIGN_REVIEW` and do not invent gameplay from output. Do not change fixtures, oracle, expected values or production to
obtain a pass; report discrepancies separately with a smallest reproducer. Keep historical CX-043 fault classes as
regression targets; never treat historical evidence as a permanent oracle.

Account for loss of frozen cross-version evidence, seeds, error polarity, diagnostic precision, transport, optional
branches or independent observers even if another layer kills the mutant. Block removal for unexplained loss, weaker
witness, unstable control or untested tier; restore or obtain new scope. A green panel cannot authorize deletion. Q2C
dispositions (D2/D3/D4/D6/S16) are references, not authorizations. Use dispositions `KEEP`, `REVISE`, `GENERALIZE`,
`CONSOLIDATE`, `RETIRE` and `DESIGN_REVIEW`.

## 5. Interpretation

Evaluate detection effectiveness (does a test detect consequential changes to the behavior it claims to verify?), design
relevance (is that behavior appropriate for Project EGO?) and design flexibility (does the implementation permit
meaningful variation without unnecessarily invasive refactoring?) independently. Mutation scores are advisory: survival
alone does not establish a missing test; detection alone does not establish desirable behavior. Classify each lane
separately, report the union without double votes, and record compile, reach, activation, propagation, witness and
classification separately; require green clean control, selected tests and proof the mutant loaded.

- **Detected:** valid execution fails a relevant assertion or reproducible behavioral error (including attributable
  panic). Save complete failing tests/sites; prove causality by restore and clean rerun. Lint, format, stale
  source-string guards and unrelated clean failures are not semantic detections. A red suite before mutation blocks
  inference.
- **Survived:** site reached, suite green, and a feasible contract-relevant distinguishing witness exists. Unknown
  reach, equivalence or relevance is **unresolved**, not survived by default.
- **Non-entry / uncovered:** site or path not executed, with reach evidence; missing required content tier blocks the
  claim, not a pass or survive. Never infer equivalence from line coverage or aggregate zero-failure strings; capture
  executed path/script lists and unique conditional labels/markers, or run a separate branch-entry diagnostic. Do not
  infer entry from `PASS`, `failures: 0` or exit 0 alone.
- **Equivalent / irrelevant:** equivalence needs a documented argument that no allowed input can distinguish behavior,
  not merely no failing example; state bounded domains. Irrelevant means distinguishable but outside the agreed
  profile/contract (e.g. uncontracted diagnostic wording). Both need independent review; deterministic log text is not
  automatically irrelevant.
- **Timeout:** record phase, status, duration and last output; treat as failure, check `ps -eo pid,ppid,pgid,sid,args`
  and leave scratch intact if processes remain or state is uncertain, because timeout alone does not prove descendant
  termination. Repeat once with clean control and 2x limit; reproducible hang is a liveness finding, not detection or
  pass.
- **Infrastructure-invalid / noncompiling:** wrong environment, missing content tier, no selected test,
  loader/cache/tool failure, unrelated flaky red, harness abort/OOM or patch compile failure; not detections, keep
  unattempted cells separate.

Separate structural invariants from selected design defaults. Prioritize intended behavior and gameplay, observable
outcomes, coherent state, determinism, persistence and subsystem interaction; do not turn arbitrary restrictions,
incidental mechanics, exact diagnostic prose or one design choice into universal invariants. New production
discrepancies get a separate `finding-ID.md`; never silently change gameplay or bless observed output.

Owner semantic decisions (Daniel Timson, semantic owner) control scope, semantics, dependencies, test retirement and
acceptance; executors are bounded implementers, not semantic authorities. Report design-review items (U1, E11, C09, T12,
D5), equivalent cases (N01, T13, E07, E08), liveness timeouts (N10, N12) and retirements for owner decision; receipts
carry `owner_acceptance: null`, and Q4 uses fresh owner-controlled challenges.

## 6. Historical CX-044 evidence

Local evidence lives under ignored `.local/cx044/`: Q1 original 96-case panel/baseline in `q1/`, strengthened B and
paired A/B in `q2/`, consolidated C and all four unscored ablation challenges in `q2c/`, retained-testing documentation
in `q3/`, and independent acceptance, D6 partial-corruption and final review in `q4/`, `q4-final-review/` and
owner-controls directories. Control inventories include the `q4-guide-acceptance-control.sha256`,
`q4-guide-correction-control.sha256`, `q4-frozen-tests.sha256` and `q4-guide-simplification-control.sha256` files under
`.local/cx044/`. Ignored records may not exist after cleanup; absence never justifies fabricating a panel or
substituting a case, and fresh experiments must not depend on them.

Exact replay of the frozen 96-case panel requires original ignored `.local/cx044/q1/panel.json` and
`.local/cx044/q1/input-manifest.json`. Before reading rows verify panel digest
`f927f69162d95f65f7a7ffa21cae237aea48e99f71e2a94a028dc0a1f897b201` and independently pinned input-manifest digest
`a06148cadb2eab0940a82f5a968bd71392d76a836109d83f5385716a8019180c`; the panel's `input_manifest_sha256` must equal that
digest. Verify manifest/base/overlay hashes. Selection is deterministic: normalize to repository POSIX path and byte
half-open span, sort by frozen `cx044-v1|987e357|stratum|path|start|end|replacementHex` rule, rotate files/families,
keep reserves ordered; freeze patch bytes before scoring, never replace/resample after scoring starts. No executable
converter is supplied: convert a row only by a reviewed operation or separately validated tool, writing no output into
the active checkout or canonical content.

Reproducing results requires frozen base `987e3578208cf3369714f2b89d3fe9c912b874a4`, exact tool versions, locked/offline
builds, recorded Cargo jobs/test-thread settings, private targets/XDG, matching content tier/fingerprints, frozen patch
bytes, complete manifests and full logs/receipts. Q1 measured 96 cases with per-case outcomes; Q2/Q2C compare A, B and C
case by case and record every detection loss, gain, changed classification and justification; Q4 records the two bounded
corrections and partial-transport challenge. Replay is reproducibility evidence, not independent generalization.
Historical expectations hold only in recorded domains; do not infer general rates or promote historical observation into
a permanent oracle.
