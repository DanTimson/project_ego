# Slice 02 — Owner discussion 04: development, equipment, defense and battlefield identity

Companion to `17-slice-02-tactical-combat.md`. Records owner answers
42–48 and closes the discussion of the four sampled Slice 02 video
chapters. Reference-game descriptions are owner reports unless identified
separately as visual observations or verified local evidence. This document
records intended EGO behavior and possible extensions, not authorization
to implement, migrate, or change tests. Exact reference rules remain
subject to the approved local research process.

## 42. Internal exploration, discovery and population development

Hero exploration remains the ordinary mechanism. Internal exploration is
distinct from external reconnaissance and knowledge of a province.

Allow additional sources of internal exploration where explicitly provided
by a mechanic, including:

- Very slow passive exploration from ranger/jaeger guilds or analogous
  capabilities.
- Province-specific buildings that provide exploration.
- Other deliberately authored sources, without requiring the presence
  of an actively exploring hero in every case.

All such exploration sources must be eligible to discover sites and
encounters. Passive exploration is not merely an increment to an economic
percentage that bypasses discovery. The exploration source and rate,
discovery eligibility, and responsibility for subsequently engaging a
discovered encounter are distinct concerns. Discovery does not by itself
imply that a non-hero source can fight the encounter.

Retain the reference relationship between explored land and settlement
growth (observed at 06:40 in the preceding video). Give the player useful
advance notice of an approaching population-development blocker, rather
than requiring the blocking event to be the first indication of it.

The owner expects the relevant thresholds to be available in the VAR
files or encyclopedia. Determine actual population ceilings, exploration
requirements, building modifiers and discovery mechanics from approved
local sources. No specific passive rate, discovery probability, event
frequency, independent housing economy, or population trait modifier
was selected. Previously discussed source-dependent exceptions remain
possible; do not make a new settlement model solely to accommodate them.

## 43. Capital construction permanence

Buildings are permanent under the selected capital-development policy.
The owner rejects demolition, replacement and repurposing as ordinary
capital actions. In particular, buildings frequently serve as prerequisites
or foundations for later construction; allowing their removal would
create unnecessary dependency invalidation and cascading decisions.

Keep prerequisite structure, building-category limits and specialization
available as design dimensions. Exact reference caps, permitted
combinations and construction requirements still require local research.
This answer selects permanence, not a particular exhaustive set of
category exclusions or a universal numerical cap.

The hypothetical question about benefits following voluntary demolition
is therefore not an ordinary supported case. Capital defeat, scenarios
with alternative defeat conditions, exceptional scripted destruction and
the status of previously acquired benefits in other kinds of facility
loss are not newly specified. Do not invent cascading deletion rules
for buildings, troops, items or learned spells.

## 44. Item durability, repair and destruction

Preserve the complete established durability mechanic in compatibility
behavior, subject to verification of reference details. The selected
ordinary EGO policy is:

- A broken item may remain equipped.
- The item's effects remain active while durability is positive and
  cease at zero durability. Do not implement gradual weakening as a
  consequence of ordinary wear.
- Heroes can have repair capabilities granted by skills, separately from
  facility-provided repair services. The owner recalls such skills in
  NH; their availability in Genesis needs verification.
- Ordinary durable items cannot be permanently destroyed merely through
  the durability/ordinary wear mechanic. Reaching zero is not deletion
  and should leave the item available for repair.
- Consumable items are a distinct category and can be consumed. Their
  use is not equivalent to a durable item breaking.

This is compatible with earlier decisions on item retention, permanent
loss of discarded loot, and possible trophies taken after hero death:
those are separate removal or loss mechanisms, not ordinary durability
exhaustion. No new rule guarantees that an item can never be lost.

Research the precise wear triggers, item durability ranges, skill repair
effects, facility requirements, prices, and any documented exceptions.
Do not infer exact mechanics from a full-condition sword or from an
item's descriptive name. The owner has not selected gradual depreciation
of effectiveness, irreversible breakage, or an additional equipment
destruction system.

## 45. Progression planning and information

The owner approves the expanded progression information proposal.

The player's available information should include:

- Immediate benefits of the offered advancement.
- Known future ranks and their benefits.
- Known class eligibility and prerequisites.
- The possible future pool of eligible improvements, without disclosing
  which random offers will actually be generated later.

As established earlier, a concise contextual inspection and a linked
encyclopedia entry have distinct roles. Make the information accessible
without requiring every inspection to become a full encyclopedia view.

This is an information policy, not a change to the advancement mechanism.
Fixed offers at combat resolution, one optionally deferred advancement,
banked subsequent experience, and atomic hero level acquisition remain
as previously selected. Knowledge of possible future choices does not
grant or guarantee any of those choices.

## 46. Province defense: independent armies and progression

### Separate engagements and ordering

Treat the present hero army, province guards and province garrison as
distinct defending forces, where present. They fight separate tactical
engagements, not a single combined battle.

The garrison always defends last. The order of the other two defending
forces is selectable:

- Province guards, then hero army, then garrison.
- Hero army, then province guards, then garrison.

These sequences describe relative ordering if all three forces exist and
the invasion reaches each of them. They do not imply that every defense
must spawn three fights, even if an earlier defense repels the attack.
The decision timing, default order, absent-force handling, and exact
continuation after each outcome should be checked against existing
campaign behavior and reference evidence.

### Hero-less engagements

In a battle without a participating hero:

- The hero's share of experience is withheld; do not redistribute it
  automatically among the units or grant it to a remote hero.
- Participating units still receive their ordinary progression.
- Eligible unit level-up and medal decisions are resolved automatically.

These are real unit and combat outcomes, not a separate aggregate-value
approximation. Existing unit identities and progression semantics remain
relevant even for forces the player is not directly piloting.

### Player control

Ordinarily, the player pilots hero-owned combat; hero-less defenses are
simulated under AI control. A player-control option for hero-less
defenses is a possible extension, not a selected default or an instruction
to combine defending armies.

Consult the accepted strategic and contested/castle implementations before
defining test obligations. The precise hero share formula, automated
choice policies, surviving-force roster routing, and guard persistence
rules were not established in this discussion.

## 47. Persistent battlefield identity

The selected policy is that the battlefield belongs to a stable encounter
location, within its province, rather than being newly randomized on
every visit.

| Context | Intended terrain identity |
|---|---|
| Same province and same site, revisited | Same battlefield seed/layout basis |
| Replay of a battle at that site | Same battlefield |
| Same province, distinct sites or encounter locations | Different battlefield seeds |
| Different provinces | Distinct location identities |
| Directed crossing of a province border | Optional extension: persistent battlefield per direction |

The seed is determined by the province and site/encounter identity.
Different instances of the same site type should not be collapsed into
one identity. For example, two ruins in one province should not share a
seed merely because they share a definition or display name.

Owner-proposed optional extension: treat a strategic border as an
encounter location. Each traversal direction may have its own stable
battlefield identity (two seeds per undirected border). Opposite directions
need not share a seed. This is a possibility, not a requirement to
introduce border combat or an adopted algorithm.

The following distinctions are implications for later design, not
newly selected mechanics:

- Terrain identity is distinct from battle-instance identity, the
  participant roster, and combat random draws. Reusing the terrain
  seed does not require the same fight outcome or reroll sequence.
- Stable terrain identity is distinct from persistence of corpses,
  deployed units, summons, temporary terrain effects, or tactical
  destruction between battles. No lasting battlefield alteration
  policy was selected.
- If future changes to terrain generation would alter historical
  replays, an exact replay needs access to its original terrain
  representation or generation identity. A seed alone is not a
  guarantee of identical replay across generator revisions.
- Unique encounter IDs and seed derivation details, collision handling,
  recon preview and persistence across save versions remain open.

Review the existing location, encounter and replay ownership before
selecting any implementation strategy.

## 48. Tactical participation and AI spell permissions

Retain the following participation modes as ordinary supported options:

1. Fully manual battle.
2. AI-controlled tactical battle with player intervention/takeover.
3. Background AI simulation with subsequent outcome inspection and replay.

Delegation of individually selected units (earlier question's second
option) was not selected. Do not add a per-unit command delegation
feature on the basis of this discussion.

The owner reports reference precedent for full AI tactical control with
spell-use restrictions, specifically:

- Unrestricted spell use (ordinary eligibility, resources and legality
  still apply).
- AI-controlled combat without spell casting.
- AI-controlled combat with spell casting except spells that sacrifice
  allied units.

These permissions constrain AI decision-making rather than changing the
underlying effects or legality of spells in the tactical model. The exact
classification of sacrifice spells, scope of the no-casting restriction,
default permissions, and behavior on takeover should be investigated and
decided where needed; no broader permission to ignore safety or resource
rules is implied. A restriction on sacrifice spells is not a blanket
ban on actions which might expose allies to risk.

All participation modes use the intended full tactical simulation,
including AI-versus-AI engagements. The earlier rejection of approximate
aggregate-value autoresolution remains in force. A choice not to watch
or command a battle does not mean that the battle did not occur.

The policies for player-owned information and retrospective battle logs
also remain in force. No new rule for mandatory intervention,
multiplayer scheduling, or information disclosure during background
simulation was selected.

## Later corpus and test review

These are prompts for later owner/manual review, not new implementation
requirements or a prescribed test suite:

- Internal exploration: verify that additional eligible sources enter
  the discovery path as well as incrementing explored area; distinguish
  internal exploration from recon and inspect the population blocker
  threshold.
- Capital: check that accepted construction dependencies and permanent
  investment semantics are consistent; do not add unsupported demolition
  behavior just to obtain a test case.
- Equipment: investigate the positive-to-zero threshold, disabled item
  effects without item deletion, and repair restoration as separate
  meaningful obligations. Distinguish item breakage from consumption
  and deliberate loss.
- Progression information: distinguish actual eligibility and benefits
  from future random offer results.
- Defense: review separate force ownership, relative defense order,
  independent encounter outcomes and ordinary unit advancement in
  hero-less combat. A missing hero is not an implicit XP recipient.
- Terrain and replay: distinguish location-stable terrain from
  encounter-instance state and tactical RNG. Review whether historical
  replay contains sufficient terrain evidence.
- AI participation: treat spell permissions and command selection as
  policies around the same authoritative simulation, not separate combat
  implementations.

No new test, source change, reference formula or production behavior is
asserted to have been independently validated by this discussion.
