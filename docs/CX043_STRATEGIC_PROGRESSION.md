# CX-043 — Native campaign and progression simulation

Status: accepted.
Implementation commit: `104503a`.
Frozen base: `bd331e5f20256ec3f12ab6af9e74624c3a64e458`.

## Authority

- `ego_core::campaign` owns strategic, contested and province simulation,
  roster transactions, encounter binding, policy and checkpoint/replay.
- `ego_core::progression` owns expedition lifecycle, experience, thresholds,
  unit and hero advancement, medals, decisions and advancement transactions.
- `ego_gdext` provides native-backed interfaces, ordered value translation,
  live-session coordination and checked digest-provider integration.
- GDScript retains authored content, VAR ingestion and normalization,
  deployment composition, consumer facades, presentation and persistence I/O.

Existing checkpoint formats and intended gameplay are preserved. Strategic
v1/v2, contested v3, province v4 and expedition/1 retain their supported
compatibility boundaries. This migration makes no new original-game
compatibility claim.

## Independent correction disposition

Accepted corrections:

- F1: staged campaign transitions and atomic encounter publication.
- F3: checked digest failure propagation.
- F4: native authority over campaign, expedition and reward inputs.
- F5: advancement queue transaction atomicity.
- F6: configured encounter and deployment participant identity.
- A1: Godot-compatible bounded RNG, historical rewards and save restoration.
- A2: existing campaign API and checkpoint codec behavior.
- A3: staged expedition lifecycle and journal coherence.

F2 (extended semantic modifier observations), F7 (normalization consolidation)
and F8 (content-adapter cleanup and duplicate tables) remain deferred. They
are not implicitly authorized implementation tasks.

## Acceptance

- Independent Codex review: PASS after corrective implementation.
- Rust formatting, strict Clippy and locked workspace tests: PASS.
  Final ego_core count: 118 tests.
- Portable Python: 417 passed, one expected skip.
- Portable Godot: 64 passed, one expected skip.
- Content Python: 418 passed.
- Content Godot: 65 passed.
- Required-pack test: passed without skip.
- Independent Godot/Rust RNG comparison: 3564/3564, including draw
  results, post-draw state and next-word consumption.
- Frozen differential: both baseline outputs byte-identical,
  89675 bytes, SHA-256
  `6892aad16d4f2f494781a30862c6ba8d5717799d21d29335542cbb875c39458f`.
- Exact accepted formatted implementation tree:
  `055ae3a59698f7ea6ca15eb34aa813d1450ea77e`.
- Windows public/private package pair: PASS; identical 7112192-byte
  native DLL, SHA-256
  `6f96f6d706bd7f571ab14e02fad692083714338566b53bdcfca69931a8f3c3e0`.
- Owner interactive acceptance: PASS.

Existing regression suites remain. No oracle expansion or test retirement
was authorized. Temporary differential and execution artifacts are retired
after acceptance rather than maintained as permanent parallel harnesses.

The preliminary integration audit and temporary probe remain available
through Git history at `104503a`; that audit is historical, not the current
finding disposition. Permanent regression tests encode the accepted
corrective behavior.
