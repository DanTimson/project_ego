# CX-036 combat decisions (authored subset)

Source/gap | Default and reason | Alternative seam / follow-up | test_documented_encounter
---|---|---|---
DELIB-0007 §7; Genesis unit.var Abilityes | Exact passive-free units only; diagnostic composition to avoid requiring unreachable replacements. No statuses, spell actions or secondary effects, so healing and casting genuinely zero. | `_compose`: expand only with validated dependencies and damage attribution; strict remains default elsewhere. | `_boundaries`, `_ranged`
DELIB-0003; no NH tactical claim | Genesis tactics for Genesis; native for identified NH, no Genesis payout. Caller resolves sources; `projection` is encounter-local, not a source ID. Hero classes use unit numbers offset by 10000; NH pack punctuation normalized to underscores for tactical grammar. | `_projection`: replace when hero definitions supported directly; NH rules still open. | Genesis `_ranged`; pairing needs integration coverage
Genesis mechanics.html §8 (STATED, adjacent version); attribution OPEN | Inclusive started rounds even on death; count actual losses, combine counters with melee for activity only to credit participation. | `collect`: compare completed turns or no retaliation credit after CX036-XP. | `_counter` (synthetic stat overrides on real definitions)
