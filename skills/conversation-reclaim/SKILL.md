---
name: conversation-reclaim
description: >-
  Escanea y libera espacio acumulado por conversaciones de Claude Code, Codex,
  OpenCode y Antigravity/Gemini. Recorta contenido anterior a la
  última compactación donde el formato lo permita, elimina caches, browser recordings,
  medios temporales opcionales y sidechains cerrados de Claude, ofrece respaldo opcional y registra cambios. Usar cuando
  el usuario pida limpiar conversaciones, liberar espacio de agentes, revisar
  cuánto ocupan, eliminar compactaciones anteriores o encontrar skills duplicadas.
---

# conversation-reclaim

La edición actual utiliza Rust. La aplicación React/Tauri y el CLI de
Python están obsoletos. Usar el ejecutable de la app o el que se compiló
desde `native/Cargo.toml` y consultar `--help` para comprobar los argumentos.

- macOS · `/Applications/Conversation Reclaim Rust.app/Contents/MacOS/reclaim`
- Windows · `%LOCALAPPDATA%\Programs\Conversation Reclaim Rust\reclaim.exe`

## Flujo obligatorio

1. Ejecutar el análisis de solo lectura de la CLI elegida y mostrar lo recuperable.
2. Explicar las categorías que se eliminarán. En particular:
   - `browser_recordings` son capturas ya consumidas por Antigravity; no se
     reutilizan. Se incluyen al elegir la categoría de Antigravity.
   - Solo los sidechains cerrados de Claude son candidatos de limpieza.
     Los rollouts de Codex, incluidos los de subagentes, se conservan.
   - OpenCode elimina todos sus snapshots locales, además de tool-output/logs.
   - Los adjuntos temporales son opcionales: solo `codex-clipboard-*` y
     `tempmediaStorage` de más de siete días. Avisar que una vista previa
     antigua puede desaparecer; preservar archivos recientes o abiertos.
   - La limpieza no cambia facturación, cargos ni uso remoto. Sí puede reducir
     el historial que herramientas como ccusage calculan desde logs locales;
     sugerir exportarlo antes si esas métricas importan.
3. Aplicar solo después de que el usuario autorice la limpieza. Ofrecer
   `--backup-dir`; es opcional para `apply` y obligatorio para `apply-db`.
4. Reportar la ruta del manifiesto y, si existe, del respaldo.
5. Verificar JSONL/SQLite y pedir al usuario reanudar una conversación reciente.

## Comandos de Rust

Usar la ruta del ejecutable en lugar de `reclaim` si hace falta.

| Comando | Acción |
|---|---|
| `reclaim scan --json` | Análisis inicial de solo lectura. Ejecutar primero. |
| `reclaim scan --extras --older-than 30 --json` | Incluye imágenes de chat, borradores y versiones viejas. |
| `reclaim skills --json` | Lista skills y duplicados. |
| `reclaim outputs --json` | Lista los archivos entregados por Codex. |
| `reclaim generated --json` | Lista las imágenes generadas y sus copias. |
| `reclaim orphans --json` | Lista carpetas de chats eliminados. |
| `reclaim apply --only CLAVES --backup-dir CARPETA --yes` | Aplicar solo las categorías autorizadas, con claves separadas por comas. |
| `reclaim apply-db --only opencode --backup-dir CARPETA --yes` | Podar la base de OpenCode con la aplicación y el servicio cerrados. |
| `reclaim apply-db --only antigravity --backup-dir CARPETA --yes` | Podar bases cerradas de Antigravity. |
| `reclaim restore --backup-dir CARPETA` | Mostrar las rutas de restauración manual. |

Para mover elementos de las tres listas a la Papelera, usar `--to-trash`
con las rutas absolutas exactas y `--yes` solo después de la autorización.
La categoría `images` reescribe chats antiguos. Explicar el efecto sobre las
imágenes antes de elegirla. Si se usa `--trash` en una limpieza que
reescribe archivos, también se necesita `--backup-dir`.

## Comportamiento por herramienta

- **Claude Code abierto:** lsof no ve una conversación abierta (Claude escribe
  y cierra el `.jsonl`). El CLI y la app omiten las de procesos vivos
  (`~/.claude/sessions/<pid>.json` y `--resume`/`--session-id`) y las que
  cambiaron en los últimos 60 minutos.
- **Claude Code:** validar marcadores JSON estructuralmente, conservar resumen y
  contenido reciente. Detectar sidechains con `isSidechain`, `agentId` y
  `sessionId`; borrar los cerrados, incluidos `agent-acompact-*`. No tocar
  `memory/` ni el transcript principal.
- **Codex:** no recortar ni borrar rollouts de `sessions` o
  `archived_sessions`, incluidos los de subagentes. El evento `compacted` no
  reemplaza el `session_meta` inicial ni todo el historial que muestra la app.
  Limpiar solo cachés regenerables. Para rollouts ya dañados, usar
  `scripts/repair_codex_sessions.py`: respaldo exacto antes de cada cambio,
  restauración completa cuando exista un original que termine con el archivo
  actual, o reconstrucción de metadatos desde `state_5.sqlite`.
- **OpenCode archivos:** borrar snapshots, tool-output y logs. El mensaje debe
  decir “todos los snapshots”, no “huérfanos”.
- **OpenCode DB:** ordenar compactaciones por sesión/tiempo/id, usar la última,
  bloquear con SQLite, borrar en una transacción, procesar IDs por lotes,
  ejecutar `VACUUM` e `integrity_check`. Rehusar si está abierto o si el
  contenido no está materializado fuera de `event`.
  Si está abierto, esperar al cierre normal de la aplicación y del servicio.
- **OpenCode 2:** detectar la versión por las tablas (`session_v2` +
  `session_message`; OpenCode 1 ya tenía `session_message` vacía) y por
  `kv.migration.v1-v2`. OpenCode 2 vacía `event` por su cuenta y deja la copia
  de OpenCode 1 en `message`/`part`. Con la importación en `completed`:
  no podar pre-compactación sobre esa copia; `--drop-v1-copy` la borra solo en
  las sesiones cuyo texto, razonamiento y salidas de herramientas están todos
  en `session_message`, y deja las filas de `session`. Si la importación no
  terminó, conservar la copia. Avisar al usuario de que, si vuelve a
  OpenCode 1, las sesiones limpiadas aparecerán sin mensajes.
- **Antigravity:** la limpieza normal incluye logs, crashes, cachés, scratch
  y grabaciones. La poda de pasos anteriores al último marcador de tipo 98
  requiere una operación de base de datos separada.
- **Medios temporales:** aceptar solo archivos regulares no symlink, cerrados y
  con más de siete días. En Codex, únicamente `codex-clipboard-*` del temporal
  del sistema; en Antigravity, imágenes bajo `.tempmediaStorage` o
  `tempmediaStorage`. No recorrer imágenes generales de brain/proyectos.

## Garantías y manifiesto

- Omitir archivos activos, enlaces inesperados, esquemas desconocidos y
  registros que no se puedan validar.
- Si falla el respaldo, detener la limpieza y explicar qué ocurrió.
- Conservar el registro de la operación y comunicar su ubicación. Para
  las bases de datos, consultar el manifiesto en la carpeta de respaldo.
- Comunicar cualquier fallo parcial y los elementos omitidos.
- Después de limpiar, verificar la integridad de las bases de datos
  afectadas y comprobar que los archivos JSONL se puedan leer.
- Las skills duplicadas solo se reportan. Pedir confirmación específica
  antes de cambiarlas.

Para la instalación y las opciones de respaldo, consultar
[la guía de Rust](../../native/README.md).
