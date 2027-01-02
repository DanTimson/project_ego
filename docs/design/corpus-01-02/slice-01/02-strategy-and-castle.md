# Opening strategic play and castle management

[Back to slice index](README.md) · [Discussion questions](05-design-questions.md)

## Opening map state and visibility

**Reference observation.** At game start, the player owns only the capital and sees
provinces one strategic-map tile away. The owner notes that in multi-shard campaign
play pre-built castle buildings can increase that distance.

*Private reference S1-view10: Reference opening strategic map.*

**Design opportunity.** This suggests a distinction between ownership, visibility
and exploration, and a potentially configurable sight radius rather than a fixed
one-tile rule. That distinction is an editorial inference to discuss, not an
accepted EGO mechanic.

## Castle construction

**Reference observation.** Building selection is organized into several construction
categories. The supplied category diagrams are reference schemas. The owner notes
that these building relationships are also encoded in VAR content.

**Owner direction.** Construction relationships should be content-driven rather
than hard-coded from this walkthrough or its diagrams. The diagrams are useful
for understanding the material, not for recreating the reference interface or
its asset arrangement.

*Private reference S1-view11: Reference castle building selection.*

### Supplied construction reference diagrams

*Private reference S1-diagram12: Central construction reference.*

*Private reference S1-diagram13: War construction reference.*

*Private reference S1-diagram14: Magic construction reference.*

*Private reference S1-diagram15: Cathedral construction reference.*

*Private reference S1-diagram16: Craft construction reference.*

*Private reference S1-diagram17: Trade construction reference.*

*Private reference S1-diagram18: Entertainment construction reference.*

*Private reference S1-diagram19: Allied construction reference.*

*Private reference S1-diagram20: Forest construction reference.*

See [construction progression](04-construction-and-heroes.md#construction-progression-and-building-history)
for a related usability idea.

## Hero recruitment

*Private reference S1-view21: Reference castle hero recruitment.*

**Owner direction.** Consider extracting hero recruitment from the castle screen
into a broader hero-management interface. This would offer more information and
options for existing heroes as well as recruitment. This is a candidate information
architecture, not yet a decision that recruitment can occur anywhere in the world.

## Garrison and compact views

*Private reference S1-view22: Reference castle garrison.*

**Owner direction.**

- Some information can remain visible within the castle as compact summaries,
  such as miniatures showing the units currently present.
- Expanding a compact view can expose a full recruitment or management interface
  on demand.
- A related pattern could make province information available through hover.
  To avoid incessant tooltips, the trigger might be limited to a relevant region
  of the tile (for example a central building indicator), rather than covering
  the whole map.

The compact-view/expanded-view idea is reusable; its precise behavior and accessibility
are undetermined.

## Treasury and vendors

*Private reference S1-view23: Reference treasury and combined vendor list.*

**Reference observation.** The owner describes the seller interface as one combined
list, with items appended as new items become available. Observed ordering therefore
depends on the order in which the castle was built. Treasury items can be placed in
arbitrary slots; a later building adds another treasury screen via a switch.

**Owner direction.** Consider grouping items by vendor or source rather than
retaining build-order-dependent list ordering. The treasury could present expanded
storage more coherently than a grafted second screen. It is not yet established
whether a vendor is a distinct economic entity or only a presentation grouping,
or whether slot placement has gameplay significance.
