# Slice 01 — Owner discussion, third pass

Companion to [the first design slice](README.md),
[discussion 01](06-owner-discussion-01.md) and
[discussion 02](07-owner-discussion-02.md).

These are owner clarifications and speculative directions, not an accepted
implementation contract. Where the notes refine earlier statements, retain
the earlier discussion as historical context.

## Resurrection location and delay

A hero's home province is the ruler's capital in the current design direction.
This may become a contextual rule with exceptions later; no exceptions have
yet been selected.

The owner recalls a reference-game resurrection-availability delay resembling
distance in strategic-map tiles from the capital, clamped to two through six
turns. Treat this as an illustrative model:

`delay = clamp(tile_distance_from_capital, 2, 6)`

It is **not** a verified legacy formula, a compatibility target or a settled
numerical EGO rule. The definition of distance and actual bounds remain open.

When a victorious or drawn-battle hero cannot afford immediate resurrection,
the surviving army remains associated with the hero in the unmodifiable
management view while awaiting resurrection. The army is not independently
released for management by this circumstance.

## Deferred progression and reward offers

The owner selects **deferred upgrade choice**, not deferred initial level gain.

The upgrade offer is generated at combat resolution: two options in the
compatibility policy, or any other selected count N in EGO. The player can
delay choosing from that already-generated offer. Delaying the choice must
not expand or substitute the offer pool to obtain higher-level rewards.

To preserve the progression sequence, the owner proposes a one-pending-upgrade
policy: additional XP is retained while an upgrade decision is pending, then
released once the decision is resolved. No further level or upgrade gains
are applied while blocked by that decision.

This is a proposed gameplay policy, not a fully specified XP accounting algorithm.
In particular, multiple thresholds crossed by a single reward, accumulated XP
released after choosing, medal interaction and the death-related advancement
restrictions remain topics to clarify. The policy must preserve earned XP,
not silently discard it.

## Divination and time reversal

### Historical narrative reference

The owner notes that the reference game provides a diegetic explanation for a
limited one-turn reversal in place of conventional save/load usage, involving
a ruler with relinquished authority over time. This is a description of the
reference, not an instruction to reproduce its narrative, assets or exact mechanic.
The owner considers such time reversal unsuitable for multiplayer.

Whether EGO should have an original single-player time-reversal mechanic,
and what its thematic framing would be, has not yet been stated.

### Prediction

The owner rules out prediction of hero actions. A possible predictive-information
mechanic instead reveals numerical probabilities or running chances of
province-level events normally hidden from the player.

Do not infer that the future outcome itself is fixed or revealed: information
about a chance is different from knowing the realized result.

### Reconnaissance

Divination could reveal some or all information on enemy and neutral provinces,
using the same kind of hover-accessible information normally available for owned
provinces. The owner has not chosen precise information tiers, duration or source
mechanics.

This is a potential expansion of information access, not automatic ownership,
ordinary interaction permissions or complete internal exploration.

### Investigation

Reconnaissance of an enemy hero could expose their most recent encounter, or N
recent encounters. A possible distinction by divination level:

- Lower level: battle outcome information.
- Higher level: the complete encounter, potentially through the replay mechanism.

Record and disclosure remain separate concerns; a simulated battle can be
recorded before any other ruler gains access to it.

## Partial simultaneous strategic turns

The owner confirms a **global strategic turn count**. Within each turn, actions
remain simultaneous for all unaffected parties, while affected parties proceed
through the interrupted/sequential mode described in earlier discussions.

Do not create independent strategic timelines or allow one group to advance
the global count by several turns while other participants remain behind.

Open: ordering of separate interrupted groups within a round, exact progression
barrier, and reenabling simturns by vote. The previous possibility of local
rollback and notification remains a direction to explore.

## Further discussion prompts

- What happens to the offer and stored XP after a single battle crosses several
  advancement thresholds? Is a fresh new offer generated at each threshold when
  the previous decision is resolved?
- Is the capital unique and fixed throughout a shard? What happens to surviving
  heroes, resurrection and the ruler's strategic presence when it is captured?
- What sorts of per-province events have running chances worth exposing? Which
  parts of the probabilities can the player affect?
- Are revealed facts held by the ruler collectively, by individual heroes, or
  both? When do reconnaissance and investigations become stale?
- If two disjoint groups of rulers have each lost simultaneous play, may the
  groups operate concurrently inside the same global round?
- Is single-player time reversal a mechanic EGO should deliberately pursue,
  independent of the historical framing, or only reference material?
