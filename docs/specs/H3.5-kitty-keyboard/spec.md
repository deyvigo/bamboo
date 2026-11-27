# Spec H3.5 — Protocolo de teclado ampliado

Historia: [incremento-03-pantalla-completa.md](../../historias/incremento-03-pantalla-completa.md#h35-protocolo-de-teclado-ampliado)

**Estado: Verificada**

## Alcance
Con la codificación clásica, `Enter` y `shift+Enter` envían el mismo `\r`, y lo mismo pasa con `Tab`/`ctrl+Tab`, `Backspace`/`shift+Backspace` o `Escape` y el comienzo de una secuencia. Las aplicaciones modernas (Claude Code, `neovim`, `helix`, `fish`) resuelven esto con el [protocolo de teclado de kitty](https://sw.kovidgoyal.net/kitty/keyboard-protocol/): la aplicación consulta si el terminal lo soporta y, si es así, pide recibir las teclas en forma `CSI … u`. Esta historia implementa ese protocolo con el nivel **1, «desambiguar»**, que basta para que `shift+Enter` haga un salto de línea en Claude Code sin configurar nada. Las aplicaciones que no lo piden siguen recibiendo exactamente los mismos bytes que hoy.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Nivel 2 (eventos de repetición y de soltar la tecla) | Más adelante |
| Nivel 4 (teclas alternativas: la versión con `shift` y la del teclado base) | Más adelante |
| Nivel 8 (todas las teclas como secuencias, también el texto sin modificadores) | Más adelante |
| Nivel 16 (texto asociado a la tecla) | Más adelante |
| `modifyOtherKeys` de xterm (`CSI > 4 ; n m`) | Más adelante (decisión 4) |
| Teclas sin representación en la codificación clásica (`F13`–`F35`, teclas multimedia, modificadores solos) | Más adelante |
| Cambiar los bytes por defecto de `shift+Enter` sin protocolo | No se hará (decisión 3) |

## Requisitos

**Estado del protocolo (`bamboo-term`)**
- **R1** `Terminal` guarda las *banderas* del protocolo de teclado: un número cuyos bits activan las mejoras. Solo se acepta el bit 1 (desambiguar); los demás bits que pida la aplicación se descartan al guardar, de modo que la consulta (R3) responde solo lo que el terminal hace de verdad. Al empezar, las banderas valen 0 y todo funciona como hoy.
- **R2** Las órdenes del protocolo:
  - `CSI > flags u` apila las banderas actuales y pone `flags` (sin parámetro, 0).
  - `CSI < n u` desapila `n` entradas (sin parámetro, 1) y restaura las banderas de la última que se quita. Desapilar más de las que hay deja la pila vacía y las banderas en 0.
  - `CSI = flags ; modo u` cambia las banderas sin apilar: modo 1 (o sin modo) las sustituye, 2 activa los bits dados y 3 los desactiva.
  - Cualquier otra forma se ignora sin romper el flujo.
- **R3** `CSI ? u` responde `CSI ? flags u` con las banderas actuales por el canal de respuestas de H3.3.
- **R4** La pantalla principal y la alternativa tienen cada una su pila y sus banderas, como pide el protocolo: entrar en la pantalla alternativa no hereda las banderas de la principal, y al salir vuelven las que había. `ESC c` vacía las dos pilas y pone las banderas en 0.
- **R5** La pila tiene un máximo de 16 entradas por pantalla. Apilar con la pila llena descarta la entrada más antigua. Una aplicación que apila sin desapilar nunca hace crecer la memoria.
- **R6** `CSI u` sin intermediarios sigue siendo «restaurar el cursor» (SCORC), como hoy.

**Codificación con «desambiguar» (`bamboo-input`)**
- **R7** Con el bit 1 activo, las teclas se codifican así (donde `m` es el parámetro de modificador `1 + shift(1) + alt(2) + ctrl(4)`, y se omite `;m` cuando vale 1):
  - `Escape` → `CSI 27 u` (con modificadores, `CSI 27 ; m u`).
  - `Enter`, `Tab` y `Backspace` **sin** modificadores → `\r`, `\t` y `DEL` como hoy (y `Enter` sigue respetando LNM). **Con** modificadores → `CSI 13 ; m u`, `CSI 9 ; m u` y `CSI 127 ; m u`. Así, `shift+Enter` envía `CSI 13 ; 2 u`. `shift+Tab` envía `CSI 9 ; 2 u` en lugar de `CSI Z`.
  - El texto sin modificadores, o con solo `shift`, se envía tal cual (`a`, `A`, `ñ`, `@`).
  - Una tecla de texto con `ctrl` o con `alt` que actúa como Meta → `CSI código ; m u`, donde `código` es el punto Unicode de la tecla **sin `shift`** y en minúscula (`ctrl+c` → `CSI 99 ; 5 u`, `ctrl+shift+a` → `CSI 97 ; 6 u`, `alt+x` con Meta → `CSI 120 ; 3 u`). Con `option` componiendo caracteres (sin Meta), el carácter compuesto es texto y se envía tal cual.
  - Flechas, `Home`, `End`, `Insert`, `Delete`, `PageUp`, `PageDown` y `F1`–`F12` mantienen sus secuencias de H3.4 (con el parámetro de modificador de xterm), que el protocolo ya considera no ambiguas. DECCKM sigue aplicándose a las flechas sin modificadores.
  - Las teclas del teclado numérico que producen texto (dígitos, `.`, `/`, `*`, `-`, `+`, `,`) envían su texto, como cualquier tecla de texto (con `ctrl` o Meta, `CSI código ; m u` con el código del carácter). El intro del teclado numérico, que no produce texto, envía `CSI 57414 u` (con `;m` si hay modificadores). DECKPAM no se aplica mientras el bit 1 está activo. Es lo que hace kitty.
- **R8** Las combinaciones con `cmd` siguen sin producir bytes (son de los atajos), y los atajos de Bamboo se resuelven antes de codificar, como hoy. Si el usuario redefine `shift+enter` con `send_text`, gana el atajo.
- **R9** Con las banderas en 0, `encode` produce exactamente los mismos bytes que antes de esta historia para todas las teclas y modificadores (las pruebas de H2.3, H3.4 y H7 no cambian).

**Aplicación (`bamboo-app`)**
- **R10** La aplicación lee las banderas de la pantalla activa junto con los demás modos de entrada y se las pasa a `bamboo-input`. Para el punto Unicode de R7 usa la tecla sin modificadores que da winit, no el texto producido.

**Memoria**
- **R11** El estado son dos pilas de 16 bytes como máximo. El `footprint` en reposo y con Claude Code abierto no cambia de forma medible respecto a la última medición de [memoria.md](../../memoria.md).

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Pila, banderas y consulta | R1–R3, R5, R6 | Tests de `bamboo-term`: apilar, desapilar de más, `=` con los tres modos, consulta, bits no soportados descartados, límite de 16, `CSI u` sigue restaurando el cursor | Pasa (tests de `keyboard.rs` y `terminal.rs`) |
| Pantallas y reinicio | R4 | Tests de `bamboo-term`: banderas separadas en la pantalla alternativa, restauradas al salir; `ESC c` las borra | Pasa (tests de `terminal.rs`) |
| Codificación desambiguada | R7, R8 | Tests de `bamboo-input`: cada caso de R7 con y sin modificadores, LNM, Meta y `option` componiendo, teclado numérico, `cmd` sin salida | Pasa (tests `kitty_*` de `bamboo-input`) |
| Sin protocolo, nada cambia | R9 | Los tests existentes de `bamboo-input` pasan sin tocarlos, más uno que recorre todas las teclas y modificadores con banderas 0 | Pasa (tests anteriores sin cambios; `without_the_protocol_shift_enter_is_still_a_return` y `kitty_leaves_the_other_keys_as_they_were`) |
| Tecla sin modificadores | R10 | Test de `bamboo-app` con la traducción separada de winit: `ctrl+shift+a` da el código de `a` | Pasa (tests de `pointer.rs`: `the_kitty_protocol_sends_the_key_without_modifiers` y `the_keyboard_flags_turn_on_disambiguate`) |
| Claude Code | todos | A mano en Bamboo: en Claude Code, `shift+Enter` inserta un salto de línea y `Enter` envía; al salir, `shift+Enter` en zsh se comporta como antes (no aparece `;2;13~` ni similar) | Pasa (a mano en Bamboo) |
| Otras aplicaciones | R4, R9 | A mano: `vim` y `less` funcionan igual; `nvim` (si está instalado) distingue `ctrl+i` de `Tab` | Pasa en `vim` y `less` (a mano: `shift+Enter` hace lo mismo que `Enter`, porque no piden el protocolo); `nvim` no se probó |
| Memoria | R11 | `footprint` en reposo y con Claude Code abierto, registrado en [memoria.md](../../memoria.md) | Pasa (89 MB con foco y 47 MB sin foco con Claude Code abierto; la diferencia con H9.4 es `IOSurface`, por el tamaño de la ventana; no se midió en reposo en el mismo proceso) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa |

## Referencias comprobadas
- [Protocolo de teclado de kitty](https://sw.kovidgoyal.net/kitty/keyboard-protocol/): pila, `CSI = flags ; modo u`, pilas separadas por pantalla, desalojo de la entrada más antigua con la pila llena, límite de tamaño a criterio del terminal, códigos funcionales y código sin `shift` para el texto.
- `kitty/key_encoding.c` (rama `master`): con «desambiguar», `Enter`, `Tab` y `Backspace` sin modificadores dan `\r`, `\t` y `DEL`; con modificadores, `CSI 13 / 9 / 127 ; m u` (también `shift+Tab`). `Escape` da `CSI 27 u`. Las teclas que producen texto imprimible se envían como texto. La documentación dice que estas tres teclas «generan los mismos bytes que en modo clásico», pero el código solo lo hace sin modificadores; seguimos el código, que es lo que esperan las aplicaciones.
- Claude Code 2.1.332: consulta `CSI ? u` y, si hay respuesta, activa las teclas ampliadas con `CSI < u`, `CSI > 5 u` (bits 1 y 4) y `CSI > 4 ; 2 m`. Al salir, `CSI < u` y `CSI > 4 m`. Sin respuesta, y sin un `TERM_PROGRAM` conocido (`ghostty`, `kitty`, `iTerm.app`, `WezTerm`…), no activa nada, que es lo que pasa hoy en Bamboo.

## Decisiones que necesito que apruebes
1. **Solo el nivel 1 (alcance, R1).** Es el que piden Claude Code, `fish` y la mayoría de editores para lo que importa: distinguir `shift+Enter`, `ctrl+i`/`Tab` y `Escape`. Los niveles 2, 4, 8 y 16 piden eventos de soltar y teclas alternativas que winit expone de forma desigual en macOS; se pueden añadir sin cambiar lo de esta historia. Como la consulta responde solo el bit 1, las aplicaciones saben que el resto no está.
2. **Como H3.5, en el incremento 3.** Es la continuación de H3.4, que dejó «protocolo de teclado ampliado» como «Más adelante».
3. **No cambiar `shift+Enter` sin protocolo (R9).** Una alternativa sería enviar siempre `ESC \r` para `shift+Enter`, pero eso cambiaría el comportamiento en zsh y en programas que esperan `\r`. Ghostty y kitty tampoco lo hacen: envían `\r` salvo que la aplicación pida el protocolo. Quien lo quiera puede usar `keybind = shift+enter=send_text:\x1b\r` (H7.4).
4. **Sin `modifyOtherKeys` (alcance).** Claude Code (2.1.332) envía a la vez `CSI > 5 u` y `CSI > 4 ; 2 m`, y entiende tanto `CSI 13 ; 2 u` como `CSI 27 ; 2 ; 13 ~`; con el protocolo de kitty basta. `CSI > 4 ; n m` se sigue ignorando (Bamboo ya lo hace), así que no hay riesgo de que una aplicación que termina mal deje la shell recibiendo `CSI 27 ; … ~` (el `;2;13~` que aparece en otros terminales).
5. **Pila de 16 entradas (R5).** El protocolo no fija un tamaño; kitty usa un límite parecido. Protege de aplicaciones que apilan sin desapilar.
