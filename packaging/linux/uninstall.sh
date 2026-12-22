#!/usr/bin/env bash
set -euo pipefail

if [ "$(id -u)" -ne 0 ] && [ -f "/usr/local/bin/zaslop" ] && command -v sudo >/dev/null 2>&1; then
    exec sudo bash "$0" "$@"
fi

rm -f /usr/local/bin/zaslop \
      /usr/local/share/applications/zaslop.desktop \
      /usr/local/share/icons/hicolor/256x256/apps/zaslop.png \
      "$HOME/.local/bin/zaslop" \
      "$HOME/.local/share/applications/zaslop.desktop" \
      "$HOME/.local/share/icons/hicolor/256x256/apps/zaslop.png"

echo "Đã gỡ cài đặt Zaslop."
