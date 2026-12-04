# Working instructions

`emu-launcher` is the shared Rust launcher kit for the emulator projects of owner `saitatter`. Write all code and documentation in English, as original work under **GNU AGPL-3.0**.

## Rules

- Keep the kit game-independent. Game names, opcodes, packet formats, client paths, option lists and GM commands belong in each game's launcher crate, never here.
- Never commit binaries, client assets, memory or file addresses, decompiled code or proprietary server references. Keep local-only notes in gitignored `*.local.md` files.
- Every color must come from `Theme`; components take the theme explicitly or read it with `ActiveTheme`.
- Keep `gpui` pinned to the same exact version that the game launchers use.
- Run `cargo fmt --all --check`, `cargo test --workspace --locked` and `cargo clippy --workspace --all-targets --locked -- -D warnings` before committing.
- Never launch GUI executables from agent background sessions; the user runs the launchers from their desktop.

## Releases

Game repositories depend on tags (`vMAJOR.MINOR.PATCH`). Breaking API changes bump the minor version until 1.0. After tagging, update the tag in each game launcher's `Cargo.toml` and run its tests.

## Git

Use Conventional Commits (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`, `ci:`) with an optional scope. Owner `saitatter` pushes directly to `main`; other contributors open pull requests. Force pushes to `main` are prohibited.
