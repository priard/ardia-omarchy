# Changelog

Versions follow [Semantic Versioning](https://semver.org/). Release tags use the form `vMAJOR.MINOR.PATCH`.

## Unreleased

- Added an [experimental browser patch](preview/README.md) for Ardia 0.2.51, a separate Rust launcher and Wayland verification notes. It covers the Settings canvas, navigation background and blank frames during tab switches. The sync CLI and installer are unchanged.
- Added optional routing through the normal Ardia desktop entry and Omarchy browser shortcuts. The launcher preserves URL arguments, respects a running stock session and falls back to the system browser after an upgrade.
- Updated the Wayland preview to handle delayed responses when restoring sleeping tabs.
- Fixed incoming file drags that stopped at the sidebar before reaching a web page in the Ardia 0.2.51 preview. Local files can also open on a new tab with suggestions visible. The preview uses a private Wayland client library and includes an offline drop test.

## [0.1.0](https://github.com/priard/ardia-omarchy/releases/tag/v0.1.0) — 2026-12-17

First public release for x86-64 Omarchy.

### Added

- Rust CLI for automatic theme sync, read-only previews, diagnostics and removal.
- Omarchy `theme-set` hook and a systemd user path unit for changes made while Ardia is closed.
- Dark and light variants with 85 theme entries each, including Settings group fills, selected tab borders and readable foregrounds.
- Profile background synchronization that preserves manual edits and restores managed profiles on disable.
- Checksum-verified installer with dependency checks and optional Ardia and CLI installation.
- Palette, contrast and installation lifecycle tests.

### Known limits

Ardia 0.2.51 controls the Settings canvas, sidebar material and some icon colors internally. Profile background updates require the Ardia CLI's browser-control permission. See [upstream #10910](https://github.com/ardia-browser/ardia/issues/10910).
