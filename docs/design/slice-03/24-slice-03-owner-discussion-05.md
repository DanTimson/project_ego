# Slice 03 · Owner discussion 05 — trade, diplomacy and turn sequencing

Owner answers 87–92, following R5. Read with R5's research and
unresolved evidence, discussions 20–23 and earlier slices. This
records original EGO gameplay direction, not implementation or a
verified runtime specification. New specific answers refine earlier
general directions.

## 87. Exclusive allocation of tradeable material access

A ruler's independently controlled, available deposits of a material
can be allocated to domestic access and separate foreign recipients.
One domestic deposit satisfies ordinary domestic access regardless of
the nominal number of units required (Q35). Additional deposits
provide redundancy or export opportunities. Each recipient allocation
requires a supporting independently controlled source.

The last deposit can be exported deliberately. The exporter then
lacks domestic access unless it has an independent unallocated source
or obtains access separately. The ruler can cancel the trade to regain
use, subject to whatever cancellation restrictions apply. This answer
does not settle minimum contract lengths or bypass such restrictions.

Illustrative: three iron deposits can support domestic access and
two recipients. Loss of one makes that total allocation unsustainable.
No stock of consumable iron is introduced; access is binary for each
recipient's use. Allocation is not literal depletion.

Imported access cannot be re-exported. Do not construct resale chains,
multi-party clearing or a complex alliance-based sharing model.
The priority among multiple commitments when a supporting source is
lost is not selected (e.g. whether a particular source is bound to
a particular agreement or which allocation fails first).

## 88. Actual supply failure and recurring currency payments

If promised resource access actually becomes unavailable, terminate
the agreement automatically. No default suspension, grace period or
automatic revival on recovery. A newly acquired source can support
a new agreement.

A recurring currency payment behaves differently: inability to
cover the payment from current funds may send the ruler's treasury
negative. The ruler must resolve that deficit; the trade continues
unless explicitly cancelled. Do not treat insufficient cash as
automatic trade termination. This selects overdraft-like behavior
for recurring trade payments, not a universal permission to make
arbitrary new purchases into debt or a general debt/interest system.

Q74 compatibility siege alone does not remove resource access.
Where broader configurable mechanics do remove it, actual loss of
the supporting access triggers the termination rule.

## 89. Sequential settlement, including simultaneous turns

Trade acceptance occurs on the receiving ruler's individual turn.
The accepting ruler gains the agreed benefit upon acceptance on
that turn; the proposing ruler gains its corresponding benefit
on its next strategic turn following acceptance. The initial
offer alone does not grant either party its benefit.

This is ruler-specific turn-relative sequencing, not a globally
simultaneous exchange at a round boundary. Even simultaneous
turn presentation retains an underlying sequence of ruler turns
and a global turn number. Do not infer unordered settlement,
alternate independent clocks or a new networking protocol.

Actual loss of access takes effect immediately in that sequence.
Example: ruler A supplies ruler B with iron. On strategic round
10, A loses its supporting source.
- If A precedes B in order, B cannot use that access during
  B's turn 10.
- If B precedes A, B had its access during the already elapsed
  portion of turn 10; the later loss does not retroactively
  invalidate completed actions. It no longer provides future access.

Thus payment is not a guarantee of access until the next round
if the source actually disappears. Q88 terminates the agreement
on actual failure. No retroactive rollback of purchases is selected.
Restitution of a paid installment, exact debit/credit timing within
individual turns and interaction with overlapping recurring
obligations remain open; do not infer a refund or penalty.

## 90. Province sales deferred

Do not implement ordinary diplomatic sale/exchange of provinces
at present. The owner recalls that this is not available in
Genesis/NH, and sees little practical value in developing it for EGO.
R5's province-selection labels are not a verified sale procedure;
preserve this evidence/recollection distinction.

This removes the immediate problem of disposing of a supporting
deposit through an ordinary province-sale transaction. It does not
remove existing conquest, peaceful accession, revolt, authored
neutralization or other selected ownership changes. Revisit
province sales only if the game actually needs the functionality.

No general policy on fault, penalties for deliberate breach,
mutual release or diplomatic reputation was selected in this answer.
Do not invent one merely to cover a deferred mechanic.

## 91. No formal ruler military alliances for now

Do not invest in formal ruler-to-ruler military alliance mechanics.
Players may coordinate independently through metacommunication,
and AI rulers may make their normal strategic decisions about
attacking a third party. The owner expects the map's
tile arrangement to make three-way border interactions infrequent;
this is a design rationale, not a verified universal map property.

Do not build mandatory war participation, shared peace/veto,
multi-party resource networks or an alliance treaty architecture.
The reference corpus contains dialogue evidence of ruler alliances
and linked war/peace obligations; retain that as historical reference,
not an EGO implementation requirement. If exact compatibility
treatment matters later, identify it explicitly rather than
assuming the omitted system exists.

This does not remove Q76's distinct race-wide population alliances
or ordinary bilateral diplomacy, peace, war and trade. No new
rules for those are implied by omitting formal military alliances.

## 92. Resource visibility in trade

Default trade information includes the other ruler's access to
map-bound binary materials, in line with the owner's recollection
of Genesis. Gold and crystal treasury balances are not disclosed
by that policy. Distinguish access from the quantity/location of
deposits, and from unallocated export capacity and actual existing
obligations; no universal disclosure of those details is selected.

General EGO may allow the information to be obscured and revealed
through divination. Do not infer mandatory hidden supply, broad
ruler surveillance, or access to other unrelated private records.
Exact assurance/reservation of proposed terms, and the precise
notification of causes of failure, payments and refunds, were
not decided. Keep Q32's ordinary history/pinning direction.

## Continuity

- Q35/59's nonconsumptive materials and global market prices remain.
  Export allocation is a right of access, not an ordinary sale
  consuming a resource unit.
- Q74's configurable access under siege and Q88's termination rule
  are complementary; siege only breaks trade if it actually denies
  supporting access.
- Q89 clarifies underlying ordered ruler turns in partial
  simultaneous play. Do not use global-round-only settlement
  if that allows access to survive until the wrong individual turn.
- Province sale and formal sovereign military alliance are not
  selected gameplay systems despite some reference terminology.
- Q76's racial alliances, Q82's peaceful accession without a new
  racial alliance, and independent local political relationships
  remain unchanged.
- Exact reference rules remain unresolved as documented by R5.
  No controlled runtime tests are authorized by this discussion.
- After R6, take stock of the corpus and remaining design/research
  gaps before authorizing a broader comparative UI/gameplay study.
