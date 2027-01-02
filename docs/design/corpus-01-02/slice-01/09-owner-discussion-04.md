# Slice 01 — Owner discussion, fourth pass

Companion to [the first design slice](README.md) and
[discussion 03](08-owner-discussion-03.md). Owner directions here are exploratory
corpus material, not current implemented behavior or authorization to change it.

## Capital and faction survival

The owner describes capital loss and faction defeat as equivalent in the historical
Genesis rules: capital loss is the sole defeat condition. The ordinary EGO
direction is to retain capital loss as the primary defeat condition.

However, advanced scenarios should be able to select alternative defeat conditions
and allow a faction to exist without a capital. No actual capital-less scenario,
replacement defeat policy or capital-less resurrection rule is specified here.

The ordinary capital should not be relocatable. The owner considers relocation
unreasonable given the scale of capital construction relative to province
construction. This is the intended ordinary policy, not a requirement to make
the implementation incapable of any future exceptional scenario.

For ordinary play, the earlier question of where dead heroes await resurrection
following capital loss is superseded by faction defeat. If a custom scenario
allows capital-less survival, its treatment of resurrection remains to be designed.
Do not invent it now.

## Strategic uncertainty, revealed checks and interventions

The owner expands the earlier idea of revealing probabilities of province-level
events. In addition to exposing probabilities, EGO could reveal the actual rolls
and saving/threshold checks behind events.

Players could be allowed to influence these checks through exceptional mechanics,
including:
- Roll or threshold/save-value modifiers;
- advantage/disadvantage or other reroll effects;
- effects granted by buildings, sites, rituals, divination or hero abilities.

This is a design space, not a prescribed dice format, a universal intervention
window or a requirement for every random event to expose a roll. The benefits,
costs and timing of any such intervention remain open. No particular RNG algorithm,
roll distribution or stacking rule was chosen.

This differs from predicting an exact hero action or declaring the future realized
outcome known. It provides visibility into and potentially influence over an
event's resolution mechanism.

## Ownership of information and granted access

Information is intended to be player-owned regardless of the source that grants
it. The owner does not want hero-specific information silos as a general mechanic.

Access or revelation can nevertheless be conditional on a source remaining active:
for example, an active ritual, an equipped item or a constructed building can
provide information. The owner has not yet specified whether previously acquired
facts persist after the source is lost, or whether only continued/live access
expires. Distinguish shared information ownership from conditional revelation.

## Time reversal and undoing combat

The owner wants to retain the ordinary single-player turn-reversal concept
discussed in the previous slice. This is an expressed reference preference;
an original EGO implementation and presentation must be distinguished from the
reference game's specific narrative and assets. Multiplayer time reversal remains
excluded by the previous discussion.

A possible extension is reversal of an individual battle outcome, potentially
returning to a choice before engagement so the player can choose to disengage
instead of fighting.

The owner proposes that involved troops might incur a cost, with examples:
- A morale reduction;
- A temporary XP gain freeze equivalent to experience reverted by the reversal.

These are alternative or candidate consequences, not a chosen penalty, precise
arithmetic rule or additional requirement for implementing reversal. The retained
state, undo boundary, reversal eligibility and interaction with later strategic
events remain open.

## Pending item from discussion 03

The proposed release of stored XP across multiple thresholds after a deferred
upgrade choice was not explicitly adjudicated in this reply. Retain the previous
one-pending-upgrade direction without declaring that detailed release sequence
accepted.

## Subsequent discussion prompts

- Which checks should be exposed before rolling, after rolling but before
  resolution, or only retrospectively? At what point may an eligible effect
  intervene, and must the player accept the new result?
- What sorts of strategic events would benefit most from interactive saving
  checks? Choose a concrete example rather than designing a general dice system
  before we know what should use it.
- When a source of reconnaissance is no longer active, is last-seen information
  retained but stale, or is the earlier fact entirely inaccessible?
- What should a combat reversal restore at the strategic boundary: resources,
  deaths, movement, action expenditure, awarded choices, RNG and information?
  Which of these may intentionally survive as a cost or recollection?
- Does the ordinary single-player reversal have a limit per turn, a resource
  budget or scenario-specific policy? The owner has not selected exact EGO
  restrictions.
