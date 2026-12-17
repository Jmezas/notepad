# Tinta

Editor de texto y código para Windows, macOS y Linux, escrito en Rust.

## Instalar

**macOS y Linux** (en una terminal):

```sh
curl -fsSL https://raw.githubusercontent.com/__REPO__/main/install.sh | sh
```

**Windows** (en PowerShell):

```powershell
irm https://raw.githubusercontent.com/__REPO__/main/install.ps1 | iex
```

También puedes descargar el instalador a mano desde
[Releases](https://github.com/__REPO__/releases/latest):

| Sistema | Archivo |
| --- | --- |
| Windows | `Tinta-windows-setup.exe` (o `Tinta-windows-portable.zip`, sin instalar) |
| macOS (Apple Silicon e Intel) | `Tinta-macos.dmg` |
| Linux (Debian/Ubuntu) | `tinta-linux-amd64.deb` |
| Linux (otras distribuciones) | `tinta-linux-x86_64.tar.gz` |

En macOS la app no está firmada por Apple. Si descargas el `.dmg` desde el navegador, abre Tinta la
primera vez con clic derecho → **Abrir**. El script de instalación no necesita este paso.

## Compilar desde el código

```sh
cargo build --release
```
