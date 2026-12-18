# Milestone demo releases

Project EGO Milestone 0.2 has one Windows x86-64 engine payload and two package
modes. Release packaging changes presentation and distribution only; it does not
change combat rules.

## Native strategic campaign review (CX-028)

This section records the CX-028 baseline route and original v1 checkpoint
contract. CX-032 adds the current v2 native save format and accepts matching v1
checkpoints; CX-033/034 have separate slots. See the
[current subsystem guide](current/SUBSYSTEMS.md#strategic-campaigns) for mode
selection and newer acceptance routes. The release packaging procedure below
remains the 0.2 historical/operational recipe, not a claim that current HEAD was
released as 0.2.

The main menu now offers **Strategic Campaign** alongside **Play Demo** (standalone
Azure versus automated Crimson) and **Campaign Demo** (short Ford/Watchpost run).
The direct `game/tactical/tactical_main.tscn` scene remains hot-seat. The strategic
entry offers New Campaign and Resume Checkpoint; a new run does not save or
overwrite a checkpoint. Owned provinces and current location are visible on the
linked map, with Keep as the objective. Only adjacent destinations are available.
Scroll the map screen vertically at the minimum window size if needed; roster
records also scroll, so casualties remain inspectable after recruitment.

The native authored opening is 12 gold, 12 turns, Vanguard 20/20 and Scout 4/4.
Home income is 3; Ford/Quarry each 4; Watchpost/Mill each 5; Keep 8. Each friendly
move, completed battle, recovery or recruit spends one turn and then credits all
owned income, including a new capture. Home recovery costs 8 and heals each
wounded survivor by 6; a Home Guard costs 10. Four living units may deploy.
Casualties remain visible and cannot recover. Keep captured on turn 12 still wins.

In battle, Azure uses the existing mouse/tactical controls and Crimson is
automated. **Apply result • Return to map** collects and commits a completed
battle exactly once. An unfinished, invalid or halted battle offers **Abandon •
Return to map**, which commits no result, income or turn. Retry uses the opening
map roster with fresh tactical objects/IDs and does not heal it. A completed
campaign remains on the map; New Campaign starts another run.

**Save checkpoint** explicitly replaces `user://strategic_campaign.json` on the
map, including a terminal map. Godot resolves `user://` in its per-user Project EGO
application-data directory. Leaving the run and restarting the process both use
the same Resume action. Version/content mismatches, malformed JSON and invalid
strategic/roster values display a reason and preserve the current run. Writes use
a complete same-directory replacement; write/publication failure preserves the
previous slot. This is native version-1 plain JSON, with no tactical RNG/session,
mid-battle resume, legacy save import, or future-version migration. Tests inject
unique temporary slots and do not touch the player's checkpoint.

Reviewer interactive WSL route, after the entire patch is ready:

1. Run `"$GODOT_BIN" --path .` and choose Strategic Campaign → New Campaign.
   At Home expect 12 gold, turn 0/12, Vanguard 20/20, Scout 4/4.
2. Choose Ford. Select Scout (the lower Azure unit), then click the adjacent
   Crimson guard to attack. Scout falls. Select Vanguard, then attack the guard.
   Choose Apply result • Return to map. Expect friendly Ford, position Ford,
   **19 gold, turn 1/12, Vanguard 14/20 and Scout 0/4 CASUALTY**.
3. Save checkpoint, return to Main Menu (or quit and restart), choose Strategic
   Campaign → Resume Checkpoint. Expect exactly the same position, ownership,
   **19 gold, turn 1/12, Vanguard 14/20, Scout casualty**. New Campaign before
   Resume may also be used to confirm it never implicitly overwrites the slot.
4. Move Home: 26 gold, turn 2. Recover: Vanguard 20/20, Scout stays a casualty,
   25 gold, turn 3. Recruit: Home Guard 20/20, 22 gold, turn 4.
5. Move Ford: 29 gold, turn 5. Choose Watchpost; select Vanguard and attack the
   adjacent guard, then Apply result. Expect 41 gold, turn 6, Vanguard 18/20.
6. Choose Keep; again attack with Vanguard and Apply result. Expect **Victory,
   position Keep, 61 gold, turn 7/12, Vanguard 16/20, Home Guard 20/20, Scout
   casualty**. Inspect the terminal map and verify New Campaign is available.

Second route, without services: New Campaign → Quarry → Mill → Keep. In each
battle select Vanguard, attack the adjacent guard, then Apply result. First
capture: Quarry, 19 gold, turn 1, Vanguard 13/20, Scout 4/4. Save/Resume there
preserves those values. Mill: 31 gold, turn 2, Vanguard 11/20. Keep: **Victory,
51 gold, turn 3, Vanguard 9/20, Scout 4/4**. Both short routes were executed by
the headless model and mouse-driven lifecycle tests; this protocol remains the
reviewer's interactive visual/input acceptance, not an original-game observation.

## Prerequisites

- a clean tracked worktree and index at the revision to release;
- Git and Python 3 for the builder;
- For the accepted CX-038 runtime, set `GODOT_BIN` (or `--godot`) to the official
  editor reporting `4.8.stable.official.6b1d9928d`. Install matching Windows
  templates including `windows_release_x86_64.exe` in the editor's
  `export_templates/4.8.stable/` (normally under `~/.local/share/godot/`
  on Linux). Do not reuse the 4.3 editor or templates.

The tracked preset is `Windows Desktop
x86-64` in `export_presets.cfg`; it exports `Project EGO.exe` plus the external
`Project EGO.pck`. CX-039 additionally requires exactly one `ego_gdext.dll`
at ZIP root. Pair manifest v2 records its SHA-256 and equality. Both stages
build from tracked sources before cache validation. Install the pinned Rust
and MinGW toolchains described in the [foundation report](CX039_RUST_FOUNDATION.md).
The executable smoke must also pass the production grid and RNG vectors.

## Build commands

`tools/build_demo.py` remains the authoritative single-mode packager for
ordinary developer builds. From a clean committed revision, for example:

```bash
python3 tools/build_demo.py --mode public --milestone 0.2
```

The official public/private path is the small pair wrapper. In the accepted WSL
setup, run it from the Windows-backed worktree and put its temporary export tree
under a Windows-backed caller-owned parent:

```bash
python3 tools/build_release_pair.py --milestone 0.2 \
    --asset-root .local/eador_assets --staging-parent /mnt/d
```

The pair wrapper runs the existing packager once per mode, requires both runtime
smokes, and then reopens both ZIPs through the existing public/private scanners,
exact private-closure validator and runtime identity checks. It writes the
ignored sidecar `dist/Project-EGO-Milestone-0.2-release-pair.json` only after the
complete pair passes. The sidecar records commit, Godot version, deterministic
epoch, artifact and runtime hashes, inventories, content-boundary results and
smoke results.

An official pair uses the exact released commit timestamp. An explicitly set
`SOURCE_DATE_EPOCH` takes precedence. Thus both modes receive the same
`built_at`, and repeated packaging with the same tracked commit, Godot payload
and private closure is byte-identical. This is not a promise across arbitrary
Godot versions: the exact reported Godot version is recorded. Single-mode
ad-hoc builds retain wall-clock timestamps unless `--reproducible` or
`SOURCE_DATE_EPOCH` is selected.

The builder refuses tracked index/worktree changes. It materializes exact
tracked `HEAD` with `git archive`, so ignored files, untracked worktree material
and local/private data cannot enter the export project. Each invocation creates
one uniquely owned temporary directory below the selected parent and removes
only that child; it never recursively removes the caller's parent. The portable
default remains ignored `.release_staging/`. The engine/PCK cache remains keyed
by exact commit and Godot version under ignored `dist/.engine-cache/`.

Output is written to:

```text
dist/public/Project-EGO-Milestone-0.2-Windows-x86_64.zip
dist/private/Project-EGO-Milestone-0.2-private-Windows-x86_64.zip
```

Each ZIP opens directly at the application files. `BUILD.json`, `BUILD.txt` and
`demo-info.txt` record Project EGO, milestone, exact commit, Godot version, mode
and UTC build time. The visible menu subtitle and About dialog use adjacent
`BUILD.json`; development runs use an explicit development fallback and generate
no tracked metadata file.


## Window, resizing, and Windows DPI acceptance

Milestone 0.2 requests a 1152×648 logical content area and enforces a 960×540
minimum. This default was selected to leave room for Windows decorations and the
taskbar on a 1920×1080 desktop at 150% scaling; it is not an arbitrary increase
to conceal clipping. Below the minimum the OS blocks further resize. Between the
minimum and default, the battlefield uniformly scales inside its region and the
right panel remains fixed-width with vertical scrolling. Above the default,
`expand` aspect handling uses the additional logical area and the battlefield
continues to fit without crossing the panel.

Godot high-DPI support is explicitly enabled. The project uses
`canvas_items` plus `expand` with the default content scale factor of 1.0, so
fonts, Controls, battlefield presentation, and optional textures share one
scaling path. Do not add a Windows compatibility override or a separate font DPI
multiplier, either of which can double-apply scaling. Pointer input is transformed
back into `TacticalBattlefieldView` local coordinates before
`TacticalCoordinateAdapter` hit testing.

Portable tests validate logical layout at 960×540, 1152×648, and 1440×810. They
do **not** change or simulate the user's Windows display scale. Before a
Milestone 0.2 release, run the exported public and private builds using this
manual matrix and record the scale shown by **Settings → System → Display →
Scale**:

| Windows scale | required check |
|---:|---|
| 100% | menu, both dialogs, tactical play, minimum/default/larger resize |
| 125% | same checks; verify text and mapped/fallback artwork scale together |
| 150% | **required release gate** on 1920×1080; verify the default opens wholly inside the work area |
| 200% | verify minimum-size usability on an available work area and record any OS work-area limitation |

At every scale verify Play Demo, Controls, About This Build, Quit, selection,
movement, melee, ranged, pass, cancel, long refusal/event text, scrollbars, panel
containment, and pointer-to-hex accuracy. A headless logical-size PASS must never
be reported as a Windows DPI PASS. Do not change the user's scale automatically.

## Public/private content boundary

The **public** package has the executable/PCK, build metadata and recipient
README. It intentionally has no original-derived presentation. The packager
fails closed on local-asset trees, `.local`, DAT files, extraction manifests,
EGOgrabber material and developer path leakage. Fallback terrain, units,
portraits and UI remain playable without any local files.

The **private** package adds only `local_assets/` beside the same executable and
PCK. The builder strictly validates the prepared version-1 index and version-1
or version-2 mapping, calculates the exact set of mapped image keys, rejects
unknown fields/types, missing files, traversal, absolute paths and escaping
symlinks, then copies only that closure. It writes a new runtime index whose
relative paths stay inside `local_assets/`; DAT files and extraction directory
layout are never copied. Private/local artifacts remain outside the public
release pipeline and are never tracked.

At runtime `TacticalAssetResolver` chooses presentation roots in this order:

1. explicit index/mapping or `EGO_ASSET_ROOT` supplied by a test/tool;
2. exported executable-adjacent `local_assets/`;
3. development `res://.local/eador_assets/`;
4. project-authored fallback rendering.

An absent optional root is normal and does not affect canonical content
identity or combat state.

## Fresh-clone rebuild and reproducibility procedure

Milestone 0.2 and its official public/private pair are already accepted. The
following commands document how to rebuild or repeat the accepted checks from a
fresh clone at the exact release commit on a Windows-backed volume; they are not
pending original-release acceptance instructions. A public-only rebuild does not
require local/private assets:

```bash
git clone <reviewed-project-ego-source> /mnt/d/project-ego-release-0.2
cd /mnt/d/project-ego-release-0.2
git checkout --detach <exact-release-commit>
python3 tools/build_demo.py --mode public --milestone 0.2 \
    --reproducible --staging-parent /mnt/d
python3 -m pytest -q tools/test_build_demo.py tools/test_build_release_pair.py
```

With a valid prepared private root outside tracked Git content, repeat the
official pair build/check:

```bash
python3 tools/build_release_pair.py --milestone 0.2 \
    --asset-root <prepared-private-root> --staging-parent /mnt/d
```

A public-only rebuild can be checked without the private root. Repeating the
pair checks requires that root, both artifacts passing all scanner, smoke,
identity and closure gates, and the generated pair manifest. Record the exact
commit, Godot version, pair-manifest hash, both artifact hashes, runtime smoke
results and Windows DPI matrix. Determinism is guaranteed for packaging a fixed
Godot export payload; independent PCK export byte identity is not claimed.

## Recipient workflow

Private-demo recipients need only:

1. Extract the ZIP.
2. Run **Project EGO.exe**.
3. Choose **Play Demo**.

They do not install or configure Git, Python, Godot, EGOgrabber or an original
game. The public workflow is the same, using authored fallback visuals. For a
developer's direct tactical route, run:

```bash
"$GODOT_BIN" --path . game/tactical/tactical_main.tscn
```

The normal project launch opens the milestone menu.


## CX-029 graphics review

The current presentation patch is at REVIEW, independently of the accepted 0.2
artifact record. See [CAMPAIGN_PRESENTATION.md](CAMPAIGN_PRESENTATION.md) for its
local mapping/bundle/capture commands. Run the existing CX-028 service route
above with the Province Map / Home tabs: recovery and recruitment now occupy
Home's separate view. Roster rows show portraits, life and casualty state and can
be selected for inspection. Map ownership shields and the HERE ring are separate.

The executor validated automated local/fallback/partial input and layout at all
three logical sizes. All five rendered capture modes passed outside the
sandbox and the interactive WSL playthrough passed. Windows export and DPI
verification remain separate platform checks.
