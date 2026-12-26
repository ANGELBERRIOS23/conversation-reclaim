# Conversation Reclaim Rust para macOS

Esta edición usa un único ejecutable de Rust. La ventana utiliza AppKit y el CLI comparte el motor de limpieza. El código de las 14 categorías se compila desde `src-tauri/src`. El binario utiliza SQLite del sistema y puede ejecutarse sin instalar Python, Node.js ni Rust.

### Instalación

Abre el DMG y arrastra **Conversation Reclaim Rust** a **Aplicaciones**. La edición nativa tiene su propio identificador y puede convivir con Conversation Reclaim 3.10.0. El paquete local tiene firma ad hoc y se actualiza instalando una nueva compilación. La versión mínima configurada es macOS 13.

La app empieza con un análisis de solo lectura. Activa **Análisis profundo** para incluir imágenes incrustadas en chats, borradores de Codex y versiones anteriores. La antigüedad se aplica a las categorías que usan fecha de modificación. Las cifras son estimaciones. En particular, dos categorías pueden coincidir en un chat y los archivos comprimidos pueden ocupar menos que las imágenes que contienen.

Elige **Respaldo** si quieres conservar los originales de la limpieza por categorías. Sin esa opción, la limpieza confirmada elimina archivos o recorta conversaciones de forma permanente. Las tres listas de Codex envían a la Papelera únicamente los elementos que selecciones. El espacio de la Papelera se recupera al vaciarla.

### Terminal

Tras instalar, puedes definir el comando en la sesión actual de Terminal.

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
- La CLI de Python del proyecto original sigue disponible para los flujos anteriores, incluidos el cierre asistido de OpenCode y la herramienta independiente de reparación de encabezados de Codex.

### Compilación local

Con Rust estable, Cargo y las herramientas de línea de comandos de Xcode, ejecuta desde la raíz de las fuentes lo siguiente.

```sh
cargo test --manifest-path native/Cargo.toml --locked
bash native/package-macos.sh
```

El instalador para la arquitectura del Mac y el binario `reclaim` quedan en `native/target/release/`.
