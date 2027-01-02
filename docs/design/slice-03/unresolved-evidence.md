# Unresolved evidence · R0/R1

[Source key](01-source-index.md) · [Comparison](02-source-comparison.md) · [Owner questions](06-owner-questions.md)

These are factual boundaries, not requests for design decisions. No gap prevents completing the textual survey. Further evidence would need to be attributable to the relevant version, not inferred from the other guide or from EGO's authored campaign.

## Highest impact on interpretation

| Evidence already available | Still missing and why it matters |
|---|---|
| `home` in N says 26.0101 despite the archive label and matching VAR text. G /10 construction requirement differs (02). | A revision history linking commentary and generated pages to installed definitions. Without it, conflicting cost counts and dates stay attached to their own sources. |
| `province_type` /1–2, `terrain` /1–4, `race` /1–4 and `difficulty` /0–3 all contain development inputs. | An authoritative account of initial population and knowledge, use of LevelPop/LevelExplored, terrain weighting, placement and the relation between site level and exploration position. These determine what a type can guarantee. |
| `dialog` /21–25; N M#exploration gives observed ranges and guesses. | Version-specific order resolution, hero time, simultaneous explorers, rounding, carried progress, visibility and persistence on transfer. G offers choices, not proof of N's stopping or XP rules. |
| `province_level` and M#Level_p establish ceilings; G M#p2 and N M#p3 identify the gate. | Exact timing of the growth check, overflow, demotion, special additions, starvation and recovery. No basis to decide whether population events bypass land shortage or income changes before the next payout. |
| N M#p2–3 warns about land and estimates mood effects. Both have separate flat and percentage bonuses. | A worked income accounting that separates terrain, type, population, race, site, guard, event and building contributions for **each** currency. No verified multiplication order, minimum or rounding. |
| Both `outer_build` /29, `race.Unrest`, acquisition terms; N /1268 and /1270 change relations and unrest independently. | Conversion between raw unrest, displayed bar and revolt; what conquest modifies; treatment of negative mood, decay phases, and overlapping persistent effects. A positive or negative number is not enough to identify the affected quantity. |
| G M#13, N M#resource_prices and `phrases` /157–158, /167, /191. | Terms of exchange, duplicate income and export eligibility, effective loss of the last source, locality of bonuses, pricing within a batch, recovery of market prices and G repair treatment. Avoid conflating a surplus label with a sale rule. |

## Important exceptions and lifecycle gaps

* **Administration:** G M#14 and N M#corruption explicitly doubt parts of their own accounts. The ruler term, lower bound, stacking across upgrades and final expense base require independent support. No general tax adjustment control was established; tribute, collector, ritual and plunder have separate evidence.
* **Construction:** `outer_build` /1, /8, /15, /29 and /40 demonstrate diverse eligibility paths, not a complete construction calendar. Capacity by province, first benefit, destruction, upgrade inheritance and interaction with occupied spaces remain open. `events` /666 may check an inn after its upgrade; the modifier alone cannot prove eligibility.
* **Events:** `province_type` /2 and `event` /16 illustrate local versus global selection. Relative weights, simultaneous checks, answer affordability after losses (/689), transfer of pending flags (/519), and site-zero behavior (/518 G) need a documented resolution sequence. No incident frequencies are estimated here.
* **After plunder:** N M#provinces_robbery conflicts with `dialog` /64 about further looting. G's three responses establish neither N's recovery schedule nor a resettlement option. Exact recovery intervals and preservation of improvements are unconfirmed.

An absence in the consulted passages is not proof that a feature is impossible. These limits can remain open if the owner chooses a different gameplay direction.
