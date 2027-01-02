# Design questions arising from slice 01

[Back to slice index](README.md)

These are editorial prompts, not specifications or a requirement to answer everything
at once. The first six concern decisions that affect several of the owner's proposals
simultaneously. Later questions can be discussed only when relevant. Record answers
in the owner's own words first; refine them into implementation requirements only
when scope is subsequently authorized.

## First discussion: the strategic turn and the player's information

1. **Time and resolution.** Which strategic actions do you want to resolve
   immediately, at turn end or at next-turn start? Is timing a global policy,
   a property of the action or a combination? Examples: movement, recruitment,
   construction, purchases, exploration and encounter entry.

2. **Simultaneous turns.** Suppose two rulers attempt to enter the same neutral
   province in the same round. What is the desired ordinary outcome and what
   should each player know before committing? Does the answer change if one
   arrives earlier, if the actions are queued, or if a tactical battle occurs?
   This is about intended interaction, not exhaustive exploit prevention.

3. **Knowledge.** Do you distinguish a province the player knows exists, a
   province currently within sight, and a province whose internal sites have
   been explored? When exploration is disabled, which of those knowledge
   dimensions should change? Should the contents of previously visited provinces
   become stale when no longer observed?

4. **Heroes and sites.** Can a player browse all known sites in a province
   regardless of whether a hero is present? When several heroes are present,
   how should choosing a hero and issuing an encounter order work? Is the list
   of known sites shared by all heroes or by the ruler?

5. **Management versus location.** In the proposed unified hero interface,
   which actions should be accessible from anywhere as information or previews,
   and which should require the hero to be physically near an appropriate
   facility? Are recruitment, equipping gear, troop transfers and spell access
   examples of the same kind of restriction, or different mechanics?

6. **Combat aftermath.** Which post-battle information should be available
   immediately, and which actions constitute mandatory decisions (such as
   progression or allocation choices)? Is a persistent battle report available
   after leaving the result interface? Relate this to the earlier owner
   discussion of draws as disengagement, permanent losses and summon-only
   outcomes; that discussion is not resolved by this slice.

## Later questions prompted by the walkthrough

### Game setup and saves
- Is a player profile intended as a local identity, multiplayer identity, a
  container for preferences, or some combination?
- Which pre-flight settings matter to players enough to expose exact numbers?
  Which are numerical, categorical, scenario-defined or not changeable after
  starting? Should generated maps expose a seed?
- Are exploration and diplomacy switches independent world-generation options
  or rules that can change during play? Would save compatibility need to record
  their policies?

### Castle and economy
- Do construction slots represent upgrade chains, display groupings, available
  space or something else? Can alternative branches exclude one another?
- What, if anything, can the player do with an earlier building once its later
  option becomes available: just inspect it, continue using it, replace it?
- What determines vendor inventory and pricing? Are vendors distinct game
  entities with their own stocks and services, or convenient groupings of
  items offered by the castle?
- Is treasury slot placement meaningful? When capacity expands, should the
  player see one storage space or several physically meaningful spaces?
- Should a garrison be managed only at its province or through a ruler-wide
  overview? What does a compact summary need to convey about capacity and
  readiness?

### Hero and combat presentation
- Which hero facts are useful across spells, troops, gear and decisions?
  Which information or actions are specific to a mode or to the current
  location?
- What is the difference between learning a spell, having it available and
  preparing or selecting it for an encounter? What determines access to spell
  sources? These are questions, not assumed mechanics.
- Which battle settings can be changed mid-combat and which belong to pre-flight
  or game-wide settings? Are they presentation-only or rules?
- How much battle history is worth presenting: aggregate outcome, per-unit
  damage, losses, progression, notable events or an optional full history?
- Which information should a dismissible compact summary or hover reveal?
  How can the user deliberately open details and avoid persistent or accidental
  overlays?
- What would the owner like to preserve in the next screenshot batch: an
  actual strategic choice and its consequence, or a full hero progression /
  battle outcome sequence? It need not survey every menu.

## Follow-up with implementation and test review

When the owner answers a question, retain the descriptive discussion and alternatives.
Only then ask an agent to locate the corresponding EGO implementation, accepted
test obligations and observable state transitions. Mark any mismatch without
automatically fixing it. Unresolved design questions remain open rather than
becoming restrictions for the sake of test coverage.
