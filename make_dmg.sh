#!/bin/bash
# Genera el instalador build/Tinta-<versión>.dmg (arrastrar Tinta a Aplicaciones).
set -euo pipefail
cd "$(dirname "$0")"

./bundle.sh
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
STAGE=build/dmg
DMG="build/Tinta-$VERSION.dmg"

rm -rf "$STAGE" "$DMG"
mkdir -p "$STAGE"
cp -R build/Tinta.app "$STAGE/"
ln -s /Applications "$STAGE/Aplicaciones"

hdiutil create -volname "Tinta $VERSION" -srcfolder "$STAGE" -ov -format UDZO "$DMG" >/dev/null
rm -rf "$STAGE"
echo "Instalador: $DMG"
