# CX-038 — Godot modernization: accepted

Frozen base `b29945a2fc1947bd8731994da8c78b98a66a1c44`. Reference `4.3.stable.official.77dcf97d8`;
review candidate `4.8.stable.official.6b1d9928d`. The original executor
checkpoint below was BLOCKED on packaging; the subsequent owner correction
and independent acceptance are recorded at the end.

## Automated checkpoint

Passes/skips, owner logs in `.local/cx038/`:

| Run | Python portable | Godot portable | Python content | Godot content |
| --- | --- | --- | --- | --- |
| Owner baseline | 417/9 | 63/1 | 424/2 | 64/0 |
| `bash "$EGO_CX038_GATES" candidate` (`E2.log`) | 420/9 | 63/1 | 427/2 | 64/0 |

Explicit requires-pack passed (Python 1, Godot dependency discovery). Both
clean imports passed with class cache and byte-identical source inventories.
`candidate-tree.json` lists all 188 paths and SHA-256 values as tested, digest
`1a85a079efcbeb48b1f27a376ff0291857595e516d797a6e19863f838293e860`; identical to the
owner package snapshot inventory. Only this handoff and the two state markers
postdate the tested tree. `checkpoint.json` in the same local directory lists
the final paths and hashes. See `state.md` for commands and investigation logs.

## Blocking package evidence

`bash "$EGO_CX038_GATES" package` exited 2 (`pkg.log`,
`package.WCLgcfbk/package.log`). The owner snapshot exported Windows EXE/PCK
but could not start the first staged `Project EGO.exe`: errno 13, permission
denied. WSL2, Linux-backed staging; cached executable mode 0644 and staging
uses `copyfile` without preserving execute bits. Neither required smoke is
verified; no passing pair manifest or final inventories. No bypass or publication.

A temporary execute-bit fix in `tools/build_demo.py` caused the next candidate
preflight (`E3.log`) to reject stale Genesis sources or generators. That file
is hashed by `content_prepare.py`. Stopped, withdrew the temporary change,
left all sealed data alone and did not retry. Owner: verify the seal, provide
Windows-executable staging via the owner gate (or separately authorize and
validate a generator change), rerun candidate and package, inspect the full
diff and complete interactive review. The permission hypothesis is not a
verified fix.

## Measured compatibility issues

Run `"$GODOT_48" --headless --path . --import`, then the same invocation
with `--script tests/test_<name>.gd` instead of `--import`. Evidence below
is from local probes, not a claim about undocumented engine internals. Paths
for logs are relative to `.local/cx038/`. `previous/modern-48-{portable,content}.log`
and `initial-test_*.log` agree on all four failures.

- **scenario**: 27 false mismatches, e.g. life 25 vs 25.0 and damage arrays.
  Comparing `str()` confused JSON doubles with different values. Only the
  fixture final-state schema has the new comparator: numeric leaves are
  integers, including nested status data. Expected doubles must be finite,
  integral and strictly within ±2^53; actual floats never qualify. Check
  unit count, keys, types, array order and exact leaf equality. Added positive
  and adversarial checks; `B-final.log` passes including unchanged traces and
  five-run determinism. No fixture, oracle or simulation edits.
- **castle_presentation**: one failure. After Market, Archery Range was
  fourth of six, fully visible at y=366–401 inside 107–487. Its focus correctly
  left the offset at zero. Retain its inspection check; require the actual
  last card (Guard Tower at y=518–553) to start clipped, receive focus,
  scroll and fit. No runtime scroll change.
- **contested_presentation**: one failure. Direct child-window injection
  missed Contested. Route through the embedding root with the window offset;
  verify the hovered target and no early transition, then deferred change
  after release. Independently the wrapping help label inflated the initial
  window to 270×2631. Seeding width or disabling wrapping after attachment
  did not fix that first measurement. Create a plain label from the outset
  with the same text, font and explicit break (437×377, origin 261,81).
  This is the only production script edit.
- **reference_layout**: six failures across three sizes. At minimum the
  enabled action center (73,90) in the picker at (248,139) needs (321,229)
  in the parent. Direct window motion had no hover and the picker remained
  open, so Space correctly did not pass. Parent routing fixes both. Disabled
  spell, targeting, cancel, keyboard choice, shrink and focused Space remain
  exercised; explicitly check focus and modal state before Space.

See `trace-*`, `geometry-*`, `parent-*`, `unwrapped-*` and `C-test_*` logs.
No sleeps, input bypass or keyboard policy change. Exact touched-file gdlint
comparison: zero before and after (commands in `state.md`).

## Source and gate policy

Keep the 4.8 compatibility flag, GL renderer, scaling, minimum size and DPI
settings. Include all 168 generated `.gd.uid` files adjacent to imported
scripts (70 core, 28 game, 3 content/campaign, 67 tests); no artificial IDs
for ignored tools or experiments. The owner scope check verifies syntax,
adjacency and uniqueness. The first **clean** portable scan (`E.log`) passed
tests but caught source drift. All three SVG imports gained only the same
nine engine defaults: compression quality mode/UASTC/RDO, mipmap alpha
coverage/threshold and identity channel remaps. Existing lossless compression,
disabled mipmaps and source assets are unchanged. Keep those schema additions.

Use the pinned executable via `GODOT_BIN`; runner validates `--version`
before clearing cache, rejects import errors, aborted scans, missing/empty
class cache and unexpected skips. As in baseline, portable's absent optional
local index logs a diagnostic SKIP inside a successful probe; the sole counted
skip is requires-pack. No new skips. Runner tests include wrong version,
silent import failure, explicit errors and unexpected skip. Launch/release
instructions and capture prerequisite updated; historical 4.3 results and
synthetic manifest values remain historical. Export explicitly excludes
experiments in addition to the ignored subtree and existing filters. No
change to tracked-only staging, public exclusion of private assets, separate
private closure, external PCK, package scanners or runtime smoke requirements.

## Original manual review checklist

Use a disposable user profile; record OS, exact version, window size, display
scale, resource mode, steps and outcome. Run the pinned editor executable
with `--path .` on native Linux and Windows where available, **not** headless.
Repeat pointer and keyboard routes at 960×540, 1152×648 and 1440×810; resize
while open and back. Check Windows DPI per [release guide](DEMO_RELEASE.md).

1. Tab through menu rows, open Options with Enter and return; verify focus,
   sound and pointer alignment. Choose Strategic Campaign → New Campaign.
   Verify the controls dialog fits, including help and dismissal. Inspect a
   distant province; Map → Home → Map should not move the army or spend a turn.
2. From fresh Home open construction by pointer. Tab to Market Build and
   accept. Verify 7 gold, Built, disabled repeat purchase and focus on Inspect.
   Navigate through Archery Range to the last card; check auto-scroll at
   minimum, full Inspect visibility and reverse navigation. Return to settlement.
3. Reopen Campaign controls. Press Contested: do not switch on mouse-down;
   release once, verify a single transition, no stuck modal. Travel and end
   turn into rival defense; check save disabled during suspension, defend
   with keyboard, select a unit by sprite and attack by pointer. Check return
   and repeat with concession; verify the rival turn completes.
4. In standalone tactical play, select Vanguard with a legal adjacent target.
   Open Unit actions; shrink while open. Spells must do nothing. Choose Stamina
   Drain by pointer; Cancel without executing. Repeat with focus and Enter,
   Escape then choose again and attack. Verify playback and Skip. Restart,
   focus the command button and press Space: one pass, no picker.
5. Follow [the release progression and checkpoint route](DEMO_RELEASE.md)
   from a fresh campaign through Ford. Save, quit, restart and Resume: Ford,
   19 gold, turn 1/12, Vanguard 14/20 and Scout casualty. Continue Home,
   recover and verify progression. Compare fallback and explicitly configured
   local presentation: same commands and results, readable controls and art.
6. Launch each extracted Windows pair member separately without a source tree;
   check public fallback vs private local resources, start, battle, save,
   restart and resume. Record any untested platform rather than inferring a pass.

## Rollback

No adoption or publication here. Retain the accepted tree at the revision above
and use its pinned 4.3 editor and matching templates, never the upgraded tree
or its import cache. If rejected, leave candidate evidence separate; the owner
can relaunch and rerun baseline gates on that clean reference. No fixture,
checkpoint, rules or data migration to reverse.


## Independent review and acceptance

18 December 2026. Godot 4.8 is accepted as production runtime; no Rust
production adoption or gameplay change. The original blocked checkpoint is
retained above as historical evidence.

The owner recovery added POSIX owner execute permission only to the staged
Windows executable immediately before the original smoke invocation. No
cache mutation, smoke marker relaxation, package payload change or alternate
test executable. Two tests cover mode handling and preservation of smoke
failure. The owner regenerated the Genesis snapshot from pinned local
inputs and required complete manifest equality except the authorized
`build_demo.py` generator hash; the old seal and artifacts were preserved
in the recovery backup. NH was unaffected. The owner sequential candidate
and package gates completed, with scope 191 paths. No updated Python
pass counts were supplied after the additional tests; the original E2 counts
above remain the executor's actual reported counts.

Package evidence (disposable snapshot, not release):
`package.qzEkvgA9/repo/dist/Project-EGO-Milestone-cx038-review-release-pair.json`.
Both actual Windows executable smokes passed via the owner package driver.
Reported artifact SHA-256:

- Public: `2c4390a339d2bbd6eee215c46cd68ee991298dd91d2ca86ab688cd1cfc1feea1`.
- Private: `985ab330dea6a91ae517203be8f2c4d2e2e912e19ade03d183291e51e25e0ed3`.

Independent source review applied the 191-path patch
(SHA-256 `b44f0afd18f4ba85ec83f72edf129b17d2475a7d13f5e88d8fdfb9ec66e8a210`)
to the reconstructed accepted CX-037 tree. All 189 checkpoint file hashes
matched; only the two approved packager correction files were additional
and matched the supplied correction exactly. All 168 UIDs were unique and
adjacent to their corresponding scripts. The task differed from the frozen
contract only in state. Oracle scope, deliberation, lineage and hygiene
checks passed (four prior lineage classification notices remain).
Independent runner unit tests: 13 passed. Independent portable Godot 4.8
clean import and standalone suite: 63 passed, one expected missing-pack
skip, zero failures; no tracked or untracked source metadata drift.
The reviewer did not reproduce the private content or Windows build on
the review machine; those gates were run by the owner.

Owner interactive review reported that the game looked fine in-game.
This is a qualitative manual smoke, not a separately logged exhaustive
resize/DPI/platform checklist or a native Windows visual validation.
Combined with the automated coverage and reviewed diff it is accepted for
the runtime cutover; future release work should retain the full manual
checklist above. No new release or compatibility claim is made.

The accepted 4.8 configuration and script UIDs now form the production
baseline. Use the pinned 4.3 CX-037 tree and its original content seal for
rollback. Preserve the CX-037 experiments unchanged; any Rust production
migration is separately scoped and accepted.
