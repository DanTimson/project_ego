# 04 · Province economy and population

[Source key](01-source-index.md) · [Growth thresholds](03-province-exploration-and-development.md) · [Buildings and events](05-mechanic-relationships.md) · [Evidence gaps](unresolved-evidence.md)

**Reading:** Judge a province on three different returns: what it regularly pays, what its resources save elsewhere, and how its development changes future costs. Gold and gems (crystals in the guides) are separate currencies. Neither is the same thing as access to a material.

## 1. From land to income: what each number belongs to

| Evidence in both, except where marked | Direct observation | Interpretation limit |
|---|---|---|
| `terrain` /1, /2, /4; `terrains` | Plains list Gold/Gem 8/1, Population/Explore 100/100. Forest 5/2 and 70/60. Swamp 2/4 and 40/50. | A landscape rich in crystals can be poor in gold. Neither the units of the last pair nor their application to starting values versus later work is settled. |
| `province_type` /1, /4; `province_types` | G /1 and /4 both list zero for Gold and Gem; N /1 adds a Gold field value of 2, /4 has Gem 1. /4 still specifies 15 sites, Population 100, Explored 20. | A type is not a terrain. Do not equate G's zero here with a zero-income province. |
| `province_level` /3, /5, /7, /11 | Income rises from 0 to 20, 50 and 150 across these selected tiers in both. N M#Level_p labels these percentage modifiers; M#p2 warns that land type matters and simple arithmetic is insufficient. | A ceiling is not a payout. G M#Level_p lacks this income column; the G VAR has the field. No exact common product of coefficients is established. |
| `difficulty` /0, /3 and G M#1, N M#difficulty | Beginner lists +15 gold and +5 gems income in both; expert lists zero additions, but starts with 500/20 G vs 600/55 N. | Separate ruler-level relief, starting stock and province receipts. The difficulty Population field is not itself a growth formula. |

Flat building revenue, percentage effects, sites, events, mood and race further distinguish settlements on the same terrain. A gold bonus need not help a crystal shortage. **Reading:** Even without exact arithmetic, a small guaranteed addition and a share of an established economy invite different locations and build dates. The exact first payout, floors, rounding, affected components and order remain open.

## 2. Inhabitants change the economic prospect

**Both:** `race` and `races` /1, /2, /4, /7. People have a preferred province type, terrain weights, economic and growth values, corruption, unrest and karma attributes. The following are **field values**, not people per turn or guaranteed percentages:

* Human /1 is a useful comparison point: gold, gems and Grow all 100; Corrupt 10. Several province types use this race (03 §1).
* Elves /2 have Gem income 150, Grow 20, Corrupt 5. Goblins /4 have gold/gem 50/70, Grow 160, Corrupt 20. Speed to the next tier can pull against current output and the cost of holding more territory.
* Centaurs /7 have Corrupt 0 but Unrest 150, against humans' 50. Low administrative cost does not imply the same political response. The sign and scaling of that Unrest input need evidence.

**N difference:** /2 forest weight changes from 40 to 35; /4 swamp from 60 to 35, with plains 10 to 0. N /4 adds Guard 43; do not identify it with a hired defender on number alone. N adds four races; /11 links to `province_type` /27 with Grow 120, Gem income 110 and Corrupt 0 on the race. These are changes to which economic combinations are available, not just alternate names. Race, province and site terrain filters coexist; the process resolving competing weights is unknown.

**Acquisition:** `province_type` /1 and /2 in both separate DiplUnrest, ConqUnrest and two karma fields. /1 gives 0 vs −1 on the unrest pair; /2 gives −2 vs 0, with karma −2 vs +2. Peaceful acquisition is not uniformly favored. `province_types` labels the entries in terms of discontent, while N M#p3 describes a negative *mood* after seizure. Keep local reaction, the accumulating unrest meter and ruler karma distinct; the field name is not proof of which meter receives the number.

## 3. Satisfaction today, growth and revolt later

**Shared documentation:** G M#p2 and N M#p3 connect discrete mood to income, population growth and the speed at which unrest accumulates or recedes. Both show labels from hatred (−5) through calm (0) to happy (+3). `phrases` /419, /539 identify discontent and sorting by it; `dialog` /62 announces revolt. A dissatisfied population is not already in revolt.

**N M#p3 only — reported magnitudes, not constants for G:**

* The displayed endpoints hide more extreme values. A point is associated with roughly 5% gold and 10–15% crystal income; the crystal effect increases with mood. A listed event income increment is a base amount, not necessarily the amount collected. This is different from receiving a lump sum.
* Growth changes by about a tenth per mood point. Positive mood amplifies both natural and building growth; negative mood cuts the natural part. At −10 the guide describes a stop; below that the **base** turns negative. Its −20 examples are −6 elves versus −48 goblins per turn. The same note protects a granary's +2 from negative mood. Thus an exact stop in **net** growth with a granary is not established, nor is an exemption from the exploration gate.
* Each negative point reportedly fills around 1% of the unrest bar per turn; each positive one removes around 0.3%. Reversing mood for the same number of turns need not erase past political damage. The guide reports one point of drift toward neutral per 20 turns for base/event mood, excluding building, site and guard contributions. This is not a timer for erasing all dissatisfaction.
* N M#provinces_ring associates rebel guard rank with settlement stage, from rank 0 in early lands to 3 in cities, unlike the geographical progression of many neutral guards. On suppression, population can fall even if relations do not (03 §5). No shared trigger threshold or simultaneous-event priority follows.

**Reading:** A ruler deciding between relief, security and a growth investment needs to know whether the obstacle is land, slow natural growth, a temporary shock or persistent local policy. The same visible mood may hide different recovery dates. The faster-growing race may also face the larger absolute loss in a crisis.

## 4. Taxation, administration and protection

**Both `outer_build` /29, `outer_buildings` /29:** The tax collector upgrades /28. Its listed cost includes 400 gold and four units of resource /6 (marble). GoldAdd is zero; GoldPerc is **40 G, 50 N**. Mood falls by one, yet the effect list separately slows unrest accumulation (+2) and cuts local corruption by 100%. The +2 has no established conversion to the mood rates above. This is a sustained local trade, not evidence for a universal adjustable tax rate. `dialog` /948 describes crystal tribute from a shaman. Correction from tracing the choice: `event` /664 creates `outer_build` /40 (+3 gems), while /665 is a separate **one-time 50 gold** tax option, not the crystal payment (05 §2). Neither establishes a province-wide tax policy.

**Both `defender` /2 and /9, `defenders`:** Cheap security can itself be costly. The thieves charge 10 to hire and advertise no service pay but −1 mood and −10% local income; the brothers give +1 mood and aid healing. The cost of protection includes what inhabitants will tolerate, not just wages. `guard` /1 is a force composition record, not the hired protector's economic contract.

**Reading:** Extracting more while containing organized resistance may still sacrifice development and crystal receipts. A protective force can complement or undermine that policy. How visible the different costs are matters more than a single nominal rate. No general tax slider was established from the records consulted.

## 5. Local corruption and empire-wide expense

**Guide model, G M#14 and N M#corruption; compare `difficulty` /0, /3.** A province contributes race plus site corruption (the thieves’ guild adds 10), adjusted by its local buildings. The guides combine provinces with a ruler component, divide by ten and apply difficulty onset. At expert the subtraction is 12 G vs 14 N; caps are 78% vs 72%. A castle-wide adjustment follows the cap. This ordering distinguishes preventing one province's contribution from discounting the aggregate. N lists additional reductions, including a race-linked castle effect.

Both guides explicitly question what else enters the ruler component beyond event effect 22, whether related castle bonuses stack and even the final application to total gold and crystal expenses. Do not book the percentage as a confirmed deduction from each province's receipts. **Reading:** A settlement that supports its own defender might still raise costs elsewhere; local administration and a castle investment need not be substitutes at every scale.

## 6. Supply, repeated demand and substitution

**Both `resource` /1, /4, /6 and `resources`:** A material carries rarity and base prices. Iron starts at 15 gold; mandrake at 10 gold plus 5 crystals. They do not all impose the same kind of shortage. A resource location is not just the corresponding price paid out each turn. In particular, iron's `site` /1 gives access plus a small income once active, not its market value (03 §3).

**Both G M#13 and N M#resource_prices:** Possession removes the need to buy that resource. Missing supply can therefore translate to monetary demand, not necessarily a ban on construction. The guides illustrate a **shared** market, including AI buyers. Compare `inner_build` /2, /26, /11: a forge needs one iron, a foundry three, a school two. If bought, the first leaves the quoted gold price unchanged; after four cumulative purchases it has risen by two, and a rival buying the last two raises it by another one. Repeated entries in a cost list count as repeated demand. No corresponding need for three distinct iron mines is described. The example does not settle the price charged to each unit *within* a purchase.

**N qualification:** Gold rises one per two units bought, the crystal component one per four. The guide counts castle and province construction, unit purchases and rituals, but excludes repair from price increases. It explicitly says an owner's use no longer pushes up that resource's price. G gives the two-unit example, not the separate crystal rule or this list of exceptions. The cost of losing one's only source may depend on opponents' intervening demand.

**Multiple sources — evidence boundary:**

1. Both `phrases` /157–158 distinguish need from surplus; /167, /191 refer to selecting a resource for exchange, /175–176 to changing or cancelling a trade agreement, and /309 to extraction. These support a distinction between production, surplus and exchange, not its ratios or duration.
2. Both `inner_buildings` /26 advertises +5 to iron income. `inner_build` /27 and `outer_build` /1 separately associate economic bonuses with resource /2. `event` /514 requires a province without a resource, not a realm without iron. Thus one may care about a second **location** even if it is not needed to avoid the same purchase twice.
3. **Reading:** The first active source has a documented avoided-cost benefit. A second may protect access after territorial loss, generate local revenue or matter in trade. None of those implies a second discount. No confirmed automatic sale price, per-copy multiplier, stock consumption rate or rule for giving up the last source was found. Substitution here means buying the missing material, not freely replacing iron with a different material.

**A linked decision:** `ritual` /10 in both costs 20 crystals and requires /4 mandrake, lasts ten turns and lists a ten-turn cooldown. `rituals` /10 describes increased gold **and** crystal receipts. N explicitly ties bought ritual materials to price growth. A poor crystal producer may thus struggle to finance its own remedy. This is a question of timing and access, not proof the ritual repays its cost.
