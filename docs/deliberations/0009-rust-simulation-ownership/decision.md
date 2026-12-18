# Decision record — DELIB-0009: Rust-first simulation ownership

## Status

Approved by owner at CX-039 preparation via explicit --approve-rust-runtime.
This supersedes only the GDScript-only production-runtime-default clause of
DELIB-0008 §1. The remainder of DELIB-0008, including selective permanent
Python oracle and module retirement gates, is reaffirmed.

## Decision

Godot 4.8 remains the presentation runtime. Pure Rust is the default target
for new simulation logic and planned incremental migration of existing
simulation. GDScript remains authoritative for each unmigrated boundary;
accepted per-boundary cutover transfers that authority once. No selectable
parallel production engine. A thin typed GDExtension boundary translates
owned values, commands and snapshots; no Godot dependency in the simulation
crate. Existing profiles, rules, deterministic replay, checkpoint format,
evidence and independence obligations remain binding. Preserve separate
identities and no core-to-game dependencies. A migration does not itself
establish original-game compatibility. Native packaging, rollback, exact
differentials and independent owner acceptance are mandatory.
CX-039 first transfers weighted path/reachability and both RNG numerical
state machines, with GD facades; remaining tactical, progression, campaign,
content and AI ownership is deferred to explicit later contracts.
Retain existing oracle and fixtures without expansion; dedicate a separate
decision/task to any redundant mirror retirement and replacement evidence.

## Consequences

Rust production introduces toolchain, adapter and packaging obligations.
Use a pinned dependency lock, no committed generated libraries, tested
source-only build and actual exported native execution. Keep 4.8 renderer,
configuration and presentation. Do not infer whole-game speedups from
microbenchmarks. Roll back via accepted CX-038 revision and its prepared
snapshot, not a runtime switch. Decision is architectural authorization,
not implementation verification.
