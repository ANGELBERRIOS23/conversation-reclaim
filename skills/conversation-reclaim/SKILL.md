---
name: conversation-reclaim
description: >-
  Escanea y libera espacio acumulado por conversaciones de Claude Code, Codex,
  OpenCode, Antigravity/Gemini y Command Code. Recorta contenido anterior a la
  última compactación donde el formato lo permita, elimina caches, browser recordings,
  medios temporales opcionales y sidechains cerrados de Claude, ofrece respaldo opcional y registra cambios. Usar cuando
  el usuario pida limpiar conversaciones, liberar espacio de agentes, revisar
  cuánto ocupan, eliminar compactaciones anteriores o encontrar skills duplicadas.
---

# conversation-reclaim

En macOS, si existe `/Applications/Conversation Reclaim Rust.app/Contents/MacOS/reclaim`,
usar ese ejecutable para las operaciones compatibles. Consultar `--help`.
El análisis inicial es `scan --json` y el profundo `scan --extras --json`.
Los comandos `outputs`, `generated`, `orphans` y `skills` admiten `--json`.
Para la Papelera usar rutas absolutas de la lista. Solo tras autorización,
usar `apply --only CLAVES --yes` con las claves de la selección. En Rust,
`apply-db` requiere respaldo y la aplicación cerrada.

Los ejemplos de Python de esta guía sirven para la CLI original y las
operaciones específicas de esa versión. Consultar `native/README.md` al
usar la edición Rust.

## Flujo obligatorio

1. Ejecutar el análisis de solo lectura de la CLI elegida y mostrar lo recuperable.
2. Explicar las categorías que se eliminarán. En particular:
   - `browser_recordings` son capturas ya consumidas por Antigravity; no se
     reutilizan. El CLI las elimina por defecto y avisa cantidad/tamaño.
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
   `--backup-dir`; es opcional para `apply` y obligatorio para `apply-db`, salvo
   aceptación explícita mediante `--no-backup`.
4. Reportar la ruta del manifiesto y, si existe, del respaldo.
5. Verificar JSONL/SQLite y pedir al usuario reanudar una conversación reciente.

## Comandos

| Comando | Acción |
|---|---|
| `python3 reclaim.py scan` | Escaneo de solo lectura. Ejecutar primero. |
| `python3 reclaim.py skills` | Lista skills y duplicados; nunca los elimina. |
| `python3 reclaim.py apply` | Limpia y escribe manifiesto sin respaldo externo. |
| `python3 reclaim.py apply --backup-dir <ruta>` | Respalda lo que se va a tocar antes de limpiar (con `--only claude`, solo esas conversaciones). |
| `python3 reclaim.py apply --only claude --recent-minutes 0` | Protege solo las conversaciones abiertas, no las que cambiaron hace poco. |
| `python3 reclaim.py apply --only claude\|codex\|opencode\|antigravity\|caches\|media` | Limita la limpieza. |
| `python3 reclaim.py apply --include-media` | Incluye adjuntos temporales antiguos; desactivado por defecto. |
| `python3 reclaim.py apply --no-antigravity-steps` | Omite la poda de DB de Antigravity. |
| `python3 reclaim.py apply-db --backup-dir <ruta>` | Poda transaccional de `opencode.db`. |
| `python3 reclaim.py apply-db --no-backup` | Poda irreversible aceptando el riesgo. |
| `python3 reclaim.py apply-db --no-backup --close-opencode` | Avisar, cerrar OpenCode normalmente y podar. |
| `python3 reclaim.py apply-db --backup-dir <ruta> --drop-v1-copy` | OpenCode 2: además borra la copia de OpenCode 1 que quedó al actualizar. |
| `python3 reclaim.py restore --backup-dir <ruta>` | Imprime la guía de restauración manual. |
| `python3 scripts/repair_codex_sessions.py` | Detecta rollouts de Codex cuyo encabezado fue retirado por versiones anteriores; solo lectura por defecto. |

## Comportamiento por herramienta

- **Claude Code abierto:** lsof no ve una conversación abierta (Claude escribe
  y cierra el `.jsonl`). El CLI y la app omiten las de procesos vivos
  (`~/.claude/sessions/<pid>.json` y `--resume`/`--session-id`) y las que
  cambiaron en los últimos 60 minutos (`--recent-minutes`, `0` lo apaga). No
  envolver `reclaim.py` para protegerlas: ya lo hace.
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
  Si está abierto, avisar y pedir autorización antes de usar
  `--close-opencode`. En Windows identificar bloqueadores mediante Restart
  Manager y solicitar `WM_CLOSE`; en macOS usar el quit normal. Nunca forzar. Si el PID
  que mantiene la DB es ancestro/anfitrión del CLI, rehusar cerrarlo y pedir que
  se ejecute desde Terminal, Codex u otro harness externo.
- **OpenCode 2:** detectar la versión por las tablas (`session_v2` +
  `session_message`; OpenCode 1 ya tenía `session_message` vacía) y por
  `kv.migration.v1-v2`. OpenCode 2 vacía `event` por su cuenta y deja la copia
  de OpenCode 1 en `message`/`part`. Con la importación en `completed`:
  no podar pre-compactación sobre esa copia; `--drop-v1-copy` la borra solo en
  las sesiones cuyo texto, razonamiento y salidas de herramientas están todos
  en `session_message`, y deja las filas de `session`. Si la importación no
  terminó, no tocar la copia. La DB la mantiene abierta el servicio de fondo
  (`opencode.exe serve --service`): `--close-opencode` lo detiene con
  `opencode service stop`, nunca con kill. Avisar al usuario de que, si vuelve
  a OpenCode 1, las sesiones limpiadas aparecerán sin mensajes.
- **Antigravity:** recortar transcripts estructuralmente, podar pasos anteriores
  al último `step_type=98`, omitir DB abiertas y limpiar logs, crashes, cache,
  scratch y browser recordings con aviso previo.
- **Medios temporales:** aceptar solo archivos regulares no symlink, cerrados y
  con más de siete días. En Codex, únicamente `codex-clipboard-*` del temporal
  del sistema; en Antigravity, imágenes bajo `.tempmediaStorage` o
  `tempmediaStorage`. No recorrer imágenes generales de brain/proyectos.
- **Command Code:** solo escanear/respaldar hasta conocer un marcador seguro.

## Interfaz visual

La aplicación portable usa Tauri 2: React/TypeScript en `src/` y un motor Rust
independiente en `src-tauri/`. El CLI y esta skill siguen usando `reclaim.py`
para la limpieza avanzada y la poda de bases de datos.
Mostrar estimación, recomendación, explicación y estado activo por categoría;
marcar por defecto solo elementos recomendados con tamaño mayor que cero. Dejar
que el usuario desmarque categorías, elija respaldo y confirme el conjunto
exacto antes de aplicar. Mantener toda operación de disco en el motor común para
que CLI y GUI compartan las mismas protecciones y manifiestos.
La interfaz principal debe ser responsive, tener scroll con barra de acción
siempre visible, Español/English persistente y respetar el estilo del sistema.

En Windows, detectar archivos abiertos y sus PID mediante Restart Manager, con
la API nativa de file sharing como comprobación conservadora. El cierre de
OpenCode solo puede solicitarse a una ventana identificada; nunca usar
`taskkill /F`.

## Distribución visual

Ofrecer varias rutas sin mezclar sus requisitos:

- Releases: `conversation-reclaim.exe` portable para Windows x64 y `.app`
  autocontenida separada para macOS Apple Silicon e Intel. No requieren Python.
- Desarrollo de la app: `npm run tauri dev`; build: `npm run tauri build`.
- Agentes/desarrolladores: usar el CLI Python para todas las opciones avanzadas.

Construir cada binario en su propio sistema operativo mediante
`.github/workflows/portable-builds.yml`; Tauri compila el frontend y el motor
Rust en GitHub Actions. Probar ambos antes de publicar el ZIP. Avisar que
los builds sin certificado pueden activar Gatekeeper o SmartScreen y que una
distribución pública pulida necesita firma/notarización del propietario.

## Garantías y manifiesto

- Fallar cerrado ante JSON inválido, marcador ambiguo, symlink inesperado,
  archivo activo, esquema desconocido o imposibilidad de comprobar el uso.
- Realizar recortes con un temporal impredecible en el mismo directorio,
  preservar permisos, sincronizar y reemplazar atómicamente.
- Registrar cada recorte/borrado con herramienta, acción, ruta, bytes, marcador,
  estado y hora en `~/.conversation-reclaim/manifest-*.jsonl`.
- Si se pidió respaldo y alguna copia/verificación falla, abortar antes de
  mutar. El respaldo debe incluir recordings, caches, estado/logs Codex y todo
  target que vaya a eliminarse.
- Propagar códigos de salida no cero; no declarar éxito cuando hubo rechazo o
  fallo parcial.

## Rutas y marcadores

| Herramienta | Ruta | Marcador |
|---|---|---|
| Claude | `~/.claude/projects/<proyecto>/**/*.jsonl` | campos superiores de resumen/compactación |
| Codex | `~/.codex/cache/` | solo cachés regenerables; no tocar rollouts |
| OpenCode | `~/.local/share/opencode/opencode.db` | part compaction con `tail_start_id` (OpenCode 1); en OpenCode 2, copia vieja verificada contra `session_message` |
| Antigravity | `~/.gemini/antigravity{,,-cli,-ide}/conversations/*.db` | step `step_type=98` |
| Command Code | `~/.commandcode/projects/` | ninguno conocido |

## Verificación

Ejecutar las regresiones del proyecto antes de distribuir cambios:

```bash
python3 -m unittest discover -v
python3 -m py_compile reclaim.py
```

Después de limpiar, comprobar `PRAGMA integrity_check` en las DB afectadas y
validar que los JSONL restantes se parsean desde la primera línea.

Las skills duplicadas solo se reportan. Proponer symlinks si el usuario desea
deduplicarlas y pedir confirmación específica antes de cambiar nada.
