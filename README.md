# emu-launcher

A shared Rust launcher kit for open-source game server emulators. It provides the services and the [GPUI](https://www.gpui.rs/) interface pieces that every emulator launcher needs. Each game keeps only a thin binary with its branding, theme, client launch method, server options and GM commands.

Used by:

- [`tera-server-emulator`](https://github.com/saitatter/tera-server-emulator): `tera-launcher`
- [`darkblood-server-emulator`](https://github.com/saitatter/darkblood-server-emulator): `darkblood-launcher`

## Crates

| Crate | Contents |
| --- | --- |
| `emu-launcher-core` | No GUI. JSON configuration with atomic, field-preserving writes, and an ordered INI document. Changelog from Git with Conventional Commit type, scope and author. TCP latency probes. The managed server process with a log tail and kill. Self-update from GitHub Releases (`update`: newest release, SHA-256 checked download, silent installer or in-place portable update, `*.old` cleanup). Option specs (toggle, number with presets, text). GM command catalog with parameter composition, examples, `;` macros and pins. The `Brand` and `ClientLauncher` contracts. |
| `emu-launcher-ui` | GPUI. `Theme` color tokens installed as a global, styled components, a single-line `TextInput` (selection, clipboard, IME, Tab focus), the window shell (header, accent rule, body, play bar), `OptionsPanel` and `GmConsole`. |

## Theming

Every color comes from `Theme`. A game overrides only the fields it wants:

```rust
let theme = Theme {
    accent: 0xC82333,
    accent_hover: 0xE02F40,
    ..Theme::default()
};
emu_launcher_ui::init(cx, theme);
```

## Using the kit from a game repository

Depend on the published crates:

```toml
[dependencies]
emu-launcher-core = "0.3"
emu-launcher-ui = "0.3"
```

or on a released tag before a version reaches crates.io:

```toml
[dependencies]
emu-launcher-core = { git = "https://github.com/saitatter/emu-launcher", tag = "v0.3.0" }
emu-launcher-ui = { git = "https://github.com/saitatter/emu-launcher", tag = "v0.3.0" }
```

The game binary and the kit must use the same `gpui` version (`=0.2.2`).

To work on the kit and a game at the same time, clone this repository next to the game and add a **local, untracked** `.cargo/config.toml` in the game repository:

```toml
[patch."https://github.com/saitatter/emu-launcher"]
emu-launcher-core = { path = "../emu-launcher/crates/emu-launcher-core" }
emu-launcher-ui = { path = "../emu-launcher/crates/emu-launcher-ui" }
```

Remove the override, tag a new kit release and bump the game's tag before publishing the game.

## Self-update

A game publishes, per release, `<package>-<version>-windows-x64-setup.exe`, `<package>-<version>-windows-x64-portable.zip` (one top-level folder) and `SHA256SUMS.txt`. At start the launcher calls `update::remove_leftovers`, then `update::latest` with its `UpdateSource` and version. To install, it downloads the package matching `update::install_kind` with `download_verified`, then runs the installer (`run_installer`, then exits) or unpacks the portable package (`apply_portable`, protecting its data folders) and calls `restart`.

## Releases

Tag `vX.Y.Z` (matching the workspace version) on `main`. The publish workflow uploads both crates to crates.io once the `CARGO_REGISTRY_TOKEN` secret is set; see [CONTRIBUTING.md](CONTRIBUTING.md).

## Development

Requires Rust 1.93 or later on Windows.

```powershell
cargo fmt --all --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

## License

GNU AGPL-3.0. See [LICENSE](LICENSE).
