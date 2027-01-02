# Slice 01 — Owner discussion, first pass

Companion to [the first design slice](README.md). Based on the owner's answers to
the initial strategic timing, knowledge, hero management and combat aftermath
questions. This records expressed design direction, not implemented behavior,
final technical specifications or authorization to change production/tests.

## Information access and simulation ownership

The reference game already separates province sites (province-owned information)
from actions upon them (hero-owned operations). The owner considers the architectural
separation sound; the problem is that it becomes two unrelated menus containing
the same objects.

EGO direction: keep the distinction in simulation ownership. Display the sites
through a shared province-oriented interface; when a hero is present and eligible,
expose the hero's site action from that same interface. Do not duplicate the site
or change who owns it simply to unify the UI.

This is different from removing location-dependent gameplay restrictions.

## Strategic action resolution

Owner's reference observation: construction completion, purchases of items,
units and spells, and some other actions already resolve immediately. No actions
currently resolve at turn end in the reference workflow described.

EGO direction: make immediate resolution possible for all strategic events.
Provide a next-turn-start compatibility policy for events that need it. Turn-end
resolution was a possibility in the initial discussion, but is not the selected
direction in this answer.

Open: distinguish issuing an order, consuming resources, and completing any
in-world duration; identify how compatibility timing is selected and scoped.
Do not infer that every building, journey, or service must have zero duration.

## Simultaneous strategic turns (simturns)

Owner direction: use the general simultaneous-turn pattern familiar from long-running
multiplayer strategy lobbies. Simturns end at a configured turn limit or upon
interaction between players, including mere mutual or one-sided sight as applicable
(the exact detection policy remains to be resolved).

If necessary, roll back the latest turns in which the encounter occurs, notify
players that simultaneous turns have ended, and replay the affected turns in
the ordinary turn mode.

Open: scope of the transition (permanent, temporary, global or player-specific),
precise sight/contact trigger, rollback checkpoint, and what information survives
a replay. No concurrency implementation is authorized by this discussion.

## Strategic knowledge, current visibility and internal exploration

The owner distinguishes these concepts:

- **Knowledge / remembered province:** a province that falls outside the
  reconnaissance radius of all owned provinces is not hidden by total fog of war.
  It is shown with semi-transparent fog and becomes non-interactable, with
  possible inspection of its name.
- **Current visibility:** requires reconnaissance on the province.
- **Internal exploration:** ordinarily requires a hero action. Exceptional
  mechanics such as automatic exploration or scout-like units in a garrison
  could provide exploration differently. The owner describes the historical
  Genesis behavior as exclusively hero-based.

These are separate dimensions. A remembered province need not currently be
reconnoitered; knowing a province exists need not imply its internal sites are
explored. The exact extent of information visible through the translucent fog
remains open; name access was tentative.

## Hero management

Owner direction: operations concerning the hero themselves should be accessible
regardless of their position and even death. Facility-provided functionality
requires the hero to be in a province with the relevant facility. The strategic
resurrection of defeated heroes is an important reason that dead heroes remain
manageable.

| Operation | Owner direction |
|---|---|
| Inspect and compare heroes | Universal access |
| Equip owned items | Universal; purchasing items or accessing treasury requires a relevant local enabling building, e.g. warehouse (Склад) |
| Recruit troops | Enabled by a relevant building, or sometimes a site |
| Transfers | Universal; the participants and precise scope of this rule warrant clarification |
| Learn owned spell scrolls | Universal; buying spells from a castle library requires a relevant local enabling building |
| Access training | Requires the relevant facility |

The common management interface should expose these operations within a coherent
workflow without confusing their distinct availability conditions. Do not infer
that all facility services become available remotely merely because the hero
management interface is accessible remotely.

Open: how universal transfers apply across different provinces, treasury and
heroes; where equipment, armies and inventory reside while a hero is dead;
what operations genuinely require a living hero versus a facility.

## Combat aftermath and replay

The owner distinguishes informational results from decisions that must be made.

**Informational:**
- Loot;
- experience gains that do not result in a level-up;
- combat outcome and post-combat statistics;
- losses.

**Action required:**
- hero and unit level gains;
- medal awards/medalling.

Owner direction: persistent, replayable logs at both tactical and strategic
levels are desirable for retrospective analysis of successes and mistakes, not
just for debugging.

Open: how reports relate to actual replay, the granularity of tactical and
strategic events, whether pending advancement choices block further progression,
and the order and dependencies of level and medal decisions.

The owner also wishes to remove the use of crude aggregate-value comparisons
for AI-versus-AI combat. The reference observation is that many such combats are
resolved this way rather than as simulated battles. The EGO direction is to
simulate these encounters rather than use that shortcut. A headless simulation
using the equivalent accepted combat rules is a plausible implementation direction,
not yet a selected technical architecture. Performance, AI decisions,
determinism and replay/storage requirements will need their own investigation.

## Questions to develop further

1. Does universal transfer mean direct transfer between heroes in different
   provinces, between a ruler's inventories, or only freedom to access the relevant
   management operation? How does death alter that?
2. When simturns end, is that transition permanent for the campaign, local to
   the interacting rulers, or reversible after the interaction ceases? What
   should happen to the other rulers' simultaneous turns?
3. Is immediate resolution a single default with a compatibility profile, or
   can different actions be assigned different timing policies? Which mechanics
   have independent durations?
4. When a province becomes remembered but no longer visible, which facts are
   retained or accessible: name, terrain, known sites, former owner, last seen
   information, or something else?
5. What ordering and dependencies exist among loot, level-ups, mandatory choices
   and medals? Can a player defer decisions while continuing to play?
6. Should every simulated AI-versus-AI encounter generate an equivalent replay
   record, or are there different visibility/retention policies depending on
   player knowledge? This is a logging policy question, not a proposal to
   replace simulation with an aggregate-value calculation.

These questions are editorial prompts. The owner's answers above remain distinct
from the prompts, and no new gameplay restrictions are introduced.
