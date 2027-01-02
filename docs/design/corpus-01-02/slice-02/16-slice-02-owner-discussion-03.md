# Slice 02 — Owner discussion 03: recruitment, retained units and battle resolution

Companion to `15-slice-02-army-composition-and-advancement.md`. Records owner
answers 35–41. Reference descriptions are owner reports unless separately
identified as visual observations. Preserve previous design decisions and
research evidence; this is not an implementation or test-change authorization.

## 35. Recruitment channels and strategic resources

### Access, offers and hiring scrolls

The ordinary unit-specific building grants full access to recruitment of
its associated unit type, rather than necessarily creating a finite pool
of individual offers.

Genesis/NH also have distinct recruitment channels:

- Some building upgrades (particularly tavern upgrades and upgrades to
  unit buildings) supply hiring scrolls. A scroll can be used to place a
  unit directly into an eligible unit slot.
- Conversion of an existing unit back into a hiring scroll does not occur
  in either reference game, per the owner. EGO may consider this as an
  additional possibility; it is not yet a selected rule.
- Tavern mercenary offers refresh every N days, independently of whether
  individual mercenaries were bought. Some buildings improve the refresh
  interval. Do not equate absence of purchases with absence of refresh.
- Some recruits are accessible at a site rather than through ordinary
  province building recruitment. In compatibility mode this consumes the
  turn through site-visit resolution; in EGO's general mode the same
  kind of action can resolve instantly while consuming action/traversal
  points, where applicable.

These are alternative recruitment channels, not a proposal to replace
ordinary building access with a universal finite stock. The prior
facility/location, unit rank, exceptional admission and garrison rules
still apply. Exact refresh intervals, stock, hiring-scroll consumption,
admission conditions and whether local population should constrain an
additional recruitment mechanic remain unspecified.

### Resource access versus consumption

The economic model reported for Genesis treats special resources as
non-consumptive access permissions for ordinary purchases. A resource
is accessible or inaccessible to the purchasing faction.

- If accessible, the corresponding resource-related cost is removed
  regardless of how many units of that resource the nominal requirement
  shows. Example: one accessible iron deposit meets the resource-access
  condition for a unit nominally requiring four iron. This does not
  consume the deposit or remove the unit's ordinary recruitment cost.
- If inaccessible, a resource-related monetary surcharge is incurred.
  Its price increases after purchases (every purchase or every N purchases;
  exact escalation schedule not confirmed).
- Multiple sources of the same resource have continuing strategic value
  through resilience against province loss and opportunities to trade
  surplus resource access through ruler diplomacy.

Do not model the numeric requirement as a conventional spendable inventory
quantity under this reference policy. Distinguish number of sources,
effective access, nominal requirement, surcharge and market escalation.
Trading rules, precise pricing and handling of repeated purchases across
different resource types remain open. No new consumptive-resource economy
has been selected.

## 36. Voluntary troop dismissal

The owner reports that ordinary Genesis dismissal simply removes the unit.
NH includes a mercenary-guild building which permits a fractional payout
of the dismissed unit's cost. This is a facility-provided exception, not
a universal sale price. Exact fraction, eligible cost basis, location and
applicability require local factual review.

Voluntary dismissal is distinct from transfer into a garrison, a combat
casualty, involuntary departure, and abandonment of a dead hero. No
additional severance, population-return or involuntary-departure policy
was selected in this answer.

## 37. Alternative actions and resource-targeting abilities

Shield Bash is already among EGO's early tactical implementations.
The owner directs us to the existing tactical design documents and
implementation evidence for the questions about alternate effects,
response rules, resistances, and action/resource semantics.

Do not treat this question as authorization to build a new action
framework or to repeat settled tactical work. During later manual
review, consult those documents and tests, correcting or expanding
them if the present corpus reveals meaningful gaps. The current
footage does not independently establish execution semantics.

## 38. Summoned participants and retention

Ordinary summons last until battle conclusion. The owner reports a
necromancy-specific exception: wizard abilities in local VAR data allow
the casting hero to retain combat-raised undead in their army permanently.

EGO should permit generalization of retention eligibility beyond undead,
even if the actual authored mechanics only use it for necromancy.
Temporary tactical existence and permission to retain a unit are distinct.
The normal end-of-battle expiration remains the default.

Retention is constrained by available army slots. The resolution
interface should support selecting which raised units to retain and
which existing units, if necessary, must give way (see 41).

No additional lifetime semantics (e.g. vanishing at caster death),
summon XP attribution, medal eligibility, spoils for killing summoned
units, or outcome/defeat counting policy was selected. These are
unresolved factual/design matters; do not infer them from the lifetime rule.

## 39. Atomic hero advancement

Ordinary unit advancement consists of selected upgrades, without the
automatic attribute gains discussed for heroes.

For heroes, a pending upgrade choice prevents the level from being
properly gained. Automatic level-dependent attribute benefits therefore
wait for resolution of the choice; they are not paid out while that
level is deferred. This accords with the earlier policy of fixing an
offer at combat resolution, allowing one pending upgrade, banking
subsequent XP, and not producing subsequent levels/upgrades until the
pending decision is resolved.

The previous footage directly shows three hero skill offers and two
ordinary-unit offers in the sampled cases. These counts are recorded
as observations; the owner has not newly confirmed universal offer
counts in this answer. Earlier decisions on configurable offer counts
and fixed options remain in force.

## 40. Effect scope, eligibility and source lifetime

The owner accepts the proposed variation in effect scope, much of which
already has reference precedent:

- Effects may apply to their bearer, the entire army, nearby units,
  units of a particular type or affiliation, or units satisfying
  other conditions.
- Eligibility often operates through exclusions rather than positive
  selection alone: undead and demons are ineligible for many effects.
- Hero status grants immunity to certain effects, including specific
  instant-death spells. Some ordinary unit types may have a quasi-hero
  status granting corresponding immunities (owner cites an NH example).
  Hero-like immunity need not imply ownership of all hero functionality.
- Bonuses supplied by a bearer cease when that bearer dies in battle.

Separate target scope, eligibility/exclusions and immunities, source
existence/liveness, spatial conditions and persistent effects. Death of
the source must not be conflated with removal of unrelated bonuses.
Exact scope and stacking rules, the relevant immunity categories and
whether independently applied lasting effects persist after the source
dies require evidence or specific design decisions.

## 41. Unified aftermath and capacity selection

In Genesis, inventory overflow brings up the hero's inventory and worn
equipment alongside the newly found items. The player chooses which
items to retain; items left behind are permanently lost.

For EGO, incorporate this decision into the comprehensive battle
resolution interface instead of an exceptional overflow-only popup.
Show loot and inventory together as regular parts of the aftermath,
including when there is no overflow. A player can make room by discarding
items they do not want to retain; items left behind are lost, not stored
in an unclaimed retrieval queue.

Apply a similar selection flow to a hero permitted to retain combat-raised
units, such as a necromancer, when eligible army slots are already full.
This is a common capacity/replacement problem, not an assertion that items
and troops share identical admission, transfer, or disposal rules.

Ordinary battle facts, site spoils, advancement, and retention decisions
remain distinguishable even if presented together. The previous distinctions
between automatically resolved informational consequences, immediately
resolved quest decisions and optionally deferred advancement still apply.
No automatic scroll learning, overflow-to-storage, or already-known-scroll
policy selected. Exact presentation order and how multiple player decisions
are confirmed remain open.

## Later corpus and test review

- Resource access: do not confuse source multiplicity with consumption.
  Existing tests should be reviewed for the actual access/surcharge policy,
  redundant sources, loss of a source, and diplomatic access.
- Recruitment: distinguish long-term availability, periodic offers, scroll
  grants, site actions and individual slot admission.
- Summoning: distinguish temporary participants, retention permission and
  accepted persistent roster; decide outcome/progression accounting based
  on evidence rather than assuming it.
- Advancement: verify atomic hero benefits and pending-choice gating while
  preserving the distinction from ordinary unit upgrades.
- Effect scope: check source and recipient eligibility independently of
  the numerical benefit; handle bearer death.
- Aftermath: inspect item and roster capacity decisions, permanent loss
  and independent award/event obligations.

These are review prompts, not prescribed tests. Source data and earlier
design documents have not been reread or revalidated in this turn. No
specific reference formula, undocumented gameplay exception or production
change is asserted.
