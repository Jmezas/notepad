#!/bin/bash
# Compila en release y genera build/Tinta.app.
# BIN=ruta usa un binario ya compilado (p. ej. universal, en CI).
set -euo pipefail
cd "$(dirname "$0")"
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
if [ -z "${BIN:-}" ]; then
  cargo build --release
  BIN=target/release/tinta
fi
APP=build/Tinta.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/Tinta"
cp Resources/Tinta.icns "$APP/Contents/Resources/Tinta.icns"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Tinta</string>
<key>CFBundleDisplayName</key><string>Tinta</string>
<key>CFBundleIconFile</key><string>Tinta</string>
<key>CFBundleExecutable</key><string>Tinta</string>
<key>CFBundleIdentifier</key><string>dev.tinta.editor</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$VERSION</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSPrincipalClass</key><string>NSApplication</string>
</dict></plist>
PLIST
codesign --force --sign - "$APP"
echo "Listo: $APP"
