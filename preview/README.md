# Ardia 0.2.51 on Wayland

This experimental source patch changes the Rust desktop UI in **Ardia 0.2.51**. The regular Omarchy sync installer leaves the browser package alone. There is no browser binary in this repository. See the [upstream source and licensing notes](https://github.com/ardia-browser/ardia/tree/v0.2.51#license).

| Spacedock Dark | Catppuccin Latte |
| --- | --- |
| [![Settings in dark mode](settings-dark.png)](settings-dark.png) | [![Settings in light mode](settings-light.png)](settings-light.png) |

## What changes

- Settings uses a theme's `card` color for the main canvas and `panel` for the navigation rail. Each surface keeps its original treatment when that role has its stock value. Category icons can still have their own colors.
- On Wayland, a switch between two individual pages in the same profile keeps the previous page visible behind an input shield while Chromium prepares the selected page. The preview waits for two consecutive ready checks after 40 ms. The hold expires after 300 ms. The outgoing page is scheduled to become hidden after 400 ms and may keep running during that interval. Returning to it cancels the pending hide.
- The readiness check uses the compositor's placement signal. It cannot guarantee that a slow page has finished drawing. The tradeoff is that the previous page can stay visible briefly after selecting another tab. Split panes, internal pages and profile changes are outside the visual hold.

## Using a local build

Quit Ardia completely before starting **Ardia Omarchy Preview** or running `~/.local/bin/ardia-omarchy-preview`. Both launchers use the same browser data by default. A browser already running can handle a second launch with its existing UI. To switch back, quit the preview and open Ardia normally.

The launcher checks the installed version and stops after an upgrade. **Keep the system browser up to date.** This patch targets one release and carries no independent security updates. Use the official app for other versions. The preview is independent of the sync CLI's enable, disable and uninstall commands.

## Verification

The repro used two already loaded local HTML files with solid red and green backgrounds under headless Sway. At 3812 × 2000 and 150% scaling, unmodified Ardia showed an intermediate solid color in 10 of 10 switches with sync enabled and 10 of 10 with it disabled. A sampled flash lasted 21–67 ms on these pages. The one-second pause reported on a real desktop could not be reproduced in this setup.

The preview was tested at 1160 × 900 with 100% scaling and 3812 × 2000 with 150% scaling. At each size, 10 keyboard switches, 10 sidebar clicks and 10 CLI switches went directly from one page color to the other in the sampled frames. A visibility-change listener confirmed the previous page became hidden. These are screen samples from a test compositor. Hardware, complex pages, extensions and fast repeated input can produce different results.

For each of 59 local palettes, three samples in Settings → General matched the expected colors for the navigation rail, main canvas and Language group. Ardia 0.2.52-nightly.5 also colored the outer surfaces in a separate Spacedock Dark check, but still flashed when switching pages.

The focused Ardia UI suite passed 41 tests covering tab switches, Settings themes and panes. After a burst of 19 rapid selections, the last selected page was visible and the previous page reported that it was hidden.

## Reproduce the build

Start in this repository's root. Use the native Arch package for Ardia 0.2.51, the Rust toolchain for that checkout, Git, lld and the upstream Linux build dependencies. The build reuses the installed Chromium engine. Review the [patch](ardia-0.2.51.patch) and [launcher](launcher.rs) before running them.

```bash
set -eu
test "$(cat /usr/lib/ardia/VERSION)" = 0.2.51
src="$PWD/preview"
work=$(mktemp -d)
git clone --depth 1 --branch v0.2.51 https://github.com/ardia-browser/ardia.git "$work/ardia"
cd "$work/ardia"
test "$(git rev-parse HEAD)" = f42079655d356d2503d4176a6888d15741e8fd8f
git apply --check "$src/ardia-0.2.51.patch"
git apply "$src/ardia-0.2.51.patch"
export ARDIA_RELEASE_VERSION=0.2.51 CARGO_TARGET_DIR="$work/target"
export RUSTFLAGS="-Clink-arg=-fuse-ld=lld"
cargo test --locked -p ardia-ui --lib -- switch_hold settings::theme settings::panes
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_INCREMENTAL=false \
  CARGO_PROFILE_DEV_DEBUG_ASSERTIONS=false CARGO_PROFILE_DEV_OVERFLOW_CHECKS=false \
  cargo build --locked -p ardia-app-host
strip --strip-unneeded -o "$work/preview.so" "$work/target/debug/libardia_app_host.so"
rustc --edition 2024 -O -C strip=symbols "$src/launcher.rs" -o "$work/launcher"
```

Continue in the same shell for a per-user installation. The commands below create a separate launcher and keep the original browser as the default. They stop if the preview already exists.

```bash
dir="$HOME/.local/lib/ardia-omarchy-preview/0.2.51"
launcher="$HOME/.local/bin/ardia-omarchy-preview"
entry="$HOME/.local/share/applications/ardia-omarchy-preview.desktop"
for f in "$dir" "$launcher" "$entry"; do
  test ! -e "$f" && test ! -L "$f" || exit 1
done
mkdir -p "$dir" "$HOME/.local/bin" "$HOME/.local/share/applications"
for file in /usr/lib/ardia/*; do
  case "${file##*/}" in
    ardia|ardia-launch) cp --reflink=auto "$file" "$dir/" ;;
    libardia_app.so) install -m755 "$work/preview.so" "$dir/libardia_app.so" ;;
    *) ln -s "$file" "$dir/" ;;
  esac
done
install -m755 "$work/launcher" "$launcher"
cat > "$entry" <<END
[Desktop Entry]
Type=Application
Name=Ardia Omarchy Preview
Exec=$launcher
Icon=ardia
Terminal=false
Categories=Network;WebBrowser;
StartupWMClass=ardia
END
```

After quitting the preview, remove its desktop entry, launcher and versioned runtime to uninstall it. The temporary source checkout and target directory in `$work` can also be deleted. Keep the system Ardia package, user profile and theme files.
