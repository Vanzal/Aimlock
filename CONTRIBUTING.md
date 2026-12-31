# Contributing to Aimlock

Bug reports, test results and code are all welcome. You don't need to be a programmer: knowing how a colour or map theme looks in a real match is one of the most useful things right now.

## Report a bug

[Open an issue](https://github.com/Vanzal/Aimlock/issues/new) with:

- what you did, what you expected and what happened
- the exact message Aimlock showed, if any
- your Aimlock version, and whether Deadlock updated recently
- a screenshot, if something looks wrong in game
- which settings you used (the Pack tab shows them all)
- any other mods you have installed

First try closing Deadlock and applying again. Game updates often need that.

To rule out other mods, use **Remove pack** in Aimlock and see whether the problem goes away.

## Suggest a feature

Open an issue before you write code for anything bigger than a small fix, so nobody's work is wasted.

Aimlock only changes how the game looks and sounds. These won't be accepted:

- anything that aims, clicks or plays for you
- anything that reads game memory or injects code
- anything that shows information the game hides, such as enemies through walls
- game files, or art, sounds and code copied from other people's mods

## Set up

You need:

- [Rust](https://rustup.rs) with the `x86_64-pc-windows-gnu` toolchain
- MinGW-w64, for `windres`
- Deadlock, if you want to test with real game files

```sh
git clone https://github.com/Vanzal/Aimlock
cd Aimlock
cargo test
cargo run --release --bin aimlock          # the current window
cargo run --release -p aimlock-window     # the new one
```

On Linux you can build and open the window too, but sound playback, finding Steam and starting Deadlock only work on Windows.

[AGENTS.md](AGENTS.md) explains the code: what each file does, how the game's formats work, and the traps to avoid. It's written for coding agents, but it's the best technical overview for people too.

## Test

```sh
cargo test
```

Some tests need the real game and are skipped without it. To include them, point `AIMLOCK_GAME` at the game's main archive. In PowerShell:

```powershell
$env:AIMLOCK_GAME = "C:\Program Files (x86)\Steam\steamapps\common\Deadlock\game\citadel\pak01_dir.vpk"
cargo test
```

Tests only read from the game folder. For changes to heroes, the map, the sky or sounds, also apply a pack and look at it in a private match.

## Send a pull request

1. Fork the repo and make a branch from `main`.
2. Keep it to one change. Leave unrelated formatting alone, and don't run `cargo fmt` on the whole project.
3. Make sure `cargo test` passes and there are no compiler warnings.
4. Add a test when you fix a bug in the engine.
5. Describe what changed and how you tested it. Say plainly if you couldn't test it in Deadlock.
6. Add before and after screenshots for anything visible.

Never commit game files, built packs or sounds you don't have the rights to.

Using an AI assistant is fine. You're still responsible for the change, so read and test it before you send it.

## Licence

Aimlock is under [MIT + No Capture (MITNC-1.1)](LICENSE), which gives MIT-style rights to everyone except the AI labs defined in section 2. By sending a contribution, you agree that it's released under the same licence.

You can still use any AI tool you like on the code for your own work. Section 2(d) of the licence allows that.

The IBM Plex fonts in `assets/` have their own licence, in [assets/OFL.txt](assets/OFL.txt).
