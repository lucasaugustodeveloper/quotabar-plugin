#!/usr/bin/env bash
set -euo pipefail

root_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
"$root_dir/scripts/check-version-consistency.sh"

if [[ "$(uname -m)" != "x86_64" ]]; then
  printf 'QuotaBar Arch packages currently target x86_64; found %s.\n' "$(uname -m)" >&2
  exit 2
fi

source_archive="$(mktemp /tmp/quotabar-local-source-XXXXXX.tar.gz)"
trap 'rm -f "$source_archive"' EXIT
tar --sort=name --mtime='@0' --owner=0 --group=0 --numeric-owner \
  --exclude-vcs --exclude=target --exclude=node_modules --exclude=dist --exclude=build \
  --exclude='./packaging/arch/src' --exclude='./packaging/arch/pkg' \
  --exclude='./packaging/arch/*.pkg.tar.zst' \
  --exclude='./packaging/arch/quotabar-local-*.tar.gz' \
  --transform='s,^,quotabar-plugin/,' -C "$root_dir" -cf - . | gzip -n > "$source_archive"
export QUOTABAR_LOCAL_ARCHIVE="$source_archive"

cd "$root_dir/packaging/arch"
makepkg --force --cleanbuild --clean --syncdeps --noconfirm
