# Slice 01 — Owner discussion, fifth pass

Companion to [the first design slice](README.md) and
[discussion 04](09-owner-discussion-04.md).

## Province events: derive questions from the actual content

The owner requests that questions about strategic events and their actual check
mechanics be directed to an authorized local VAR exploration, rather than asking
the owner to enumerate representative events from memory.

Research should use the exact approved historical inputs available locally,
distinguish the version and actual evidence from inference, and avoid assuming
that declarative data alone completely determines execution semantics. Report
design-relevant patterns, uncertainty, source locations and questions for EGO;
do not reproduce original narrative text, production content tables, assets or
a complete existing-game implementation. Private reference inputs and detailed
working evidence remain local.

The original questions were: what types of province events occur, what makes
their outcomes uncertain, and where might a player meaningfully influence
the relevant checks?

## Reconsidering a province event

Some reference events have uncertain consequences that vary between occurrences.
The owner proposes an original EGO extension: when an applicable condition is met,
offer a **revert-event** option (reroll its outcome).

- It is limited per event.
- Each reroll costs resources.
- The upper reroll limit should not be trivial to reach.
- Buildings may be one source of this availability; some historical building
  concepts could be enriched with such an effect if appropriate.
- Reverting/rerolling an event and modifying a roll are separate mechanics.
- Neither extension is high priority at present.

The owner states that these are not existing Genesis mechanics. No universal
dice mechanism, exact cost, upper limit, or whether the earlier outcome may be
kept after a reroll was selected.

## Conditional information access

The owner resolves the previous temporary-information question: item-granted
information is available only while the relevant item is equipped. A player
is responsible for seeing and acting on it while the source is active, and can
reequip it to inspect the information again.

Thus player-owned information access need not imply permanent recorded access
to temporarily granted facts. The interface should respect the source's active
condition, without assuming the player literally forgets information they saw.

This answer concerns the specified conditional grants. Do not silently extend
it to ordinary reconnaissance or the previously discussed remembered-province
fog model unless separately specified.

## Reversal scope

The owner distinguishes two intended reversal scopes:

- An original EGO addition: return from a battle to the point immediately before
  engagement, so the player can choose not to engage.
- Whole strategic-turn reversal as the established conceptual reference for
  ordinary single-player reversal.

The owner did not select individual tactical-action undo or a combat-start-only
reset as additional mechanics. Multiplayer reversal remains excluded from the
earlier discussion, apart from the separately scoped simulation rollback used
to resolve simultaneous-turn transitions.

Potential morale or XP-related consequences of combat reversal remain exploratory,
not a selected penalty.

## Research handoff: strategic province events and checks

Use a fresh read-only investigation of the approved local content and existing
EGO source. Produce:

1. Inventory of event-related tables and records by source/version, with stable
   identifiers and local source references; distinguish confirmed event records
   from candidate records. Keep detailed inventory local.
2. Describe the data structures that encode eligibility, random selection,
   alternative consequences, conditions and effects; distinguish data evidence
   from implementation evidence and unknowns. Do not assume a generic d20
   saving-check format.
3. Examine relationships with building/site/ritual/hero effect definitions.
   Identify only substantiated connections and plausible original design
   opportunities, labeled separately.
4. Describe which high-level event families and outcome structures offer useful
   questions for the owner, and which details cannot be established from VAR
   data alone. No exact narrative prose or exhaustive original-game content
   tables in the exported summary.
5. Compare this with the current EGO implementation only where a relevant path
   exists. Do not implement, change tests or bind a reference rule as design
   authority.

Report a concise abstract discussion brief with findings, uncertainties and
questions; mark the detailed source references/inventory as private local notes.
