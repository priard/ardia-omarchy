# v0.1.0 verification

Tested on x86-64 Linux with Omarchy 4.6.1, Ardia 0.2.51, CLI 0.9.0 and Rust 1.100.1.

## Palette and rendering checks

The local palette set contained 59 stock and user `colors.toml` files, including legacy ANSI palettes. Omarchy resolved the values for each one. The Rust tests checked both appearance blocks, 85 entries per block, 19 foreground and background pairs plus two Settings canvas pairs, and a minimum 4.5:1 contrast ratio for those pairs. All generated files passed `ardia theme check`.

For the visual check, an isolated Ardia profile ran under a headless Wayland compositor with a 1160 × 900 output. With Settings → General open, the check applied each palette and selected its matching appearance. The pixel inside the Language card at (735, 112) matched the generated `groupFill` for all 59 palettes. A separate light-appearance check with Spacedock Dark exercised the derived variant.

Manual inspection covered the new tab page, sidebar, selected tab, command bar, top tabs, and Settings controls in representative dark and light themes. Rendered contrast can vary with tint, transparency and the surface beneath a control. The pixel sample covers one card per palette. It does not establish that every pixel or every browser dialog is themeable.

## Installation checks

- Built with the locked dependency graph. Ran formatting, Clippy, unit tests and optional integration tests.
- Exercised a fresh installation, repeat installation, conflicting configuration, invalid palette, theme change, disable, enable and uninstall in an isolated home.
- Verified the Arch package against its upstream SHA-256 digest and checked that it contains the CLI bundle. Ran the bundled CLI installer in an isolated home. The desktop already had Ardia, so the system-wide pacman installation was skipped.
- Applied the release binary on the desktop, confirmed the Omarchy hook and systemd user service, and verified all three existing profile backgrounds.
