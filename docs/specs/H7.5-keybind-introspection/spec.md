# Spec H7.5 — Introspección

Historia: [incremento-07-atajos.md](../../historias/incremento-07-atajos.md#h75-introspección)

**Estado: Verificada**

## Alcance
Dos comandos de línea, como `+show-config` y `+list-fonts` ([H4.3](../H4.3-config-errors/spec.md)), que imprimen y salen sin abrir ventana:
- `bamboo +list-actions`: las acciones que se pueden poner en un atajo, con una línea de descripción.
- `bamboo +list-keybinds [--default]`: los atajos activos (los de por defecto de la plataforma con las líneas `keybind` del archivo en uso aplicadas encima), o solo los de por defecto con `--default`.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Las acciones de incrementos futuros (`new_tab`, `toggle_sidebar`, `quit`…) | Su incremento. No salen en `+list-actions`: hoy se aceptan y no hacen nada |
| Ver los atajos desde dentro de la ventana (una paleta de comandos) | No se hace |
| Salida en JSON u otro formato para máquinas | No se hace (decisión 3) |
| Decir de qué línea del archivo sale cada atajo | No se hace: `+show-config` ya da las líneas |

## Requisitos
**Datos (`bamboo-input`)**
- **R1** Cada acción tiene una **descripción** de una línea, en la misma tabla que su nombre (`ACTIONS`), así que no puede haber una acción sin descripción ni un nombre distinto del que lee el analizador. `send_text:<text>` y `unbind` también la tienen.
- **R2** `actions()` da la lista para `+list-actions`, en el orden de `ACTIONS` (el de [atajos.md](../../atajos.md#acciones-disponibles)): las acciones sin argumento, `send_text:<text>` y `unbind`. La descripción de una acción que aún no hace nada (`search`, `open_config`) acaba en «(not available yet)» y la de las `scroll_*` en «(main screen only)».
- **R3** `Keybinds::entries()` recorre el trie y da cada atajo como `(pasos, &Action)`, también los de varios pasos. El orden es el de R6; no depende del orden del `HashMap`.

**`+list-actions` (`bamboo-app`)**
- **R4** Imprime una acción por línea: el nombre, espacios hasta una columna común y la descripción. Ejemplo:
  ```
  copy                Copies the selection to the clipboard
  scroll_up           Scrolls one page towards older output (main screen only)
  send_text:<text>    Writes <text> to the shell, with \xNN, \n, \r, \t and \\ escapes
  unbind              Leaves the shortcut without an action, so the key goes to the program
  ```
  No lee la configuración. No admite argumentos (código 2, como `+list-fonts`).

**`+list-keybinds` (`bamboo-app`)**
- **R5** Sin argumentos, la tabla es la que usaría la ventana: `Keybinds::defaults(Platform::current())` con las líneas `keybind` del archivo en uso (la misma función que `Settings`, sin duplicarla). Los avisos de la configuración van a la salida de errores como `bamboo: warning: …` (como en `+show-config`) y el código es 0. Con `--default`, solo los de por defecto y sin leer el archivo. Otra opción es un error de uso (código 2).
- **R6** Imprime un atajo por línea: los pasos en forma canónica (`cmd+shift+comma`, `ctrl+a>c`), espacios hasta una columna común y la acción en forma canónica (`copy`, `send_text:\x15`). Van **agrupados por acción**, en el orden de R2 (los `send_text` al final, ordenados por sus bytes), y dentro de cada acción por el texto del atajo. Ejemplo (macOS):
  ```
  cmd+c                 copy
  cmd+v                 paste
  cmd+plus              increase_font_size
  cmd+equal             increase_font_size
  ```
- **R7** Con la tabla vacía (`keybind = clear` sin nada más) no imprime nada y el código es 0.
- **R8** Cada línea se puede pegar en el `.conf` detrás de `keybind = ` cambiando los espacios por `=`: el atajo y la acción salen en la forma que lee el analizador (`cmd+j=send_text:ls\n`).

**General**
- **R9** El mensaje de un comando desconocido lista los cinco: `+show-config [--default], +validate-config [FILE], +list-fonts, +list-actions, +list-keybinds [--default]`.
- **R10** Se actualizan `atajos.md` (cómo listar y un ejemplo de salida), `configuracion.md` (la tabla de comandos) y `memoria.md` (sin estructuras nuevas en la ventana).

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| `bamboo +list-actions` imprime la lista vigente | R1, R2, R4 | Tests de `bamboo-input`: toda acción de `ACTIONS` tiene descripción y su nombre se lee de vuelta; las marcas «(not available yet)» y «(main screen only)». Tests de `bamboo-app`: la salida, la columna, un argumento da código 2 | Cumplido ||
| `bamboo +list-keybinds` imprime la lista vigente | R3, R5 a R8 | Tests de `bamboo-input`: `entries()` con secuencias y en orden estable. Tests de `bamboo-app`: los de por defecto, con `keybind` del archivo (redefinido, `unbind`, `clear`, secuencia, `send_text`), `--default` ignora el archivo, avisos a la salida de errores, tabla vacía, cada línea se lee de vuelta como `keybind`, opción desconocida | Cumplido ||
| Comando desconocido | R9 | Test de `bamboo-app` | Cumplido ||
| Se ve en la terminal | R4 a R6 | Manual: `bamboo +list-actions`, `bamboo +list-keybinds`, `bamboo +list-keybinds --default` y con una secuencia en el `.conf` | Cumplido |
| Documentación | R10 | `atajos.md`, `configuracion.md`, `memoria.md` | Cumplido ||
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido |

## Decisiones (aprobadas)
1. **`+list-actions` lista solo las acciones que existen hoy**, con descripción, no las de incrementos futuros. Las que existen pero aún no hacen nada (`search`, `open_config`) salen marcadas «(not available yet)», porque ya tienen atajo por defecto y el usuario las verá en `+list-keybinds`. Listar las futuras confundiría: se aceptan en el `.conf` pero no hacen nada.
2. **`+list-keybinds` agrupa por acción** (R6), en el orden de `atajos.md`, y no por tecla. Así los atajos de una acción salen juntos (`cmd+plus`, `cmd+equal` y `cmd+shift+equal` suben la fuente). Para buscar una tecla basta con `grep`.
3. **Dos columnas de texto, sin JSON**: se leen bien y cada línea se convierte en un `keybind` cambiando los espacios por `=` (R8). La alternativa de imprimir `keybind = cmd+c=copy` es más fácil de pegar pero más difícil de leer, y `+show-config` ya da las líneas del archivo.
4. **`--default` en `+list-keybinds`**, como en `+show-config`, para ver los de por defecto aunque el archivo tenga `keybind = clear`. `+list-actions` no lo necesita: no depende del archivo.
5. **Las descripciones en inglés** (es salida del programa, según `AGENTS.md`), en `bamboo-input` junto al nombre.
6. **La rama sale de `main`** (`feat/list-keybinds`).
