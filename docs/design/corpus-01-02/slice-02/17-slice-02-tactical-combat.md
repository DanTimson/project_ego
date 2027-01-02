# Slice 02 — Tactical encounters, province development and defense

## Source and limits

Eador Genesis playthrough 5 (Overlord difficulty), part 1, chapter 16,
"Tactical combat", supplied as private clip S2-16. Source stream:
https://www.youtube.com/watch?v=vTRCGrce_1Q, 01:47:12–02:03:55.
Local clip: 16:43 (1003 s), 960×720, 30 fps, no audio.
Every timestamp in this document is clip-relative; add 01:47:12 for
the original stream position.

Sampled review across the entire clip, with extra frames near management,
advancement, invasion and deployment. Not a complete command-by-command
transcription. The interval ends during a fight, not at its outcome.
Visible tooltips establish advertised effects, not their execution.
No implied comparison of balance, deterministic seeds, actual damage
formulas, or exact command sequences. No content, implementation or
test changes authorized. The source is comparative evidence for original
EGO design, not an instruction to reproduce its interface or assets.

Companion to documents 11–16. Earlier owner decisions remain in force;
this document adds observations and questions rather than replacing them.

## 1. Observation ledger

| Clip time | Visible evidence | Implication / limit |
|---|---|---|
| 00:00 | Capital building plan; necromancy-related facility advertises access to several first-circle spells, a strategic ritual, and a cap of four buildings of its type. | A building can enable multiple distinct operations at different gameplay layers and participate in a category cap. Not proof of a shared global cap, prerequisite chain or whether replacement is possible. |
| 00:10; 00:35–02:00 | Enemy-turn indicator followed by combat on a mixed forest/hill map. Selected unit has small per-unit resource bars, exact side-panel numbers, action icons and an effects region; unit positions, selection, casualties and displayed resources change. | Different levels of information are available simultaneously. The exact meaning of every icon and precise trigger order should be derived from established evidence, not this footage. |
| 02:20; 03:10 | Separate fight on largely open hills with rocky elevations and small pools. The level-two warrior's advancement dialog appears by 03:10, advertises a health attribute increment and three skill offers. | Confirms separate encounters within the chapter and another example of combined hero attribute/selected skill progression. No new advancement policy. |
| 03:20–03:40 | Strategic map inspection; one province has a 75% exploration indicator, resource not found and discontent; a later site list contains three entries, two of which share a displayed site type but differ in enemy description. | Province exploration, knowledge of deposits, mood, site identity and occupants are distinct state dimensions. Identically named sites need distinct identity rather than a single entry keyed by type. |
| 04:20–05:50 | Another mixed-forest engagement, with hill and rock features. Units converge near the left deployment side, and corpses become visible. | Distinct terrain layout and a changed spatial distribution. This does not isolate movement modifiers or establish the map-generation algorithm. |
| 06:20–06:30 | Level-11 hero advancement: another three skill offers and a health attribute increment. The inspected offensive tactics skill describes benefits at five successive ranks, including different benefits at different ranks. | The choice UI offers prospective information beyond the next incremental benefit. Exact cumulative/replacement math and compatibility data require local evidence. |
| 06:40 | Quiet Grove (forest, 36% explored, large village) reports that housing space is exhausted because residents are unwilling to settle unexplored land; the event directs the player toward hero exploration. | Direct evidence that internal exploration can affect settlement development, not only encounters, resource discovery or map knowledge. Exact population ceilings and event trigger conditions are unverified. |
| 06:50–07:05 | Strategic hero panel, then management with owned/equipped items and an item offer/storage area; inspected shortsword shows 40/40 durability, melee and counterattack bonuses, and a selling price. Subsequently recruitment/garrison view. | Durability, individual item state, price and its current holder are distinct. Seeing a repair-like control is not proof of repair policy, cost or timing. |
| 07:25–07:40 | Another first-circle magical building advertises multiple learnable spells, a strategic ritual, and a four-building type limit. | Reinforces that spell and ritual availability may share facility investment. It does not establish whether those services have equal location requirements. |
| 08:20–09:00 | Forest/wetland encounter: terrain patches, pools, hills, tree cover, resource/effect indicators and temporary-looking humanoid or statue-like actors. | More terrain variety and active participant information. Visual appearance alone does not classify an actor as summoned, inanimate, or permanent. |
| 10:00 | Hero management displays a current quest with numeric progress of 4/9, equipment, spell slots and units. | Quest progress can be measured rather than just completed/not completed; its ownership and possible pinning were already discussed. |
| 10:20–11:00 | Enemy-turn indicator then another encounter in marsh/woodland terrain. | A fight may be entered within a strategic turn transition; exact scheduler and action order not captured. |
| 11:40–12:15 | Map inspection of a free settlement with no resource found, population category, economic and other province values; capital construction revisited. | Strategic loop includes province assessment and capital investment between fights. |
| 12:28–12:30 | An invasion notification names the province, rival ruler and attacking hero; reports six enemies and three spotted unit categories. | Defensive event contains attacker identity, location, count and partial composition intelligence. The notification response labels alone do not prove distinct tactical choices. |
| 12:34–12:50 | Battle begins with six figures on the left and a larger army on the right, with positions visibly rearranged within its deployment area; opposing units remain visible. | Defensive battle provides evidence of formation in this context, consistent with earlier discussion. Do not infer the responsible commander, exact garrison/guard category, initiative tie-break, or whether the defender has a hero from these frames alone. |
| 13:20 | Detailed enemy hero inspection overlays live combat; displayed hero is an assassin-class character with exact stats, skill/property icons and effects region; description combines general class properties and specialization. | A concise current-state inspection can coexist with class-level descriptions. It shows the reference's available information, not an instruction to reproduce its screen design. |
| 15:00–16:30 | Defensive fight still ongoing; relative positions and resource values change, effects and a new visually distinct red creature are visible. | Repeated tactical decisions occur under a changing battlefield state. New actor origin and lifetime are not traced; no final outcome observed. |

## 2. New design relationships

### Exploration as an economic constraint

Internal exploration is not equivalent to recon or site discovery. This
clip gives a concrete link from unexplored territory to a blocked
settlement expansion. EGO may choose among development ceilings tied to
exploration, specific discovered developable land, independent settlement
capacity, or policies combining these. The useful question is how much
development depends on exploration, rather than whether exploration is
always good. A hero exploring instead of fighting has a possible
opportunity cost and economic value.

### Construction as a capability portfolio

A facility may have several independent effects: enable learning,
provide ritual access, unlock recruits or alter economy. Category
capacity and mutually exclusive choices can create specialization without
equating architecture with an individual action menu. A player considering
a purchase should be able to judge the capabilities gained and choices
foreclosed. Reference construction counts are factual investigation items,
not proposed EGO constants.

### Equipment state and service access

An item definition, an owned item with current condition, equipability,
its effects and its commercial value are different facts. A condition
and repair policy can affect tactical preparation and strategic supply.
This is compatible with the earlier separation of universal inspection
and equipping from facility-provided purchases and services. No wear
rule is inferred from this clip.

### Long-term progression information

Skill offers can show the immediate gain and the future rank ladder.
That information is useful for planning even if the actual future
upgrade offer is random. Showing a possible path does not promise that
a later offer will be generated. Earlier fixed-offer, deferred
advancement and atomic hero-level decisions are not reopened.

### Defense and encounter ownership

A strategic invasion notification becomes a tactical defense. Consider
who owns/commands the units (hero party, local garrison, recruited guards,
or some combination), who supplies formation and actions, and where
survivors and advancement return. These are distinct from the unit's
combat rules. The already selected goal of simulating AI-versus-AI
combat rather than cheap aggregate comparison should be distinguished
from how much manual participation a player wants in routine defense.

### Terrain and legibility

The clip presents visually different battlefield arrangements. It does
not determine whether terrain is generated per province, per site,
per encounter or stored persistently. Terrain composition, passability,
traversal costs, combat effects, and what the player can predict
before engagement are separate questions. Existing tactical mechanics
and tests should be reviewed before expanding any of those rules.
A readable original EGO interface should separate permanent terrain,
temporary effects, unit occupancy and action indicators without
requiring constant full-screen inspection.

## 3. Owner discussion questions (42–48)

42. **Exploration and population development.** Should the default limit on
    settlement growth depend on explored province area, as the displayed
    event suggests, or on independent housing/developable land capacity?
    Could buildings, population traits or special sites modify/bypass
    either limit? Should a player see an upcoming growth bottleneck
    before it causes a blocking event?

43. **Capital construction and specialization.** Should category limits and
    mutually exclusive investments remain substantive strategic choices,
    rather than granting eventual access to all buildings? Should there
    be any way to demolish, replace, repurpose or rebuild an investment,
    potentially losing its services and dependent new purchases? What
    happens to already acquired troops/spells/items if the enabling
    facility is later lost? Exact Genesis/NH caps and dependencies go
    to local data exploration.

44. **Durability and maintenance.** What portion of equipment maintenance
    should be a strategic decision? Can an item be carried/worn while
    broken, do its benefits diminish or cease, and is it repaired in
    place or only with an appropriate facility? Should wear/repair and
    destruction be separately selectable policies? Exact wear, repair
    costs and sale valuation belong to reference research.

45. **Progression planning.** Beyond the immediate offered benefit, should
    EGO expose every known future rank of a skill or capability, along
    with class eligibility and known prerequisites, in the concise
    choice or a linked encyclopedia view? Should the possible future
    pool be inspectable without revealing future random offers? Do not
    reopen the already fixed/deferred offer policy.

46. **Province defense ownership.** Can a province field independent guards,
    a transferable garrison and any present hero army in a defense, and
    if several exist, do they fight together or in separate engagements?
    Who receives XP/medals and what happens to survivors of a battle
    with no hero? Existing contested/castle implementations and accepted
    reference research are the starting point; distinguish these from
    desired extensions such as combined defense.

47. **Battlefield persistence and anticipation.** Should the terrain basis
    be determined by the province, modified by the site and encounter
    circumstances, and revisitable as stable terrain, or can it change
    with each battle? Could reconnaissance expose terrain and deployment
    constraints before engagement? Distinguish the stable terrain
    distribution from random arrangement, temporary tactical entities
    and permanent battlefield change.

48. **Manual versus delegated tactical participation.** In an invasion,
    routine encounter or a battle while the player is elsewhere, should
    the player be able to delegate actual commands to AI, watch,
    interrupt/take over, or elect to resolve the battle entirely in
    the background and inspect the replay later? Which events should
    demand a decision before resolution? This is not a request for
    cheap statistical autoresolve: every mode would use the intended
    full simulation, with the replay and information-access policies
    already discussed.

## 4. Factual follow-ups for local evidence

- Review province population/growth, internal exploration and event data:
  exact explored-area dependency, ceilings, settlement stages, modifiers,
  and response choices. Distinguish tooltip/event prose from actual
  runtime behavior.
- Review building caps, prerequisite and exclusion groups, unlocks,
  demolition/loss rules and the separate availability of tactical spells
  and strategic rituals. Review existing capital design material first.
- Review item condition, wear trigger, service/repair availability and
  value, using item data and earlier verified research. Avoid inferring
  rules from one full-durability sword.
- Check skill rank data, classes and offer eligibility; derive displayed
  future benefits independently from the offer generation logic.
- Review existing province defense/castle model and historical decisions
  for guards, garrisons, hero participation, command ownership, advancement
  and persistence. Determine which of those questions already have
  accepted answers, before proposing changes.
- Review map generation, site/terrain relations and tactical costs/effects
  from available documents and approved local reference material. The
  screenshot evidence is insufficient to establish exact mappings.
- Inspect existing tactical tests in the future against intended
  mechanics, with particular care around dependencies, information and
  meaningful outcomes. No test retirement or specific new test selected.
