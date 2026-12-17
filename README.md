# Tinta

Editor de texto y código rápido y ligero para **Windows, macOS y Linux**. Escrito en Rust, con una sola base de código y sin navegador embebido.

[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-blue.svg)](LICENSE)
[![Última versión](https://img.shields.io/github/v/release/Jmezas/notepad?label=versi%C3%B3n)](https://github.com/Jmezas/notepad/releases/latest)

## Instalación

### macOS y Linux

```sh
curl -fsSL https://raw.githubusercontent.com/Jmezas/notepad/HEAD/install.sh | sh
```

- **macOS**: instala `Tinta.app` en `/Applications` (o `~/Applications` si no hay permiso).
- **Linux (x86_64)**: instala en `~/.local/bin/tinta` y añade Tinta al menú de aplicaciones.

### Windows

En PowerShell:

```powershell
irm https://raw.githubusercontent.com/Jmezas/notepad/HEAD/install.ps1 | iex
```

Instala para tu usuario, sin permisos de administrador, y añade Tinta al menú Inicio.

### Descarga manual

Todos los instaladores están en [Releases](https://github.com/Jmezas/notepad/releases/latest):

| Sistema | Archivo |
| --- | --- |
| Windows | `Tinta-windows-setup.exe` (o `Tinta-windows-portable.zip`, sin instalar) |
| macOS (Apple Silicon e Intel) | `Tinta-macos.dmg` o `Tinta-macos.zip` |
| Linux (Debian/Ubuntu) | `tinta-linux-amd64.deb` |
| Linux (otras distribuciones) | `tinta-linux-x86_64.tar.gz` |

> **macOS:** la app no está firmada por Apple. Si descargas el `.dmg` desde el navegador, abre Tinta la primera vez con clic derecho → **Abrir**. El script de instalación no necesita este paso.
>
> **Windows:** SmartScreen puede avisar por lo mismo. Elige **Más información → Ejecutar de todas formas**.

## Funciones

- **Pestañas** y sesión automática: al cerrar no pregunta y recupera tus documentos (incluso los sin guardar) al abrir.
- **Resaltado de sintaxis** para más de 30 lenguajes, con detección por extensión.
- **Buscar y reemplazar** con expresiones regulares, palabra completa y mayúsculas; **buscar en archivos** de una carpeta.
- **Codificaciones** UTF-8, UTF-16 LE/BE, Windows-1252 y Mac Roman, con detección automática; fin de línea LF, CRLF o CR.
- **Operaciones de línea**: duplicar, eliminar, mover, unir, ordenar, quitar duplicadas y vacías, espacios y tabulaciones.
- **Edición**: comentar/descomentar, sangría, mayúsculas/minúsculas, autocompletar palabra, ir a línea, zoom, ajuste de línea.
- **Herramientas**: Base64, codificación URL y hashes MD5, SHA-1, SHA-256 y SHA-512.
- **Macros**: graba y reproduce secuencias de edición.
- Modo **claro y oscuro** según el sistema. Arrastra archivos a la ventana para abrirlos.

## Atajos

`Cmd` en macOS, `Ctrl` en Windows y Linux.

| Acción | Atajo |
| --- | --- |
| Nuevo / Abrir / Guardar | `Cmd+N` / `Cmd+O` / `Cmd+S` |
| Guardar como / Guardar todo | `Cmd+Shift+S` / `Cmd+Alt+S` |
| Cerrar pestaña | `Cmd+W` |
| Buscar / Reemplazar | `Cmd+F` / `Cmd+Alt+F` |
| Siguiente / Anterior | `Cmd+G` / `Cmd+Shift+G` (o `F3` / `Shift+F3`) |
| Buscar en archivos | `Cmd+Shift+F` |
| Ir a la línea | `Cmd+L` |
| Duplicar / Eliminar línea | `Cmd+D` / `Cmd+Shift+K` |
| Mover línea | `Alt+↑` / `Alt+↓` |
| Comentar | `Cmd+/` |
| Sangría | `Cmd+]` / `Cmd+[` |
| Autocompletar | `Ctrl+Espacio` |
| Cambiar pestaña | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| Zoom | `Cmd+=` / `Cmd+-` / `Cmd+0` |
| Grabar / Reproducir macro | `Cmd+Shift+R` / `Cmd+Shift+P` |

## Compilar desde el código

Necesitas [Rust](https://rustup.rs). En Linux instala antes `pkg-config`, `libxkbcommon-dev` y `libwayland-dev`.

```sh
git clone https://github.com/Jmezas/notepad.git
cd notepad
cargo run --release
```

Para generar el instalador de macOS: `./make_dmg.sh`.

## Publicar una versión

Sube una etiqueta y GitHub Actions compila y publica los instaladores de los tres sistemas:

```sh
git tag v0.2.0
git push origin v0.2.0
```

## Licencia

[MIT](LICENSE)
