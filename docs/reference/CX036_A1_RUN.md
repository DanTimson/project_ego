# Expedition policies — amendment 1

All interpretations below are provisional, not new recovered behavior. See
CX036_SOURCES.json for exact identities. Integration checks: test_progression_run.gd
unless noted. Companion matrices cover combat, selection, classes, medals and UI.

| Source / gap | Selected default and reason | Alternative seam / follow-up |
|---|---|---|
| Genesis 1.05.1 mechanics #8, unknown partial credit | Actual losses, counter as melee, started rounds, floor combined award. Keeps ordinary casualties payable without rounding components. | `collect` and `battle_experience`; compare CX036-XP, test_documented_encounter and test_battle_experience. |
| NH 26.0620.f01 mechanics #xp and #unit_xp | Ordinary sub-cap, no hero/summons: common 40/60, same activity terms. Floor cumulative unit threshold at end, stop at 20 available rows. | `nh_ordinary`, `_threshold`; check fractional thresholds and hero/summon differences before broadening. NH test uses /1. |
| No original scenario claimed | Two tactical fights on a small field, default seed 11 chosen to demonstrate a real /12 draw, guard at 10 HP in Genesis opening, opponent at 6 HP. Near-threshold Genesis starts, no fabricated XP outcome. Persist wounds and effects without free rest. | `start`, `fight`; change composition only within supported definitions. Verify balance separately. |
| NH-001 owner report: separate confirmations, category order OPEN | Order by deployed roster; per survivor apply medal before level, notify, generate next offer only after prior choice. Strict follows submission order. Enhanced independent picks; manual hero, optional unit auto. | `advancement_queue` and registry; compare controlled category order. Exhaustion defers with XP by default, configurable no-upgrade only for true exhaustion. |
| Save identity and replay are authored | `expedition/1` records accepted commands, mechanical settings, source roster digest and expected result digest. Replay into a new instance between encounters including pending decisions. Presentation excluded; one local slot. | Bump schema for incompatible semantics; no migration of old saves. Recheck replay cost before longer campaigns. |

See CX036_A1_UNITLEVEL, CX036_A1_HEROLEVEL, CX036_A1_MEDALPLAY,
CX036_A1_INTERFACE and CX036_A1_COMBATPLAY in this directory. The
CX036-UNIT-01, CX036-HERO, CX036-XP and CX036-MEDAL-01 requests remain
refinement questions, not evidence. R15: compare option counts when underfull.
