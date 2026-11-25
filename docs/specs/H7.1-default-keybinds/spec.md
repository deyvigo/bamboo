# Spec H7.1 — Atajos por defecto

Historia: [incremento-07-atajos.md](../../historias/incremento-07-atajos.md#h71-atajos-por-defecto)

**Estado: En curso**

## Alcance
Hoy los atajos están repartidos y fijos: `clipboard_key` (`cmd`+`c`/`v`, [H6.2](../H6.2-selection-clipboard/spec.md)), `scroll_key` ([H6.1](../H6.1-scrolling/spec.md)) y las convenciones de edición de macOS dentro de `encode` (`cmd`+`backspace`, `alt`+flechas…, [H1.1](../H1.1-pty-shell/diseno.md)). Esta historia los reúne en **una tabla de atajos** (`Keybinds`) de `utrr-input`: una combinación de teclas → una **acción**. La tabla trae los atajos por defecto de [atajos.md](../../atajos.md) para las acciones que ya existen o que el incremento 7 completa, tiene una capa de **usuario que sobrescribe** a la de por defecto y se adapta a Linux (`cmd` → `ctrl+shift`). La aplicación consulta la tabla antes de codificar la tecla hacia el PTY.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| La sintaxis `keybind = …`, `unbind`, `clear`, avisos de conflicto y la recarga en caliente de los atajos | [H7.2](../../historias/incremento-07-atajos.md#h72-redefinición) |
| Secuencias `ctrl+a>c`, `keybind-sequence-timeout` e indicador | H7.3 |
| Leer `send_text:<texto>` del `.conf` y sus escapes (aquí `send_text` solo es una acción de la tabla, con el texto ya en bytes) | H7.4 |
| `utrr +list-actions` y `+list-keybinds` | H7.5 |
| Que `open_config` abra el archivo | H7.6 (aquí tiene atajo y no hace nada) |
| `toggle_fullscreen` y su atajo | H7.7 |
| Que `search` busque | Incremento 11 (aquí tiene atajo y no hace nada) |
| Los atajos de pestañas, ventanas, barra lateral, `jump_to_prompt`, `select_all`, `quit` | Su incremento (8, 9, 10, 12.5) y la historia que crea la acción |
| `shift`+flechas para crecer la selección | Siguen fijos ([H6.2](../H6.2-selection-clipboard/spec.md) R21): no son una acción, sino que dependen de que haya selección |

## Requisitos
**La tabla (`utrr-input`, sin winit)**
- **R1** `Action` es el conjunto de acciones de esta historia: `Copy`, `Paste`, `ScrollUp`, `ScrollDown`, `ScrollToTop`, `ScrollToBottom`, `IncreaseFontSize`, `DecreaseFontSize`, `ResetFontSize`, `ClearScreen`, `Search`, `ReloadConfig`, `OpenConfig` y `SendText(bytes)`. `ScrollAction` y `ClipboardAction` dejan de ser tipos propios del camino de las teclas: la tabla devuelve `Action`.
- **R2** Un `Trigger` es una tecla más sus modificadores (`shift`, `alt`, `ctrl`, `cmd`). La tecla puede ser una letra o un signo (en minúscula, sin el efecto de `shift`), `enter`, `tab`, `backspace`, `escape`, las flechas, `home`, `end`, `insert`, `delete`, `pageup`, `pagedown`, `f1`…`f12` o `space`. Los modificadores deben coincidir **exactamente**: `cmd`+`c` no coincide con `cmd`+`shift`+`c`.
- **R3** `Keybinds::get(trigger) → Option<&Action>`. `Keybinds::defaults(platform)` da la tabla de por defecto; `Keybinds::with_user(defaults, user)` aplica una lista de atajos del usuario encima: **un atajo del usuario para la misma combinación sustituye al de por defecto** (también si el del usuario es otra acción), y los demás quedan. La tabla se construye una vez, se comparte con `Arc` y no cambia con el uso.
- **R4** La prioridad es la de [atajos.md](../../atajos.md#prioridad): atajos del usuario, atajos por defecto, codificación hacia el PTY. Una tecla sin atajo sigue su camino a `encode` sin cambios.

**Los atajos por defecto**
- **R5** En macOS la tabla trae, de [atajos.md](../../atajos.md#atajos-por-defecto-macos), estas filas:

| Atajo | Acción |
|---|---|
| `cmd+c` / `cmd+v` | `copy` / `paste` |
| `cmd+plus`, `cmd+equal`, `cmd+shift+equal` / `cmd+minus` / `cmd+0` | `increase_font_size` / `decrease_font_size` / `reset_font_size` |
| `cmd+k` | `clear_screen` |
| `cmd+f` | `search` |
| `cmd+,` | `open_config` |
| `cmd+shift+,` | `reload_config` |
| `shift+pageup` / `shift+pagedown` | `scroll_up` / `scroll_down` (una página) |
| `cmd+home` / `cmd+end` | `scroll_to_top` / `scroll_to_bottom` |
| `cmd+backspace` / `ctrl+backspace` / `alt+backspace` | `send_text:\x15` / `\x17` / `\x1b\x7f` |
| `cmd+left` / `cmd+right` | `send_text:\x01` / `\x05` |
| `alt+left` / `alt+right` | `send_text:\x1bb` / `\x1bf` |

- **R6** En Linux, **cada `cmd` de la tabla se sustituye por `ctrl+shift`** (`ctrl+shift+c` copia). Las filas sin `cmd` no cambian (`shift+pageup`, `ctrl+backspace`, `alt+…`). La única excepción es `open_config`, que en Linux es `ctrl+,`: `cmd+,` y `cmd+shift+,` coincidirían en `ctrl+shift+,`. Dos filas que acaben en la misma combinación solo se admiten con la misma acción (las tres de `increase_font_size`); con otra, la tabla no se construye: es un fallo de programación y lo detecta un test, no el usuario.
- **R7** `ctrl+c` sigue siendo `^C` y no está en la tabla. `cmd`+`c` con la tabla sigue sin hacer nada si no hay selección (R11 de H6.2).
- **R8** Las acciones `scroll_*` solo valen en la pantalla principal: en la alternativa el atajo **no coincide** y la tecla llega a la aplicación como hoy (R13 de H6.1). Las demás acciones valen en las dos pantallas.

**Las acciones**
- **R9** `copy`, `paste`, `scroll_*` y `send_text` hacen lo que hacían los atajos fijos: mismo comportamiento, mismos tests. `send_text` escribe sus bytes en el PTY como una tecla: vuelve la vista al final y borra la selección.
- **R10** `increase_font_size` y `decrease_font_size` cambian el tamaño **1 pt**, entre **6 pt y 72 pt**, y `reset_font_size` vuelve al `font-size` de la configuración. El cambio se aplica como una recarga de `font-size` (se reconstruyen la fuente y el atlas y se reajusta la rejilla al tamaño de la ventana, con un solo `SIGWINCH`). Una recarga de la configuración en la que `font-size` **no cambia** respeta el tamaño elegido con los atajos; si cambia, manda el del archivo.
- **R11** `clear_screen` vacía el historial (como `CSI 3 J`) y envía `^L` (`\x0c`) al shell, que borra la pantalla y vuelve a pintar el prompt arriba. En la pantalla alternativa no hace nada y no envía nada.
- **R12** `reload_config` hace lo mismo que `SIGUSR2` ([H4.2](../H4.2-config-reload/spec.md)): recarga ya, sin esperar al silencio del archivo.
- **R13** `search` y `open_config` tienen atajo y **consumen la tecla** (no llega al shell), pero hoy solo dejan una línea `debug` («action not implemented yet»). Cada una se completa en su historia.

**El camino de las teclas (`utrr-app`)**
- **R14** El orden en `handle_key` es: `shift`+flechas con selección (R21 de H6.2), la tabla (R4) y `encode`. Las teclas se miran con la **tecla lógica sin modificadores** (la que daría sin `shift` ni `option`), para que `cmd+shift+,` y `option` no cambien de tecla según el teclado; `shift` solo cuenta como modificador.
- **R15** `encode` deja de conocer las convenciones de macOS: `Backspace` envía `DEL` (`\x7f`) con cualquier modificador excepto `alt`, que envía `ESC DEL`, y las flechas con `cmd` o `alt` envían la secuencia xterm con modificador. Las convenciones viven solo en la tabla, de modo que `unbind` (H7.2) las desactiva de verdad. Una combinación con `cmd` que no está en la tabla sigue sin enviar nada (reservada).
- **R16** Sin atajos del usuario, el comportamiento observable en macOS es el de hoy en todo lo que hoy existe: las mismas teclas producen los mismos bytes y las mismas acciones.

**Memoria y documentación**
- **R17** La tabla ocupa **≤ 4 KiB** en el montón y no se reconstruye ni se copia por sesión; una consulta no asigna memoria.
- **R18** Se actualizan `atajos.md` (quitar los avisos «Hoy… son fijos» de H6.1 y H6.2 que ya no valen, anotar que `search` y `open_config` aún no hacen nada, el tamaño de fuente y `clear_screen`), `arquitectura.md` y `memoria.md` (técnica y registro del incremento 7).

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Copiar, pegar, tamaño de fuente, limpiar pantalla, buscar, recargar y abrir configuración tienen atajo | R5, R9 a R13 | Tests de `utrr-input`: cada fila de R5 de `defaults(MacOs)` devuelve su acción. Tests de `utrr-app`: cada acción hace su efecto, con el terminal y el PTY de prueba | Parcial: la tabla y `scroll_of` tienen tests; el efecto de cada acción en `Gui` no tiene test automático: falta la ventana real |
| Edición de texto en macOS por defecto, como `send_text` | R5, R15, R16 | Tests de `utrr-input`: las seis filas de edición devuelven `SendText` con los bytes de R5; los mismos que antes daba `encode`; `encode` ya no los conoce | Cumplido |
| Un atajo del usuario sobrescribe al de por defecto | R3, R4 | Tests: `with_user` sustituye una combinación (misma y otra acción) y respeta el resto; sin atajo la tecla va a `encode` | Cumplido |
| En Linux, `cmd` es `ctrl+shift` | R6 | Tests: `defaults(Linux)` no tiene `cmd`, trae `ctrl+shift+c`, conserva `shift+pageup` y `ctrl+backspace`, usa `ctrl+,` para `open_config` y construirla comprueba que no hay choques | Cumplido |
| Las acciones de desplazamiento no valen en la alternativa | R8 | Test: `scroll_*` no coinciden con la alternativa activa; `copy` sí | Cumplido |
| Tamaño de fuente | R10 | Tests de `utrr-app`: ±1 pt, topes 6 y 72, `reset`, una recarga sin cambio de `font-size` lo respeta y con cambio lo sustituye | Parcial: pasos, topes y recarga tienen tests (funciones puras); falta ver el cambio en la ventana |
| `clear_screen` | R11 | Test de `utrr-app`/`utrr-term`: vacía el historial y escribe `\x0c`; en la alternativa, nada | Parcial: `Terminal::clear_history` tiene test; falta ver `cmd+k` en la ventana |
| Se ve en la ventana real | R5, R9 a R12 | Manual: `cmd+c`/`v`, `cmd`+`+`/`-`/`0`, `cmd+k`, `cmd+shift+,` tras editar el `.conf`, `cmd+backspace` y `alt+←/→` en zsh, `shift+PageUp` | Pendiente |
| Memoria | R17 | Test de `heap_bytes` ≤ 4 KiB; `get` devuelve una referencia y no asigna | Cumplido |
| Documentación | R18 | `atajos.md`, `arquitectura.md`, `memoria.md` | Cumplido |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido |

Los tests que hoy fijan `clipboard_key`, `scroll_key` y el `encode` de `cmd`/`alt`+`backspace`/flechas se migran a la tabla (R16 pide que las mismas teclas den lo mismo).

## Decisiones que necesito que apruebes
1. **Alcance de la tabla**: solo las acciones de R1. Los atajos de pestañas, barra lateral, `quit`, `select_all` y `jump_to_prompt` entran con la historia que crea su acción, para no tener atajos que consumen la tecla sin motivo. `search` y `open_config` sí entran ya, porque la historia lo pide, aunque no hagan nada hasta su historia (R13).
2. **Tecla sin modificadores y modificadores exactos** (R2, R14). `cmd+shift+]` es la tecla `]` con `shift`, no `}`. Es lo que permite escribir los atajos igual en cualquier teclado, y el coste es que winit da la tecla sin modificadores con una extensión de macOS (`key_without_modifiers`); en Linux se usa la tecla lógica en minúscula.
3. **`cmd+plus` y `cmd+equal` suben la fuente** (R5). En un teclado US `+` es `shift`+`=`, y pulsar `cmd`+`shift`+`=` debe subirla también; con «modificadores exactos» eso exige una tercera fila `cmd+shift+equal`, que añado. Quedan tres filas para `increase_font_size`.
4. **`clear_screen` = vaciar historial + `^L`** (R11), no un `CSI 2 J` escrito por uTrr en la rejilla: así el prompt vuelve a su sitio y el shell sabe que la pantalla está limpia. Si el programa en primer plano no es un shell, recibe un `^L`.
5. **El tamaño de fuente con atajos es de sesión** (R10): no se escribe en el `.conf`, y una recarga lo respeta salvo que `font-size` cambie.
6. **`encode` pierde las convenciones de macOS** (R15) en lugar de dejarlas como último recurso. Es lo que hace que `unbind` (H7.2) funcione. Por eso, con un atajo desactivado, `cmd+backspace` no envía nada y `alt+backspace` envía `ESC DEL` como cualquier terminal.
