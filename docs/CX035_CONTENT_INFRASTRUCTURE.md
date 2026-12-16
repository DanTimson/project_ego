# CX-035 — private content and execution handoff

Frozen HEAD = local main `1ddb3111b0cc3ba3678c45795ac69f852cc2b116`.
Mixed research worktree only. [Operator guide](LOCAL_CONTENT.md) and
[contract](codex/tasks/CX-035.md). Owner: Daniel Timson; independent whole-patch
review including new files, ChatGPT review and engine resource review required.
No staging or integration. No gameplay, oracle, release, transfer, profile,
expected-value or binding changes. The pins are for this audited input set only.

## Disposition and measurements

All 13 launcher paths present; private absolute inventory, progress and commands
under `.local/cx035/` (ledger `state.md`). No recursive discovery in the umbrella
`EGO_CONTENT_ROOT` or unrelated historical directories. Use the seven specific
source paths in the guide. `EGO_ASSET_INDEX` / `EGO_GENESIS_AUDITED_EXPORTS`
are prior comparison inputs only. No dependency on `EGO_GRABBER_BIN`,
`EGO_GRABBER_WORKING_SOURCE` or `EGO_GRABBER_HISTORY`; don't substitute or merge.
No executables of the original games used. Do not remove historical or NH inputs.

| SHA256 | Identity |
|---|---|
| `28560fa61212b49a34ef37142145451676fc658b05ed174c7e1de272f3089e3b` | Genesis VAR zip |
| `e61513053b1d8deb4228f56d8cff40a0f340045a3ae292a72c299c3d5d6a0a10` | Genesis DAT zip |
| `ee98bbb76b4d399a42fb3063baa71bb1f6f03e7f2e5d8f1d7f7d873f34d2cdf6` | NH tree, Python sorted-key JSON of relative POSIX names to SHA256 |
| `1f49bd2838a184c69e6b48b26e2bbcd2840cbe8b79ac4f7ec5e748569d7e4560` | Genesis v1, unchanged |
| `40445b51c559f8693ee53b34abff529f405a0a5b9820b958bb8ecc5505d2e446` | NH v1 |
| `df8b9e49818f0b78984eba8a4ca25ce5be830b5f28ac22110422952969e05a82` | Genesis discovery |
| `94e2a6200daf9373bb26b7ec459497a1e40bc3db4d1ec9be5676c2ff1208f481` | NH discovery |

VAR: all 59 tables, 10,263 slash records. Seven explained parser warnings:
prefix/Suffix/credits one-based counts without zero, names four repeated
one-based sequences (quantity, nonmonotone, duplicates), landmark permutation.
Unexpected warnings fail. CampDiff, heroPrice, mercenary, stat and terr_layer
retain ordered globals/sections despite zero records. Raw entries preserve
CP1251 decoded lines normalized to LF; inferred types and generic field groups
are lossy conveniences, not strategic schemas. NH VAR tests are synthetic.

Post-colon whitespace affected 1,440 upgrade fields. Previously 22 single pairs
crashed arithmetic and 1,418 multi-pair fields were ignored. `python3
tools/var/options.py "$EGO_GENESIS_VAR"` now succeeds (71 named schedules).
Strict discovery includes reserved zero: 72 schedules, 20 levels each. Positive
integer pairs except sole 0,0 empty; independent fold of source lines agrees on
4,406 grants, weight 18,239 and cumulative profiles. Also checked 157 positional
ability references and 165 upgrade opcode occurrences; zero unresolved within
that scope. Compared all eight generated runtime tables byte-for-byte against
pre-edit serialization: identical, intentionally retaining legacy fragments there.
Use discovery, not the pack, to inspect corrected schedules.

DAT: `g++ -std=c++17 -O2 "$EGO_GRABBER_SOURCE/src/main.cpp" -o eador_dat`
(in ignored scratch, g++ 13.3.0, canonical b52a3b4945e0b44cb23e9dfa27cd0c21d08e13a9),
`eador_dat list DAT` then `eador_dat extract DAT .` per empty archive directory,
so root metadata is explicitly relative. Built binary SHA256
`c8af368aee25a0b00ee0ef11c66d842b8c01ea86d7f0dc9e91da136c1511239a`;
not identical to prior binary, no output substitution. Two independent Genesis
extractions matched every exported file. Counts match audit: 50 archives,
3,989 objects, 3,652 images, 284 Ogg signatures, 53 other raw. NH DAT-only
unknown release: 60 archives (18 identical, 32 differing, 10 additional),
8,850 objects, 8,040 images, 747 Ogg signatures, 63 other raw. Each has three
1,030-byte raw Site entries (no decoding assumed) and four malformed )GG labels
with Ogg/Vorbis headers. No claim of complete decoder validity.

Presentation: historical 1,953-index subset of 2,602 visual entries; 56 private
renamed BMPs and 170 sound entries verified against regenerated exports (2,828
payload comparisons after path/key deduplication). CX029: 70 slots / 56 images;
CX031 adds five, CX032 separately adds six. No conflicts; checked union using
`map_campaign_art` selection and merge, 81 slots / 66 images in existing minimal
numbered BMP layout. Preserve color-key adaptation in resolver. No standalone
inspection PNG or original sound binding added. Full sound set remains in DAT
exports, not copied from the old review directory.

## Owner-only migration plan

1. **Dry run (default):** `python3 tools/cx035_gate.py sources`. Inspect local
   hashes, then `python3 tools/content_prepare.py verify --snapshot all` on the
   prepared worktree. Check destination environment for prior overrides; stop
   on any different existing target, broken link, unverified pack or conflicting
   assignment. Use a fresh worktree, never overwrite a pack or old art root.
2. Only after independent acceptance select the verified bundle in a subshell
   as in the guide. No move, link rewrite, deletion or shell startup edit. Keep
   the historical ~141 MiB review tree including conversions and audio, archives,
   extractor histories and NH originals. The presentation subset is not a backup.
3. Roll back by exiting that subshell and reopening the previous checkout with
   its original variables. Do not retire anything without a separate decision.

## Patch inventory

- F: root and docs AGENTS, docs WORK_ALLOCATION, codex README/TASK_TEMPLATE,
  queue, CX-035 state, docs README, this handoff and LOCAL_CONTENT.
- A: `tools/var/{eador_var,options}.py`, `tools/extract/build_pack.py`,
  `tools/content_var.py`. B/E: `.gitignore`, `tools/content_{query,prepare}.py`,
  `tools/cx035_gate.py`. C/D: `tools/{prepare_tactical_assets,map_campaign_art}.py`,
  `tools/content_{art,dat}.py`. Tests: `tools/test_content_{art,dat,prepare,var}.py`.
- Private products: `.local/content/{genesis-1.05.2,nh-local-001}` and sibling
  seals, `packs/genesis/data`, `.local/cx035` validation scratch and logs.
  Four bounded child sessions reported 23,399 output tokens combined;
  reliable aggregate parent usage unavailable.

## Validation and outstanding work — historical BLOCKED handoff

Python 3.12.3, configured Godot 4.3 Steam Windows executable over WSL. Ran
these commands before installing the pack (unset asset overrides), then via
`python3 tools/cx035_gate.py content` with the guide's runtime variables:

```sh
python3 -m pytest -q
python3 oracle/test_fixtures_current.py
python3 tools/check_oracle_scope.py --base 1ddb311 --task docs/codex/tasks/CX-035.md
python3 tools/check_oracle_scope.py
python3 tools/check_deliberations.py
python3 tools/check_public_lineage.py
python3 oracle/test_repository_hygiene.py
python3 tools/check_generated_bindings.py
python3 tools/run_godot_tests.py
git diff --check
```

- Portable pytest 379 passed / 9 skipped (prior 356 / 9); content 386 / 2,
  also four passing subtests each, inherited return-value warning. `python3 -m
  pytest -q -m requires_pack` 1 passed. `python3 -m pytest -q -rs` identifies
  both remaining skips as NH roster checks: NH VAR unavailable, no substitute.
  All other non-Godot gates passed; four public-lineage notices remain.
- `python3 tools/cx035_gate.py sources` passed. `python3 tools/content_prepare.py
  prepare --snapshot all` twice, then `python3 tools/content_prepare.py verify
  --snapshot all`: identical output. Manifest SHA256 (excluding seal):
  Genesis 4,177 artifacts `521c340b30f8eb90e255e26ab2a13a5b276cfa50a91afb850884996db24924f2`;
  NH 8,912 `520b0a9c0d4eccebdb9e9d496d328adc496d11a68f678f85cca8387bf1b5ccb3`.
  One whitespace byte added to ignored CampDiff JSON made Genesis verify fail;
  restored exact bytes, all verified again. Ran the guide's queries (fixed and
  retested exact-key pagination), plus `q record names 1`, `q record unknown 0`
  and NH `tables` (all correctly rejected). Synthetic tests cover missing seal,
  stale payloads, malformed references, unsafe paths and collisions.
- Patch audit: `git status --porcelain --untracked-files=all`, `git diff -U0`
  plus new files; 26 allowed text paths only, no private home paths or binary
  data, no file hash match against inputs or products and no added exact VAR
  lines longer than 22 characters. No generated binding changes.
- **Both clean Godot runs failed**: editor `--quit` reported UNC filesystem
  errors and aborted its scan. Missing class cache then caused 53 script failures
  in each mode, not a pass. No checker changed. Worktree-local launcher used the
  configured executable, worktree temp logs, Windows path conversion and WSLENV
  asset forwarding. Separate diagnostic: `"$GODOT_BIN" --headless --path "$PWD"
  --import` and `PYTHONPATH=. python3 .local/cx035/rerun.py` using the runner's
  discovery, subprocess limits and failure predicates on every standalone script.
  Portable: 52 pass, one expected skip (matches prior). Content: 53 pass, zero
  skips including explicit requires-pack success. This does **not** replace
  the clean editor check. Rerun both guide gate modes on a native Godot host.
- Guide's castle capture with an isolated review copy: 15 rendered PNGs in
  `.local/cx035/review/stdout/captures-cx032`, five per mode. All local images
  differ from fallback; partial differs on built home only. First adapter put
  the log option after user arguments, then relayed log and stdout twice; final
  adapter passes log option before `--` and uses native console output once.
  All three capture modes passed. Interaction rehearsal completed for each.
  `"$GODOT_BIN" --headless --path "$PWD" --script .local/cx035/check_art.gd
  -- full` (also `partial` and `fallback` with corresponding environment) verified
  resolver loads, two slots, fallback, and standalone Vorbis decode/playback start
  in mapped modes. Not a listening test. Owner to inspect captures and listen
  locally, confirm union/equivalence with engine reviewer and decide any future
  migration. No source retirement or NH release attribution authorized.

## Reviewer correction — 2026-12-16

Native Linux Godot 4.3 reproduced the content scan abort despite exit zero.
The reviewer-authorized runner correction uses `--import`, rejects aborted
scans and requires a nonempty class cache. Owner reran both full gates:
portable 52 Godot passes / one expected skip, content 53 / zero skips,
no failed checks in either. These results supersede the original host blocker
above, not the original diagnostic evidence. The following correction adds
regression coverage, bounded batch queries and standing ledger policy.
Final corrected gate reruns and owner presentation confirmation were pending at
this correction stage. Historical art inputs remain required; no retirement is
authorized.

## Reviewer closeout — DONE (2026-12-16)

The owner reported both full corrected gates passing, with no failed checks:
portable Godot 52 passed / one expected skip, content Godot 53 passed / zero
skips, and explicit Genesis requires-pack one passed. The final content log
excerpt reports 397 deselected in that explicit tier. Independent portable
pytest: 389 passed / nine skipped, four subtests; independent VAR reproduction
matched the counts above and all eight legacy runtime pack payloads. The
reviewed implementation and correction comprise 29 changed paths, before this
documentation-only closeout. A fresh application to the reconstructed baseline
matched all 29 resulting Git blob hashes. Full DAT extraction and presentation
evidence remain host-side, not independently reproduced by ChatGPT. The owner
accepts preservation of existing presentation; the capture and playback-start
checks do not establish original fidelity or constitute a listening test.

No remaining implementation blocker for CX-035. The queue and task record DONE.
Keep all external source archives, extractor histories and historical art
inputs intact; the generated bundle is not a backup. NH remains DAT-only with
unknown release and no runtime support. New worktrees must provision or verify
their own ignored content using the operator guide; the CX-035 frozen-base gate
is historical after integration, not a general successor-task gate. Canonical
integration is an owner operation, separate from the executor handoff.
