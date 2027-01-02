#!/usr/bin/env bash
# Draws the 1280x640 social preview from its SVG.
set -euo pipefail
cd "$(dirname "$0")"
rsvg-convert -w 1280 -h 640 social-preview.svg -o social-preview.png
