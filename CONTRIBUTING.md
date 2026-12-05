# Contributing to emu-launcher

- Code is licensed under **AGPL-3.0-only**; every source file carries `// SPDX-License-Identifier: AGPL-3.0-only`.
- Keep the kit game-independent: games supply branding, themes, options and client launch code.
- Commits follow **Conventional Commits** (`feat(update): ...`, `fix(ui): ...`).
- Before a pull request: `cargo fmt --all --check`, `cargo test --workspace --locked` and `cargo clippy --workspace --all-targets --locked -- -D warnings`.

## Branches and releases

- `main` is protected: changes arrive through pull requests with passing CI and the code owner's approval; force pushes and deletion are blocked.
- The owner (`saitatter`) bypasses the rules and pushes directly to `main`.
- Only the owner creates `v*` tags. A tag must match the workspace version; the publish workflow then creates the GitHub release from `CHANGELOG.md` and uploads `emu-launcher-core` and `emu-launcher-ui` to crates.io through Trusted Publishing (no stored token). Add a `CHANGELOG.md` section before tagging.
