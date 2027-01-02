# Aimlock

A small Windows app that recolours Deadlock's heroes, map and sky, and swaps its hit sounds. It builds one addon pack from the game files already on your PC.

![Icon](assets/icon.png)

## Features

- **Heroes:** one colour for everyone, or one per hero, with saved colours
- **Map and sky:** smooth single-colour themes, and a black or custom sky
- **Comp mode:** solid heroes with no shading, on a plain pale map with a black sky and no snow. A second level takes the light and shadow off the map too
- **Texture detail:** four levels of smaller textures that use less graphics memory, with heroes on a separate switch
- **Sound:** your own headshot, body shot and killing blow sounds (OGG, WAV, MP3) with volume, pitch and silence trim, plus gun volume
- **Crosshair:** design one with a live preview, copy it as a Deadlock code, or paste someone else's code to edit it
- **Mods library:** add mods from .vpk, .zip, .7z or .rar files, switch them on and off, one by one or several at once, pick the options of ones that have several, drag them to change which one wins, save profiles, and start Deadlock without mods. Each mod has its own page with its description, pictures, changelog, comments and files. All but the comments are saved when you download it, so they open without internet too
- **Home:** featured and popular mods, mods by hero, your own mods and your look
- **Store:** find mods and sounds on [GameBanana](https://gamebanana.com/games/20948), install them, and check for updates
- **Downloads:** pause, resume, cancel or retry mods on their way, while you use the rest of the app
- **Hero skins:** pick a skin for each hero, or shuffle them all
- **Skin editor:** start from a hero's normal look or a skin you have, change its colours, portraits and sounds, and save it as a new mod
- **Performance:** FPS settings one by one or as a preset, and an editor for `autoexec.cfg` that finds commands Deadlock doesn't know
- **Stats:** a player's matches, heroes and team-mates, how every hero is doing, and the leaderboards, from [deadlock-api.com](https://deadlock-api.com)
- **Pack:** apply, save or remove in one click. It uses a free addon slot, leaves other mods alone, and shows which ones change the same files

Home, the Store, Hero skins, a mod's own page, "Check for mod updates", "Get missing pictures", "Get names", "Bring them over" and switching on "Show sensitive pictures" contact GameBanana. Home, Stats and Hero skins contact deadlock-api.com, which has the hero portraits. Home does so when Aimlock opens, unless you switch off "Show popular mods on Home" in Settings > About. "Check for a new Aimlock" in Settings asks GitHub, only when you press it. Nothing else uses the internet. There's no account and no tracking.

## Status

Version 1.0.1. The pack format is tested against real game files, and invisible heroes have been checked to stay invisible in the game. The rest hasn't been confirmed in a match yet.

## Use

Run `Aimlock-Setup.exe`, or `aimlock.exe` by itself if you'd rather not install anything. [README.txt](README.txt) explains the rest. Apply again after each Deadlock update.

## Build

See [BUILD.md](BUILD.md).

## Thanks

The window's layout follows [Deadlock Mod Manager](https://github.com/deadlock-mod-manager/deadlock-mod-manager). None of its code or artwork is used here.

## Contribute

See [CONTRIBUTING.md](CONTRIBUTING.md). Coding agents should read [AGENTS.md](AGENTS.md).

## Notes

Not affiliated with Valve. Valve doesn't officially support Deadlock mods, so use this at your own risk. No game files are included in this repository.

## Licence

[MIT + No Capture (MITNC-1.1)](LICENSE). You get MIT-style rights to use, change, share and sell it, as long as you keep the licence with it. The exception is AI labs that restrict public research or keep top models for selected partners, as defined in section 2. Because it excludes some parties, this is a source-available licence, not an open source one. "NC" doesn't mean non-commercial.

The app is built with other people's libraries, which keep their own licences. Every build comes with the full list in `THIRD-PARTY.txt` and `Rust.html`. [BUILD.md](BUILD.md) shows how to make them.
