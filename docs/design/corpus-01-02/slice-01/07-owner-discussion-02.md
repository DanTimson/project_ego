# Slice 01 — Owner discussion, second pass

Companion to [the first slice](README.md) and
[the first owner discussion](06-owner-discussion-01.md). This records the
owner's further clarifications, not current implemented behavior or authorization
to change it. Where a previous note is refined, the more specific direction here
takes precedence as an exploratory design statement.

## Transfers and logistics

The owner's reference observation is that two distant heroes can use their
respective storage-enabling province buildings: one deposits an item and the
other retrieves it at another qualifying location.

EGO direction: allow a direct item exchange between distant heroes if both
meet the relevant storage-access condition, removing the intermediate deposit
and retrieval steps as a UI requirement. This should not expose unrestricted
long-distance item transfer where neither hero has storage access.

| Transfer | Intended ordinary availability |
|---|---|
| Items between distant heroes | Both have qualifying access to storage-enabling province buildings |
| Units between heroes | Heroes are present in the same province |

The underlying transfer implementation may be sufficiently general to support
long-distance unit exchange. The ordinary rules never grant that capability,
unless a future deliberately chosen mechanic does. General implementation
capability is not the same as a granted gameplay permission.

Open: local item transfer without a facility, exact ownership/access requirements
for participating storage locations, and whether the direct exchange represents
a shared store or a transfer with any additional resource/time cost. These are
questions, not extra restrictions assumed by the editor.

## Simultaneous strategic turns

When affected by the prescribed interaction triggers (including sight/contact),
simturns ordinarily remain disabled for the rest of the shard. The configured
round limit also remains a termination condition from the prior discussion.

The owner would consider an optional player vote to reenable simturns, with the
understanding that the same interaction triggers disable them again. Unaffected
players may remain in simultaneous-turn mode until they are themselves affected.

This refines the earlier idea of ending simultaneous play: transition can be scoped
to affected players rather than necessarily forcing every participant to stop
playing simultaneously. The exact scheduling mechanism, rollback scope and
required voting constituency are not yet specified.

## Hero death, possessions and resurrection

### Possessions and surviving troops

Some items may be lost by chance as enemies collect trophies. Items not lost
remain with the hero.

Surviving troops are unaffected: in the ordinary context described by the owner,
their survival implies that the defeated hero's army achieved victory or draw.
This statement does not by itself specify every exceptional battle outcome,
retreat or future mechanic.

### Availability of resurrection

A hero cannot act while dead.

- If the battle in which the hero died ended in victory or draw, and the
  necessary resources are available, the hero should be eligible for immediate
  resurrection.
- Otherwise, a distance-based number of turns should pass before the hero
  becomes available for resurrection at their home province.

Open: how distance is calculated, where an immediate resurrection occurs,
how surviving troops are anchored during a delay, the applicable resource cost
and what happens if resources are insufficient at the moment of otherwise
immediate eligibility.

### Management while deceased

This is a specific exception to the general remote hero-management direction
in the first discussion:

- Hero information remains inspectable.
- All ordinary modifications are prohibited and shown as disabled while the
  hero awaits resurrection.
- A dead hero cannot be stripped of retained equipment as a source of loot.
- Special mechanics could deliberately grant exceptions in the future; none
  are specified here.

This is an owner-selected gameplay constraint, not just a menu limitation.

### XP-related advancement

A hero who died must wait before processing XP-related advancement:

- EGO direction: advancement becomes available after resurrection.
- Compatibility option: advancement becomes available after the hero's next
  victory.

The owner did not specify an immediate loss of accumulated XP or how many choices
might be pending. Preserve the distinction between earning XP and eligibility
to resolve advancement decisions.

## Combat advancement

In compatibility mode, mandatory combat advancement decisions are resolved
before proceeding, as in the earlier question.

For the general EGO workflow, those decisions may be resolved later.
This opens a distinction between the battle's authoritative outcome and pending
player decisions arising from it. The exact timing of applying level benefits,
medals and any unselected progression choices is open, including the death-related
restrictions above.

## Replay history and divination

The owner notes that information-gathering through divination has often had
relatively low utility in other strategy games despite its apparent value.
This is the owner's design assessment, not an externally verified ranking.

EGO may permit information about past enemy battles (e.g. hero army composition
or spells) to become available. Such knowledge could be valuable, but the owner
has not yet identified specific divination mechanics that would enable it.

Do not infer that every AI-versus-AI replay should be visible to the player
by default. The prior direction to simulate AI-versus-AI fights still stands.
Recording complete events for simulation/analysis and disclosing selected
information to players are distinct concerns.

## Next questions

1. What are the location and persistence rules while a dead hero waits for
   resurrection? How should resurrection distance and timing be determined?
2. When an advancement is deferred, is the hero or unit's level already raised,
   with only the choice pending, or is the entire advancement deferred?
   Can a pending decision accumulate across later battles?
3. Which individual effects of death or battle outcome prevent pending
   advancement, and which belong to the hero versus their surviving army?
4. Is reenablement voting limited to affected players, or does it require
   all shard participants? What happens to simultaneous planning if only
   some factions have encountered each other?
5. Does another hero require access to a shared network of qualifying storage
   facilities for item exchange, or is independent qualifying access at both
   endpoints sufficient?
6. If a past battle can be divined, what would make access to its report
   genuinely useful? Would disclosure be a partial observation, full battle
   history, or depend on the source of knowledge?
