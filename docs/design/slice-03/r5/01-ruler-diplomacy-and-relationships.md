# R5 · 01 — Who can commit whom?

A ruler can have friendly relations without a military ally. A ruler who agrees to peace may also end a third party's fighting. Neither fact tells us whether an iron supplier can still deliver. The strongest common evidence for political commitments is a set of paired reports, not the list of actions.

**Reading R5.** G = Genesis, N = New Horizons. File stems with /numbers denote literal installed `.var` records; guide pages are `eadoropedia/<stem>.html`, M# = `mechanics.html` anchor in that edition's documentation ZIP. See [R0 index](../01-source-index.md) and [comparison](../02-source-comparison.md). G guide 1.05.1 differs from installed data in places. N supplied as 26.0620.f01 labels its home page 26.0101 despite R0's normalized matches. “Both” means evidence in both, not identical processing. Conversation text describes possible situations, not observed play. Q numbers refer to owner decisions through Q86; new questions are separate.

## Finding a counterpart

* Slice 01/01 reports a setup switch for interaction with other rulers. This is owner-reported reference context, not a demonstration of what happens to war or earlier commitments with diplomacy disabled.
* Both `phrases` /154–159 and /196–198 distinguish messaging, enemies, allies, resource needs and excess, defeat and an identified sender. There is a reason to know whom one is dealing with. Neither an initial universal roster nor a first-contact requirement follows. Even an unknown label (/271) needs context.
* Both `dialog` /832 describes rival expeditions contesting the same province. It names the rival and leader, gives numbers and spotted troops and presents a fight or withdrawal **before** the local defense. /1240 instead identifies an owner when local guards try to leave. These are concrete ways to encounter another interest, not evidence that scouting a border, seeing a hero or fighting is required to send a message. The two sides need not both have a hero present to be identifiable in the second example.
* Both `players` /1 has different first-meeting, later-meeting and attack references. The first leads to `camp_event` /1052 → `campaign_dialog` /995. A named ruler's scripted introduction is not the rule for recognizing someone on an ordinary shard.

## From proposal to political consequence

The shared `phrases` /160–186, /194–198, /202 support making political and commercial proposals, offering or asking, demands, editing or withdrawing, sending, assent and refusal. They distinguish peace, declaration of war, alliance, ending an alliance and changing trade. A neutral approach in the sense of simply making an offer need not imply friendship. No distinct formal neutrality pact, compulsory acceptance of demands, automatic counteroffer or fixed price for peace is established. Nor do two labels for breaking an alliance prove two distinct legal procedures.

| Situation | Both `dialog` records | What the terms mean for a player |
|---|---|---|
| Ally enters war | /829 gives the obligation to join; /830 reports the resulting declaration to the other side. | War may spread without a fresh dispute. No explicit defensive-only qualification here, nor a demonstrated choice to opt out. |
| Ally seeks peace | /1125 solicits agreement or opposition, explaining the shared consequence; /1126 reports a concluded peace applying to the recipient too. | Distinguish consultation from being bound. The latter's unhappy reply need not undo the settlement. A veto, sequence through both records and treatment of separate wars are unproved. |
| New alliance | /1152 temporarily bars ordinary dissolution; /1153 rejects a second ally. | The surrounding ruler restrictions suggest a single ruler ally. /1153 alone doesn't name the category. Don't derive this limit from the racial rule or assume a shared slot. |
| Recent peace or gift received | /1150–1151 bar a declaration for turns still to run. /1195–1196 ask for confirmation of a surprise attack in peace or against an ally. | Accepting a gift can restrict the **recipient**. A surprise attack is described as betrayal, not as ordinary notice. No quantified political price is given. |
| Payment demanded again | /1164 refers to recent payment to the would-be claimant and turns until another demand is allowed. | This limits repeat extraction. It doesn't establish automatic tribute, what counts as a gift, or a required payment in every peace settlement. |

An ally planning a profitable campaign may prefer to oppose an early peace. A trader depending on the enemy's iron may prefer to support it. If that war was itself forced by an alliance, the trader may not have chosen to put supply at risk. [03](03-agreement-lifecycles-and-breach.md) separates that possibility from a deliberate commercial exit.

**A narrower example of costs.** In both `camp_event` /1341–42 with `campaign_dialog` /1252–53, an attempt to bargain at an attack meets distrust and refusal. In contrast `players` /14 points to /1366 in `camp_event`. Its bargaining route /1367 → /1376 → /1377 (`campaign_dialog` /1269–71) allows a 600 energy offer, then a choice to back out or pay. Only the payment record here carries effect 1 at −600. This is evidence of an authored concession with separate assent and debit, **not** a shard exchange currency, price of peace or general policy for accepting offers.

## Attitude, conduct and population

Both `attitude` /0, /5, /10 distinguish hostility at the low extreme, indifference around zero (−9…9), and friendship at the high extreme. Both `players` /1 assigns +100 toward /3 and −100 toward /4; /1 and /3 have karma −100, /4 has +100. These entries are consistent with affinity, but pair values are listed separately from karma and from traits such as Diplomacy and Loyal. They don't supply a formula, a threshold for peace, symmetry in play or a prediction of bargaining behavior.

N M#karma explicitly connects conduct with relations with races **and other rulers on the shard**. Choices, acquisition and plunder (−5 per looting in the guide) can change karma. The guide's ruler titles are not bilateral attitude bands. No equally specific G shard bargaining rule was found. Neither a warning about treachery nor this general link establishes a reputation penalty for involuntary nonperformance, statements to third parties or a universal trust score.

For contrast, both `province_type` /2 gives diplomatic versus conquest karma of −2 versus +2. Peaceful local terms need not be morally preferred. Both `encounter` /1–6 and the `encounters` entries show local diplomacy affecting the price of submission. N M#army_power discusses the hero's diplomacy in strength checks. These are not discounts on another ruler's demands. Q62 permits contextual checks including relative alignment, diplomacy and relative force, not a mandatory joint test. Local mood remembered by ruler differs from accumulated unrest and local effects (Q56/72; G M#p2, N M#p3).

Q76's compatibility racial alliance is unique, with the race, independent of holding a settlement. Q82 allows peaceful accession without a new alliance, even as a possible substitute for a political reward. See [R3 01](../r3/01-province-acquisition-and-allegiance.md) and [R4 03](../r4/03-quest-lifecycles-and-participants.md). Neither submission nor earning a commission binds a second sovereign to war or grants trade access across that race's lands.
