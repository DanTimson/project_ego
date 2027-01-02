# 02 · Comparing the evidence

[Directory and citation key](01-source-index.md) · [Unresolved evidence](unresolved-evidence.md)

## What the sources establish

**Definition** means the supplied loose VAR, not a reconstruction from a page. **Documentation** describes intended or reported behavior, including estimates. **Reading** below and in 03–05 means an inference about decisions, not observed play. Repeated pages are related views, not independent confirmations. No executable behavior was sampled.

G has 59 stems, all present in N; just `mapobject, terr_layer, group_coord, landmark` match bytewise. Byte changes need not imply rule changes. Compare `province_level` /7: different settlement names, same population ceiling, Income and Explored. Conversely `province_type` /1 retains its name, 8 sites and population fields but Gold changes from 0 to 2. Compare by function, record and linked effects together.

| VAR header Quantity | G → N | What needs following |
|---|---|---|
| province_type; race | 24 → 28; 8 → 12 | type mix vs inhabitants, terrain weights and conquest terms |
| terrain; resource | 6 → 6; 9 → 9 | same size does not settle yield or market rules |
| site; outer_build | 65 → 143; 40 → 58 | hidden opportunities and local modifiers |
| inner_build; ritual | 211 → 290; 24 → 44 | enabling and remote effects |
| event | 1,263 → 2,187 | includes continuations, not that many independent incidents |

## Version checks

* G `home` says unmodified 1.05.1. But its `vars/` includes pages for the four N-only stems and test. Comparing each installed file to the corresponding rendered preformatted text (decoded and whitespace collapsed), **34/59** agree. Differences range from wording (`province_type` /19) to cost: G `inner_build.var` /10 has two requirements for resource 2, G `vars/inner_build.var.html` /10 shows three. Use the former for this corpus's defined demand; keep the other as conflicting evidence. Neither proves which cost was charged in a particular release.
* N archive and supplied distribution identify 26.0620.f01; `home` advertises **26.0101** and even names an earlier download. Yet **63/63** installed files match their N rendered VAR text under the same comparison. This supports the definitions, not the date of the commentary. Whitespace normalization cannot establish exact source identity. No external version was substituted.

## Reading across the two guides

| Problem | G starting evidence | Additional N explanation; limits on transfer |
|---|---|---|
| Growth and mood | M#Level_p, #p1, #p2: population ceilings, gate, ritual link and direction of effects | M#Level_p, #p2, **#p3**: income column, land caveat, deeper mood than display, differing bonus treatment and decay. Same #p2 is not the same note. |
| Internal discoveries | province_types, sites, heroes and terrain fields | M#exploration, #sites: interruptions, placement and experience, including an explicitly conjectural speed relation. `tips` gives economic advice, not a rule table. |
| Provincial security | type event lists and guard/defender entries | M#provinces_ring, #provinces_raids, #provinces_robbery distinguish geography, rebellion, depopulation and recovery. M#outer_buildings restricts a defender bonus to the garrison. |
| Procurement | M#13 shared purchases; resources and cost entries | M#resource_prices separates currencies, identifies consumers and repair exception. Do not silently add those details to G. |
| Expansion costs | M#14 and difficulty | M#corruption has a similar calculation with different onset and more race terms. Recheck rather than merging. |

For formulas, distinguish numerical input from its use. For example, a named Gold field, a displayed income bonus and a realized balance change could all differ without contradiction. For a conditional branch, check both its incoming link and its outgoing consequence; presence alone says nothing about reachability, probability normalization or when it resolves. The remaining review is confined to provincial consequences.
