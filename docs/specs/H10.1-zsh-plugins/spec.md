# Spec H10.1 — Plugins y temas

Historia: [incremento-10-zsh.md](../../historias/incremento-10-zsh.md#h101-plugins-y-temas)

**Estado: Verificada**

## Alcance
La mayoría de lo que necesitan los plugins y temas de zsh ya existe (truecolor, subrayado rizado y con color, bracketed paste, DECSCUSR, pantalla alternativa, reporte de foco, anchos Unicode, DA1/DA2/XTVERSION, `OSC 10`/`11`). Esta historia:

1. **Comprueba** que zsh se ve y se comporta igual que en otro terminal con oh-my-zsh, zinit, powerlevel10k (con *instant prompt*), zsh-autosuggestions, zsh-syntax-highlighting, fzf-tab y modo vi, con un entorno de prueba que no toca los archivos del usuario.
2. **Cubre los huecos** que hacen falta para que eso sea «sin parpadeos»: la salida sincronizada (`?2026`) y la consulta de modos (DECRQM), con la que los programas averiguan si el terminal la tiene.
3. **Fija con tests** las secuencias concretas que emiten zsh y estos plugins, para que un cambio futuro no las rompa.
4. **Registra las secuencias no soportadas**, para ver qué ignora Bamboo durante la comprobación en lugar de adivinarlo.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Inyección automática por `ZDOTDIR` y hooks propios | [H10.2](../../historias/incremento-10-zsh.md#h102-inyección-automática) |
| `OSC 7` y `OSC 133` (directorio y marcas de prompt) | H10.3, H10.4 y H10.5 |
| Consultar o cambiar la paleta (`OSC 4`), el color del cursor (`OSC 12`) y cambiar el fondo y el texto (`OSC 10`/`11` con un valor) | Más adelante: ninguno de los plugins de la historia los usa (decisión 4) |
| DECRQSS y XTGETTCAP | Más adelante, cuando un programa los necesite |
| Otros plugins o temas (starship, prezto, zim, antidote…) | No se prueban; deberían funcionar por lo mismo, pero no es un CA |
| Que los iconos de Nerd Font existan en la fuente del usuario | Es cosa de la fuente; H5.3 ya cubre el fallback |

## Requisitos

**Salida sincronizada (`bamboo-term`, `bamboo-app`)**
- **R1** `CSI ? 2026 h` empieza una actualización sincronizada y `CSI ? 2026 l` la termina. `Terminal` expone si hay una en curso; desde cuándo lo anota la aplicación. `ESC c` la termina. El cambio de pantalla no la toca.
- **R2** Mientras hay una en curso, la aplicación no dibuja el contenido nuevo del terminal: el último frame presentado se queda en pantalla. Lo demás (barra de pestañas, barra lateral, animaciones, avisos, cursor parpadeando) sigue dibujándose.
- **R3** Al terminar, se dibuja el contenido entero de una vez. Si una actualización dura más de **1 s** (un programa que se cuelga o termina sin cerrarla), se dibuja igualmente y se sigue dibujando con normalidad hasta el siguiente `?2026 h` (decisión 2).
- **R4** Solo afecta a la pestaña que la pide: las demás y su actividad (H8.6) no cambian. Una pestaña en segundo plano con una actualización en curso no retrasa nada.

**Consulta de modos (`bamboo-term`)**
- **R5** DECRQM privado, `CSI ? Ps $ p`, responde `CSI ? Ps ; Pm $ y` con `Pm` = `1` (activado) o `2` (desactivado) para los modos privados que Bamboo guarda como estado: `1`, `5`, `6`, `7`, `25`, `40`, `47`, `1000`, `1002`, `1003`, `1004`, `1006`, `1007`, `1047`, `1049`, `2004` y `2026` (`47`, `1047` y `1049` responden si la pantalla alternativa está activa); y `0` (desconocido) para cualquier otro. `3` (DECCOLM) y `1048` responden `0`: el primero depende de `?40` y el segundo no es un estado, solo guarda el cursor.
- **R6** DECRQM ANSI, `CSI Ps $ p`, responde `CSI Ps ; Pm $ y`: `20` (LNM) con `1` o `2`, y `0` para cualquier otro.
- **R7b** (añadido tras la comprobación manual) XTSAVE, `CSI ? Pm s`, guarda el estado de cada modo de R5 y XTRESTORE, `CSI ? Pm r`, lo vuelve a poner (como si llegara `h` o `l`). Guardar otra vez un modo sustituye lo guardado; restaurar uno que no se guardó no hace nada; los modos que R5 no conoce se ignoran (y se registran, R10). `ESC c` olvida lo guardado. Se guarda como mucho una entrada por modo de R5.
- **R7** Como las demás consultas (H3.3 R1, R8, R9): no cambia el estado, va a la cola acotada y no se responde con la marca de ignorada o con varios parámetros.

**Secuencias de zsh y sus plugins (`bamboo-term`, tests)**
- **R8** Se fijan con tests de `bamboo-term` las secuencias que emiten zsh y estos plugins, tal como las emiten:
  - `PROMPT_SP`: el `%` en vídeo inverso seguido de `columnas − 1` espacios y `CR`, con y sin una línea sin terminar delante, deja el cursor al principio de una línea vacía sin desplazar de más.
  - `RPROMPT` que acaba en la última columna: no desplaza la pantalla y el cursor vuelve a la izquierda con `CR`/`CUB` (espera de ajuste).
  - El *instant prompt* de powerlevel10k: el prompt guardado se escribe, se borra (`CSI J`) y se vuelve a escribir en el mismo sitio sin dejar restos.
  - zle con teclas de aplicación (`CSI ? 1 h`, `ESC =`) al empezar a editar y su desactivación al ejecutar.
  - fzf-tab: fzf con `--height` (sin pantalla alternativa), que pide la posición del cursor (`CSI 6 n`), desactiva el ajuste de línea (`CSI ? 7 l`) y deja la pantalla como estaba al salir.
  - Modo vi: DECSCUSR `2` (bloque) y `6` (barra) al cambiar de modo, y `0` al ejecutar un comando.
  - zsh-syntax-highlighting y zsh-autosuggestions: subrayado (`SGR 4`/`24`), colores 256 (`38;5;n`) y texto atenuado (`SGR 2`) que se borra con `CSI K`.
- **R9** Ninguna de las secuencias de R8 deja caracteres visibles que no sean texto del programa.

**Registro de lo no soportado (`bamboo-term`)**
- **R10** Cada secuencia que `Terminal` ignora por no soportarla (CSI, OSC, ESC y DCS) se registra con `tracing` en el nivel `debug` y el destino `bamboo_term::unsupported`, con la secuencia en forma legible (`CSI ? 2027 h`, `CSI 3 SP x`, `OSC 4 ?`, `ESC # 3`, `DCS + q`). El `ESC \` que termina un `OSC` o un `DCS` no se registra. Las que se ignoran a propósito por estar fuera de alcance de esta historia (`OSC 7`, `OSC 133`) también. No se registra el texto de títulos ni de otros `OSC` con datos del usuario: solo el número y, si es una consulta, `?`; de un `DCS`, solo los intermedios y la acción (decisión 3).
- **R11** Con el registro desactivado (lo normal) no cuesta nada: ni se formatea la secuencia ni se reserva memoria.

**Comprobación manual (`scripts`)**
- **R12** `scripts/zsh-plugins.sh <omz|zinit>` prepara un entorno de prueba en `$TMPDIR/bamboo-zsh-plugins/` (un `ZDOTDIR` propio, los plugins clonados con `git`) y abre zsh con él. No lee ni modifica `~/.zshrc`, `~/.zshenv`, `~/.p10k.zsh` ni nada fuera de ese directorio. `scripts/zsh-plugins.sh clean` lo borra.
  - `omz`: oh-my-zsh, powerlevel10k con *instant prompt* (configuración `lean` incluida en p10k, sin asistente), y los plugins `git`, `vi-mode`, `fzf-tab`, `zsh-autosuggestions` y `zsh-syntax-highlighting`.
  - `zinit`: zinit cargando powerlevel10k (también con *instant prompt*), `fzf-tab`, `zsh-autosuggestions`, `zsh-syntax-highlighting` y `zsh-vi-mode`.
- **R13** La lista de comprobación manual está en el diseño. Lo que falle se anota allí y se corrige o se aplaza con su motivo, como con `vttest` en H3.3.

**Documentación**
- **R14** Se actualizan `integracion-zsh.md` (compatibilidad: salida sincronizada, DECRQM; cómo probar), `memoria.md` y la tabla de specs.

**Memoria**
- **R15** La salida sincronizada guarda un `bool` por terminal y un instante por ventana (el de la pestaña activa); no se copia la rejilla. DECRQM no reserva nada fuera de la cola acotada. XTSAVE guarda como mucho 17 pares `(u16, bool)` por terminal.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Salida sincronizada | R1 | Tests de `bamboo-term`: `?2026 h`/`l`, el instante, `ESC c`, el cambio de pantalla | Pasa (tests de `bamboo-term`) |
| Sin dibujar a medias | R2–R4 | Tests de la lógica de cuándo dibujar (separada de winit): en curso, terminada, pasado 1 s, otra pestaña. Manual: `scripts/sync.sh` (dibuja una pantalla línea a línea despacio dentro de `?2026`) se ve de golpe; sin `?2026`, línea a línea | Pasa (tests de `sync.rs`, test de píxeles de la rejilla retenida y `scripts/sync.sh` en Bamboo, manual del usuario) |
| DECRQM | R5–R7 | Tests de `bamboo-term`: cada modo soportado activado y desactivado, uno desconocido, ANSI `20` y otro, la marca de ignorada, varios parámetros. `scripts/queries.sh` con las nuevas filas | Pasa (tests de `bamboo-term`; `scripts/queries.sh` en Bamboo: todas `ok`, con `OSC 10`/`11` comprobando solo el formato porque el color depende de la configuración) |
| XTSAVE y XTRESTORE | R7b | Tests de `bamboo-term`: guardar, cambiar y restaurar (`?7`, como fzf), varios modos a la vez, guardar de nuevo, restaurar sin guardar, `ESC c`, la pantalla alternativa y el cursor | Pasa (tests de `bamboo-term`) |
| Secuencias de zsh | R8, R9 | Tests de `bamboo-term`, uno por cada punto de R8, con la pantalla resultante comparada entera | Pasa (tests de `bamboo-term`, a partir de grabaciones de zsh 5.9 con p10k) |
| Registro | R10, R11 | Tests de `bamboo-term` con un suscriptor de prueba: lo que se registra y su forma; los títulos no aparecen. Sin suscriptor, ningún formateo (test con un contador) | Pasa (tests de `bamboo-term`) |
| Plugins y temas | R12, R13 | Manual con `scripts/zsh-plugins.sh omz` y `zinit`, y con la configuración real del usuario: la lista del diseño, sin parpadeos, desalineaciones ni secuencias visibles; con `RUST_LOG=bamboo_term::unsupported=debug`, lo registrado se revisa y se anota | Pasa (manual del usuario con `omz`, `zinit` y su configuración, con fzf instalado; lo registrado está anotado en el diseño) |
| Documentación | R14 | `integracion-zsh.md`, `memoria.md`, tabla de specs | Hecho |
| Memoria | R15 | `memoria.md` | No se midió el `footprint`, por decisión del usuario: no hay nada que crezca con el uso (un `bool` y como mucho 17 pares por terminal, un instante por ventana), y las pestañas y ventanas con p10k ya se midieron en H8.x y H9.4 (ver `memoria.md`) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa (fmt, clippy y test en local; CI al abrir la PR) |

## Decisiones que necesito que apruebes
1. **Añadir la salida sincronizada (`?2026`) aunque la historia no la nombra.** «Sin parpadeos» depende de ella: p10k, fzf, neovim y otros la usan para que el terminal no dibuje una pantalla a medio escribir. Hoy Bamboo puede dibujar entre dos lecturas del PTY y enseñar el prompt borrado un frame. DECRQM va con ella porque es como los programas preguntan si existe.
2. **Límite de 1 s para una actualización sincronizada.** Es el que usan Ghostty y la propuesta original de la especificación; protege de un programa que se cuelga dentro de una. Alternativa: 150 ms (kitty, foot), más reactivo si algo va mal pero puede cortar una actualización grande legítima.
3. **Registrar lo no soportado con `tracing` en `bamboo-term`.** Añade `tracing` como dependencia de `bamboo-term` (ya lo usa `bamboo-app`). Sirve para esta historia y para las siguientes. Alternativa: un contador o lista en `Terminal` que la aplicación consulta; más código y no da contexto.
4. **`OSC 4`, `OSC 12` y fijar `OSC 10`/`11` quedan fuera**, aunque H3.3 los aplazó al incremento 10. Ninguno de los plugins de la historia los usa; si el registro (R10) muestra que alguno sí, se añaden aquí.
5. **Probar en un entorno aislado y clonar los plugins con `git`.** El script descarga oh-my-zsh, zinit, powerlevel10k y los plugins desde GitHub a `$TMPDIR`. fzf-tab necesita el binario `fzf`, que no tienes instalado: `brew install fzf` queda a tu decisión (no lo hago yo); sin él, fzf-tab se prueba solo hasta donde llega y se anota.
6. **No se guardan grabaciones reales de la salida de zsh en el repositorio.** Llevarían rutas, usuario y máquina. Los tests de R8 escriben a mano las secuencias, copiadas de lo que emiten zsh y los plugins.
7. **La rama sale de `main`** (`feat/zsh-plugins`).
