# CX-036 — initial BLOCKED handoff on b741d4a

Historical initial execution result. Owner amendment 1 in the task contract
authorizes bounded incomplete-content composition and provisional progression
policies, and reopens execution. The original measurements below are preserved;
the executor must add a fresh Continuation 1 results section before next handoff.

No playable progression entry yet. No new native campaign, original executable
run, binding write, oracle change or claim of exact compatibility. Keep the
current STATUS baseline. Review untracked files as well as tracked diffs.

## Initial blockers (before owner amendment 1)

1. Strict Genesis Scenario composition (DELIB-0007) fails even for ordinary
   unit/4 against unit/1: mandatory replacement units 21,37,56,65 have
   unbound abilities. Diagnostics include opcodes 15,28; 50; 14,43,50;
   28,50,2019 respectively. Supply reviewed supported bindings/handlers
   or explicitly authorize a bounded incomplete-content route with diagnostic
   handling and no reachable replacement. No switch to native or weakened gate.
2. Provide an address-free PROG-002 prerequisite and prior-selection weight
   calculation including a worked repeated-value vector. R15 remains conditional
   on a reachable consumer. Supply class/skill generation, automatic parameter
   schedule and effect/sprite bindings for one hero path through levels 10/20.
   See [requests](observations/requests/) CX036-UNIT-01, CX036-HERO,
   CX036-XP and CX036-MEDAL-01. These are specifications, not results.

## Reference and capability matrix

Use the launcher environment and [pins](reference/CX036_SOURCES.json).
`python3 tools/content_prepare.py verify --snapshot all` verified both copied
CX-035 bundles including generator inputs; all eight installed Genesis runtime
files matched the sealed pack. 202 pinned SHA-256 checks matched before and
after interruption. The new NH documentation hash 1ae1b24e… is distinct
from registered 05b7469f…; no substitution. Genesis 1.05.1 applicability
to 1.05.2 is owner-reported only. See linked notes for commands and hashes.

| Area | Capability / boundary |
|---|---|
| A | [Books](reference/CX036_REFERENCE.md): `python3 tools/reference_books.py prep` then `verify`; 180 + 192 pages and 41 Text files. [Observations](reference/CX036_OBSERVATIONS.md): `python3 tools/observation_index.py`, 42 captures, NH 25.0101 only. |
| B | [Identified NH](reference/CX036_DISTRIBUTION.md): `python3 -m tools.cx036_nh verify nh-26.0620.f01`; discovery, not a runtime pack. Independent extractions matched; malformed /290 level 7 held. All three tools rejected damaged copies. |
| C/D | [Battle facts](reference/CX036_FACTS.md) and documented XP below. Tactical hooks opt-in. Strict real encounter stopped before combat; duplicate outcome guard not verified with pack. |
| E/F | [Unit](reference/CX036_UNITS.md) and [hero](reference/CX036_HERO.md) threshold functions and tests, not selections, advancement or persistent effects. NH bounded arithmetic only. |
| G | [Medals](reference/CX036_MEDAL.md): isolated /4 and /5 helper, not full nomination or real battle award. |
| H | Data-only registry with command journal, owner/revision, dependencies and restrictions. No integrated checkpoint, presentation, UI controls or command routing. |
| I | Held on D–H. No two-encounter demonstration, milestone run, UI capture or pending campaign replay. Native authored rewards untouched. Owner visual and diff review outstanding. |

## XP and sequencing

Genesis `mechanics.html#8` STATED, neutral difficulty (#1): sum killed
unit Exp times (10 + earned level)/10, including summons, plus ten per
enemy hero level. Apply living hero army bonus. Hero receives 30% scaled
by personal bonus, then participates in both remaining shares. Split the
balance (whole pool without hero) 40% by rounds alive, 60% by activity.
Start at one; add melee/ranged kills ×20/10, melee/ranged damage ×2/1,
received damage, cast stamina ×3, Healer restoration ×2 and spent stamina.
Lost dead/summoned unit shares stay lost; dead hero award flags deferred
advancement until subsequent victory. No losing award. NH `#xp` instead
states 40/24/36 with different summon and hero participation; no fallback.

`core/progression/documented_profile.gd`: edit `defaults()` copy before
one `configure` call. Enhanced base, weights and percentages 0–100 integers;
manual/auto unit policy (selection held); null/unlimited per battle and three
lifetime by default, both nullable nonnegative. Strict fixes defaults and
one per battle. Identity hashes sorted mechanical settings only. XP API
accepts up to 1000 unmodified pool XP, 1000 aggregate rounds, 100000
aggregate activity, bonuses through 100%; reject missing activity. Provisional
floor-final-v1 uses integer ratios and returns lost and unallocated numerators
with common denominator, including empty shares. Not recovered rounding.

`decision_registry.gd`: construct with config and snapshot identities and
resolution policy. Submit topologically ordered rows; query `pending`,
`detail`, `blockers`; use `offer` for deferred generation, `resolve` for
choice/ack, `snapshot` and `restore` for journal replay. Enhanced allows
independent order. Strict follows submission order, not an original category
order claim. NH-001 owner reports sequential windows; NH-001-005/007/008
are references only. Caller still needs atomic game effects and live checks.

## Validation

Ran owner `$EGO_CX036_GATES` separately with `portable` and `content`
(asset overrides unset on entry). Godot 4.3. Logs private in `.local/cx036`.

| Mode | pytest | Godot |
|---|---|---|
| Portable PASS | 408 pass, 9 skip | compile PASS, 59 pass, 1 skip |
| Content FAIL | 415 pass, 2 skip | compile PASS, 59 pass, 0 skip, 1 fail |

Only `tests/test_documented_encounter.gd` failed. Direct run failed on
composition; added mandatory replacement preflight, which reported unit/21
in the gate without retrying combat. Requires-pack discovery passed. Driver
stopped at Godot; ran remaining `python3 -m pytest -q -m requires_pack`
(1 pass, 0 skips) and `git diff --check` separately. No new lint findings
on changed GDScript (10 inherited scenario findings). No test bypass.

Targeted `python3 -m pytest -q` for tests/test_{reference_books,cx036_nh,
observation_index}.py passed 3/8/2 respectively. Godot `--headless --path .
--script tests/test_<name>.gd`: battle_experience, battle_facts,
unit_progression (12 checks), hero_progression (33), medal_progression
(2048 seeds), decision_registry (37 checks) passed. Arithmetic vectors are
synthetic, not original-game observations. No second Python implementation.

## Continuation 1 results

Owner amendment 1 supersedes the earlier development holds. The preceding
report is historical. See [policy matrix](reference/CX036_A1_RUN.md) and
its companion matrices for tests, assumptions and fidelity questions.

### Play

Use the verified CX-035 local Genesis bundle and pack, and for NH use
`python3 -m tools.cx036_nh prepare nh-26.0620.f01` with pinned inputs.
Launch the application, select Progression, then Start Genesis → Fight →
Auto battle, or issue orders manually. Keyboard: Tab and Enter. In the
default seed 11 auto demonstration a wounded guard earns /12 and both
survivors level. Inspect the medal notice, choose the hero first, save,
load, and finish remaining decisions before fighting again. Compare strict
order with enhanced on the same settings. The single expedition save slot
is available between battles, not mid-combat. Specialize and Promote use
separate near-threshold starts. Start NH exercises unit progression only.

| Area | Integrated capability | Limits |
|---|---|---|
| Genesis | Real unit/1 and warrior /40, Genesis tactics, permissive diagnostics, counter and partial-round XP, persistent wounds | No reachable replacement or unbound passive; strict loader unchanged |
| Growth | Ordered cumulative offers, manual or automatic unit choice, manual skills, class branches 5/6 and promotion | Scalar adaptations, not all opcodes or class abilities; fallback presentation |
| Awards | Automatic, separately acknowledged; compatible subset of §11 with stat/upkeep effects | Only available channels, no full catalogue or legacy RNG claim |
| Decisions | Mandatory turn/deployment boundary, independent order or strict sequence, command replay and mid-resolution restore | Expedition only; no new transfer or strategic event gameplay |
| NH | Identified 26.0620.f01 unit/1 and upgrade tables through shared pipeline, explicit native tactics | No NH hero, medal or tactical parity claim |

### Checks

`"$GODOT_BIN" --headless --path . --script tests/test_<name>.gd` passed
for documented_encounter, hero_advancement, unit_advancement, medal_progression,
progression_run and progression_ui. The integration script checks duplicate
refusal, two victories, pending restore, persistent stats, automatic choice,
strict order, independent limits, both milestones and real NH advancement.
`"$GODOT_BIN" --rendering-method gl_compatibility --audio-driver Dummy --path .
--script tests/test_progression_ui.gd` passed scripted interaction with private
setup, battle and pending PNGs. Independent owner presentation and diff review
remain required. Changed GDScript lint: 10 inherited findings, no increase.

Owner `"$EGO_CX036_GATES" all` (asset overrides unset on entry) exited 0:
portable pytest 408 passed / 9 skipped, Godot 63 passed / 1 skipped;
content pytest 415 passed / 2 skipped, Godot 64 passed / zero skips.
Both compile checks passed. Requires-pack pytest 1 passed / zero skips,
Godot pack discovery PASS. All 202 pinned inputs rechecked unchanged.
REVIEW, unstaged. Partial child telemetry across sessions (not total cost):
4,170,803 input / 46,263 output tokens.

## Reviewer correction — transaction and capability boundaries

Pending owner revalidation on the required 4.3 host. The completed tactical
outcome is now prepared read-only and consumed only after detached progression
finalization succeeds. Failed finalization keeps the completed encounter and
unchanged persistent queue available for explicit retry; the retry adds no
extra tactical order or replay event. Standalone collection remains apply-once.
NH deployment refuses unsupported hero, summon and other unit projections
before combat; this milestone offers the previously reviewed ordinary unit/1
slice only. NH rejects non-default medal settings at start rather than claiming
an effect (default settings are accepted as an inactive shared schema field).
Presentation states that heroes and medals are unavailable on NH. No reward
arithmetic, selection policy, compatibility code or old checkpoint schema changes.
An unaccepted earlier expedition save with an unsupported NH medal policy is
explicitly refused on replay; no silent normalization. Real content regression
and portable tests remain required before acceptance.

## Independent review and integration closeout

2026-12-18; owner host, native Linux Godot 4.3.stable.official.77dcf97d8.
The reviewer correction was revalidated on the owner host with the focused
documented-encounter, progression-run and progression-UI scripts and the full
standing gates. Original executor worktree portable pytest 408/9 and Godot
63/1, content pytest 415/2 and Godot 64/0 (passes/skips).

The accepted candidate was checked in a temporary Git index against the frozen
executor tree (64 paths), and checked for applicability to
`b409df871fece3fdef3a355cbf86c82bd796d266` (the intervening four harness-pilot
paths were disjoint). Candidate SHA-256:
`8b5e108dfbd9134e1da0a85faf79881439c8b442873a25dacfc56cd561798562`.

A separate detached integration worktree applied the exact reviewed candidate
on that integration base; the owner copied the sealed content and requisite NH
artifacts, verified the resulting tree, then ran the original standing commands
using an owner integration driver. An initial reviewer-driver working-directory
defect ran pytest in the wrong checkout and stopped at oracle scope; it was
corrected by explicitly entering the integration worktree after preflight.
Those initial results are not acceptance evidence.

| Combined-tree mode | pytest | Godot |
|---|---|---|
| Portable | 417 passed, 9 skipped, 1 inherited warning, 8 subtests passed (7.85s) | compile PASS; 63 passed, 1 skipped, 0 failed |
| Content | 424 passed, 2 skipped, 1 inherited warning, 8 subtests passed (7.67s) | compile PASS; 64 passed, 0 skipped, 0 failed |
| Required content | 1 passed, 425 deselected (0.73s) | pack dependency discovery PASS |

Both standing modes passed, including source and sealed snapshot verification
in content mode. The warning is the inherited pytest return-value warning in
the public-lineage test. Nine harness pilot tests are included, without billable
agent calls. Contract-specific reference preparation, reproducibility,
corruption rejection, observation indexing and rendered interaction checks are
recorded in the preceding handoffs; no claim that the combined standing gate
reran every one of those independent checks.

Accepted boundaries: the progression chronicle is a diagnostic UI, not a
production visual design. Automated interaction and rendering passed; independent
aesthetic acceptance is explicitly deferred by adoption of this owner closeout.
No exact weighting, rounding, selection/RNG order or full medal/class/effect
compatibility claim is made. The identified NH route remains ordinary unit/1
only, using explicit native tactics; unsupported hero/summon/other-unit
projections and non-default medal policy are refused. Generalized snapshot
registration remains a follow-up beyond the reviewed explicit registry path.
CX036-XP, CX036-HERO, CX036-UNIT-01 and CX036-MEDAL-01 remain evidence requests.
All existing provenance, binding and release holds remain. DONE refers only
to the bounded amended implementation, not a new packaged release.

The owner closeout changes documentation and task status only; no runtime
implementation, test or source data changes are included after the combined
gate.
