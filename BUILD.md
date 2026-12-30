# Building Aimlock

On Windows: install Rust from rustup.rs with the `x86_64-pc-windows-gnu` toolchain and MinGW-w64 (for `windres`), then run:

    cargo build --release --bin aimlock

- `src/vpk.rs`, `kv3.rs`, `res.rs`, `tex.rs`, `audio.rs`: the game's file formats
- `src/pack.rs`: decides which game files change and how
- `src/steam.rs`: finding the game, addon slots, gameinfo.gi
- `src/crosshair.rs`: crosshair settings and share codes
- `src/main.rs`, `scene.rs`: the window and its street sketch
- `src/bin/`: developer checks (`cli`, `check`, `inspect`)

Tests: `cargo test`. Set `AIMLOCK_GAME` to the path of `pak01_dir.vpk` to include the checks against real game files.

GitHub tests and builds every pull request and every change to `main` (`.github/workflows/build.yml`). It has no game files, so those checks are skipped there. Run them yourself before merging. The finished app is under Artifacts on each run's page.
