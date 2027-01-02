# Session entry and game setup

[Back to slice index](README.md) · [Discussion questions](05-design-questions.md)

## Main menu and profiles

**Reference observation.** The walkthrough begins at the main menu. The reference
game has a player-selection/creation screen ("Новый игрок"); the owner describes
it as allowing one player profile with one single-shard scenario save and one
campaign save.

*Private reference S1-view01: Reference main menu.*

*Private reference S1-view02: Reference new-player menu.*

**Owner direction.** A player/profile system is potentially useful, but the
one-save-per-mode limitation should not carry over. Profiles, saves and settings
should be handled as distinct concerns rather than tightly coupled to one game slot.

## Campaign and single player

**Reference observation.** The campaign and individual-game entry screens offer
relatively sparse selection interfaces.

*Private reference S1-view03: Reference campaign menu.*

*Private reference S1-view04: Reference single-player menu.*

**Owner direction.** Develop substantially richer save and settings management
rather than adopting the original menu limitations. Exact navigation, save lifecycle
and presentation remain open.

## Multiplayer

*Private reference S1-view05: Reference multiplayer menu.*

**Owner direction.** Online multiplayer is considered a major differentiating
feature of EGO, at a much later implementation stage. The owner's understanding is
that the reference versions discussed did not offer online multiplayer. This is a
reference claim, not an independently verified compatibility statement.

The immediate design implication is to avoid treating a single-player-only
scheduling limitation as a universal mechanic. See [turn timing](03-encounters-and-resolution.md#strategic-turn-timing-and-resolution).

## Settings and credits

*Private reference S1-view06: Reference settings.*

**Owner direction.** Many settings could benefit from range-based or numerical
controls, where the underlying quantity actually supports them. Discrete policies
need not be represented as sliders.

*Private reference S1-view07: Reference credits.*

**Owner direction.** Credits are a late-stage concern; a placeholder is adequate
now. The eventual presentation may draw on user-supplied reference material,
subject to separate asset provenance and permission decisions.

## Single-player pre-flight configuration

*Private reference S1-view08: Reference new-game setup.*

**Owner direction.** The new-game screen is an opportunity for a richer and
clearer strategy-game setup flow. Avoid the limitations of the reference game;
the desired direction is comparable in usability to modern strategy setup screens.

### Map settings

*Private reference S1-view09: Reference map settings.*

**Owner direction.** Where numerical parameters exist, expose readable exact
values and informative explanations, instead of relying exclusively on an unlabeled
or low-information slider. Factorio is mentioned as a usability reference, not a
request to reproduce its interface.

### Exploration and diplomacy modules

**Reference observation.** The owner describes switches that disable exploration
(all provinces fully explored immediately) or diplomacy (no interaction options
with other rulers). These are switches, not separate menus.

**Owner direction.** Retain these as low-priority possibilities if inexpensive.
They are not central to the intended ordinary play experience. Their precise
meaning and interaction with other systems remain open.
