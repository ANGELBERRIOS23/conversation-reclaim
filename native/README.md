# Conversation Reclaim Rust para macOS y Windows

Esta edición usa un único ejecutable de Rust. La interfaz utiliza AppKit en macOS y Win32 en Windows. La aplicación y el CLI comparten el motor de limpieza. El código de las 14 categorías se compila desde `src-tauri/src`. En macOS se utiliza SQLite del sistema y en Windows se incluye en el ejecutable. Puedes usar la app sin instalar Python, Node.js ni Rust.

### Migración a Rust

La interfaz de React/Tauri y el CLI de Python están obsoletos. Se conservan por compatibilidad con instalaciones y scripts existentes. La app y el CLI actuales comparten un motor de Rust. Las funciones de análisis profundo se ejecutan al pedirlas para reducir el trabajo del análisis inicial.

Para migrar un script, consulta `reclaim --help`. La sintaxis de confirmación, la selección de categorías y el formato de los respaldos cambiaron. El ejecutable de Rust abre la interfaz gráfica cuando se inicia sin argumentos. Usa `scan` para analizar desde la terminal.

### Instalación

En **macOS**, abre el DMG y arrastra **Conversation Reclaim Rust** a **Aplicaciones**. La edición nativa tiene su propio identificador y puede convivir con Conversation Reclaim 3.10.0. El paquete local tiene firma ad hoc y se actualiza instalando una nueva compilación. La versión mínima configurada es macOS 13.

En **Windows x64**, abre el instalador y sigue el asistente. Encontrarás **Conversation Reclaim Rust** en el menú Inicio. El instalador utiliza la carpeta de programas de tu usuario y registra el desinstalador en Aplicaciones instaladas.

En **Imágenes**, haz clic en una miniatura para verla ampliada. Puedes navegar con **Anterior** y **Siguiente**. Usa las casillas para elegir qué mover a la Papelera. **Archivos grandes** también muestra miniaturas para imágenes. Los formatos disponibles dependen de los códecs del sistema.

La app empieza con un análisis de solo lectura. Activa **Análisis profundo** para incluir imágenes incrustadas en chats, borradores de Codex y versiones anteriores. La antigüedad se aplica a las categorías que usan fecha de modificación. Las cifras son estimaciones. En particular, dos categorías pueden coincidir en un chat y los archivos comprimidos pueden ocupar menos que las imágenes que contienen.

Elige **Respaldo** si quieres conservar los originales de la limpieza por categorías. Sin esa opción, la limpieza confirmada elimina archivos o recorta conversaciones de forma permanente. Las tres listas de Codex envían a la Papelera únicamente los elementos que selecciones. El espacio de la Papelera se recupera al vaciarla.

### Terminal

En Windows puedes consultar los comandos desde PowerShell.

```powershell
$reclaim = "$env:LOCALAPPDATA\Programs\Conversation Reclaim Rust\reclaim.exe"
& $reclaim --help | Out-Host
& $reclaim scan --json | Out-Host
```

En macOS puedes definir el comando en la sesión actual de Terminal.

```sh
reclaim="/Applications/Conversation Reclaim Rust.app/Contents/MacOS/reclaim"
"$reclaim" --help
"$reclaim" scan --json
"$reclaim" scan --extras --older-than 30
"$reclaim" outputs --no-copies
"$reclaim" generated
"$reclaim" orphans
"$reclaim" skills
```

- `apply` exige `--only` con las claves del análisis, separadas por comas, y `--yes`. Elige una carpeta existente con `--backup-dir`. El registro se guarda en `~/.conversation-reclaim/`. `--trash` envía archivos descartados a la Papelera y exige respaldo para reescrituras.
- Las listas aceptan `--reveal N` y `--open N`. Para enviar a la Papelera usa `--to-trash` con las rutas absolutas exactas de la lista y `--yes`.
- `apply-db` funciona desde Terminal con la aplicación correspondiente cerrada. Requiere `--backup-dir` y `--yes`. OpenCode es el valor predeterminado. `--drop-v1-copy` verifica el contenido de las sesiones migradas. `--only antigravity` selecciona las bases de Antigravity.
- `restore --backup-dir CARPETA_DEL_RESPALDO` muestra las rutas del respaldo y de los originales para restaurarlos manualmente. Para una sesión de Codex con imágenes, revisa también la posición de lectura guardada en SQLite.
- El cierre asistido de OpenCode pertenece al CLI obsoleto. La herramienta de reparación de encabezados de Codex sigue siendo un script independiente de Python.

### Compilación local

Con Rust estable, Cargo y las herramientas de línea de comandos de Xcode, ejecuta desde la raíz de las fuentes lo siguiente.

```sh
cargo test --manifest-path native/Cargo.toml --locked
bash native/package-macos.sh
```

El instalador para la arquitectura del Mac y el binario `reclaim` quedan en `native/target/release/`.

Para generar el instalador de Windows x64 desde Bash, instala el destino de Rust `x86_64-pc-windows-gnu`, MinGW-w64 con `windres` y NSIS 3. Con las herramientas en el PATH, ejecuta `bash native/package-windows.sh`. La carpeta `native/target/x86_64-pc-windows-gnu/release/` contendrá el instalador y el ejecutable.
