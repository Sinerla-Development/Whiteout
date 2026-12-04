<p align="center"><img src="assets/icon.png" width="96" alt="Whiteout"></p>

![whiteout text](images/whiteout-text.png)
---

<p align="center">An open source save editor for <b>The Long Dark</b>.<br>Windows, macOS and Linux. No account, no cloud.</p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-8E1B3A?style=for-the-badge" alt="Windows">
  <img src="https://img.shields.io/badge/macOS-C7294F?style=for-the-badge" alt="macOS">
  <img src="https://img.shields.io/badge/Linux-E6456C?style=for-the-badge" alt="Linux">
  <img src="https://img.shields.io/badge/License-MIT-2b2b2b?style=for-the-badge" alt="MIT license">
  <img src="https://img.shields.io/badge/Version-0.2.2-E6A23C?style=for-the-badge" alt="Version 0.2.2">
</p>

<p align="center"><a href="https://whiteout.sinerla.fi/">whiteout.sinerla.fi</a></p>

> [!IMPORTANT]
> Installers are on the [Releases](https://github.com/Sinerla-Development/Whiteout/releases) page. What changed in each version is in the [changelog](CHANGELOG.md), and there is more at [whiteout.sinerla.fi](https://whiteout.sinerla.fi/).

## What it does

You open a slot, change what you want and save. Whiteout backs up the old file first, every time, so you can always go back.

1. Health, needs, inventory, skills, afflictions, time, aurora and the cougar
2. A More tab for Well fed, nutrition, tales, transmitters, prepper caches, feats, the Trader and game stats
   A Journal tab that shows your days as charts (read only)
3. A Trader card where you can change your trust and see the trade you agreed and what is on offer this aurora, with prices in plain names
4. Teleport by coordinates, a bookmark or a click on the map
5. A list of your changes before anything is written, and it won't let you save values that would break the slot
6. The open slot updates by itself when the game saves
7. If your slot disappears while the game runs, like when you die, Whiteout keeps a copy
8. A map with your position, the path you walked and your own pins, plus an overview of the whole island
9. A map remote, a global hotkey (Ctrl+Alt+W by default) that lets you pick teleports with number keys while the game is in front, so you can keep the map on a second screen
10. One search box for every tab, press / to jump to it
11. Loadouts you build yourself, and you can copy items from another slot
12. Your pins and loadouts can live in iCloud, Google Drive, OneDrive or Dropbox, so they follow you to other computers
13. Live support on Windows, experimental: while you play, see your health, needs, weather and position, let the map follow you, save the game with a shortcut and add items straight into your backpack

Everything on the More tab has been tried in the game. [docs/MORE-FEATURES.md](docs/MORE-FEATURES.md) lists what each feature writes to the save and what was left out until it has been tested.

## Live support (Windows, experimental)

With the small Whiteout bridge in the game folder, Whiteout talks to the running game instead of only the save file.

- The **Live** chip in the top bar opens a panel with your health, calories, thirst, fatigue, cold, position, weather, temperature and wind, updated twice a second
- The map follows you as you walk and switches region when you do
- **Save game now**, a shortcut (Ctrl+Alt+S by default) or Ctrl+S in the game makes the game save itself
- **Add item** puts items straight into your backpack, with the count and condition you choose

Whiteout sets it up for you. It finds the game through Steam and asks once whether to install the bridge. Settings, Live shows whether it is installed and has Install, Remove and a button for choosing the game folder if Steam does not know it. With automatic install on, Whiteout puts a missing bridge back and updates an old one, always while the game is closed. It never touches a `winhttp.dll` that belongs to another mod. To set it up by hand instead, close the game and copy `winhttp.dll` from the [Releases](https://github.com/Sinerla-Development/Whiteout/releases) page into the game folder, next to `tld.exe`. To remove it, press Remove or delete that file. The bridge only loads into The Long Dark, never goes online, and finds what it needs by name, so a game update turns a feature off instead of breaking things. You can also build it yourself. How it works, what it reads and changes, and how to build it are in [bridge/README.md](bridge/README.md).

Back up your saves before you try it. The bridge runs inside the game, and if anything feels off, deleting `winhttp.dll` puts everything back.

## Make loadouts with an AI assistant

Don't feel like adding every item by hand? Give an AI assistant like ChatGPT or Claude the page [docs/LOADOUTS.md](docs/LOADOUTS.md) and the item list [docs/loadout-items.csv](docs/loadout-items.csv), then tell it what you want, for example "a cold weather kit for Interloper". It writes a `whiteout-loadouts.json` file that you import in Whiteout. The page tells the assistant which item ids exist and how much of each item to give, so the file works on the first try.

## Screenshots

<p align="center"><img src="assets/screenshots/editor.png" width="820" alt="The editor"></p>

<p align="center">
  <img src="assets/screenshots/start.png" width="400" alt="The start screen">
  <img src="assets/screenshots/tour.png" width="400" alt="The first run tour">
</p>

## Privacy

Whiteout works offline and your saves stay on your computer. Only two things ever go online, and both ask you first. The map images come from Steam, so Steam sees your IP address when they load. The update check talks to GitHub once a day at most, and nothing gets installed until you press Install. On Windows the window runs on Microsoft's WebView2, which can talk to Microsoft on its own. The optional live bridge never goes online either: it talks to Whiteout over a local pipe on your computer and writes a short log file in the game folder. To find the game, Whiteout reads Steam's own settings and library files on your computer, and installing the bridge copies one file into the game folder. No analytics, no telemetry, no account.

## Install

Close the game before you save to it, Whiteout won't write while it's running.

On Windows run the `.exe`. The builds aren't signed yet, so SmartScreen may complain, just press More info and Run anyway. On macOS open the `.dmg` and drag the app to Applications. The first time macOS blocks it, so open System Settings, go to Privacy & Security and press Open Anyway. On Linux use `sudo apt install ./Whiteout_*.deb` or run the `.AppImage`. Whiteout is tested on Windows and macOS. The Linux builds are not tested yet, so expect rough edges there. It looks for saves from the native game, Proton and Flatpak Steam. If the window stays blank, start it with `WEBKIT_DISABLE_DMABUF_RENDERER=1 whiteout`.

## Thanks

Huge thanks to [HokuOwl](https://steamcommunity.com/profiles/76561198212232496). Their [Updated Region Maps [2025]](https://steamcommunity.com/sharedfiles/filedetails/?id=3255435617) guide is what makes the map view possible, and they kindly let Whiteout use the maps. The images aren't bundled with the app, they load from Steam when you open the map. Skill levels come from [The Long Dark Wiki](https://thelongdark.fandom.com/). The Game World Map, Langston Mine map and Transition Cave map are by [Krueger](https://steamcommunity.com/profiles/76561198054890338), from their guide [Tales from the Far Territory map locations](https://steamcommunity.com/sharedfiles/filedetails/?id=2899955301). Krueger shares the maps freely with credit to the creator and the source.

## Collaboration

<p align="center"><img src="assets/collab-sinerla-tinkes.png" width="640" alt="Sinerla Development × Tinkes Productions"></p>

Whiteout is made by [Sinerla Development](https://github.com/Sinerla-Development). We're teaming up with [Tinkes Productions](https://github.com/Tinkes-Productions) on what comes next, and joint work shows up here when it ships.

## Not affiliated

Whiteout is an independent fan project and has not been authorized, sponsored, or otherwise approved by Hinterland Studio Inc. The Long Dark is a trademark of Hinterland Studio Inc., registered in the United States and other countries. Editing saves can break them, so keep your backups.

## License

[MIT](LICENSE). The licenses of the bundled components and the [Archivo](https://github.com/Omnibus-Type/Archivo) font are in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt), and the ones compiled into the live bridge are in [bridge/THIRD-PARTY-NOTICES.txt](bridge/THIRD-PARTY-NOTICES.txt). Found a security problem? See [SECURITY.md](SECURITY.md).
