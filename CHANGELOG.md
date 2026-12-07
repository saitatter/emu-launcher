# Changelog

All notable changes to the launcher kit. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added
- `gm_bridge`: optional `active_quests` and `completed_quests` lists on `OnlinePlayer` (`#[serde(default)]`) so launchers can populate live quest pickers.
- `components`: reusable `vertical_scrollbar` (paired with GPUI `ScrollHandle`, clickable track, draggable thumb, auto-hiding thumb) and `checkbox_animated` (smooth `ease_out_quint` check/uncheck fill and checkmark transition).
- `gm_console`: `GmConsole::set_param_choices` for runtime dropdown updates, vertical scrollbars on the command list, detail pane, and parameter picker, plus a Python-style searchable + categorized parameter picker popup (`Search <Param>:`, `Category: [All ▾]`, two-column monospace rows, Enter-to-select, match count footer).

### Changed
- `options_panel`: toggle checkboxes now use `checkbox_animated` on user clicks (skipping startup animation on initial render).
- `gm_console`: clicking outside or focusing another input automatically closes open category, target, and parameter picker dropdowns.

### Fixed
- `gm_console`: avoid nested `deferred()` when opening the category dropdown inside a parameter picker popup (preventing GPUI abort `0xc0000409`).

## [0.4.5] - 2026-12-07

### Changed
- `gm`: support `"ID — Name (Extra)"` choice entries in `GmParam::validate` (`choice_value` / `choice_parts`) and concise `format_limits` for large catalogs.
- `gm_console`: auto-open the searchable catalog dropdown when typing, render two-column `ID` + `Name (Extra)` rows with match count footer, and display the resolved name next to the parameter input.

## [0.4.4] - 2026-12-06

### Fixed
- `gm_bridge`: drain full HTTP POST body before closing the mock socket in unit tests to prevent Windows `RST` (`os error 10054`) flakes.

## [0.4.3] - 2026-12-06

### Added
- `gm_console`: searchable popup picker for `ParamKind::Choice` parameters with more than 6 entries (live-filtered as you type in the parameter input, with `deferred` + `.occlude()` overlay).

## [0.4.2] - 2026-12-06

### Changed
- `gm_console`: render category and target dropdown menus on a `deferred` overlay with `.occlude()` so they always float above the command list; style command names in white (`text_main`); move parameter inputs into an inline horizontal `Params:` bar directly above the command input; move the `PINNED` bar directly below the `GM COMMANDS` header strip.
- `shell`: render `image_emblem` directly on the transparent header background without an opaque box or border.
- `process`: implement `Drop` on `ManagedProcess` so managed server processes are terminated and reaped when the launcher exits.

## [0.4.1] - 2026-12-06

### Added
- `gm_bridge`: unified HTTP JSON client (`GmBridgeClient`, `ServerStatus`, `OnlinePlayer`, `GmCommandRequest`, `GmCommandReply`) for `GET /api/status` and `POST /api/gm/command`, shared across emulator launchers.

## [0.4.0] - 2026-12-06

### Added
- `gm`: `ParamKind::Float`, `ParamKind::Choice`, `ParamKind::Flags`, `GmParam::format_limits`, `GmParam::validate`, `GmCommand::separator`, and `GmCommand::validate`.
- `gm_console`: category filter dropdown (`All Categories` + per-category counts), target character dropdown (`Auto` + online targets), clickable chips for `Choice` parameters, and live parameter validation with error feedback.
- `shell`: `image_emblem` (with automatic fallback to `initials_emblem`) and `apply_window_icon` (Windows `WM_SETICON` for titlebar and taskbar icons).

### Changed
- Crates are published through crates.io Trusted Publishing; no stored token. docs.rs builds the documentation for Windows.
- README reorganized: install, contents and an example, with theming, self-update and local development in collapsible sections.

### Fixed
- The publish workflow's release-notes pattern contained line breaks that made the workflow file invalid.

## [0.3.0] - 2026-12-05

### Added
- `update` module: self-update from GitHub Releases. Finds the newest release above the running version (pre-release builds follow the pre-release channel), downloads the installer or portable package with a SHA-256 check against `SHA256SUMS.txt`, runs the installer silently or unpacks the portable package in place (running files are renamed to `*.old`, data folders are protected), cleans up leftovers and restarts.
- crates.io metadata for `emu-launcher-core` and `emu-launcher-ui`, and a tag-triggered workflow that publishes both crates and creates the GitHub release from this changelog.
- Contribution rules, CODEOWNERS, issue forms and a pull request template.

### Changed
- `emu-launcher-ui` depends on `emu-launcher-core` by version as well as path, so both crates can be published.

## [0.2.0] - 2026-12-05

### Added
- `ini` module: an ordered INI document that keeps comments and key order when values change (used by the DarkBlood launcher's `darkblood_options.ini`).
- Managed processes can be killed outright, for servers that ignore a stop request on stdin.
- GM command examples: a command can carry documented example lines that fill the console instead of structured parameters.

## [0.1.0] - 2026-12-05

### Added
- `emu-launcher-core`, extracted from `tera-launcher`: JSON configuration with atomic, field-preserving writes; changelog from Git with Conventional Commit type, scope and author; TCP latency probes; managed server process with log tail; option specs; GM command catalog with parameters, `;` macros and pins; the `Brand` and `ClientLauncher` contracts.
- `emu-launcher-ui`: `Theme` color tokens, styled components, `TextInput` (selection, clipboard, IME, Tab focus), the window shell, `OptionsPanel` and `GmConsole`.

[0.4.4]: https://github.com/saitatter/emu-launcher/compare/v0.4.3...v0.4.4
[0.4.3]: https://github.com/saitatter/emu-launcher/compare/v0.4.2...v0.4.3
[0.4.2]: https://github.com/saitatter/emu-launcher/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/saitatter/emu-launcher/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/saitatter/emu-launcher/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/saitatter/emu-launcher/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/saitatter/emu-launcher/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/saitatter/emu-launcher/releases/tag/v0.1.0
