#!/usr/bin/env bash
# Bootstrap the verified release. The Rust executable owns installation and removal.
set -euo pipefail

main() {
  local version=0.1.0
  local sha=de8b016cb0db4334c6a7db2169c795026feb891b384e5936c8ab9623056be8bd
  local artifact=ardia-omarchy-linux-x86_64
  local base="https://github.com/priard/ardia-omarchy/releases/download/v$version"
  local tool answer
  local -a missing=()
  [[ $EUID != 0 ]] || { echo 'Run as your desktop user, without sudo.' >&2; return 1; }
  [[ $(uname -sm) == 'Linux x86_64' ]] || { echo 'This build requires x86-64 Linux.' >&2; return 1; }
  for tool in omarchy systemctl pacman; do
    command -v "$tool" >/dev/null || { echo "Missing $tool. Run this on Omarchy." >&2; return 1; }
  done
  systemctl --user show --property=Version >/dev/null
  for tool in curl sha256sum tar gzip flock awk; do
    command -v "$tool" >/dev/null && continue
    case "$tool" in
      sha256sum) missing+=(coreutils) ;;
      flock) missing+=(util-linux) ;;
      awk) missing+=(gawk) ;;
      *) missing+=("$tool") ;;
    esac
  done
  if (( ${#missing[@]} )); then
    read -r -p "Install missing packages through Omarchy (${missing[*]})? [y/N] " answer </dev/tty
    [[ $answer == [yY] || $answer == yes ]] || return 1
    omarchy pkg add "${missing[@]}" </dev/tty
  fi
  tmp=$(mktemp -d)
  trap 'rm -rf -- "$tmp"' EXIT
  echo "Downloading ardia-omarchy v$version"
  curl -fsSL --proto '=https' --retry 2 -o "$tmp/$artifact" "$base/$artifact"
  (cd "$tmp" && printf '%s  %s\n' "$sha" "$artifact" | sha256sum --check -)
  chmod 755 "$tmp/$artifact"
  "$tmp/$artifact" install
}

main "$@"
