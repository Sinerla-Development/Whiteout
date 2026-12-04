# Changelog

## v0.3.0 (2026-12-04)

### Live support on Windows (experimental)

Whiteout can now talk to the running game, not only the save file. A small bridge (`winhttp.dll` in the game folder) loads into The Long Dark and talks to Whiteout over a local pipe on your computer. It never goes online and stays out of every other program.

- **Live panel.** The Live chip in the top bar opens your health, calories, thirst, fatigue, cold, position, weather, temperature, wind and wind chill, updated twice a second. Thirst, fatigue and cold read like the game's own bars
- **The map follows you.** Your live position shows on the map, and Follow player switches region as soon as you change it in the game. Indoors the marker stays on your last outdoor spot
- **Save from outside the game.** Save game now, a save shortcut (Ctrl+Alt+S by default) and Ctrl+S in the game. Whiteout only says Game saved once the save file has actually changed
- **Add item.** Puts items straight into your backpack with the count and condition you choose
- **Automatic install.** Whiteout finds the game through Steam, asks once and installs the bridge for you. With automatic install on, it puts a missing bridge back and updates an old one, always while the game is closed. It never touches a `winhttp.dll` that belongs to another mod
- **Settings, Live.** Install, Remove, choosing the game folder, the save shortcut, Ctrl+S in the game, and letting the game answer while it is in the background

The bridge comes inside the Windows installer, so there is nothing to download separately.

> Live support is experimental. Back up your saves before you try it. If anything feels off, press Remove in Settings, Live, or delete `winhttp.dll` from the game folder, and the game is exactly as before.

### Also

- The README has a new Live support section and the Whiteout wordmark

## v0.3.0 (2026-12-04)

### Live support on Windows (experimental)

Whiteout can now talk to the running game, not only the save file. A small bridge (`winhttp.dll` in the game folder) loads into The Long Dark and talks to Whiteout over a local pipe on your computer. It never goes online and stays out of every other program.

- **Live panel.** The Live chip in the top bar opens your health, calories, thirst, fatigue, cold, position, weather, temperature, wind and wind chill, updated twice a second. Thirst, fatigue and cold read like the game's own bars
- **The map follows you.** Your live position shows on the map, and Follow player switches region as soon as you change it in the game. Indoors the marker stays on your last outdoor spot
- **Save from outside the game.** Save game now, a save shortcut (Ctrl+Alt+S by default) and Ctrl+S in the game. Whiteout only says Game saved once the save file has actually changed
- **Add item.** Puts items straight into your backpack with the count and condition you choose
- **Automatic install.** Whiteout finds the game through Steam, asks once and installs the bridge for you. With automatic install on, it puts a missing bridge back and updates an old one, always while the game is closed. It never touches a `winhttp.dll` that belongs to another mod
- **Settings, Live.** Install, Remove, choosing the game folder, the save shortcut, Ctrl+S in the game, and letting the game answer while it is in the background

The bridge comes inside the Windows installer, so there is nothing to download separately.

> Live support is experimental. Back up your saves before you try it. If anything feels off, press Remove in Settings, Live, or delete `winhttp.dll` from the game folder, and the game is exactly as before.

### Also

- The README has a new Live support section and the Whiteout wordmark

## Unreleased

### Added

- Live support on Windows, experimental. An optional bridge (`winhttp.dll` in the game folder) lets Whiteout talk to the running game. See [bridge/README.md](bridge/README.md)
- A Live chip in the top bar and a panel with health, calories, thirst, fatigue, cold, position, weather, temperature, wind and wind chill, updated twice a second. Thirst, fatigue and cold read like the game's own bars
- The map follows your live position and Follow player switches region as soon as you change it in the game. Indoors the marker stays on your last outdoor spot
- Save game now, a save shortcut (Ctrl+Alt+S by default) and Ctrl+S in the game. The game saves itself, and Whiteout only says Game saved once the save file has changed
- Add item puts items straight into your backpack with the count and condition you choose
- Settings, Live: the save shortcut, Ctrl+S in the game, and letting the game answer while it is in the background
- Whiteout installs the bridge by itself. It finds the game through Steam, asks once, and with automatic install on puts a missing bridge back and updates an old one while the game is closed. Settings, Live has Install, Remove and Choose game folder, and Whiteout never touches another mod's `winhttp.dll`
- The Windows installer carries the bridge, so there is nothing to download separately

## 0.2.2

### Added

- Inventory sorts by condition and weight both ways, from the Sort menu or by clicking the Item, Condition and Weight column headers

### Fixed

- The inventory list scrolls again
- The tour names all seven sections

## 0.2.1

### Changed

- A new start screen with cards for the latest save, the other slots and opening a file from elsewhere
- A calmer look across the app in the style of shadcn/ui: bordered cards, smaller and steadier text, new buttons, inputs, switches, sliders, badges, tabs and dialogs. The styles live in ui/theme.css
- Map remote: arrow keys move the map and Page Up, Page Down and Home zoom while the remote is on. Pressing the shortcut again stops the remote and leaves the map where it is

### Fixed

- Links in the app open in the browser again
- Map remote: opening it again keeps the map you left it on while you are still in the same region
- Map remote: all the numbered exits show, wrapping to a second row when needed, and the help line no longer covers the map
- The map fits between the toolbar and the bottom bar, so nothing covers it when it opens

## 0.2.0

### Added

- When the slot disappears while the game runs, Whiteout offers to restore the copy it kept: the slot opens with full health and needs and every affliction cured, and Save to game puts it back. The command palette has the same action for later
- A Journal tab that shows the slot's journal as charts: condition, world explored, calories burned, hours rested, afflictions by day, days per region, most visited places and the slot totals, each with hover details and a table view. A Wildlife section estimates attacks from wounds and shows the cougar threat per region. In the desktop app the Journal also shows a gallery of the slot's camera photos
- Tales on the More tab: Signal Void, Buried Echoes and Last Horizon with their objectives in game order, a progress bar and the item counters the game keeps
- A Feats card with all 13 feats, using the ids the game itself uses, and the difficulty's feat limit
- Prepper caches on the More tab: which caches are stocked or abandoned, which region they are in and whether you have been inside. Force reveal marks the known hatches as visited and opens every region on the map (not tried in the game yet)
- Sticks and stones on the More tab: how many spawners wait to respawn in each region and when, with a Respawn now button (not tried in the game yet)
- Inventory weights for every item, read from the game files. Water and powders are weighed by their amount
- Undo and redo buttons in the header
- Units after the game stats
- The Trader card shows when a trade has been completed in the slot

### Changed

- The More tab is split into Body, Tales, World, Feats, Trader and Stats
- Afflictions shows injuries and illnesses side by side, the raw illness values are behind Raw values
- The Trader is marked Beta and shows an Experimental notice when you open it
- The Player tab is laid out evenly and Calories has a slider like the other needs
- Well fed no longer has an editable hours field, the switch sets the value the game accepts
- Shorter texts across the app and wider, heavier headings

### Fixed

- The Journal left out days in Mountain Town, Sundered Pass, Forsaken Airfield, Transfer Pass, Zone of Contamination and Far Range Branch Line
- Two feat ids were wrong, so Straight to the Heart and Night Walker could not be turned on
- The Teleport tab could show "null" and say a region has no map after the game saved
- The Map button no longer moves left when Follow player appears

## 0.1.0

The first release. Edit your Long Dark saves on Windows, macOS and Linux with a backup before every save, a list of changes before writing, a map with your position and pins, loadouts, and a data folder that can sync through the cloud. Map images load from Steam and the update check asks before it ever runs.

### Included

- A More tab: Well fed, nutrition, illnesses, missions, transmitters and game stats
- A Trader card on the More tab: trust, the agreed trade and this aurora's offers with their prices
- Map remote: a global hotkey (default Ctrl+Alt+W, changeable in Settings) with number keys for teleport picks
- A search box shared by every tab, press / to focus it
- Maps and positions for Zone of Contamination, Forsaken Airfield, Transfer Pass, Far Range Branch Line, Blackrock and Winding River
- The map shows how long ago you were at your last saved position, since the game only updates the save when it saves
- docs/MORE-FEATURES.md lists what every More tab feature writes to the save
