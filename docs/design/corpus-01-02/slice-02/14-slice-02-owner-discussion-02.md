# Slice 02 — Owner discussion 02: deployment, preparation and consequences

Companion to `13-slice-02-combat-and-upgrades.md`. Records owner answers
29–34. The selected EGO behavior is distinguished from reported reference
behavior, optional design dimensions and unresolved details. No implementation
or test change is authorized by this document.

## 29. Encounter formation and deployment

Formation is arranged per encounter, but the latest arrangement is retained
as the default for subsequent encounters. Rearrangement replaces the saved
arrangement. This is not a permanent formation that constrains the player
to deploying identically in all encounters.

Deployment order and information are asymmetric according to initiative:

- The lower-initiative side arranges its formation first, seeing only its own
  units.
- The higher-initiative side arranges second and sees the opposing formation.
- This is a meaningful advantage of initiative before the first tactical
  action, separate from tactical turn order.

The deployment area should be modifiable by applicable mechanics. The owner
reports that Genesis has no such modification mechanic; this is an EGO
extension, not a confirmed compatibility rule.

Open details: equal initiative ordering, when initiative is evaluated, how
saved formations adapt to absent/new units or unavailable cells, and which
mechanics modify the deployment area. No particular coordinate
representation or persistence implementation selected.

## 30. Encounter preparation

Optional pre-battle decisions are desirable, including decisions enabled by
skills, equipment, facilities, rituals, terrain or other applicable conditions.
The owner accepts the proposed design dimensions:

- Changing initial opponent morale or stamina.
- Revealing opposing composition.
- Modifying deployment areas.
- Establishing temporary battlefield effects.
- Interfering with opposing preparation.
- Varying the disclosure of costs/effects and uncertainty through scouting
  and other applicable mechanics.

Some such mechanics already exist in Genesis/NH (owner report). Exact
reference variants, conditions, timing and formulas should be investigated
from approved local evidence. This acceptance does not specify their
individual effects, availability or balance in EGO.

## 31. Combat reversal: restitution, forfeiture and historical record

The original EGO combat-only reversal proposal returns the engagement to its
pre-engagement state. This is distinct from the existing reference-style
whole-strategic-turn reversal.

Resources spent and consumables used are generally refunded, but specific
costs and consumables may be forfeited according to configuration. A
reversal can therefore be costly without necessarily keeping all costs
from the abandoned branch. Exact refund/forfeiture policies and previously
discussed morale or XP penalties remain unspecified.

Information already learned by the human player cannot be taken back;
their memory is outside the game's authority. This does not imply that
every former state projection should continue to be shown as current.
What the interface presents as historical information, and what it presents
as the current world, remain distinct.

The entire reversal process is valid gameplay history and remains logged,
including the reverted combat and reversal itself. Neither is silently
deleted from the record. A replay of that combat is historical evidence of
what occurred, not evidence that its consequences still apply to the
current simulation. This is not authorization for using reversal in
multiplayer.

## 32. Quest rewards, events and notification feed

Resolve quest reward choices upon completion. Do not generally apply the
deferred XP/advancement choice policy to completed quests.

Event presentation and event resolution are separate concerns. Completed
events and choices may remain in a common notification feed for subsequent
review and uniform presentation without remaining unresolved.

Some ongoing events and quests should be pinnable, whether by default or
by the player's choice. Pinning can support tracking:

- An explicit duration or expiration.
- An actionable decision whose deadline has not yet passed.
- An ongoing quest or event of interest.

Pinning is a presentation/tracking property, not ownership or a reason
to pause a timer. Exact expiry handling, default pinning, and whether
particular decisions are mandatory remain subject to the relevant event.

## 33. Abandonment of deceased heroes

Keep the reference game's voluntary abandonment option after defeat.
Abandonment is distinct from a recoverable death and from waiting to
resurrect an owned hero.

Everything associated with the abandoned hero is lost. No recoverable
equipment, troops, hero-bound progress or associated holdings are implied.
This preserves the earlier rule against stripping a deceased hero's
equipment while awaiting resurrection. The abandonment option matters
economically because subsequent hero purchases become more expensive as
the number of owned heroes grows.

The owner did not specify particular price formulas, whether associated
world-level events need explicit cancellation, or how independently
faction-owned quests react to loss of a participating hero. The earlier
distinction between quest ownership and participation still applies:
a faction-owned obligation is not automatically a hero-owned asset.

## 34. Tactical enemy inspection

The default is precise, transparent enemy inspection, including current
derived statistics, abilities and active effects, following the owner's
description of the reference game's clarity.

Mechanics that hide some information or require divination to reveal it
should remain possible, but are not the current default. Do not impose
such concealment merely because the implementation could support it.

Earlier decisions on separating concise contextual inspection from the
full reference entry remain in force. Precise current-state inspection does
not itself imply exact knowledge of future random rolls or unrevealed
conditional effects.

## Review notes (not additional decisions)

These answers identify several behavioral obligations that can be reviewed
against existing tests later rather than prescribing tests now:

- Formation persistence, validity and asymmetric visibility are distinct
  from whether a formation is editable.
- Encounter preparation, placement, combat, consequences and reversal
  can be described separately without losing their causal relationships.
- Reversal changes current state while keeping both branches' recorded
  gameplay history distinguishable. Configuration controls restitution.
- Notification persistence and pinning are not equivalent to postponing
  the decision represented by a notification.
- Recovery and abandonment have different ownership and economic
  implications.
- Current-state information transparency is separate from predictive
  certainty.

Reference verification remains necessary where stated. No source investigation
or new empirical test was performed for this owner discussion.
