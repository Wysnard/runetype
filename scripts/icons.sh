#!/usr/bin/env bash
# Redraws the PNG icons the desktop app embeds from their SVG sources in assets/icon.
# Run it after changing either SVG. Needs `rsvg-convert` (librsvg).
set -euo pipefail
cd "$(dirname "$0")/../assets/icon"
rsvg-convert -w 512 icon.svg -o icon.png
rsvg-convert -w 512 icon-macos.svg -o icon-macos.png
