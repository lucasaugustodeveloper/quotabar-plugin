#!/bin/sh
set -eu

binary="${TMPDIR:-/tmp}/quotabar-t01-xfce-abi"
trap 'rm -f "$binary"' EXIT

cc -std=c11 -Wall -Wextra -Werror \
  $(pkg-config --cflags gtk+-3.0 libxfce4panel-2.0) \
  "$(dirname "$0")/t01_xfce_abi.c" \
  $(pkg-config --libs gtk+-3.0 libxfce4panel-2.0) \
  -o "$binary"

"$binary"
