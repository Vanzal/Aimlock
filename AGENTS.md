# AGENTS.md

Instructions for coding agents working on Aimlock. People should start with [CONTRIBUTING.md](CONTRIBUTING.md).

## What this is

Aimlock is a Windows app (Rust, with a Tauri window) that recolours Deadlock's heroes, map and sky, and swaps its hit sounds. It reads the installed game, builds replacement files and writes them into one addon pack, `game/citadel/addons/pakNN_dir.vpk`.

It is a cosmetic mod tool. It never reads or writes game memory, injects code, automates input or shows hidden information. Don't add features that do.

## Rules that must not break

1. **Never modify Valve's files.** Open `pak01_*.vpk` and map files read-only. The one exception is `gameinfo.gi`, and only through `steam::edit_gameinfo`, which writes a backup first. It switches addons on or off, and holds the FPS settings the player picked between two marker comments. Lines from Valve or other tools stay as they are.
2. **Never change what's inside another mod's pack.** Only a pack containing `aimlock.json` (or the old `deadtint.json`) is ours. Overwrite and remove it only through `steam::target` and `steam::installed`. Other packs are moved, renamed or deleted only by `src/mods.rs`, only when the user asks, and never while Deadlock runs. Packs another mod manager looks after stay locked until the user brings them over.
3. **Always build from the installed game.** Don't embed game files, or cache them between runs. A Deadlock update must only require applying again.
4. **Never commit game files, built packs or user sounds.** `.gitignore` covers `*.vpk` and `*.exe`, but check `git status` for extracted `*_c` files.
5. **Write files atomically:** a temporary file, then a rename. A failed write must leave the old file intact.
6. **Go online only when the user asks.** The one exception is Home, which asks for its mods once per run, unless "Show popular mods on Home" is off. Home, the Store, Hero skins, opening a mod's page, "Check for mod updates", "Get missing pictures", "Get names", "Bring them over" and switching on "Show sensitive pictures" talk to GameBanana, Stats and the heroes' portraits come from deadlock-api.com (asked for by Home, the Store and Hero skins; other pages only show ones already there), and nothing else may connect. No telemetry, no accounts, nothing in the background, and no check for new versions of Aimlock except "Check for a new Aimlock" in Settings, which asks GitHub when it's pressed. Adding another site means adding it to the page's rules in `window/tauri.conf.json` and the browser arguments in `window/src/main.rs`, and asking first.
7. **Don't put local paths in a pack.** People share packs.
8. **Fail with a message, not a panic.** Release builds use `panic = "abort"`, so a panic closes the window without explanation. Functions that read game or user files return `Res<T>`, and the error text is shown to the user as it is.
9. **Keep the old names working.** `deadtint.json` packs and `%APPDATA%\Deadtint` settings are from before the rename.

## Layout

| File | Job |
| --- | --- |
| `src/vpk.rs` | Reads VPK v1/v2, writes single-file v2 |
| `src/res.rs` | Compiled resource container (`*_c`): blocks, stream data, external references |
| `src/kv3.rs` | Binary KeyValues3: reads v4 and v5, writes v4 with LZ4 |
| `src/tex.rs` | Flat textures, recolours that keep alpha, flat cubemap skies, dropping the largest sizes |
| `src/audio.rs` | Decodes, resamples, trims and compiles sounds; the Play button |
| `src/pack.rs` | `Config`, and all decisions about which game files change |
| `src/steam.rs` | Finds the game, addon slots, conflicts, `gameinfo.gi` |
| `src/mods.rs` | The mods library: lists, adds, orders, switches and deletes other mods' packs |
| `src/skin.rs` | The skin editor: finds a hero's textures, portraits and sounds in the game or a mod, and builds a new pack |
| `src/tune.rs` | The Performance page: FPS settings in `gameinfo.gi`, `autoexec.cfg`, and which commands Deadlock knows |
| `src/crosshair.rs` | The crosshair, its `DL.` share codes, and where the game draws each part |
| `src/bin/` | Developer tools: `cli`, `check`, `inspect`, `licences` |
| `window/src/main.rs` | The window (Tauri): settings file, game folder, worker threads and the commands the page calls. No file format logic here |
| `window/src/loader.rs` | Builds Microsoft's WebView2 loader into the app, so no DLL has to sit beside it |
| `window/setup.iss` | The setup, made with Inno Setup. `setup-test.ps1` installs, updates and removes it on GitHub's machine |
| `window/ui/` | Its pages: `index.html` holds the frame and the background drawing, `app.js` draws the pages and handles clicks, `mods.js` holds the mods library, `store.js` the Store, a mod's page, Hero skins and the mods on Home, `loads.js` Downloads and its queue, `skin.js` the Skin editor, `stats.js` Stats, `tune.js` Performance, `scene.js` is the street sketch (drawn shapes only, no game art), `style.css` the look |
| `tests/engine.rs` | All tests |

Apply runs `Game::build` in `pack.rs` on a worker thread, then `vpk::write`. `make` in `window/src/main.rs` does this, and tells the page through the `state` and `note` events.

- The page never decides what goes in a pack. It sends the whole `Config` to `set`, and asks `aim` for crosshair codes and shapes.
- The page's scripts share one global scope, so a name declared at the top of two files stops the second file from running. `node --check` on one file doesn't show that.
- The window's size is kept in `%APPDATA%\Aimlock\window.json`, apart from the settings.
- The page is plain HTML, CSS and JavaScript, with no libraries and no code loaded from the internet. Put user text, and everything from a website, through `esc` before it goes into HTML.
- Use the colour variables in `style.css`, not fixed colours, or the page won't follow the window's colour themes.
- Commands that wait for a dialog, read packs or play sound are `#[tauri::command(async)]`, so the window doesn't freeze.
- The Tauri versions are pinned exactly, so an update can't pull in 3.0 early.

## Commands

```sh
cargo test                                  # game-file checks are skipped without AIMLOCK_GAME
cargo build --release -p aimlock-window     # the app, target/release/aimlock.exe
cargo run --release --bin licences -- <folder>   # the licences that go with it
cargo run --release --bin cli -- <citadel folder> <config.json> <out.vpk>   # build a pack, no window
cargo run --release --bin inspect -- <pack.vpk>          # summarise a pack and parse every file in it
cargo run --release --bin check -- <path to pak01_dir.vpk>   # re-encode the game's KV3 files and compare
```

`AIMLOCK_GAME` is the full path to the game's `pak01_dir.vpk`. A config for `cli` can hold any subset of the fields of `Config`, for example `{"colour":[0,255,0],"sky":"PitchBlack"}`.

The window's `build.rs` needs `windres`. The engine and its tools also compile on Linux, but sound playback, Steam detection and Start Deadlock do nothing there.

## How the changes work

**Heroes.** `scripts/heroes.vdata_c` lists the heroes and their models. Materials come from each model's folder and external references. Each colour texture is replaced with a flat one and the material's tints are reset. Cut-out and see-through materials (`F_ALPHA_TEST`, `F_TRANSLUCENT`, `F_ADDITIVE_BLEND`, `F_GLASS`) keep their alpha channel. Heroes in `Config::plain` are skipped, in comp mode too, and so are their files when another hero borrows them.

**Map.** Materials come from the references inside `maps/dl_midtown.vpk` and the practice maps (`new_player_basics.vpk`, `hero_testing.vpk`), plus models named in their entity data. Gameplay objects are skipped by `landmark` in `pack.rs`. The winter snow is `materials/dev/citadel_snow.vmat_c`, which no map mentions.

**Comp mode.** `Mat::flatten` in `pack.rs` swaps a solid material's textures for three tiny ones of our own, `materials/aimlock/*.vtex_c`, and puts the colour in the material's settings. To remove shading, the colour becomes a faint tint (a tenth of it) that glows at 10, the most the game's lighting pass can store, so light landing on it adds next to nothing. Full metalness removes soft light, full roughness (with `F_NO_SPECULAR_AT_FULL_ROUGHNESS` on heroes) removes highlights, and black masks remove the rim light and ink outline. See-through materials and ones whose glow the game scripts are skipped. Map colours are each texture's average, from its header, washed out by `tex::pale`. "Heroes only" gives walls the same colours but leaves them lit. The snow is switched off with its own height limit, `g_flMaxHeight`.

**Sky.** Every sky material's cubemap becomes one flat BC6H colour. The ambient lighting stored in the texture is kept on purpose, so heroes stay lit.

**Texture detail.** `Game::shrink` runs last and skips every texture a colour or theme already replaced. It drops the largest stored sizes, so nothing is re-encoded and the big sizes are never read. Flat goes down to 4×4 for surfaces, but keeps 256 for masks, cut-outs, overlays and `landmark` materials. `tex::shrink` leaves a texture alone if its layout is unfamiliar. Hero textures change only with the heroes switch.

**Guns.** Events in `soundevents/hero/` whose base chain ends at `Base.Weapon` (but not `Foley`) are changed. `volume` is in decibels. Zero percent also swaps the sounds for the game's own `sounds/common/null.vsnd`.

**Crosshair.** Not part of the pack. The app makes a `DL.` code that the player pastes into Deadlock, so it never edits the game's settings files. `Config::same_pack` keeps crosshair edits from asking for a new Apply.

**Mods library.** The files are the truth. A mod is on when its pack is `addons/pakNN_dir.vpk`, and off when it's in `game/citadel/aimlock/`. `library.json` in that folder holds only names, where a mod came from, the options picked for it, and profiles, so never record there what's on. Packs from one download share a `set` and show as one mod, whose options menu switches each pack. `pick` remembers the options while the mod is off. Two packs that share more than half of the larger one's files are `rivals`, so only one can be on. With less overlap the smaller one goes `over` the bigger one, or the main part would cover it. A new download starts with only its main part on. A pack's id is a checksum of its file list, except our own, which is always `look` because every Apply changes it. On, off, order and profiles all go through `mods::arrange`, which undoes every rename if one fails. Delete moves packs to the Recycle Bin (`steam::recycle`) and leaves their entry in `library.json`, so a restored one gets its name back. "Start without mods" comments out the addons line in `gameinfo.gi`, and "Start Deadlock" restores it. Archives are opened with the `tar.exe` in Windows. `Known::added` is when a mod's files were put there, and `From::by` its author. Mod pictures are saved in `pictures/` when a mod is downloaded or updates are checked, and the page loads them from `http://picture.localhost/`, so opening the library never goes online. Ones GameBanana covers are saved only with "Show sensitive pictures" on.

**Stats.** `window/ui/stats.js` asks deadlock-api.com only while its page is open. Each answer is kept with the player, search or match that asked for it, so a late one can't show under another name. Never pass `force_refetch`. Answers stay in memory; only the chosen player's number and name are saved.

**Performance.** The settings are `SETTINGS` in `tune.rs`, written to the `ConVars` section of `gameinfo.gi`, because Deadlock ignores most of them in `autoexec.cfg`. A name another tool already set there is skipped and shown as theirs. `Config::fps` remembers the picks, so the page can offer them again after a game update wipes the file. New ones must exist in the game, not be `gameinfo_cannot_override`, not be in Deadlock's own video settings, and never show anything the game hides, like outlines or a wider view. Unknown startup commands are found by looking for their names in the game's own programs, so there's no list to keep up to date. A known name can still be one Deadlock ignores.

**A mod's page.** `modPage` in `store.js` shows a mod from the library, the Store or both. `shop.mod` holds which one is open and what GameBanana said about it. `mods::keep` saves the details, changelog and pictures in `details/` and `pictures/` whenever a mod is downloaded, and `mods::pictures` fills in missing ones. The page shows those first and then asks GameBanana for newer numbers, so its own buttons and all but the comments work offline. The changelog and comments are only asked for when someone opens those tabs. Reinstall is `mods::install` replacing a mod with the same file, which puts every file back.

**Home.** `restock` in `store.js` asks once for GameBanana's featured mods and the most downloaded of each kind in `SHELVES`, and keeps them in `front` until the window closes. Home must still work with that switched off or offline: the banner is then the player's own look.

**Downloads.** The queue is `loads` in `loads.js`, and nothing of it is saved. Rust fetches one file at a time (`mods::fetch`), without the `busy` flag, so the rest of the app stays usable. Pausing stops `curl` and keeps the part in `downloading/`, one folder for each download. `land` then installs what arrived (`mods::install`), one at a time, and waits while Deadlock runs or another job is busy. Aimlock empties `downloading/` when it opens and closes.

**Store and Hero skins.** The page asks GameBanana's public API for lists and details. `find` in `store.js` adds 50 mods at a time as the user scrolls. GameBanana can't exclude a category or hide NSFW and outdated mods, so `wanted` does that afterwards. Mods last updated before `BROKE` count as outdated. Move that date when a Deadlock update breaks older mods again. `mods::fetch` fetches the file itself with the `curl.exe` in Windows, picks up where it stopped when the server hangs up, and refuses one that GameBanana's virus scan hasn't cleared or whose checksum doesn't match. Sounds are numbered separately from mods, so an id always travels with its `sound` flag. An update is a file newer than every file the mod had when it was downloaded, and replaces all packs that came from the same download. `Mod/Multi` refuses the whole list if one mod was taken down, so `updates` drops that one and asks again. Hero skins wears a skin by moving its pack to the front, see `dress`. Pictures GameBanana covers stay covered unless "Show sensitive pictures" is on. Only then are they saved, with a name ending in `-covered`, so the library can hide them again.

**Skin editor.** `Skin::build` copies the source pack without mod programs' labels and lays the changes on top, so the source is only ever read. `tex::repaint` recolours every stored size, keeps alpha and the header, and writes BC3 or BC1. Files another hero uses, or in another hero's folder, are left alone. `Adjust::apply` and `recolour` in `skin.js` must give the same result, or the preview lies.

**Hit sounds.** These replace `sounds/hit_indicators/damage_send_{crit,default,lethal}_*.vsnd_c` with 16-bit PCM. MP3 would add a delay at the start.

## Traps

- **Shared textures.** `materials/default/`, `materials/particle/` and similar are used across the whole game. `shared()` in `pack.rs` guards against replacing them. Extend it rather than working around it.
- **Mip order.** Texture mips are stored smallest first, so the largest is at the end of the stream.
- **Loading picture.** Extra record type 1 in a texture is a 32×32 BC3 stand-in, whatever the texture's shape. Change it with the texture, or the old colours show while loading.
- **Pack size.** Light with heroes comes to about 1.8 GB. `vpk::write` refuses packs near 2 GB, because it isn't known whether the game can load them.
- **KV3 types 26 and 27** are the constants 0 and 1. They have no stored value.
- **Unlit heroes.** Heroes in comp mode keep their normal shader on purpose. It's the one that fades an invisible hero, and `F_UNLIT` isn't, so switching them would show players the game hides.
- **Invisible heroes.** The game blends a hidden hero into the background by `$cloakfactor`, 0 to 1, and only hides it completely at 1. A full-strength glow shines through everything in between, so `Mat::cloak_glow` fades it with the same value. Any new way of making heroes bright must do this too.
- **Texture lists.** A material only loads textures named in its `RERL` block. `Mat::paint` makes `build` rewrite that list with `Resource::set_refs`.
- **Tone curve.** A surface without shading still goes through the game's tone curve. `tex::light` undoes it, and a test compares its numbers with the installed game.
- **Missing material settings aren't off.** Materials list only what differs from the shader's default, and tints, vertex colour and overlays default to on. Use `Mat::off`, not `edit`, to turn one off.
- **Colour texture alpha** is the tint mask in `environment_*` shaders, metalness in solid `pbr` and visibility in cut-outs.
- **KV3 counts matter.** The object and array counts in the header match Valve's own. `check` compares them.
- **Colour space.** Texture bytes are sRGB. Material tints are treated as linear, see `tex::linear`.
- **Addons need two more lines.** With `Game citadel/addons` first in `gameinfo.gi`, Deadlock looks for its default keys in there and won't start, unless `Mod citadel` and `Write citadel` are listed too. `patch_gameinfo` adds them, also to files an older Aimlock left without them. A PC that had another mod manager has them already, which hides the problem.
- **Pack order.** The lower pack number wins a conflict, confirmed in game. `steam::conflicts` finds packs that share files with ours, and the window warns about the ones that win.
- **Block counts.** Detailed hero models have hundreds of blocks (Solomon has 640), and the list of materials comes near the end. Never cap the count.

## Checking your work

- Run `cargo test`. Set `AIMLOCK_GAME` if you have the game. If you don't, say that the game-file checks were skipped.
- Changed `kv3.rs` or `res.rs`: `check` must report `bad 0`.
- Changed `pack.rs` or `tex.rs`: build a pack with `cli`, then run `inspect` on it.
- Changed `window/`: open the app and look at every page at 940 × 640 and maximised.
- A pack that parses can still look wrong. Only claim that something works in Deadlock if a person has seen it there.

## Style

- Keep it small. Prefer the standard library, and explain any new dependency in the pull request.
- The code is dense on purpose and isn't `rustfmt` formatted. Match the file you're in, and don't reformat code you aren't changing.
- No compiler warnings.
- Comments explain why, not what.
- Interface text uses British spelling ("colour"), plain words and sentence case. Errors say what went wrong and what to do next.
- Update `README.txt` when users will notice a change. The version number is in `Cargo.toml`, `README.txt` and `README.md`.
- Changed dependencies: run `licences`. It stops if a library came without its licence.
- The licence is MITNC-1.1, in `LICENSE`. Don't change its text, and don't add code or dependencies whose licence conflicts with it, such as the GPL.
- The window's layout follows Deadlock Mod Manager on purpose: top bar, side menu, mod cards, mod page and settings. Work only from what it looks like. Its code is GPL and its art is copyrighted, so never copy either, or any from other mod tools. The name, logo, background and side menu drawing are Aimlock's own.
