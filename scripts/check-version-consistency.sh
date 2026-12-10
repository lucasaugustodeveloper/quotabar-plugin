#!/usr/bin/env bash
set -euo pipefail

root_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root_dir"

workspace_version="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)"
daemon_version="$(sed -n 's/^version\.workspace = true$/workspace/p; s/^version = "\([^"]*\)"$/\1/p' apps/desktop/src-tauri/Cargo.toml | head -n 1)"
desktop_version="$(python3 -c 'import json; print(json.load(open("apps/desktop/package.json"))["version"])')"
tauri_version="$(python3 -c 'import json; print(json.load(open("apps/desktop/src-tauri/tauri.conf.json"))["version"])')"
plugin_version="$(sed -n "s/^[[:space:]]*version: '\([^']*\)'.*/\1/p" plugins/xfce/meson.build | head -n 1)"
package_version="$(sed -n 's/^pkgver=//p' packaging/arch/PKGBUILD | head -n 1)"

declare -A versions=(
  [Cargo-workspace]="$workspace_version"
  [Tauri-Cargo]="$daemon_version"
  [desktop-package.json]="$desktop_version"
  [Tauri-config]="$tauri_version"
  [XFCE-plugin]="$plugin_version"
  [Arch-PKGBUILD]="$package_version"
)

for component in "${!versions[@]}"; do
  if [[ -z "${versions[$component]}" || "${versions[$component]}" != "$workspace_version" ]]; then
    printf 'Version mismatch: %s=%s, workspace=%s\n' "$component" "${versions[$component]}" "$workspace_version" >&2
    exit 1
  fi
done

printf 'All release components use version %s.\n' "$workspace_version"
