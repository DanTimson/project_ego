# Slice 02 — Combat, preparation, consequences and reversal

## Scope and evidence

Reference: Eador Genesis playthrough 5 (Overlord difficulty), part 1,
chapter 08, “Combat and upgrades”, supplied as
private clip S2-08.
Source: https://www.youtube.com/watch?v=vTRCGrce_1Q
Original stream interval 00:27:14–00:35:38. Local clip duration 8:24,
960×720, 30 fps, no audio. Timestamps below are local to the clip;
add 27:14 for source-stream time.

This is a sampled visual review, with denser inspection around state
transitions, not a frame-by-frame transcription. Gameplay explanations
are observations or hypotheses; no exact numerical formula, hidden AI
policy, reference-game implementation or approved EGO behavior is inferred
from UI appearance. No new implementation task or test change is authorized.

## 1. Observation ledger

| Clip time | Visible evidence | Relevance / limitation |
|---|---|---|
| 0:00–0:50 | Capital construction overview and province granary offer; the offer describes population growth and famine-risk effects, with a price. | A building may alter ongoing population processes as well as economic risk. Exact effects belong to local reference-data investigation. |
| 1:40–2:36 | Tactical action on a hex grid with hills, mountains, wooded tiles and ponds; selection-specific statistic/action/effect panel; changing unit positions, visible health/stamina/morale-like bars, and casualty markers. | Distinct terrain, tactical state, action availability and inspection. The footage alone does not establish movement, targeting, height or damage formulas. |
| 2:40–2:43 | Victory summary displays both parties, casualties, and six gold/zero gems in spoils. Next, a separate quest-completion event offers a reward choice between gold, gems and a magic item. | The battle result and fulfillment of a strategic quest are different consequences of one encounter. A claim decision is not necessarily ordinary battle loot. |
| 2:50–3:35 | Strategic construction list/overview, purchasable magic crystal priced 13 gold and 21 gems; treasury changes from 559/34 to 546/13; site list contains multiple instances of the same kind with different opponents. | Immediate expenditure, persistent sites, and the distinction between site type and site identity. The separate instances reinforce earlier unified province-site discussion. |
| 3:45–3:55 | Enemy-turn transition; on the tactical map, a scouting-related opportunity offers enemy-camp sabotage for 67 gold or proceeding without it; displays treasury of 790 gold. | A strategic skill/resource can offer a tactical preparation decision. Specific sabotage effect, timing relative to deployment and affordability behavior require investigation. |
| 4:10–4:58 | Tactical combat, units resting, movement, casualties, changed unit bars; defeat summary shows the player's party marked with skulls. | A result can follow complex intermediate state, not just comparison of army strengths. The snapshot does not tell whether defeat followed a retreat command, automation, elimination or another termination rule. |
| 4:59–5:01 | Strategic turn 14 with 756 gold/19 gems and no hero at the previously visible location; loading screen; strategic turn 13 with 546 gold/13 gems and the hero restored. | Direct evidence that a previous strategic state is restored after defeat. Exact invocation/checkpoint mechanism not visible. Do not equate this with the proposed EGO combat-only reversal. |
| 5:02–5:30 | Management, item purchasing, recruitment and army/garrison views; visible rank slots and changes in funds. | A different preparation sequence is taken after returning to an earlier turn. No claim that every purchase or troop replacement is precisely identified. |
| 5:35–5:50 | Turn transition and tactical battlefield with same recognizable terrain pattern as earlier encounter; friendly forces displayed on the left before opponents appear; different distribution of units. | Consistent with reattempt and changed formation. The UI supports an apparent deployment/preparation stage; exact placement rights not established. |
| 6:40–7:55 | Combat with both sides visible; changes in positions/units; effect icons on the hero; opponent inspection displays stats, skills/properties, active effects and a long description. | Useful evidence of enemy as well as friendly inspection; reinforces owner's decision to separate concise inspection from the encyclopedic entry. No rule about hidden enemy data inferred. |
| 8:07–8:13 | Defeat-related prompt explicitly reports hero killed; offers recovery to capital (two turns) versus abandonment. Loading, then strategic turn 13 with 496 gold/13 gems and hero present. | Direct evidence of a two-turn transport duration in this case and an explicit recovery choice, followed by another return to an earlier strategic state. Not proof of a universal 2–6 clamp, cost or recovery eligibility formula. |
| 8:13–8:24 | Strategic list of site instances visible again. | Reinforces persistent site-selection context; exact cause of the restored state unobserved. |

The chapter title is not proof of unit or hero level-up choices. No clear
level-up selection screen was established in this sampled clip. Existing
owner decisions on deferred XP/upgrade choices remain intact.

## 2. Mechanic relationships worth describing separately

- **Preparation:** access to an encounter, strategic information available
  beforehand, army composition, equipment, formation, encounter-local
  decisions and expenditure. All can vary independently of the tactical
  resolution itself.
- **Outcome:** battlefield end condition, victory/draw/defeat, surviving
  individuals, casualties, resource changes and fulfilled quest conditions.
  No conclusion that every terminal result means every depicted unit died.
- **Consequences and choices:** ordinary rewards and persistent effects versus
  decisions requiring an owner (e.g. quest reward and body recovery). This
  extends, but does not replace, prior owner decisions about XP deferral.
- **History and reversal:** a restored strategic state differs from an ordinary
  new encounter, a tactical replay for inspection, and a combat-only reversal
  before engagement. History visibility and retained observations are separate
  from authoritative current-state facts.

These are descriptive distinctions, not an imposed schema or prescribed UI.

## 3. Questions for the owner (29–34)

29. **Deployment and formation.** Is formation a persistent editable property
    of an army (a formation template used as the default in each battle),
    or an encounter-local arrangement? Should both exist? Can the allowed
    deployment area be changed by terrain, ambush, skills, defender status
    or explicit scenario rules?
30. **Preparation decisions.** Do we want optional skill-, item-, facility-
    or terrain-enabled decisions after encounter selection but before the
    first tactical action? Should their cost/effects be shown completely,
    or can scouting, uncertainty and counterplay modify what is disclosed?
31. **Reversal and knowledge.** For the original EGO combat-only reversal
    proposal, what happens to preparation expenditures and consumables,
    newly obtained intelligence, and the reverted battle's replay?
    A restored simulation need not erase the player's memory, but it should
    distinguish retained knowledge/history from state that is no longer true.
32. **Quest choices.** Should a quest reward selection be deferred much like
    an advancement choice, or are there situations where resolution must be
    immediate because the reward/decision changes the strategic state or
    unlocks another quest? Should the choices be fixed at fulfillment?
33. **Hero recovery.** The reference explicitly offers body recovery versus
    abandonment after defeat. Do we want permanent voluntary dismissal at
    that point, or should recovery be automatic under the earlier policy?
    If dismissal exists, what happens to their inaccessible equipment and
    unfinished hero-owned quests? This is separate from capital loss.
34. **Enemy tactical information.** Should selecting an opponent give the
    precise current derived stats and active effects by default (as the
    observed inspection suggests), or should some information be concealed
    absent a specific reconnaissance/detection mechanic? Should the action
    preview distinguish known exact consequences, estimates, and unknowns?

## 4. Factual follow-ups for later local evidence review

Not owner-memory questions; do not guess from the visual sample:
- Extract granary/building effects, hero-scouter sabotage variants, cost and
  eligibility definitions from the approved local data where available.
- Establish deployment restrictions and any persistent formation behavior
  through reference data, existing research and targeted supported runs.
- Determine reference-game recovery timing and costs, and whether dismissal
  or hero-owned quests have special handling. The observed two-turn transport
  is one case, not a general rule.
- Resolve prior open recruitment XP, exceptional rank admission, affiliation
  morale and intercept-selection compatibility questions separately for each
  version.
- Inspect existing Project EGO tests/source only when authorized for the
  planned manual review. These observations identify questions and candidate
  evidence, not reasons to extend our tests merely to match the reference.
