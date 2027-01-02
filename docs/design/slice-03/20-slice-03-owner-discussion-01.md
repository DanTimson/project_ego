# Slice 03 — Owner discussion 01: exploration, provincial policy and economic relationships

Companion to R0/R1, the reconciliation in document 19, and previous
owner decisions in Slices 01–02. Records answers 50, 51, 54–57, 59–62,
and 64. No implementation or test changes are authorized by this
discussion. Reports about Genesis and NH remain distinct from selected
EGO design and independently verified reference behavior.

## 50. Exploration timing, movement cost and discovery

### Compatibility behavior

Retain a location-linked discovery percentage in a province's exploration
progress. The owner selects the suspected Genesis-style behavior for
compatibility: when the exploration progress reaches a site's discovery
threshold, the site encounter is presented and exploration stops at that
percentage for the current turn. No further exploration occurs that turn.
R1's NH commentary supports a comparable interruption policy, but the
precise Genesis behavior and numerical rates remain to be verified.

### General EGO behavior

Instead of waiting for turn-start resolution, a hero's exploration action
resolves immediately and spends action/traversal points. Share the
terrain cost policy with other strategic and tactical traversal actions
where appropriate, including actor-specific terrain mastery discounts.
Owner examples are 1 for regular land, 2 for hills and 4 for swamp;
these illustrate the proposed common pricing policy, not independently
validated reference constants or a requirement that every action has
identical costs.

Permit the action even if the remaining points are less than its normal
cost. For example, a hero with 1 point remaining can explore swamp with
a nominal cost of 4. Spend the points available and potentially reduce
exploration progress through an overcost penalty. The penalty mapping is
not selected. Do not equate affordability with eligibility, permit a
negative point balance, or infer that a hero with zero points can repeat
actions indefinitely. The zero-point boundary, rounding, regeneration
and cost discount ordering require later explicit decisions or evidence.

A discovery retains its province-linked threshold. Declining to resolve
the site encounter (including disengaging) must not prevent further
exploration by the hero or by automatic sources under the EGO policy.
A discovered site can remain unresolved; the act of discovery and the
decision to engage are different. The exact handling of remaining
progress within a single action that reaches one or several thresholds
is not specified, except that declining must not block continued
exploration. Compatibility's current-turn stopping rule remains distinct.

### Passive exploration

Earlier Q42 supports non-hero exploration and discovery. Existing
capital forest-district facilities are candidate enablers of passive
exploration. Apply the same location-linked discovery concept to
these sources; passive progress must be capable of reaching and
discovering sites, including noncombat opportunities.

Rates, which facilities grant the capability, combinations of sources,
scheduling, and who chooses to engage are open. Do not silently charge
hero action points for autonomous exploration or force a hero into
an encounter on account of a passive discovery. Research facility
effects and the original discovery behavior.

## 51. Hidden economic effects and investigation

Ordinary province accounting shows resulting income, not an unexplained
deduction explicitly attributed to an unseen site. This is a deliberate
limit on disclosure, not a change to the authoritative economic model.

Investigation should be capable of encountering/discovering the hidden
site. The site need not be combat-related: it may provide a quest or
only a location-discovery notification. Do not make combat a prerequisite
of discovery or automatic revelation of the cause part of ordinary
income inspection.

This complements earlier conditional information/divination decisions.
The exact means, costs and information made available by investigation
remain open.

## 54. Divination and acquisition consequences

The owner recalls no corresponding reference example of previewing a
province's future political reaction. If predictive acquisition
information is introduced, divination is a suitable enabling mechanic.
No universal pre-acquisition prediction or mandatory preview of unknown
consequences is selected. Keep known immediate terms separate from
future uncertain consequences and information gated by divination.

## 55. Extraction, mood and resistance

Account for reference-supported effects that raise extraction or contain
resistance while worsening other local outcomes. The owner identifies
criminal/evil-associated buildings and guards, and inquisitorial
institutions, as thematic examples of such a tradeoff.

Treat these as authored, contextual effects. Do not introduce a
universal adjustable tax slider or a blanket alignment-based penalty
merely because an individual facility produces these effects. R1
provides possible reference precedents; exact scope remains to be
verified. Extraction, mood, unrest, growth and revenue can vary
independently.

## 56. Mood, accumulated unrest and rebellion

Show both mood and accumulated unrest, including known changes, as
distinguishable information. The owner describes the reference
presentation as a mood word (e.g. content or discontent) on a meter
representing unrest. This is observational reference context, not a
requirement to reproduce the interface.

- Only some unfavorable moods cause unrest to accumulate.
- Favorable moods slowly reduce accumulated unrest.
- Favorable mood does not guarantee immunity to rebellion: quests,
  events and rituals can trigger rebellion even in otherwise stable
  provinces.

Do not use a single mood value as an equivalent of unrest or as a
universal condition for every rebellion. Distinguish accumulated
political state, current rates, and independent event-triggered revolt.
The exact thresholds, rates, units, timing and stacking remain research
obligations (R1 already identifies documentation estimates).

## 57. Corruption

Retain reference-supported corruption behavior. The owner recalls it
in NH and likely Genesis, with race-dependent corruption modifiers.
Consult race definitions, encyclopedia explanations and related
economic effects rather than inventing a new administration model.

Expansion of corruption is not a priority and no alternative mechanic
is selected. Exact aggregation, local vs realm-wide application,
difficulty effects and expense base remain unresolved factual matters.
Do not equate the R1 guide's conjectural arithmetic with verified
execution.

## 59. Shared resource market and information

Resource prices are global and known to all players. Purchases by
different rulers can contribute to common price developments. This
refines Q35's resource access and inflation rules; it does not change
the distinction between accessible nonconsumptive materials and bought
missing access requirements.

Price changes may permit inference about an opponent's purchasing in
a two-player match; this is acceptable. The owner anticipates limited
attributability in larger matches. This is a design assessment, not a
proven limit on inference. No special concealment of market prices is
required merely to prevent such inference.

No obligation to publish buyer identities, purchase ledgers, past
price history or opponent stocks was selected. Exact price increments,
batch accounting, resource-specific currency components and trading
rules remain to be investigated.

## 60. Capital effects on existing provincial buildings

Capital capabilities may conditionally affect provincial buildings,
including those already constructed.

Owner example: a tavern or its upgrades may provide a mood bonus only
when the owning ruler's capital has a Theater. This is a reference
claim with support from R1's conditional effect survey; exact upgrade
and stacking rules still require verification.

When a province changes ownership, these conditional effects are
evaluated against the new ruler's relevant capital capabilities, not
those of the former ruler. A local building may remain present while
its active services or effects change. Do not treat its initial
construction context as a permanent grant of all conditional bonuses.

This concerns ownership-dependent effects on retained installations,
not a new rule that every building survives conquest or that losing a
capital leaves the faction in play. Earlier primary defeat and optional
capital-less scenario policies remain.

## 61. Local building capacity

The owner's nominal example is three ordinary provincial building
slots. Its exact compatibility behavior is unverified. EGO should
not hard-code three as an immutable limit across scenarios or during
play.

Allow both of these independent kinds of exception:

- Certain circumstances can grant individual buildings even when
  ordinary construction capacity is exhausted.
- Effects can modify ordinary construction capacity locally or
  globally, permitting additional ordinary construction.

An exceptional grant above capacity is not necessarily a permanent
capacity increase. Do not equate the capacity used for ordinary
construction with an unconditional invariant forbidding every
above-limit building state.

Earlier Q43 selects permanent construction; these extensions are not
authorization to demolish buildings or to silently delete structures
when a capacity modifier expires. The treatment of above-capacity
states after loss of a capacity source, ordinary future admission,
event requirements, warning and UI policy remain open. Research the
two reference versions rather than assuming Genesis has these
extensions.

## 62. Context-sensitive options in events and conversations

Guards and stationed heroes can enable noncombat event responses and
affect the consequences of local crises; this complements earlier
defense/ownership rules without combining separate armies.

The owner also supports a broader contextual response design: an
otherwise unavailable conversation or event option can become eligible
through an applicable stat, skill, specialty, military situation or
alignment. Diplomacy is the primary and potentially broadly applicable
stat for such checks, but should not monopolize all contextual options.
The owner cites the general idea of special conditional dialogue
options in other games as inspiration, not their specific text or UI.

Owner-reported reference examples include:

- Diplomacy skill checks.
- Ruler alignment checks independent of diplomacy.
- Combined diplomacy and alignment-relative checks.
- Combined diplomacy and relative army-power checks.

Diplomacy contributes positively in the reported combined-check model.
Alignment contribution depends on the alignment of the interlocutor
or other relevant party: alignment correspondence is beneficial, rather
than good always being positive and evil always negative. This is a
relational compatibility concept, not a fixed moral scalar applied
to every conversation. Exact scoring, thresholds, weights, interaction
with karma, and army-strength calculation are unverified.

Inspect relevant dialog, event, skill, attitude, force and alignment
definitions in the later event/diplomacy passes. Separate option
eligibility from chance of success and from the option's consequence.
Do not introduce a universal roll or exact check formula based on the
owner examples.

## 64. Devastation and resettlement

Support exceptional resettlement after devastation. The owner describes
devastation as rare and primarily associated with undead or demonic
occupation, with the hostile forces needing to be defeated before
repopulation. This is a reference report to check, not a verified
exhaustive eligibility rule.

Selected direction: resettlement does not preserve the province's
previous inhabited/developed state. Its intrinsic economic potential
may survive and become productive again as the new population reaches
the relevant development thresholds. Distinguish underlying province
potential from actual production, prior residents, their political
state and constructed improvements.

Do not infer that the province's geographical identity or its stable
battlefield identity must be erased. The precise treatment of sites,
stored resources, outstanding events, terrain and ownership history,
and exact rebuilding conditions remains open. This exceptional
reset is distinct from ordinary conquest and ordinary recovery with
the same inhabitants.

## Disposition and future review

- Q52 (advance warning of growth blockers) and Q58 (multiple-resource
  resilience and trade) remain answered by prior discussion.
- Q49 and Q53 remain optional, pending meaningful tradeoffs; Q63 is
  deferred to the broader event research.
- The next research discussion starts at Q65. Do not renumber or
  reopen recorded decisions without a substantive new reason.
- Review exploration cost/discount/overcost as distinct from discovery
  and encounter admission. No concrete numerical EGO rate is selected.
- Review observed economic totals separately from disclosure of hidden
  causes, and mood separately from accumulated or event-driven revolt.
- Review global market state, ownership-dependent building effects
  and ordinary capacity versus exceptional grants as independent
  relationships.
- Review contextual responses and effective alignment against the
  actual evidence, rather than assuming universal diplomacy checks.
- Keep devastation and recovery separate from normal transfer of
  control and normal construction permanence.

The above are design and future manual-review prompts; no new
reference verification, implementation, balance tuning, or test
disposition was performed.
