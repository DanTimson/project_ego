# 01 · Local source index

[Comparison](02-source-comparison.md) · [Development](03-province-exploration-and-development.md) · [Economy](04-province-economy-and-population.md) · [Interactions](05-mechanic-relationships.md) · [Questions](06-owner-questions.md) · [Evidence gaps](unresolved-evidence.md)

## Citation key and access

* **G** = Genesis definitions (59 files), also the corresponding private archive (all 59 byte-for-byte matches). **N** = New Horizons definitions (63 files, distribution 26.0620.f01). A bare VAR stem takes `.var`; `/n` means the literal numbered record, not a row offset. Both means evidence in each, not a claim about their engines.
* G pages = Genesis encyclopedia (1.05.1 v001); N pages = NH encyclopedia (26.0620.f01, internal label caveat in 02). Page stems resolve **inside the appropriate ZIP** to `eadoropedia/<stem>.html`. `M#…` = `eadoropedia/mechanics.html` named anchor. Search entry numbers or Russian names within a member. No external site required.
* VAR: loose CRLF text; Windows-1251 reads Russian, with ASCII-only `stat, stat_progress, terr_layer, mercenary, heroPrice` in each. Often `Quantity`, slash IDs (including /0 placeholders), named fields, semicolon-terminated text, lists, and repeated weighted branches. Not uniform: `province_level` starts directly at /0; `stat` has named blocks with Lvl rows. Respect nested fields and repeated IDs inside lists; a number is not necessarily a percentage.
* HTML: G declares UTF-8 for `home, mechanics, vars` and Windows-1251 for the other 177. N declares Windows-1251 for 191; `menu` is a fragment readable as Windows-1251. Do not apply a single archive-wide UTF-8 conversion.

## Complete VAR stem directory by search purpose

| Start here | Stems (both unless marked) | Encyclopedia route |
|---|---|---|
| Land, development, production | province_type, province_level, province_name, race, terrain, resource, outer_build, inner_build, build_group, castle | province_types, races, terrains, resources, outer_buildings, inner_buildings; M for thresholds |
| Local opportunities and threats | site, encounter, guard, guard_type, defender, event, dialog, question, quest, attitude | sites, encounters, guards, guard_types, defenders, events, quests. Follow links rather than assuming matching singular names |
| Strategic context and narrative | difficulty, CampDiff, players, shard, shard_bonus, camp_event, campaign_dialog, ruler_nick, ruler_title | M difficulty; vars for campaign detail |
| Map and placement | mapobject, landmark, terr_layer, group_coord, bf_object | vars; N M map objects |
| Hero, forces, progression | hero_class, heroPrice, hero_advice, skill, unit, unit_class, unit_type, unit_upg, mercenary, ability_num, effects, medal, stat, stat_progress; N only hero_bonus, unit_subtype | heroes, units and variants, upgrades, abilities, medals; N mercenaries |
| Equipment and magic | item, item_set, item_slot, item_type, prefix, Suffix, spell, ritual | items and variants, item_sets, spells, rituals |
| Names, presentation and miscellaneous | names, phrases, credits; N only names_woman, yuplay | vars; phrases for player-facing conditions |

## Documentation routes

The page families above refer to the private guides. Root entries link
related effects; `tables/` offers comparisons. Rendered `vars/<stem>.var.html`
pages are documentation, not proof of installed files. See 02 before relying
on them. Archive inventories remain private.

## Fast paths into R1

1. Start with `province_types` → `races`, `terrains`; compare `province_level` with M#2 (G) or M#provinces (N), then M#p1 and M#p2 in each. For progress per action add N M#exploration. See 03.
2. For yield and spending follow `resources` → consumer (e.g. `inner_buildings`) and M#13/#14 (G) or M#resource_prices/#corruption (N); cross-check `difficulty`. See 04.
3. For conditional change start with a province's Events list → `event` → `dialog` and linked outcomes; check `sites`, `rituals`, `outer_buildings`, `heroes` and `guards` before generalizing. See 05. N M#outer_buildings, #inner_buildings, #sites add context.
