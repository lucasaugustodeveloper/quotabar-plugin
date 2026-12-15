#!/usr/bin/env bash
set -euo pipefail

if [[ $# != 1 || ! -f "$1" || "$1" != *.pkg.tar.zst ]]; then
  echo "Usage: bash scripts/smoke-arch-cli.sh /path/to/quotabar.pkg.tar.zst" >&2
  exit 2
fi
if ! command -v docker >/dev/null 2>&1; then
  echo "Docker is required to run the Arch package smoke test." >&2
  exit 1
fi

package="$(realpath -- "$1")"
if [[ "$package" == *,* ]]; then
  echo "Move the package to a path without commas before running this test." >&2
  exit 2
fi

docker run --rm --init --interactive --platform linux/amd64 \
  --mount "type=bind,source=$package,target=/tmp/quotabar.pkg.tar.zst,readonly" \
  archlinux:base bash -se <<'CONTAINER'
pacman -Syu --noconfirm
pacman -U --noconfirm /tmp/quotabar.pkg.tar.zst
pacman -Q quotabar
useradd --create-home quotabar-test
install -d -m 0700 -o quotabar-test /run/quotabar-test

runuser -u quotabar-test -- env XDG_RUNTIME_DIR=/run/quotabar-test bash -se <<'SMOKE'
pid=
stop_daemon() {
  if [[ -n "$pid" ]]; then
    kill -TERM "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    pid=
  fi
}
trap stop_daemon EXIT

expect_unavailable() {
  local rc=0
  quotabar-cli status || rc=$?
  if [[ "$rc" != 1 ]]; then
    echo "Expected exit 1 with the daemon stopped; got $rc." >&2
    return 1
  fi
}

start_and_check_status() {
  local output i
  quotabar-daemon &
  pid=$!
  for ((i = 0; i < 30; i++)); do
    if output="$(quotabar-cli status 2>/dev/null)" &&
       [[ "$output" == "QuotaBar status"* ]]; then
      printf '%s\n' "$output"
      return 0
    fi
    if ! kill -0 "$pid" 2>/dev/null; then
      echo "QuotaBar daemon exited before replying." >&2
      return 1
    fi
    sleep 1
  done
  echo "QuotaBar CLI did not receive a valid status from the daemon." >&2
  return 1
}

expect_unavailable
start_and_check_status
refresh="$(quotabar-cli refresh)"
[[ "$refresh" == "Refresh requested." ]]
stop_daemon
expect_unavailable
start_and_check_status
echo "Arch CLI smoke test passed (no Codex credentials or XFCE session)."
SMOKE
CONTAINER
