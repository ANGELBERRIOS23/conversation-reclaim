# Conversation Reclaim

[English](README.md) · [Notas de la versión](https://github.com/ANGELBERRIOS23/conversation-reclaim/releases/tag/v3.11.0-native.3)

Descubre cuánto espacio ocupan tus herramientas de IA. Revisa las cachés, el historial compactado y los archivos generados antes de decidir qué eliminar. El análisis se realiza en tu equipo.

## Descargar la edición en Rust

| Plataforma | Instalador | Instalación |
| --- | --- | --- |
| macOS 13 o posterior con Apple Silicon | [Descargar DMG · 911 KB](https://github.com/ANGELBERRIOS23/conversation-reclaim/releases/download/v3.11.0-native.3/Conversation-Reclaim-Rust-3.11.0-native.2-Apple-Silicon.dmg) | Arrastra **Conversation Reclaim Rust** a Aplicaciones. |
| Windows x64 | [Descargar instalador · 1,19 MB](https://github.com/ANGELBERRIOS23/conversation-reclaim/releases/download/v3.11.0-native.3/Conversation-Reclaim-Rust-3.11.0-native.3-Windows-x64-Setup.exe) | Ejecuta el instalador y abre la app desde Inicio. |

**Instalación manual.** En Mac, la versión 3.11.0-native.2 tiene firma local. En Windows, cierra la app antes de ejecutar el instalador de la versión 3.11.0-native.3, que está sin firmar.

## Capturas de la edición Rust

Las capturas muestran datos de ejemplo. Haz clic en una imagen para ampliarla.

| macOS · Modo claro | macOS · Modo oscuro |
| --- | --- |
| ![Limpieza en macOS con el espacio estimado por categoría](docs/screenshots/macos-rust-light.png) | ![Limpieza en macOS en modo oscuro](docs/screenshots/macos-rust-dark.png) |

| Windows · Modo claro | Windows · Modo oscuro |
| --- | --- |
| ![Limpieza por categoría en Windows](docs/screenshots/windows-rust-light.png) | ![Espacio recuperable en Windows en modo oscuro](docs/screenshots/windows-rust-dark.png) |

| Galería en macOS | Galería en Windows |
| --- | --- |
| ![Miniaturas de imágenes generadas en macOS](docs/screenshots/macos-rust-gallery.png) | ![Miniaturas de imágenes generadas en Windows](docs/screenshots/windows-rust-gallery.png) |

## Por qué migramos a Rust

Migramos la interfaz de escritorio y la herramienta de terminal a Rust para mejorar el rendimiento, reducir el tamaño de las descargas y mantener las reglas de limpieza en un solo lugar. Ambas comparten el motor que ya estaba escrito en Rust. La interfaz usa AppKit en macOS y Win32 en Windows. Los instaladores incluyen todo lo necesario para ejecutar la app y el CLI.

El DMG para Apple Silicon pasó de **6,25 MB a 911 KB**, un **85,4 % menos** que nuestra compilación local de la versión 3.10.0. El análisis de imágenes lee las conversaciones línea por línea. El análisis profundo se ejecuta a petición del usuario y la galería carga las miniaturas de la página visible.

> **Código anterior obsoleto (deprecated)** — Conservamos la aplicación React/Tauri y el CLI de Python (`reclaim.py`) por compatibilidad con instalaciones y scripts existentes. El desarrollo continúa en [la edición Rust](native/). El motor compartido, las integraciones y el manejo de archivos siguen en `src-tauri/src/`. [Documentación anterior](docs/legacy/LEEME.md)

## Primer análisis

1. En **Limpieza**, revisa la estimación por herramienta, incluidas Claude Code, Codex, OpenCode y Antigravity. Activa **Análisis profundo** para incluir imágenes de chats, borradores de Codex y versiones anteriores.
2. En **Imágenes** o **Archivos grandes**, haz clic en una miniatura para ampliarla. Marca los archivos que quieras enviar a la Papelera.
3. Para la limpieza por categorías, elige una carpeta de respaldo si quieres conservar los originales. Revisa la selección antes de confirmar. Esta operación puede borrar archivos de forma permanente y recortar el historial.

## Terminal

La aplicación y el CLI usan el mismo ejecutable. Para adaptar un script, consulta las opciones actualizadas con `--help`. Empieza con un análisis de solo lectura.

**macOS**

```sh
reclaim="/Applications/Conversation Reclaim Rust.app/Contents/MacOS/reclaim"
"$reclaim" scan --json
"$reclaim" scan --extras --older-than 30
```

**Windows PowerShell**

```powershell
$reclaim = "$env:LOCALAPPDATA\Programs\Conversation Reclaim Rust\reclaim.exe"
& $reclaim scan --json | Out-Host
```

`apply` requiere elegir categorías con `--only` y confirmar con `--yes`. La poda de bases de datos con `apply-db` también exige una carpeta de respaldo. Para usar `--to-trash`, indica las rutas exactas que aparecen en la lista. El script independiente de reparación de encabezados de Codex sigue usando Python.

## Desarrollo

```sh
cargo test --locked --manifest-path native/Cargo.toml
cargo build --release --locked --manifest-path native/Cargo.toml
```

[Compilar instaladores para macOS y Windows](native/README.md) · [Añadir una herramienta](docs/ADDING_A_HARNESS.md) · [Skill para agentes](skills/conversation-reclaim/SKILL.md) · [Licencia MIT](LICENSE)
