## What and why

<!-- What this changes and which launcher needs it. -->

## Checks

- [ ] Conventional Commit title (`feat(scope): ...`, `fix(scope): ...`)
- [ ] `cargo fmt --all --check`, `cargo test --workspace --locked` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass
- [ ] Game-independent: no TERA or DarkBlood specifics in the kit
- [ ] README updated when the public API changed
