# Slice 02 — Recruitment, unit inspection and encounter negotiations

## Reference and scope

- User-supplied private clip S2-03 (Early recruitment and tactics), from the
  *Eador Genesis Playthrough 5 (Overlord Difficulty), part 1* stream,
  https://www.youtube.com/watch?v=vTRCGrce_1Q .
- Stream interval 00:04:47–00:07:26; clip duration 159 seconds.
- Video: 960 × 720, 30 fps, no audio. All times below are **clip-relative**;
  add 04:47 for the corresponding stream time.
- Method: sparse overview plus targeted full-resolution frames. This is
  observational evidence, not an exhaustive frame-by-frame transcription,
  a verification of underlying code, an instruction to reproduce the reference
  UI, or an approved EGO behavior specification. No tactical battle was
  observed in the sampled images.
- The source is retained separately by the owner. Frame timestamps provide
  visual references without duplicating imagery or narrative text.

## Observations

### A. Recruitment as a connection between construction and army capacity

- 00:00: a recruitment-related building tooltip shows a price of 60 gold,
  unlocks a particular first-rank unit and describes a limit of four buildings
  in its category. The displayed gold balance is 378.
- 00:05: the map displays 318 gold (60 less). The sequence is consistent with
  immediate construction and charging. The exact click was not inspected.
- 00:13–00:17: a management screen simultaneously presents hero equipment,
  stats, active army, locally available recruit offers and a separate local
  unit roster. Hero and local rosters are arranged by four ranks; slots can be
  open, occupied or blocked. The hero currently has only three visibly open
  rank-I slots.
- 00:17–00:27: unit composition changes. The recruitment area offers units
  at 10 and 40 gold during the sequence, and the balance falls as recruits
  appear. Existing units can appear in the distinct local roster rather than
  disappearing from the army management context.
- 00:40 and 01:46: a disband confirmation exists. Its presence does not
  establish that the specific disband was confirmed in either sampled frame.

Design significance: recruitment permission, resource price, availability of an
individual recruit, local storage capacity, hero command capacity, and disposal
of an existing unit are different concerns. The interface should help players
compare them together without conflating them. Prior owner decision that local
facilities govern recruitment and same-province presence ordinarily governs
unit transfers still applies.

### B. Unit inspection: definition versus individual

- 00:27 and 00:31: inspection of an existing wolf shows rank, numerical stats,
  state bars, a separate progression indicator, ability icons with numerical
  badges, and descriptive text. The visible level-like indicator is 11 while
  the unit remains rank I. Rank is not simply its current experience level.
- 00:45: inspection of a prospective first-rank brigand shows stats, an
  alignment label, two gold-denominated values, ability icons, and a description.
  The visible upward-arrow value is not interpreted here.
- 02:07: the shop's pending mercenary offer is a lizardman. The unit inspection
  shows a 20-gold value while the shop offer shows 40; another 4-gold value
  appears on the card. The displayed 40-gold offer is an example of a context-
  dependent acquisition price, not necessarily a universal multiplier.
- 02:17: the local roster now contains two visibly distinct lizardmen.
  Inspection of the second shows a level-like indicator of 2, a medal icon,
  changed numerical stats, additional ability icons, and an 8-gold value
  compared with the earlier card's 4. The balance has changed from 240 to 200.
  This is evidence that individual units of one definition can differ materially.
  It is consistent with purchasing a veteran mercenary, but does not reveal the
  generation rule or why a particular unit was offered. The exact meanings of
  the 4 and 8 currency values require independent confirmation (likely upkeep).
- 02:33: a nested ability explanation describes a protective reaction in which
  a neighboring ally's incoming attack is redirected to the protector. The
  explanation is reference UI evidence only; no actual trigger, order of
  operations, selection rule, or damage resolution was observed in this clip.

Design significance: distinguish inspectable shared unit concepts from effective
stats and acquired properties of a persistent individual. Price quotes and
eligible interactions depend on context rather than being an inseparable part
of the unit definition. Ability explanations should be available without
requiring combat to occur.

### C. Composition changes and local reserves

- 00:17: the active hero roster contains three different unit types; a previous
  unit is visible in the separate local roster.
- 01:52–01:57: the active roster instead contains three visually similar
  brigands, each marked with green +2, while a wolf and lizardman remain in the
  local roster.
- 02:21–02:37: the active roster remains three brigands; the separate local
  roster displays the wolf and both lizardmen.

Do not infer the meaning or cause of the +2 marker from the imagery alone.
It is a candidate composition-related modifier worth confirming; there may
be confounders, including the intervening turn change. The player demonstrably
has the ability to manage more units than the hero can currently bring, and
the interface shows persistent unit distinctions.

### D. Diplomacy and quest initiation

- 00:53–00:59: the strategic panel initially displays no current quest.
- 01:07: an encounter dialog offers multiple approaches, including negotiation,
  coercion, combat and departure.
- 01:20–01:23: the response rejects a threat and presents further branches.
  One visibly dimmed option is alongside active alternatives; the reason for
  its unavailability is not established by the frame.
- 01:33–01:38: the conversation advances to a proposal for a plunder-related
  undertaking in exchange for future service.
- 01:41: the map shows turn 2 and a resource balance of 260 gold and 22 gems,
  with displayed changes of -8 gold and +4 gems. The quest panel still briefly
  shows no quest.
- 01:43: the hero panel now displays the plunder-related quest and the local
  recruitment action is available. The quest is initiated without an observed
  tactical battle. The exact acceptance/turn scheduling, conditions counting
  toward the task, and scope of its ownership are not established.

Design significance: an encounter is a decision point, not inherently a battle.
A diplomatic outcome may create a future obligation rather than resolve the
whole situation. Quest visibility and eligibility should be understandable in
the strategic interface. Existing owner direction to combine province and hero
interactions without conflating their state ownership remains relevant.

## Questions for owner discussion (continuing slice 01 numbering)

These are questions about **EGO's intended design**. Historical implementation
details should instead be pursued through approved local reference content and
the current project code.

22. **Command capacity and rank.** Should army capacity remain organized
    by unit rank, or be expressed as a more general command budget with rank-
    constrained slots as one possible policy? Can lower-rank troops fill a
    higher-rank slot or is capacity independently constrained by rank?
23. **Local reserve versus defensive deployment.** When a unit is stored in
    a province, is storage necessarily membership in that province's defending
    force? Should resting, training or holding units out of a defense be
    distinct permissions/assignments? This extends rather than revisits the
    earlier decision about transfer locations.
24. **Recruitment as a supply of individuals.** Should ordinary facilities
    provide deterministic fresh recruits while some recruitment sources offer
    pre-existing individuals with experience, awards or acquired abilities?
    Which aspects of availability, replenishment, acquisition price and
    recurring cost should be possible to vary by recruitment source?
25. **Unit inspection.** Should the inspection screen distinguish innate or
    definition-level traits, permanent advancement/medals, equipment, and
    temporary/contextual modifiers, allowing the user to see why an effective
    stat differs? How much should be visible before recruitment or while
    inspecting an enemy, subject to the existing reconnaissance decisions?
26. **Composition effects.** Should combinations of units influence one another
    beyond tactical adjacency, e.g. army-wide morale or discipline, group
    affinities or formation-relevant bonuses? What information should the
    player see before committing to a roster change? The observed +2 is not
    yet a verified example of any particular mechanic.
27. **Protection reactions.** When multiple eligible protectors could receive
    an attack in place of its original target, should the system choose by
    explicit player policy, deterministic priority, or a reaction decision?
    Defer detailed applicability and interaction ordering until we examine
    tactical footage.
28. **Negotiated obligations.** Should quests offered by province populations
    be tracked as player/faction obligations, hero obligations, or support
    either by context? When an encounter option is unavailable, should EGO
    explain unmet conditions where the player is entitled to know them, or
    allow deliberately opaque alternatives?

## Local research referrals

- Independent local VAR/code inspection: rank/command capacity and recruitment
  access, individual recruit generation, acquisition price versus upkeep,
  progression and medal state, alignment, and actual composition modifiers.
- Confirm what the green +2 marker represents from tooltips or code; do not
  bind a regression test to an assumed meaning.
- Treat the negotiation scene as a candidate additional witness for event/quest
  exploration already queued in discussion 05; investigate source/view scope,
  option prerequisites and deferred obligation only in the approved local data.
- Inspect actual combat for protective reactions, movement, attack resolution,
  stamina, morale and other mechanics before drawing execution conclusions.

No new EGO mechanic, balance value, test obligation, or source-code change is
authorized by this observation entry.
