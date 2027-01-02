# Slice 03 · Owner discussion 03 — provincial control, defense and continuity

Owner decisions on R3 questions 72–79. Read alongside R3's research
documents and unresolved evidence, discussions 20–21, and the earlier
slices. This is descriptive direction for original EGO, not an
implementation contract. Reference recollections are not independently
verified runtime findings.

## 72. Ruler relationships and local political state

Each ruler has their own relationship with the province's population.
Ruler-specific memory applies to mood/relations, not a separate unrest
account for each ruler. A previous ruler's favorable relations can
therefore matter upon returning to a province that another ruler has
plundered or otherwise mistreated. Racial alliances may also distinguish
rulers' relationships with that population (Q76).

Location-specific effects apply to whoever owns the place, including
semi-permanent effects from buildings or sites and temporary effects from
rituals or other sources. Keep these separate from remembered ruler
relationships and from accrued unrest. The latter is not a history
indexed by ruler.

This does not prescribe a universal acquisition adjustment, precise
unrest carryover/reset formula, or a decomposition of all mood inputs.
Q56's distinction between mood, unrest, and rebellions arising independently
of either remains.

## 73. Exploration, sites and knowledge after ownership transfer

Exploration progress is a province property, not a ruler property. Its
population-growth consequences remain with the province. Sites are
positioned along that exploration progress; discoveries and access to
those sites persist under ordinary ownership changes, irrespective of
which ruler discovered them. Normal site-specific eligibility still
applies (Q50, Q69–70). Ordinary transfer does not create a new untouched
province.

Experience of encounters and knowledge of their outcomes belongs to the
player/ruler that experienced them and is recorded in that player's logs.
Site discovery and an experienced encounter's private information are
distinct. Whether divination should grant access to such logs remains
open, as do the precise dated last-seen details available after losing
reconnaissance. Do not equate public/site access with private scouting
information or live updates outside recon range.

Q64's exceptional devastation/resettlement is separate from ordinary
transfer. Q47's location-persistent battlefield remains distinct from
the history of a particular combat.

## 74. Siege access

The owner recalls the following Genesis behavior. Retain the intended
compatibility policy subject to verification of exact source behavior.

| Function during a siege | Compatibility direction |
|---|---|
| Income | Continues |
| Special resource access | Continues |
| Recruitment and other building services | Unavailable |
| Treasury access | Unavailable |
| Reconnaissance | Continues |

The general EGO implementation should allow these availability conditions
to vary; no single alternative default is selected. Siege restrictions
are distinct from ordinary ownership transfer (Q66). The attacker does
not automatically gain access merely by denying it to the defender.

The fate of interrupted trade agreements (immediate termination,
suspension, grace period, etc.) is not decided by this answer; keep it
open for a relevant trade/diplomacy study. The cited R3 evidence does
not establish the entire compatibility siege policy independently.

## 75. Self-contained events

Keep events separated and self-contained unless specifically stated
otherwise. Do not build broad automatic interconnectedness between
independent events merely because they occur in the same province.
Important authored events may have explicit cross-event dependencies,
but this is low priority.

A pending mining project and a planned revolt are not required to share
an inheritance or retargeting rule. Their individual conditions and
effects govern their intended outcomes. The owner did not select a
universal ownership-transfer, cancellation, notification, or
retargeting policy for pending events. In R4, inspect existing authored
continuations and exceptional interactions without proposing a general
event-dependency graph or automatic propagation. Distinguish an authored
multi-step event's own lifecycle from coupling unrelated events.

## 76. Racial alliances

Compatibility direction, based on the owner's Genesis recollection:
a formal racial alliance is unique; the ruler cannot form multiple
such alliances concurrently. Diplomacy and conditional conversation
options still allow some individual provinces of other races to be
acquired peacefully without forming an alliance.

The alliance is with the race overall, rather than a particular
province. Losing the last friendly settlement is not in itself loss of
the alliance. Particular benefits may still need local facilities,
appropriate population or other independently authored conditions.
Do not infer instantaneous availability of all allied buildings or
units simply from alliance.

No general EGO multi-alliance default or treaty termination procedure
was selected. Racial alliances, territorial acquisition and ruler-to-
ruler diplomatic/commercial agreements should remain distinct.

## 77. Binding guard agreements

Peaceful accession may come with binding guard arrangements. Preserve
the possibility of accepting the province with its guard obligations,
negotiating accession without the guard where permitted, and terminating
a binding arrangement through an appropriate special action, negotiation
or conflict. There is no guarantee all three choices are available in
each case.

Some guards can also be bought ordinarily but cannot be dismissed by
ordinary means. The owner identifies this as existing Genesis behavior
and points to the VAR corpus. Treat it as a reference lead rather than
assuming every guard is removable or every protected guard uses the
same rule. R3 documents related conditions and uncertainty.

This is not Q71's compensated individual troop dismissal. Guard
contracts and units assigned to garrison slots remain distinct.

## 78. Guard replenishment and repeated attacks

Owner recalls gradual, free guard replenishment in Genesis. Defeating
part of a guard without winning the province can therefore still have
lasting strategic value: repeated offensive attempts wear the guard
down faster than it recovers.

The remaining-power score can represent depleted strength and recovery.
The suggested recovery priority is health restoration first, then
replacement of absent units. This is a direction and candidate
representation, not an exact recovery rate, rounding policy, formula
or finalized individual-state model. No assumption of an immediately
restored full army after each battle.

The separate question of whether a guard's pre-battle withdrawal
terminates its contract/noncombat benefits remains unselected, as do
precise survivor routing and the retention of individual veteran
progression in replenishing guards. Preserve these as evidence or
design gaps, not inferred defaults.

## 79. Fortification damage and recovery

Fortifications accumulate or retain damage while under siege. When
there is no siege they recover gradually, rather than automatically
resetting to full condition after the assault, relief or withdrawal.

Owner recalls the Genesis assault opportunity opening once at least
one wall section is missing. The attacker may instead continue the
siege until all wall sections have been destroyed. Preserve this
compatibility direction; exact damage, repair and assault rules are
still to be verified. No particular sectional representation,
recovery rate or broader EGO alternative was selected.

Damage is condition, not demolition, loss of a building place or
automatic destruction of the inherited installation (Q65–67).
This direction supports retaining damage through the resolution of
a siege, including conquest, with recovery when uncontested; do not
infer a universal destruction or reset rule for exceptional events.

## Continuity and later methodology

- Q72–73 distinguish political memory, local effects, unrest, province
  development, site discovery and player knowledge.
- Q74 adds a compatibility-oriented siege availability policy while
  retaining scope for general EGO alternatives.
- Q75 deliberately avoids general event interdependence. Specific
  consequences can be authored where meaningful, without making
  complex cross-event interactions a default.
- Q76–77 separate peaceful acquisition, formal alliances and guard
  obligations. Retain authored restrictions and alternatives.
- Q78–79 make attrition meaningful across repeated attacks and sieges;
  they do not establish numerical recovery rates or require a universal
  persistent-personnel implementation.

### Later comparative design pass

After accumulating sufficient descriptive and visual material, and
before turning the corpus into a systematic design specification or
comprehensive implementation/test review, compare it with established
UI and gameplay approaches in existing video games, particularly
strategy games. Use their accumulated interaction language and
conventions without imitating an entire game or copying proprietary
interfaces, content or assets.

This is a distinct research direction, not a current R4 instruction.
Compare how games solve analogous player tasks: reading state and
changes, making commitments, inspecting prerequisites and tradeoffs,
managing units and territories, interpreting uncertainty, reviewing
history, and handling outstanding events. Examine the strengths,
limitations and context-dependence of those approaches, including
when a familiar convention would conflict with EGO's mechanics.

Use the original EGO corpus and owner decisions as the design target;
comparison supplies vocabulary, alternatives and evidence, not
automatic adoption. Later connect the accumulated design material
to an owner-led review of existing implementations and retained tests,
and review subsequent new tests as the design develops (post-CX-044
direction). Do not prematurely replace corpus work with a formal
framework or implementation plan.
