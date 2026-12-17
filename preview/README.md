# Ardia 0.2.51 on Wayland

This experimental build changes the Rust desktop UI in **Ardia 0.2.51** and bundles a private Wayland client library for incoming file drags. The regular Omarchy sync installer leaves the browser package alone. There is no browser binary in this repository. See the [upstream source and licensing notes](https://github.com/ardia-browser/ardia/tree/v0.2.51#license) and the [Wayland license](wayland-LICENSE).

| Spacedock Dark | Catppuccin Latte |
| --- | --- |
| [![Settings in dark mode](settings-dark.png)](settings-dark.png) | [![Settings in light mode](settings-light.png)](settings-light.png) |

## What changes

- Drag files from a file manager across the sidebar to a website's drop zone or file input. Drop a local file on a tab row or a blank new tab to open it. The new tab accepts files even while the address suggestions are visible.
- Settings uses a theme's `card` color for the main canvas and `panel` for the navigation rail. Each surface keeps its original treatment when that role has its stock value. Category icons can still have their own colors.
- On Wayland, switching between two individual web pages in the same profile keeps the previous page visible behind an input shield while Chromium prepares the selected page. For an already loaded tab the patch waits for two consecutive placement checks after 40 ms, with a 300 ms limit.
- Restoring a sleeping tab can take longer. The preview gives the browser 160 ms to start the navigation, checks the initial document and load progress, and dims the previous page with a loading indicator after 300 ms. You can switch away at any time. A 15-second limit releases the view if loading stalls. At that point the browser's blank background may become visible.
- The previous page can keep running during the transition. After a short grace period, the compositor checks whether its surface is still mapped before deferring the hide again. Returning to the tab cancels its pending hide. Split panes, internal pages and profile changes are outside the visual hold.

These checks approximate when Chromium has painted the page. A late paint can still show through, and a slow page can keep the previous content on screen briefly under the selected tab's address.

### How file drops work

Ardia's Rust UI and Chromium share a Wayland display. On this build, Chromium owns the data device. When the pointer enters the sidebar, Chromium releases the offer because the sidebar belongs to GPUI. That can end the drag before the pointer ever reaches the page. See [Ardia issue #8807](https://github.com/ardia-browser/ardia/issues/8807) for the related UI problem.

The private client library keeps a rejected file offer alive while the pointer crosses an opted-in GPUI surface. Moving onto a website hands control back to Chromium's native drag handling. No script runs in the destination page. Leaving the UI without dropping releases the offer. Dropping on the UI requests the URI list and passes local paths to Ardia's existing file handlers. The Rust reader limits the list to 1 MiB and waits up to four seconds off the UI thread. These limits apply to the list of paths, regardless of file size.

This handles incoming drags offering `text/uri-list` and a copy action with Wayland data offers version 3 or newer. It does not add outbound dragging or force websites to accept files. The private library runs only inside this preview. It leaves the system Wayland libraries, the packaged browser and clipboard ownership unchanged.

## Using a local build

After [building and installing](#reproduce-the-build), save your work and quit Ardia completely. Open **Ardia Omarchy Preview** or run `~/.local/bin/ardia-omarchy-preview`. Both versions share your existing profile. Opening a second window leaves the running version in charge.

The separate Preview entry checks for Ardia 0.2.51 and stops after an upgrade. **Keep the system browser up to date.** This patch targets one release and carries no independent security updates. The preview is independent of the sync CLI's enable, disable and uninstall commands.

### Use the normal Ardia icon and Omarchy shortcut

This optional step assumes the Arch package and default XDG paths, a home directory without spaces and an existing preview installation from this checkout. It leaves system files and key bindings alone. When `omarchy-cmd-default-browser` prints `ardia.desktop`, the **Ardia** icon and Omarchy's **Super+Shift+B** and **Super+Shift+Enter** shortcuts all read the same entry.

```bash
(
  set -eu
  router="$HOME/.local/bin/ardia-omarchy-browser"
  desktop="$HOME/.local/share/applications/ardia.desktop"
  test -x "$HOME/.local/bin/ardia-omarchy-preview"
  test ! -e "$desktop" && test ! -L "$desktop" || exit 1
  grep -Fxq 'Exec=/usr/bin/ardia %U' /usr/share/applications/ardia.desktop
  ln -s ardia-omarchy-preview "$router"
  sed "s|^Exec=/usr/bin/ardia |Exec=$router |" /usr/share/applications/ardia.desktop > "$desktop"
  update-desktop-database "$HOME/.local/share/applications"
)
```

Links still go to an open stock session. Quit the whole application when ready and reopen **Ardia** normally. The regular entry falls back to `/usr/bin/ardia` if the system version changes or the preview files are missing. Direct calls to `/usr/bin/ardia` and the Ardia CLI stay unchanged.

To check the active build, run `readlink "/proc/$(cat ~/.local/share/ardia-gpui/ardia.lock)/exe"`. The patched executable lives under `~/.local/lib/ardia-omarchy-preview/0.2.51/`. To undo this optional step, remove only the override and symlink created above, then quit Ardia and reopen it.

```bash
rm "$HOME/.local/share/applications/ardia.desktop" "$HOME/.local/bin/ardia-omarchy-browser"
update-desktop-database "$HOME/.local/share/applications"
```

## Verification

### File drops

With Folio 0.8.7 and stock Ardia 0.2.51 on isolated Hyprland 0.57.2 and Sway sessions, dragging a file across the sidebar could end the drag before the page received it. With the preview, the page received trusted events and could read the expected file contents through both a JavaScript drop zone and a native file input. Hyprland checks covered 100% and 150% scaling, multiple files, a name containing spaces, Polish characters and `#`, a cancelled drag, a sidebar tab and a new tab with suggestions open.

To check your installation offline, open [drop-test.html](drop-test.html) from a local checkout. Drag a small file from your file manager through the sidebar onto the first target, then repeat on the native file input. Each target should show “Trusted event”, the file name, its size and “readable”. The page reads at most one byte per file and sends nothing. Open a new tab and drop the same file onto the suggestions to check opening a file instead.

### Tab switches and Settings

With two loaded local pages under headless Sway at 3812 × 2000 and 150% scaling, unmodified Ardia showed an intermediate solid color in 10 of 10 switches with sync enabled and 10 of 10 with it disabled. A sampled flash lasted 21–67 ms. The previous preview still showed a blue background for most of a delayed navigation after waking a tab.

The updated preview was tested at 1160 × 900 with 100% scaling and 3204 × 2000 with 150% scaling. At each size, 10 keyboard switches, 10 sidebar clicks and 10 CLI switches went directly from red to green or back in the sampled frames. After a burst of 19 rapid selections, the last selected page was visible and the previous page reported that it was hidden.

To test a cold switch, serve two solid-color pages over loopback with caching disabled. Open both, return to the first, put the second to sleep and confirm its state is `asleep`. Delay the second page's HTTP response, select it and sample a fixed pixel inside the content area until the destination color appears. Recreate the sleeping tab for each run.

- At both scales, the 2.5 s and 6 s delays showed the dimmed previous page followed by the destination without a sampled blue frame.
- With a 600 ms document delay and a separate 5 s image delay, the destination appeared after 711 ms at 100% scaling while the image was still loading.
- Switching to a third tab during a restore kept that tab visible when the delayed response arrived.

The focused Ardia UI suite passed 108 tests covering tab switches, Settings themes, panes and drop handling. The GPUI Wayland suite passed 81 tests, the Wayland library passed 26 test groups and the launcher passed two routing tests. In the previous Settings checks, three samples in Settings → General matched the expected colors for the navigation rail, main canvas and Language group for each of 59 local palettes.

These measurements come from a test compositor. Hardware, complex pages, extensions and input timing can produce different results.

## Reproduce the build

Start in this repository's root. Use the native Arch package for Ardia 0.2.51, the Rust toolchain for that checkout, Git, lld and the upstream Linux build dependencies. The Wayland build also uses curl, tar, xz, a C compiler, Meson, Ninja, pkgconf, libffi and Expat. The build reuses the installed Chromium engine. Review the [Ardia patch](ardia-0.2.51.patch), [Wayland patch](wayland-1.26.0.patch) and [launcher](launcher.rs) before running them.

```bash
set -eu
test "$(cat /usr/lib/ardia/VERSION)" = 0.2.51
src="$PWD/preview"
work=$(mktemp -d)
cd "$work"
curl --fail --location --proto '=https' --proto-redir '=https' \
  -o wayland-1.26.0.tar.xz \
  https://gitlab.freedesktop.org/wayland/wayland/-/releases/1.26.0/downloads/wayland-1.26.0.tar.xz
printf '%s  %s\n' 64176eaa46e4969903e286f8e5ef8331affc17fdf03ac9b58381d2b23162b7a3 \
  wayland-1.26.0.tar.xz | sha256sum -c -
tar -xf wayland-1.26.0.tar.xz
git -C wayland-1.26.0 apply "$src/wayland-1.26.0.patch"
meson setup wlbuild wayland-1.26.0 -Ddocumentation=false -Dtests=false --buildtype=release
meson compile -C wlbuild wayland-client

git clone --depth 1 --branch v0.2.51 https://github.com/ardia-browser/ardia.git "$work/ardia"
cd "$work/ardia"
test "$(git rev-parse HEAD)" = f42079655d356d2503d4176a6888d15741e8fd8f
git apply --check "$src/ardia-0.2.51.patch"
git apply "$src/ardia-0.2.51.patch"
export ARDIA_RELEASE_VERSION=0.2.51 CARGO_TARGET_DIR="$work/target"
export RUSTFLAGS="-Clink-arg=-fuse-ld=lld"
cargo test --locked -p gpui_linux --lib -- linux::wayland
cargo test --locked -p ardia-ui --lib -- switch_hold settings::theme settings::panes dropped_ new_tab_drop drop_on_new_tab
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_INCREMENTAL=false \
  CARGO_PROFILE_DEV_DEBUG_ASSERTIONS=false CARGO_PROFILE_DEV_OVERFLOW_CHECKS=false \
  cargo build --locked -p ardia-app-host
strip --strip-unneeded -o "$work/preview.so" "$work/target/debug/libardia_app_host.so"
rustc --edition 2024 --test "$src/launcher.rs" -o "$work/launcher-tests"
"$work/launcher-tests"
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
    libwayland-client.so.0) install -m755 "$work/wlbuild/src/libwayland-client.so.0" "$dir/libwayland-client.so.0" ;;
    *) ln -s "$file" "$dir/" ;;
  esac
done
install -m644 "$src/wayland-LICENSE" "$dir/wayland-LICENSE"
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

Undo the optional desktop override first if you enabled it. After quitting the preview, remove its desktop entry, launcher and versioned runtime to uninstall it. The temporary source checkout and target directory in `$work` can also be deleted. Keep the system Ardia package, user profile and theme files.
