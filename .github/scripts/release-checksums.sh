#!/usr/bin/env bash
# Provenance: CamCraft release workflow contract (#125, #5844).
# Checks that at least one platform asset exists in dist/ and writes + verifies dist/SHA256SUMS.txt.
set -euo pipefail

cd dist
shopt -s nullglob
assets=(*.zip *-setup.exe *.tar.gz *.deb *.rpm *.dmg *.AppImage *.snap *.flatpak *.pkg.tar.zst)
if [ ${#assets[@]} -eq 0 ]; then
  echo "::error::no platform built an asset - nothing to publish"
  exit 1
fi
printf '%s\n' "${assets[@]}"
sha256sum "${assets[@]}" > SHA256SUMS.txt
sha256sum -c SHA256SUMS.txt
