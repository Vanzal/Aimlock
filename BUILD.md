# Building Aimlock

On Windows: install Rust from rustup.rs with the `x86_64-pc-windows-gnu` toolchain and MinGW-w64 (for `windres`), then run:

    cargo build --release -p aimlock-window

The app is `target/release/aimlock.exe`, and it needs no other files. The page inside is shown by the WebView2 that comes with Windows.

If you share the app, share the licences of what it's built with too. This writes `THIRD-PARTY.txt` and `Rust.html` to the folder `dist`:

    cargo run --release --bin licences -- dist

- `src/vpk.rs`, `kv3.rs`, `res.rs`, `tex.rs`, `audio.rs`: the game's file formats
- `src/pack.rs`: decides which game files change and how
- `src/steam.rs`: finding the game, addon slots, gameinfo.gi
- `src/tune.rs`: FPS settings and autoexec.cfg
- `src/mods.rs`: the mods library
- `src/crosshair.rs`: crosshair settings and share codes
- `src/skin.rs`: the skin editor
- `window/src/main.rs`: the window's settings, folders and background work
- `window/src/loader.rs`: builds Microsoft's WebView2 loader into the app
- `window/ui/`: its pages, in plain HTML, CSS and JavaScript
- `src/bin/`: developer tools (`cli`, `check`, `inspect`, `licences`)

Tests: `cargo test`. Set `AIMLOCK_GAME` to the path of `pak01_dir.vpk` to include the checks against real game files.

GitHub tests and builds every pull request and every change to `main` (`.github/workflows/build.yml`). It has no game files, so those checks are skipped there. Run them yourself before merging. The finished app is under Artifacts on each run's page.
