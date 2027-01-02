# Encounters, turns and combat resolution

[Back to slice index](README.md) · [Discussion questions](05-design-questions.md)

## Site discovery and encounter selection

*Private reference S1-view24: Reference hero site/encounter selection, first capture.*

*Private reference S1-view25: Reference hero site/encounter selection, second capture.*

*Private reference S1-view26: Reference hero site/encounter selection, third capture.*

**Reference observation.** Site/encounter selection from the hero view is separated
from the province's site/encounter browsing interface.

**Owner direction.** Unify the informational view and the action affordance.
The site view should remain accessible for browsing, with the action present or
active when an eligible hero is present. Eligibility, visibility, selection
among several heroes and the exact behavior of an unavailable action are open.

## Strategic turn timing and resolution

**Reference observation.** The owner describes strategic actions as resolving
at the start of the next turn.

*Private reference S1-view27: Reference turn/action resolution.*

**Owner direction.** Explore alternative timing policies: resolution when an action
is selected, or at turn end, instead of preserving turn-start resolution as
the only option. The reference turn-start behavior may remain a compatibility
policy. The owner considers it a poor default and a significant obstacle to the
intended simultaneous-turn multiplayer feature.

**Important distinction.** This is a policy choice, not a continuous slider.
The notes do not establish which individual actions resolve immediately, which
are queued, or how simultaneous conflicts, hidden information, resource reservations
and tactical encounters would be handled. Those decisions need discussion before
an architecture is proposed.

## Combat presentation and settings

*Private reference S1-view28: Reference combat starting view.*

*Private reference S1-view29: Reference combat settings modification.*

*Private reference S1-view30: Reference combat view after settings change.*

**Reference observation.** The owner records combat start, a settings change and
the resulting view.

No specific new combat settings, layout or control semantics were prescribed here.
This sequence invites a later discussion of presentation, clarity and information
density without reproducing the reference UI.

## Combat results

*Private reference S1-view31: Reference combat-end screen.*

*Private reference S1-view32: Reference subsequent combat resolution screen.*

**Reference observation.** The reference resolves the end of combat through a
series of relatively low-information-density screens.

**Owner direction.** Collect the relevant information into a comprehensive
combat-results interface, which the player can review at leisure. Where a
compatibility or sequential-decision mode is needed, preserve ordering within
that richer common implementation rather than building two unrelated result
interfaces.

The underlying question is whether each stage is purely informational or requires
a decision before the next stage can resolve. A single presentation does not imply
that every choice can legally occur in arbitrary order.
