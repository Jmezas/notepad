#!/bin/sh
# Instala la última versión de Tinta en macOS o Linux (x86_64) sin clonar el repositorio:
#   curl -fsSL https://raw.githubusercontent.com/Jmezas/notepad/HEAD/install.sh | sh
set -eu

REPO="${TINTA_REPO:-Jmezas/notepad}"
URL="https://github.com/$REPO/releases/latest/download"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

case "$(uname -s)" in
Darwin)
    echo "Descargando Tinta para macOS…"
    curl -fL --progress-bar "$URL/Tinta-macos.zip" -o "$tmp/tinta.zip"
    ditto -x -k "$tmp/tinta.zip" "$tmp"
    dest=/Applications
    [ -w "$dest" ] || dest="$HOME/Applications"
    mkdir -p "$dest"
    rm -rf "$dest/Tinta.app"
    mv "$tmp/Tinta.app" "$dest/"
    xattr -dr com.apple.quarantine "$dest/Tinta.app" 2>/dev/null || true
    echo "Listo: $dest/Tinta.app"
    ;;
Linux)
    if [ "$(uname -m)" != "x86_64" ]; then
        echo "Por ahora solo hay versión para Linux x86_64." >&2
        exit 1
    fi
    echo "Descargando Tinta para Linux…"
    curl -fL --progress-bar "$URL/tinta-linux-x86_64.tar.gz" -o "$tmp/tinta.tar.gz"
    tar -xzf "$tmp/tinta.tar.gz" -C "$tmp"
    bin="$HOME/.local/bin"
    share="${XDG_DATA_HOME:-$HOME/.local/share}"
    mkdir -p "$bin" "$share/applications" "$share/icons/hicolor/256x256/apps"
    cp "$tmp/tinta/tinta" "$bin/tinta"
    chmod 755 "$bin/tinta"
    sed "s|^Exec=.*|Exec=$bin/tinta %F|" "$tmp/tinta/tinta.desktop" > "$share/applications/tinta.desktop"
    cp "$tmp/tinta/tinta.png" "$share/icons/hicolor/256x256/apps/tinta.png"
    update-desktop-database "$share/applications" 2>/dev/null || true
    echo "Listo: Tinta está en el menú de aplicaciones (y en $bin/tinta)."
    ;;
*)
    echo "Sistema no soportado. En Windows usa install.ps1." >&2
    exit 1
    ;;
esac
