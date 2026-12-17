#!/bin/bash
# Compila en release y genera build/Bloc.app
set -euo pipefail
cd "$(dirname "$0")"
source "$HOME/.cargo/env"
cargo build --release
APP=build/Bloc.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS"
cp target/release/bloc "$APP/Contents/MacOS/Bloc"
cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Bloc</string>
<key>CFBundleExecutable</key><string>Bloc</string>
<key>CFBundleIdentifier</key><string>dev.bloc.editor</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSPrincipalClass</key><string>NSApplication</string>
<key>CFBundleDocumentTypes</key><array><dict>
  <key>CFBundleTypeName</key><string>Texto</string>
  <key>CFBundleTypeRole</key><string>Editor</string>
  <key>LSHandlerRank</key><string>Alternate</string>
  <key>LSItemContentTypes</key><array><string>public.text</string><string>public.data</string></array>
</dict></array>
</dict></plist>
PLIST
codesign --force --sign - "$APP"
echo "Listo: $APP"
