# Building Aimlock

On Windows: install Rust from rustup.rs with the `x86_64-pc-windows-gnu` toolchain and MinGW-w64 (for `windres`), then run:

    cargo build --release -p aimlock-window

The app is `target/release/aimlock.exe`, and it needs no other files. The page inside is shown by the WebView2 that comes with Windows.

If you share the app, share the licences of what it's built with too. This writes `THIRD-PARTY.txt` and `Rust.html` to the folder `dist`:

    cargo run --release --bin licences -- dist

To make the setup as well, install Inno Setup 6.6 or newer, copy `aimlock.exe`, `README.txt` and `LICENSE` into `dist` too, then run this. It writes `dist/Aimlock-Setup.exe`:

    ISCC.exe window/setup.iss

- `src/vpk.rs`, `kv3.rs`, `res.rs`, `tex.rs`, `audio.rs`: the game's file formats
- `src/pack.rs`: decides which game files change and how
- `src/steam.rs`: finding the game, addon slots, gameinfo.gi
- `src/tune.rs`: FPS settings and autoexec.cfg
- `src/mods.rs`: the mods library
- `src/crosshair.rs`: crosshair settings and share codes
- `src/skin.rs`: the skin editor
- `window/src/main.rs`: the window's settings, folders and background work
- `window/src/loader.rs`: builds Microsoft's WebView2 loader into the app
- `window/setup.iss`: the setup
- `window/ui/`: its pages, in plain HTML, CSS and JavaScript
- `src/bin/`: developer tools (`cli`, `check`, `inspect`, `licences`)

Tests: `cargo test`. Set `AIMLOCK_GAME` to the path of `pak01_dir.vpk` to include the checks against real game files.

GitHub tests and builds every pull request and every change to `main` (`.github/workflows/build.yml`). It has no game files, so those checks are skipped there. Run them yourself before merging. The finished app and its setup are under Artifacts on each run's page. GitHub also installs, updates and uninstalls the setup (`window/setup-test.ps1`).

To release a version, change the number in `Cargo.toml`, `README.txt` and `README.md`, run `cargo check` so `Cargo.lock` follows, and merge that. Then push a tag with the same number, like `v1.0.1`. GitHub builds it and drafts a release with the files. Nobody else sees the draft until you publish it.
