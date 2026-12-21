# Documentation working rules

This file applies to `docs/` and its subdirectories.

## Navigation and authority

After the frozen contract and governance, use `README.md` to locate the relevant
subsystem and decisions. Consult only the authorized evidence needed for a
specific question. Apply `WORK_ALLOCATION.md` §5 to blockers; do not resolve
protected choices by editing a specification. When a contract grants §3a bounded
design authority, record the implementation choices and compatibility gaps
separately from source findings; do not make a new provisional choice into an
original-game claim. Owner amendments, not executor edits, expand authority.

Current coverage and task states belong
in `STATUS.md` and `CODEX_WORK_QUEUE.md`; use the relevant subsystem specification
and binding decision rather than copying current-state text into historical
reports. Historical reports and accepted frozen records are not operational
instructions. Preserve their original scope, review facts and evidence locators.
For historical paths relocated during documentation consolidation, and for
completed task contracts collapsed from the working tree, see
`history/README.md`. A locator or retrieval change does not amend a frozen
specification.

## Evidence documents

Evidence documents record what a source supports, with confidence,
observation status, binding scope and engine obligation kept separate.

- Preserve addresses, source locators, rejected alternatives and uncertainty.
- Do not turn a recovered implementation detail into a universal engine
  requirement without stating its binding scope.
- `PROVEN` does not imply `VERIFIED`.
- Engine implementation status is maintained separately from binary confidence.

## Deliberations

`docs/deliberations/` is for architectural or workflow questions that benefit
from independent positions.

- `brief.md` is human-owned.
- `position_binary.md` and `position_engine.md` are independent analyses.
- Do not edit the other side's position during independent review.
- `cross_review.md` isolates agreements and genuine disputes.
- `decision.md` is the only binding artifact in a deliberation package.
- Accepted decisions are not rewritten to erase history. Supersede them with a
  new deliberation when the decision materially changes.
- Keep implementation progress in `status.yaml`; do not turn position essays
  into status logs.

Validate deliberation packages with:

```bash
python3 tools/check_deliberations.py
```
