![Ardia for Omarchy — your desktop palette, in your browser](assets/cover.png)

# Ardia for Omarchy

Change your [Omarchy](https://omarchy.org/) theme and [Ardia](https://ardia.dev/) follows. The Rust CLI updates tabs, the command bar, Settings controls and profile backgrounds. It runs on theme changes and browser startup, then exits.

[Download v0.1.0](https://github.com/priard/ardia-omarchy/releases/tag/v0.1.0) · [Inspect the installer](install.sh) · [Changelog](CHANGELOG.md) · [Report a problem](https://github.com/priard/ardia-omarchy/issues)

## Quick install

Run this as your regular user in an **x86-64 Omarchy** terminal. The prebuilt version needs neither Rust nor Python.

```bash
curl -fsSL https://raw.githubusercontent.com/priard/ardia-omarchy/v0.1.0/install.sh | bash
```

The installer verifies the release binary against a pinned SHA-256 digest, checks Omarchy and your systemd user session, and confirms that Ardia and its CLI are installed. It keeps existing installations. If something is missing, it asks before installing packages.

- **Tools** — missing utilities are offered through `omarchy pkg add`. If curl itself is missing, run `omarchy pkg add curl` first.
- **Browser** — the installer can download the [official Ardia 0.2.51 Arch package](https://github.com/ardia-browser/ardia/releases/tag/v0.2.51), verify its pinned checksum and run `sudo pacman -U`. Pacman resolves its dependencies. Users with an existing Ardia package repository can install `ardia-bin` through that repository first.
- **CLI** — Ardia's bundled installer checks its archive and sets up the command for your account. It may also adjust your shell PATH and refresh editor skills.

Open Ardia. If it asks whether its CLI may control the browser, review the prompt. Profile sync needs that permission. **Ardia grants broad browser control** to the CLI. This integration calls only `profiles.list` and `profiles.setLook` on the running browser. It never requests tab contents, cookies or browsing history.

Now switch themes in Omarchy as usual. Check the installation at any time with `~/.local/bin/ardia-omarchy doctor`.

## What changes

| Spacedock Dark | Catppuccin Latte |
| --- | --- |
| [![Dark sidebar and new tab](assets/ardia-dark.png)](assets/ardia-dark.png) | [![Light sidebar and new tab](assets/ardia-light.png)](assets/ardia-light.png) |
| [![Dark Settings groups](assets/settings-dark.png)](assets/settings-dark.png) | [![Light Settings groups](assets/settings-light.png)](assets/settings-light.png) |

These are screenshots of Ardia 0.2.51 in an isolated Wayland session. Click to enlarge.

- **Browser UI** — 85 theme entries per appearance cover tabs, fields, buttons, popovers, selection, status colors and more. The active mode uses Omarchy's palette. The opposite mode gets a derived variant with the same accent, so a different Ardia appearance remains readable.
- **Profiles** — the sidebar inherits Omarchy's background on profiles with a stock look. Ardia adds its own tint. Manually edited backgrounds are preserved. Reset a profile to its stock look and run `ardia-omarchy sync` to include it again.
- **Settings** — cards, search, labels, selected navigation items, checkboxes and switches use theme colors. Ardia 0.2.51 has a [fixed outer canvas](https://github.com/ardia-browser/ardia/blob/v0.2.51/crates/ardia-ui/src/settings/panes.rs#L150-L156) and a separate sidebar material. In an isolated test, Ardia 0.2.52-nightly.5 also colored those two surfaces.

Websites keep their own styles. The integration leaves fonts, tab layout and the browser's appearance preference alone.

### Wayland file drops, tab flashes and Settings backgrounds

In Ardia 0.2.51, a file drag can end as soon as the pointer crosses the sidebar on its way to a website. The [optional Wayland preview](preview/README.md) keeps that drag active and supports opening local files on a new tab. It also keeps the outgoing page visible briefly during tab switches and applies the palette to both outer Settings surfaces.

The preview requires a separate browser UI build and a private copy of the Wayland client library. After installing it, you can [use the normal Ardia icon and Omarchy shortcut](preview/README.md#use-the-normal-ardia-icon-and-omarchy-shortcut). The quick installer installs only the theme integration.

## Commands

| Command | Effect |
| --- | --- |
| `ardia-omarchy doctor` | Check the theme, hook, startup watcher and CLI socket. |
| `ardia-omarchy sync` | Refresh the active generated theme. |
| `ardia-omarchy preview` | Print the theme JSON without writing any files. |
| `ardia-omarchy preview /path/to/colors.toml` | Render another palette without switching the desktop. |
| `ardia-omarchy disable` | Pause sync and restore managed backgrounds to their stock look. |
| `ardia-omarchy enable` | Select the generated theme and resume sync. |
| `ardia-omarchy uninstall` | Remove the binary, hook, service, watcher and generated theme. |

Keep Ardia open for removal so the CLI can restore managed profile backgrounds. If it was closed, launch it and repeat the uninstall command. Backups remain in `~/.local/state/ardia-omarchy/`. Ardia and its CLI stay installed.

## How it works

Omarchy runs `~/.config/omarchy/hooks/theme-set.d/ardia-sync` through Bash. This two-line hook starts the Rust binary, which reads `omarchy theme color --all` and validates changed output with `ardia theme check` before replacing the generated file. Overlapping calls are serialized. An invalid palette leaves the last good theme in place.

On Linux, Ardia 0.2.51's GUI and CLI can look in different directories. Two compatibility links point the GUI at the CLI's `config/config.json` and `config/themes/omarchy-sync.json` under `~/.config/ardia/`. The installer stops on conflicting files or a different active file theme. Back up your own theme and choose `ardia theme use none` first if you want to switch.

A systemd user path unit watches `~/.local/share/ardia-gpui/ArdiaControl.sock`. If you change themes while the browser is closed, Ardia reads the file on launch and the one-shot service updates eligible profiles. Profile IDs, base colors and the last background applied are kept locally to protect subsequent edits. [Ardia issue #10910](https://github.com/ardia-browser/ardia/issues/10910) proposes a file-based backdrop that would remove the need for browser control.

## Troubleshooting

| Symptom | Check |
| --- | --- |
| Sidebar still has its original color | Check CLI access in Ardia, then run `ardia-omarchy sync`. A custom profile background takes precedence. |
| Sync paused | Run `ardia theme list`. Selecting a different theme pauses automatic updates. |
| Browser was closed during a switch | Check `systemctl --user status ardia-omarchy.path` and `journalctl --user -u ardia-omarchy.service -n 20`. |
| Existing file or custom path detected | The installer targets default Linux paths under your home directory and the native browser under `/usr/lib/ardia`. Flatpak, AppImage and custom data directories are outside the installer’s scope. |

## Build and test

Use Rust 1.89 or newer on Omarchy. The executable embeds the hook and both systemd units.

```bash
git clone https://github.com/priard/ardia-omarchy.git
cd ardia-omarchy
cargo build --release --locked
./target/release/ardia-omarchy install
```

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
# On Omarchy with Ardia and its CLI installed
cargo test --locked -- --include-ignored --nocapture
```

The optional checks validate local palettes with the Ardia CLI and exercise the installation lifecycle in a temporary home directory with a simulated systemd manager. See [the v0.1.0 test report](TESTING.md) for the UI checks and their limits.

Independent community project. Ardia and Omarchy are separate projects.
