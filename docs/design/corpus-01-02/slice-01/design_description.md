# Owner walkthrough · Slice 01

Game loads. We are at the main menu

*Private reference S1-view01.*

Новый игрок menu -- likely a legacy account system for our purposes -- generally useful, but the original game's limitation of "1 player, 1 single shard scenario save, 1 campaign save" is obviously not something we carry over.

*Private reference S1-view02.*

Кампания menu -- like with most other menus, we probably want to improve it substantially, having a regular system of saves and settings rather than just the barebones selection the original has.

*Private reference S1-view03.*

Один игрок -- likewise.

*Private reference S1-view04.*

Multiplayer -- one of the most substantial and "killer" features of our work, albeit for a much later stage -- neither Genesis nor NH never had online multiplayer.

*Private reference S1-view05.*

Settings -- a lot of these are likely to have to be converted to sliders.

*Private reference S1-view06.*

Credits -- complicated and late-stage section, a placeholder is good for now. Likely to be asset-driven by user provided Eador source.

*Private reference S1-view07.*

Single player > New -- pre-flight Single Player screen, good place to do better with design rather than be limited by what Genesis gives us, closer to something HoMM-like/modern strategy pre-flight configs.

*Private reference S1-view08.*

Single player > New > Настройки карты -- already has sliders, but people who actually play these games love their numbers -- we can make our sliders a lot better, closer to what Factorio gives, with exact numbers and expansive descriptions.

*Private reference S1-view09.*

Single player > New > Исследование/Дипломатия -- exposes both of these as modules that can be disables, making all provinces fully explored instantly if disabled and having no option of interacting with other rulers. Low priority mechanic as nobody ever plays without those, but seems cheap to do. Not menus of their own, just switches.

Game start, we only have the capital province and see provinces 1 strategy map tile away. That number is modifiable in multi-shard campaign as it offers having pre-built castle buildings, some of which can provide vision over more distance.

*Private reference S1-view10.*

Castle Screen -- Building selection. all *Construction images show Genesis relevant reference schemas -- these are naturally encoded in var files as well, and we don't need to hard implement any of this rather than content implement, but nice to have.

*Private reference S1-view11.*

Castle Screen -- Hero Recruitment. Can likely be extracted from here altogether and converted to a separate general "hero management" menu not connected to the Castle screen and having much more information and options on existing heroes.

*Private reference S1-view21.*

Castle Screen -- Garrison. Here we can see that we can make some menus be always present on the castle screen, but operating as minis until entered fully, only conveying what units are already present with miniatures and switching to a full recruitment menu on demand; that same mechanism can be used to have the currently not utilized "hover" operation give data on provinces; likely to be better tied to a section of a tile like its center (where the building icon is on our screenshots) so that hover doesn't become annoying by being everywhere on the map.

*Private reference S1-view22.*

Castle Screen -- Treasury and vendors. The game doesn't actually have vendor specific menus, everything is dumped on the right side seller menu; potentially we can do better and actually group items by vendors, and not have them all be grouped together, making the item order no longer reliant on castle build order, etc (as the vendor screen is populated from 0 to whatever last item with items added as they become available in the original game). For treasury, items can be placed in whatever slot, and a later building provides a second treasury screen toggled by a switch. We can likely arrive at a more elegant implementation rather than that grafted one.

*Private reference S1-view23.*

Hero action -- site/encounter selection. Currently decoupled from "view sites/encounters" menu that belongs to province view instead of hero view -- we should probably fix that, making it so the view is always accessible and just has an action option present/active if a hero is present.

*Private reference S1-view24.*

*Private reference S1-view25.*

*Private reference S1-view26.*

End turn, new turn, action resolution -- one of the biggest things I'd like to have two ways that aren't exactly a slider in any way -- I find the action resolutions belonging to turn start rather than turn end or instant resolution on action selected to be a technical limitation of the original game that can be preserved as a compatibility option to be selected, but is a poor MO for a game like this to have, becoming a particularly massive issue if proper multiplayer is to be a thing, as it makes simturns basically unviable.

*Private reference S1-view27.*

Combat start, settings modification, new view after settings changed

*Private reference S1-view28.*

*Private reference S1-view29.*

*Private reference S1-view30.*

Combat end, combat resolution -- done as sequential, low content  density screens -- can be collected in a complete combat resolution menu containing everything to review at leisure, locked into being sequential as needed for compatibility without getting rid of the complete menu implementation.

*Private reference S1-view31.*

*Private reference S1-view32.*

Building selection and new option taking its place -- can be enriched by making it possible to see previous buildings of that slot that are already constructed, on hover (as addition to current hover info as seen) or M2, for example

*Private reference S1-view33.*

*Private reference S1-view34.*

Mage guild/school contents

*Private reference S1-view35.*

Hero spell, unit and item selection -- should probably be a part of previously discussed major hero management menu rather than its own menu that needs exiting to interact with each other and other hero-relevant menus.

*Private reference S1-view36.*

*Private reference S1-view37.*

*Private reference S1-view38.*
