# Conversation Reclaim · Documentación anterior

> **Versión obsoleta.** Esta guía corresponde a la app de React/Tauri y al CLI de Python.
> Consulta la [guía actual de Rust](../../LEEME.md) para instalar y usar la nueva versión.

*[English version](README.md)*

> **Probado en macOS.** Linux debería funcionar. **Windows: aún NO está
> probado** — la herramienta es multiplataforma por diseño e incluye detección
> de rutas para Windows, pero si la corres ahí eres el pionero. Mira las
> [notas de Windows](#notas-de-windows-cómo-encontrar-qué-limpiar).

Recupera el espacio en disco que tus conversaciones de IA se comen en silencio
— **sin romperlas**.

Cada agente de IA guarda una copia completa de cada conversación en disco.
Cuando una conversación llega al límite de contexto se **compacta**: el modelo
resume todo lo anterior en unos párrafos y sigue. Pero el contenido original
**nunca se borra** — se queda en disco, inservible, esperando un resume que
solo cargará el resumen y los mensajes recientes.

```
1 → 100 (conversación completa)        compactada → resumen A
1 → 100 (conversación completa)        compactada → resumen B (incluye A)
1 → 100 (conversación completa)        compactada → resumen C (incluye B)
```

Encontramos una conversación de 776 MB de la cual **774 MB eran basura
pre-compactación**. Y no es solo la compactación: OpenCode guarda un log de
eventos donde cada actualización de streaming copia el mensaje completo (una
sola sesión llegó a **4.7 GB** de eventos redundantes), Antigravity deja
gigabytes de capturas del modo browser, y los agentes copian las mismas skills
en cuatro carpetas distintas.

Esta herramienta detecta el **último marcador de compactación** de cada
conversación y recorta todo lo anterior — conservando el resumen y lo reciente
intactos. Después limpia datos desechables: snapshots, tool-outputs, logs,
caches, grabaciones del browser y transcripts de subagentes cerrados. Antes
muestra estas categorías destructivas; el respaldo externo completo es opcional.

## Vista previa de la aplicación nativa

| macOS | Windows 10/11 |
|---|---|
| ![Demostración de Conversation Reclaim en macOS](../screenshots/macos-demo.png) | ![Vista previa de Conversation Reclaim en Windows](../screenshots/windows-demo.png) |

Los valores están identificados como datos de demostración; la app instalada
calcula localmente el espacio real. La imagen de macOS se basa en la aplicación
nativa y la de Windows es una vista previa con el marco de esa plataforma,
pendiente de sustituirse por una captura real del build publicado.

## Pensada para agentes de IA — y para humanos

Tres formas de usarla:

1. **Por un agente de IA (recomendado)** — el repo incluye una skill para
   agentes (`skills/conversation-reclaim/SKILL.md`). Instálala y dile a tu
   agente *"libera espacio de mis conversaciones"* (o en inglés; la herramienta
   habla el idioma en el que le hables). La skill conoce los marcadores, las
   reglas de seguridad y el flujo revisión-primero. Así la usa el autor.
2. **Interfaz visual** — una aplicación nativa Tauri 2 con interfaz React y
   motor de limpieza en Rust. Respeta el modo claro/oscuro del sistema, se
   adapta a ventanas pequeñas, recuerda Español/English, marca lo recomendado
   y confirma antes de escribir. La app portable es independiente del CLI:
   quien la descarga no instala Python, Node ni Rust.
3. **Directo desde la terminal** — un CLI de Python (solo
   stdlib), sin dependencias ni instalación. Corre `scan` primero, revisa los
   números, y luego `apply` con un destino de respaldo:

### Opciones de descarga

Los [Releases de GitHub](https://github.com/ANGELBERRIOS23/conversation-reclaim/releases)
ofrecen descargas nativas generadas por GitHub Actions:

- **Windows x64 Setup (recomendado):** instala la app y habilita las
  actualizaciones automáticas firmadas.
- **Windows x64 portable:** descomprime y ejecútalo sin instalar. Usa Setup si
  quieres actualizaciones transparentes.
- **macOS Apple Silicon:** descomprime el paquete `macOS-arm64` y abre la app.
- **macOS Intel:** descomprime el paquete `macOS-x64` y abre la app.

Esos paquetes contienen la aplicación React/Rust ya compilada: el usuario no
instala Python ni ninguna dependencia. Un build de desarrollo
sin certificado puede requerir **clic derecho → Abrir** en macOS o confirmar
Windows SmartScreen. La app revisa el Release más reciente de GitHub al abrir;
si hay una actualización la muestra en Protección y solo la instala cuando el
usuario elige **Instalar y reiniciar**. Cada actualización se firma y verifica
criptográficamente antes de instalarse. Cada tag `v*` crea los paquetes
nativos, el índice del actualizador y sus firmas, y los adjunta al Release.

```bash
python3 reclaim.py scan                    # estimación de solo lectura
python3 reclaim.py apply                   # aplica; escribe manifiesto en ~/.conversation-reclaim/
python3 reclaim.py apply --backup-dir /Volumes/DISCO/respaldos-ia   # respaldo opcional de lo que se va a tocar
python3 reclaim.py apply --only claude --recent-minutes 0   # Claude: protege solo las abiertas, no las recién cambiadas
python3 reclaim.py apply --only antigravity   # solo una herramienta
python3 reclaim.py apply --only media         # solo adjuntos temporales antiguos (opcional)
python3 reclaim.py apply --include-media      # incluir adjuntos temporales en una limpieza completa
python3 reclaim.py scan --extras             # mide también los extras opcionales de abajo
python3 reclaim.py apply --only images --trash        # imágenes dentro de chats viejos de Claude Code / Codex
python3 reclaim.py apply --only codex-work --trash    # capturas y borradores en las carpetas work/ de Codex
python3 reclaim.py apply --only old-versions --trash  # versiones viejas de Claude Code / Codex y restos
python3 reclaim.py apply --extras --older-than 30     # todos los extras, solo lo que no cambió en 30 días
python3 reclaim.py outputs                    # outputs de Codex del más pesado al más liviano; marca copias y versiones v1/v2
python3 reclaim.py outputs --to-trash 3 7 12  # manda a la Papelera solo los números que elijas
python3 reclaim.py outputs --external /Volumes/DISCO  # busca copias también en un disco externo
python3 reclaim.py generated                  # imágenes generadas por Codex; primero las recomendadas (ya copiadas)
python3 reclaim.py generated --to-trash 1 2   # manda a la Papelera solo las imágenes que elijas
python3 reclaim.py outputs --open 3           # abre el 3 con su app (--reveal 3 lo muestra en Finder)
python3 reclaim.py orphans                    # carpetas de tareas de Codex cuyo chat se eliminó
python3 reclaim.py orphans --to-trash 1 2     # manda esas carpetas completas a la Papelera
python3 reclaim.py apply-db --backup-dir /Volumes/DISCO   # poda opencode.db (opencode cerrado; respaldo obligatorio o --no-backup)
python3 reclaim.py apply-db --no-backup --close-opencode  # avisa, cierra OpenCode normalmente y poda
python3 reclaim.py apply-db --backup-dir /Volumes/DISCO --drop-v1-copy  # OpenCode 2: borra también la copia vieja de OpenCode 1
python3 reclaim.py skills                  # lista skills y detecta repetidas
python3 reclaim.py restore --backup-dir /ruta
```

**El respaldo es opcional, no es el comportamiento por defecto.** `apply` no
copia nada a un disco externo salvo que pases `--backup-dir`. Sin él, cada
cambio queda registrado en un manifiesto en
`~/.conversation-reclaim/manifest-<fecha>.jsonl` (archivo, bytes recortados,
offset del marcador, fecha), y los recortes JSONL son atómicos (temp + rename):
si el script se interrumpe, el original queda intacto. `apply-db` es la única
operación irreversible: **exige** un `--backup-dir` explícito (o `--no-backup`
para asumir el riesgo).

Idioma: la salida sigue `$RECLAIM_LANG`, luego `$LANG`, o usa `--lang es|en`.
Pídele en español y responde en español; en inglés, en inglés.

## Qué limpia, por herramienta

| Herramienta | Almacenamiento | Marcador de compactación | Qué hace `apply` |
|---|---|---|---|
| **Claude Code** | `~/.claude/projects/**/*.jsonl` | evento estructurado de resumen/compactación | recorta antes del último marcador + elimina sidechains cerrados |
| **Codex** | `~/.codex/cache/` | — | elimina cachés regenerables; conserva intactos todos los rollouts de sesión y archivados |
| **OpenCode** | `~/.local/share/opencode/opencode.db` | part `type=compaction` con `tail_start_id` | `apply-db`: eventos de streaming redundantes + mensajes pre-compactación + VACUUM. OpenCode 2: `--drop-v1-copy` borra la copia de OpenCode 1 que queda al actualizar |
| **OpenCode (archivos)** | `snapshot/`, `tool-output/`, `log/` | — | todos los snapshots locales, tool-outputs y logs |
| **Antigravity / Gemini** | `~/.gemini/antigravity{,,-cli,-ide}/conversations/*.db` | pasos `step_type 98` (CONVERSATION_HISTORY) | poda pasos pre-compactación + transcripts, scratch, logs, caches, `browser_recordings` |
| **Medios temporales (opcional)** | temporales del sistema `codex-clipboard-*` y `tempmediaStorage` de Antigravity | más de 7 días, archivo regular y cerrado | borra solo imágenes temporales identificadas estructuralmente; una vista previa antigua puede desaparecer |
| **Command Code** | `~/.commandcode/projects/` | ninguno detectado | solo escaneo/respaldo |
| **Imágenes en conversaciones (extra)** | Claude Code `~/.claude/projects` y Codex `~/.codex/sessions` (`.jsonl` y `.jsonl.zst`) | sin cambios en N días (14 por defecto) | reescribe el chat sin sus imágenes en base64: las que veía el modelo pasan a un texto corto y las copias de la interfaz a un PNG de 1×1; las demás líneas quedan idénticas y el chat se puede retomar |
| **Archivos de trabajo de Codex (extra)** | `~/Documents/Codex/<fecha>/<tarea>/work/` y `~/.codex/generated_images` | sin cambios en N días | borra imágenes y videos de `work/` solo si la tarea tiene archivos en `outputs/`; nunca `outputs/` ni dentro de un repo git; las imágenes generadas solo si hay una copia idéntica fuera de `work/` |
| **Versiones viejas y restos (extra)** | `~/.local/share/claude/versions`, `claude-code/` de la app de Claude, `~/.codex/packages/standalone/releases`, `~/.claude/file-history`, `*.bak-*` de Codex | siempre se queda la versión en uso y la más nueva; puntos de restauración y respaldos sin cambios en N días | borra versiones viejas, puntos de restauración viejos y respaldos de reparación |

## El problema del opencode.db (opencode-db-prune, integrado)

El `opencode.db` de OpenCode usa event-sourcing: cada actualización de
streaming escribe un snapshot completo de la parte. Una sesión larga genera
cientos de miles de filas de pura duplicación — en nuestro caso 147k filas /
**4.4 GB** de una base de 4.9 GB, más del 90% redundante. `apply-db` elimina
esos eventos redundantes, luego poda los mensajes pre-compactación y hace
`VACUUM`. Es una fusión del proyecto dedicado
[opencode-db-prune](https://github.com/ANGELBERRIOS23/opencode-db-prune)
(úsalo directo si solo te interesa la base de datos).

### OpenCode 2

OpenCode 2 vacía ese log de eventos por su cuenta, pero la primera vez que
arranca copia todas las conversaciones a tablas nuevas (`session_v2` /
`session_message`) y deja la copia de OpenCode 1 (`message` / `part`). Anota la
importación en `kv` como `migration.v1-v2 = completed` y ya no vuelve a leer la
copia vieja, así que después de actualizar cada conversación está dos veces en
la base.

`scan` muestra esa copia junto a OpenCode como *copia de OpenCode 1*.
`apply-db --drop-v1-copy` la borra sesión por sesión, y solo cuando cada texto,
bloque de razonamiento y salida de herramienta de la copia vieja también está en
las tablas nuevas; la sesión que no pasa esa revisión conserva su copia. En una
actualización real (120 sesiones) borró 114, conservó 6 y bajó la base de
269 MB a 143 MB, y OpenCode 2 exportó igualita una sesión de 261 mensajes antes
y después.

Otras dos diferencias con OpenCode 2:

- Si OpenCode 2 ya importó las sesiones, `apply-db` ya no poda los mensajes
  pre-compactación de la copia vieja: en las sesiones que no pasan la revisión,
  ahí puede estar lo único que falta en la copia nueva.
- La base la tiene abierta el servicio de fondo de OpenCode 2, no una ventana.
  `--close-opencode` lo detiene con `opencode service stop`; nunca mata el
  proceso.

## Seguridad

- **Conversaciones abiertas de Claude Code.** Claude Code abre su `.jsonl`,
  agrega una línea y lo cierra, así que `lsof` no ve que la conversación sigue
  abierta. Por eso no se tocan (ni se recortan, ni se les quitan subagentes o
  imágenes):
  - las conversaciones de los procesos vivos según `~/.claude/sessions/<pid>.json`;
  - las de `--resume`/`--session-id` en la línea de comando de un proceso;
  - las que cambiaron en los últimos 60 minutos (`--recent-minutes`; `0` lo
    apaga).
  `scan` dice cuáles están abiertas. La app de escritorio sigue la misma regla.
- **El respaldo cubre solo lo que se va a tocar.** Con `--backup-dir`:
  - `--only claude` copia solo las conversaciones que se van a recortar y los
    subagentes que se van a borrar;
  - los rollouts de Codex solo se copian si se van a quitar imágenes.
  `--trash` solo aplica a los extras.
- **Respaldo opcional pero recomendado.** `apply` sin `--backup-dir` no copia
  nada a ningún lado; en su lugar escribe un manifiesto de cambios en
  `~/.conversation-reclaim/` y usa reemplazos atómicos de archivo (una corrida
  interrumpida deja los originales intactos — ver la skill para las recetas
  manuales de respaldo).
- `apply-db` exige un respaldo explícito (`--backup-dir`) o `--no-backup`.
- Refusa tocar `opencode.db` mientras opencode esté corriendo. Con OpenCode 2
  eso incluye su servicio de fondo (`opencode service stop`).
- `--drop-v1-copy` solo actúa cuando OpenCode 2 ya marcó su importación como
  terminada, y solo en sesiones cuya copia vieja está completa en las tablas
  nuevas.
- `--close-opencode` avisa y solicita el cierre normal de la app en macOS o
  Windows. En Windows usa Restart Manager para identificar los PID exactos y
  envía `WM_CLOSE`; nunca usa `taskkill` forzado. Se
  niega si OpenCode es el anfitrión/ancestro del comando actual, para no matar
  al agente que ejecuta la limpieza. Ejecutarlo desde Terminal, Codex u otro
  harness externo.
- Pre-flight: no borra eventos si el contenido solo vive en la tabla de
  eventos.
- Verificación de integridad (`PRAGMA integrity_check`) tras operar en DBs.
- Las DB de conversación de Antigravity se omiten si la app las tiene abiertas.
- Nunca recorta ni elimina rollouts de Codex, incluidos los archivados y los
  de subagentes.
- Los sidechains de Claude, incluidos `agent-acompact-*`, se validan mediante
  sus metadatos JSON y solo se eliminan cuando no están abiertos.
- Antes de borrar sidechains de Claude o `browser_recordings`, el CLI
  muestra cantidad y tamaño. Las grabaciones son capturas ya consumidas que
  Antigravity no reutiliza.
- Los medios temporales están separados y **desmarcados por defecto**.
  `--only media` o `--include-media` elimina únicamente archivos antiguos
  `codex-clipboard-*` e imágenes dentro de las carpetas temporales explícitas
  de Antigravity. Conserva archivos de menos de siete días, abiertos, symlinks
  e imágenes en carpetas normales de proyectos/brain. Una conversación antigua
  puede perder su vista previa local después de esta limpieza.
- Se puede limpiar desde Codex: ninguna categoría por defecto toca los
  rollouts; solo sus cachés regenerables siguen siendo elegibles. Solo el
  extra opcional de **imágenes en conversaciones** reescribe un rollout, y
  conserva `session_meta`, el orden y todas las líneas sin imágenes.
- `outputs` nunca borra nada por su cuenta: lista lo que Codex entregó
  (`~/Documents/Codex/*/*/outputs`) del más pesado al más liviano, marca los
  que ya tienen una copia idéntica fuera de `~/Documents/Codex` y las versiones
  `v1`/`v2` viejas, y manda a la Papelera solo lo que elijas. La app tiene la
  misma lista en la página **Archivos grandes**.
- `generated` hace lo mismo con `~/.codex/generated_images`: las imágenes que
  ya tienen una copia idéntica fuera de las carpetas `work/` de Codex salen
  primero como recomendadas, con el título del chat. En la app, la página
  **Archivos grandes** tiene la pestaña **Imágenes generadas** con miniaturas
  (la app solo puede leer esa carpeta para mostrarlas). Cada archivo de las dos
  listas se puede ver dentro de la app (imágenes, video y audio), abrir con su
  app o mostrar en Finder/Explorador antes de decidir.
- `orphans` lista las carpetas `~/Documents/Codex/<fecha>/<tarea>` cuya
  conversación de Codex ya no existe (ninguna sesión activa ni archivada
  trabaja en ella) y que no tienen archivos cambiados en los últimos 2 días. Si
  alguna sesión no se puede leer, no se marca ninguna. En la app salen en la
  pestaña **Chats eliminados** y sus outputs llevan la etiqueta **Chat eliminado**.
- Los extras vienen **desmarcados** y solo tocan lo que no cambió en N días
  (`--older-than`, 14 por defecto; la app tiene el mismo ajuste). Con
  `--trash` todo va a la Papelera, incluido el original de cada chat que se
  reescribe, así que no se pierde nada hasta vaciarla. Las sesiones de Cowork
  nunca se reescriben: cada línea lleva una firma (`_audit_hmac`) que dejaría
  de cuadrar.
- Codex recuerda hasta dónde leyó cada sesión en
  `~/.codex/thread_history_*.sqlite` (`thread_history_projection_state`).
  Cuando el extra de imágenes achica una sesión de Codex, esa posición se mueve
  a la misma línea en el archivo más chico (las líneas conservan su
  `ordinal`), así un chat retomado sigue mostrando los mensajes nuevos.
  **Cierra Codex antes:** mientras su base de historial está abierta, esos
  chats se omiten. Si falla el ajuste de la base, se regresa el archivo original.

### Reparar rollouts dañados por versiones anteriores

Las versiones anteriores recortaban desde un evento `compacted` y quitaban el
`session_meta` inicial que Codex necesita. Primero revisa el plan sin cambios:

```bash
python3 scripts/repair_codex_sessions.py
```

Si tienes un respaldo completo previo de Conversation Reclaim, pasa su raíz
con `--originals-root /ruta/al/respaldo`. Solo se restaura el original completo
si termina exactamente con el rollout actual. En los demás casos, se reconstruye
el encabezado a partir de `~/.codex/state_5.sqlite`. Para aplicarlo, usa
`--apply --backup-dir /ruta/a/una/carpeta/nueva`. Antes de reemplazar cada
archivo, la herramienta crea y verifica una copia exacta del archivo actual.
El encabezado reconstruido permite leer el historial que queda, pero no puede
recuperar los mensajes que la versión anterior ya recortó.
- Las skills **solo se listan, nunca se borran** (las repetidas se pueden
  deduplicar con symlinks).
- Los caches (tool-output, logs, snapshots, scratch) son seguros de borrar —
  el prompt caching vive en el servidor, no cuesta tokens.

### Reportes locales de uso y facturación

La limpieza nunca modifica la facturación del proveedor, cargos de API, uso de
la suscripción, facturas ni registros remotos de la cuenta. Sin embargo,
herramientas como [ccusage](https://github.com/ccusage/ccusage) calculan sus
reportes históricos a partir de logs locales de los agentes. Recortar un
transcript o eliminar una sesión antigua puede hacer que los totales históricos
locales y el detalle por sesión queden más bajos o incompletos. Exporta el
reporte de ccusage a JSON antes de limpiar si ese historial local te importa.

## Notas de Windows: cómo encontrar qué limpiar

La app apunta a **Windows 10 de 64 bits, versión 1803 o posterior**, y Windows
11. Tauri utiliza Microsoft Edge WebView2, distribuido con esas versiones de
Windows. Las rutas de limpieza todavía necesitan más pruebas reales, así que
la experiencia de usuarios de Windows sigue siendo bienvenida:

| Qué | Ruta en Windows |
|---|---|
| Conversaciones de Claude Code | `%USERPROFILE%\.claude\projects\<proyecto>\<uuid>.jsonl` |
| Sesiones de Codex | `%USERPROFILE%\.codex\sessions\<año>\<mes>\<día>\rollout-*.jsonl` |
| Base de OpenCode | `%USERPROFILE%\.local\share\opencode\opencode.db` (también `%LOCALAPPDATA%\opencode\data` o `%APPDATA%\opencode`) |
| Snapshots / tool-output / logs de OpenCode | mismo directorio que la DB |
| Antigravity / Gemini | `%USERPROFILE%\.gemini\antigravity{,,-cli,-ide}\...` |
| Logs de las apps de Antigravity | `%APPDATA%\Antigravity\logs` y `%APPDATA%\Antigravity IDE\logs` |
| Command Code | `%USERPROFILE%\.commandcode\projects` |
| Skills | `%USERPROFILE%\.claude\skills`, `%USERPROFILE%\.config\opencode\skills`, `%USERPROFILE%\.agents\skills` |

Notas para usuarios de Windows:

- La detección usa Restart Manager y la API nativa de archivos compartidos de
  Windows, así que identifica los PID y omite historiales activos sin depender
  de `lsof`. `--close-opencode` puede pedir el cierre normal de la ventana, pero
  rechaza procesos desconocidos y nunca fuerza su terminación.
- El recorte de JSONL funciona exactamente igual: el archivo se reescribe desde
  el último marcador de compactación.
- Las rutas de Antigravity bajo `%USERPROFILE%\.gemini` son las mismas en
  Windows.
- Si encuentras una ruta distinta, abre un issue o un PR — el proyecto quiere
  ser verdaderamente multiplataforma.

## Resultados verificados (macOS, máquina del autor)

- Claude Code: 1.8 GB → 355 MB (una conversación era de 776 MB, 774 MB de
  basura pre-compactación).
- OpenCode DB: 4.9 GB con 4.7 GB de eventos redundantes (147k filas).
- Antigravity/Gemini: 19 GB → 4.6 GB (poda de conversaciones + grabaciones de
  browser + respaldos que ya no servían).
- Skills: 12 duplicadas en 5 raíces (~17 MB, deduplicación vía symlinks).

## Aviso legal (disclaimer)

**Sin garantía, úsalo bajo tu propio riesgo.** Esta herramienta borra datos
(contenido pre-compactación, caches, transcripts de subagentes, eventos
redundantes). Está diseñada para que tus conversaciones sigan funcionando — se
conservan el resumen y los mensajes recientes — pero eres **totalmente
responsable de lo que le pides a tu agente que elimine**. Si borras una
conversación importante, es decisión de quien lo pidió, no de este proyecto.
Revisa siempre la salida de `scan` antes de `apply`, y usa `--backup-dir` ante
la duda.

## Contribuciones — nuevos harness bienvenidos

Este proyecto quiere cubrir **todos los harness de IA**, no solo los actuales.
Son bienvenidas las contribuciones para **Cursor, Kiro, Ghost, Trae, los
harness de DeepSeek o cualquier otro** — incluido un harness que estés
construyendo tú mismo.

La app nativa usa un registro `Harness`: cada integración mantiene en un solo
módulo sus metadatos, raíces permitidas, reglas de escaneo y plan de limpieza.
El panel y el ejecutor descubren las integraciones registradas automáticamente
y muestran un símbolo neutral si aún no existe un logo. Consulta la
[guía para añadir un harness](../ADDING_A_HARNESS.md).

Checklist para el PR (para que los mantenedores puedan confiar y verificar):

1. **Indica el SO donde probaste** (p. ej. "probado en Windows 11 Pro 24H2",
   "probado en macOS 15, Linux sin probar").
2. **Indica el nombre de la herramienta y una URL** — el repo del CLI/app, la
   página del marketplace o sus docs — para que los mantenedores puedan
   verificar que la herramienta existe y cómo guarda datos antes de revisar.
3. Explica **dónde viven los datos** y **cuál es el marcador de compactación**
   (un campo del JSONL, una tabla/columna de SQLite, un tipo de evento...).
   Reutiliza los mismos patrones: `scan_<tool>()` + `apply_<tool>()` + una
   entrada en `PATHS`.
4. Muestra la salida de `scan` de tu herramienta antes/después, y confirma que
   el resume funciona tras el recorte.
5. **Todo PR pasa revisión humana** antes de aprobarse. Ningún automatismo
   fusiona código externo. Mantén los cambios en un solo archivo
   (`reclaim.py`) más los docs.

Si no escribes código: abre un **issue** con el nombre de la herramienta,
dónde viven sus conversaciones y una muestra del formato de almacenamiento —
eso ya es una gran contribución.

## Verificaciones de desarrollo

El proyecto sigue usando solo la biblioteca estándar. Ejecuta las regresiones:

```bash
python3 -m unittest discover -v
```

Para construir el paquete nativo del sistema operativo actual:

```bash
python3 -m pip install -r requirements-build.txt
npm ci
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build -- --bundles app       # macOS .app
# Windows: npm run tauri build -- --no-bundle
```

Cubren marcadores estructurados, recortes atómicos con permisos, subagentes,
manifiestos, totales, transacciones OpenCode y códigos de salida.

## Licencia

MIT — ver [LICENSE](../../LICENSE).
