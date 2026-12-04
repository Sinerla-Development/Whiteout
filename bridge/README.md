# whiteout-bridge

An optional add-on that lets Whiteout read and change The Long Dark while the game is running. Windows only for now.

> [!WARNING]
> The bridge is experimental. It loads into the game process. If the game misbehaves, delete `winhttp.dll` from the game folder and everything is back to normal. Back up your saves.

## What it does

- It is a `winhttp.dll` that sits next to `tld.exe` in the game folder. The game loads it by itself at startup, the same way BepInEx Doorstop does.
- Every `winhttp` function jumps on to Windows' own `winhttp.dll` in the system folder, so the game's own networking works as before. The real DLL is loaded the first time the game calls one of them.
- It does nothing unless the process is `tld.exe`, and it stays idle if a known anti-cheat module is loaded.
- It finds the game's classes and fields by name through il2cpp and checks each field's type before using it. A game update that renames something turns that one feature off (`unsupported`) instead of reading the wrong memory.
- It never goes online. Whiteout talks to it over a local named pipe that refuses remote clients.
- No obfuscation, no injector, nothing hidden. All the code is in this folder.

### What it reads

Health, calories, thirst, fatigue, cold, position, sleeping, weather, indoors or outdoors, temperature, wind speed, direction and chill, the active scene and the game version.

### What it changes

Only when you ask from Whiteout or press Ctrl+S in the game:

- **Save:** calls the game's own `GameManager.TriggerSurvivalSaveAndDisplayHUDMessage()`, so the game saves itself.
- **Add item:** calls the game's own console function `PlayerManager.AddItemCONSOLE(name, count, condition)`.
- **Answer in the background** (a Whiteout setting, on by default): sets `Application.runInBackground = true`, so Unity keeps updating while you are in Whiteout. The game still pauses itself when it loses focus.

## Install and remove

Whiteout installs the bridge for you. The first time it asks, and if you say yes it copies `winhttp.dll` next to `tld.exe` and keeps it up to date whenever Whiteout updates. It waits until the game is closed, because Windows keeps the file in use while the game runs. Settings, Live shows the state and has Install, Remove and a way to choose the game folder if Whiteout does not find it through Steam. Whiteout never touches a `winhttp.dll` that is not its own, so another mod loader stays as it is.

To install by hand instead, close the game and copy `winhttp.dll` into the game folder, next to `tld.exe`. On Steam that is usually `C:\Program Files (x86)\Steam\steamapps\common\TheLongDark`.

To remove it, press Remove in Settings, Live, or delete `winhttp.dll` (and `whiteout-bridge.log`) from the game folder. Nothing else is changed.

Some antivirus programs are suspicious of DLLs that sit next to a game. The source is here, so you can build it yourself.

The bridge writes a short log to `whiteout-bridge.log` in the game folder, or to `%LOCALAPPDATA%\Hinterland\TheLongDark\` if the game folder is read only.

## Build

On Windows, `npm run dev` and `npm run build` build the bridge first (`npm run bridge`), and Whiteout's Windows installer carries `winhttp.dll` inside. By hand:

```
cd bridge
cargo build --release
```

Cross-compiling from Linux or macOS:

```
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

The forwarded functions are listed in `winhttp-exports.txt`, and `build.rs` turns each one into a small exported jump (`src/forward.rs`), so MSVC and GNU builds export the same thing. The licenses of the code compiled into the DLL are in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt). The classes and fields the bridge uses are in [MAPPINGS.md](MAPPINGS.md) (notes in Finnish for now).

## Main thread

Unity objects must only be touched from the game's main thread. The bridge hooks `GameManager.Update` (a 5-byte jump at the start of the function, made with the `retour` crate) and runs at most 8 queued jobs after the original `Update` each frame. Each job has a 2.5 second deadline and is dropped if it is late, so an item is never added after Whiteout has already reported a timeout.

If `Update` has not run for 0.4 seconds (the game is in the background and background answering is off), a request waits in the queue for up to 30 minutes and the answer is `{"ok":true,"queued":true}` right away. It runs as soon as the game updates again.

The bridge's own threads attach to il2cpp only while they read and detach right after. A thread that stays attached keeps Unity from quitting.

## Protocol 1

Pipe `\\.\pipe\whiteout-bridge`, one client at a time, one JSON object per line.

On connect the bridge sends:

```json
{"type":"hello","bridge":"0.2.2","protocol":1,"game":"2.60 189457","process":"tld.exe","ready":true,"error":null,"features":{"health":"ok","calories":"ok","thirst":"ok","fatigue":"ok","freezing":"ok","position":"ok","save_position":"ok","weather":"ok","indoors":"ok","temperature":"ok","wind_strength":"ok","wind_mph":"ok","wind_angle":"ok","windchill":"ok","sleeping":"ok","save":"ok","add_item":"ok","scene":"ok"},"paths":["player.health","player.calories","player.thirst","player.fatigue","player.freezing","player.position","player.save_position","world.weather","world.indoors","world.temperature","world.wind_strength","world.wind_mph","world.wind_angle","world.windchill","player.sleeping","game.scene"]}
```

If `ready` is `false` the game is still starting. When it is ready the bridge sends `{"type":"features","ready":true,"features":{...},"game":"..."}`. Whiteout subscribes to every path in `paths`, so new values need no changes in Whiteout's Rust code.

| Request | Answer |
|---|---|
| `{"id":1,"op":"ping"}` | `{"id":1,"ok":true}` |
| `{"id":2,"op":"get","path":"player.health"}` | `{"id":2,"ok":true,"value":84.5,"max":100}` |
| `{"id":5,"op":"get","path":"player.position"}` | `{"id":5,"ok":true,"value":[x,y,z]}` |
| `{"id":6,"op":"get","path":"world.weather"}` | `{"id":6,"ok":true,"value":4,"name":"Clear"}` |
| `{"id":3,"op":"subscribe","paths":["player.health"],"hz":2}` | `{"id":3,"ok":true}`, then `{"type":"values","t":…,"values":{"player.health":{"value":84.5,"max":100}}}` (0.2 to 20 Hz) |
| `{"id":7,"op":"call","name":"save"}` | `{"id":7,"ok":true}`, `{"ok":true,"queued":true}` or an error |
| `{"id":9,"op":"call","name":"add_item","item":"GEAR_Hatchet","count":2,"condition":0.8}` | `{"id":9,"ok":true,"item":"GEAR_Hatchet","count":2}`, `queued`, or an error. Count 1 to 999, condition 0 to 1, the name only A to Z, 0 to 9 and `_` |
| `{"id":8,"op":"config","ingame_save":true,"background":true}` | `{"id":8,"ok":true,"ingame_save":true,"background":true}`. With `ingame_save` Ctrl+S saves while the game has focus, at most every 15 seconds |
| `{"id":4,"op":"set",…}` | `{"id":4,"ok":false,"error":"read_only"}` |

Errors: `not_ready` (il2cpp is not ready yet), `not_in_game` (main menu or loading), `unsupported`, `unknown_path`, `unknown_item`, `bad_value`, `bad_request`, `unknown_op`, `unknown_call`, `timeout`.

## Trace mode

For mapping new fields. While a file named `whiteout-trace.on` exists in the game folder, the bridge writes every changing number, bool, enum, string and vector of every `GameManager` component to `whiteout-trace.tsv`, one `time<TAB>component.field<TAB>value` line per change. Floats are written at most once a second per field and the file stops at 200 MB. It only reads. Delete the flag file to stop.
