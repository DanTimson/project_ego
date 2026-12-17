# Controlled observations

This directory contains preregistered black-box protocols and result sheets.

An observation is evidence only when the build, initial state, command sequence
and observed values are recorded. A remembered outcome or an unrecorded
playthrough remains a hypothesis.

## Rules

1. Record Genesis and New Horizons separately.
2. Restore an identical save or scenario before each case.
3. Use public unit/ability identities, not binary addresses.
4. Record the command sequence before running it.
5. Capture screenshots or video when practical.
6. Do not fill an ambiguous field with an inferred value.
7. Submit completed sheets before changing expected engine behaviour.
8. A result may close a binary request only when the competing interpretations
   produce distinct recorded outcomes.

Current packets:

- `OBS-R12-R13-PREFLIGHT.md`
- `OBS-R12-HIT-RETURN.csv`
- `OBS-R13-START-EFFECT.csv`
- `OBS-R14-LARGE-UNIT-PREFLIGHT.md`
- `OBS-R14-LARGE-UNIT.csv`
- `OBS-R17-MELEE-SECONDARY-PREFLIGHT.md`
- `OBS-R17-MELEE-SECONDARY.csv`

## Standing requests

Prefer observation over binary investigation when it can distinguish outcomes.
Keep specifications only in `requests/<ID>.md`: ID, question, target version,
evidence checked (cite capture IDs individually), initial state, steps, desired
captures, competing outcomes, blocking scope and status. State whether this
is a controlled experiment (all rules above apply) or ordinary reference
(version attribution, screen/context and capture suffice; mark irrelevant
fields N/A). Keep results private under `.local/`, linked by request and
session ID. Separate visual readings from owner reports. Neither references
nor requests establish mechanics. See [index usage](../reference/CX036_OBSERVATIONS.md).
