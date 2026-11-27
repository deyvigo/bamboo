# Spec H7.2 — Redefinición

Historia: [incremento-07-atajos.md](../../historias/incremento-07-atajos.md#h72-redefinición)

**Estado: Verificada**

## Alcance
[H7.1](../H7.1-default-keybinds/spec.md) dejó la tabla `Keybinds` con una capa de usuario (`with_user`) que nadie rellena. Esta historia la rellena desde el `.conf`: la clave repetible `keybind = <atajo>=<acción>` redefine un atajo, `keybind = <atajo>=unbind` lo desactiva y `keybind = clear` quita todos los de por defecto. Los conflictos entre líneas del usuario se avisan y los cambios se aplican con la recarga en caliente ([H4.2](../H4.2-config-reload/spec.md)).

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Secuencias `ctrl+a>c` y `keybind-sequence-timeout` | H7.3. Hasta entonces una línea con `>` se acepta y se ignora sin aviso, como las claves de `PENDING` |
| `send_text:<texto>` y sus escapes | H7.4. Hasta entonces una línea con `send_text:` avisa «not available yet» y no se aplica |
| `bamboo +list-actions` y `+list-keybinds` | H7.5 |
| Acciones de incrementos que no han llegado (`new_tab`, `goto_tab:N`, `toggle_sidebar`, `jump_to_prompt:±1`, `select_all`, `quit`…) | Su incremento. Se aceptan y se ignoran sin aviso, para que `docs/ejemplos/bamboo.conf` no llene el título de avisos; no desactivan ni cambian nada |
| `toggle_fullscreen` | H7.7 |
| `cmd` = `ctrl+shift` en la configuración del usuario en Linux | No se hace (decisión 3) |

## Requisitos
**Sintaxis (`bamboo-input`, sin winit)**
- **R1** El valor de `keybind` es `<atajo>=<acción>`, partido en el **primer** `=`. El atajo son modificadores y una tecla unidos por `+`: `cmd+shift+,`. El valor `clear` solo (sin `=`) es la directiva de R6. Los espacios alrededor de cada parte se ignoran y las mayúsculas no cuentan.
- **R2** Modificadores: `cmd` o `super`, `ctrl` o `control`, `alt`, `opt` o `option`, y `shift`. Repetir un modificador (`cmd+cmd+c`) es un error.
- **R3** Teclas: una letra, un dígito o un signo suelto (`,` `.` `/` `[` `]` `;` `'` `` ` `` `\` `-`); los nombres `enter` (o `return`), `tab`, `backspace`, `escape` (o `esc`), `space`, `up`, `down`, `left`, `right`, `home`, `end`, `insert`, `delete`, `pageup`, `pagedown` y `f1`…`f12`; y los de los signos que la sintaxis ocupa o que se confunden: `plus` (`+`), `equal` (`=`) y `minus`, `comma`, `period`, `slash`, `backslash`, `semicolon`, `quote`, `grave`, `bracket_left`, `bracket_right` como alias de su signo. Una tecla distinta es un error.
- **R4** La acción (las mayúsculas no cuentan) es `copy`, `paste`, `scroll_up`, `scroll_down`, `scroll_to_top`, `scroll_to_bottom`, `increase_font_size`, `decrease_font_size`, `reset_font_size`, `clear_screen`, `search`, `reload_config`, `open_config` o `unbind`. Una acción con argumento sin que lo admita (`copy:1`) es un error. Un nombre desconocido es un error que sugiere el más parecido («unknown action `copi`; did you mean `copy`?»). Las acciones de la lista «fuera de alcance» no son un error (se ignoran).
- **R5** `Trigger` y `Action` tienen una forma de texto canónica (`cmd+shift+comma`, `scroll_up`) que el analizador lee de vuelta con el mismo resultado; la usan `+show-config` y los avisos.

**Directivas y capas**
- **R6** El valor `clear` quita **todos los atajos por defecto y los del usuario escritos antes**; los que vengan después se aplican sobre la tabla vacía. `keybind =` sin valor (restablecer, como en las demás claves) vacía la lista del usuario: vuelven los de por defecto.
- **R7** `keybind = <atajo>=unbind` quita ese atajo de la tabla, sea de por defecto o del usuario anterior; la tecla vuelve a `encode`. Un `unbind` de una combinación que no está en la tabla no hace nada ni avisa.
- **R8** `keybind = <atajo>=<acción>` pone la acción en esa combinación, sobrescribiendo la de por defecto o la anterior del usuario. Las directivas se aplican **en orden de aparición** (también a través de `include`, que ya acumula las claves repetibles).
- **R9** `Keybinds::with_directives(base, &[Directive])` aplica la lista a la tabla de por defecto y la devuelve; `with_user` desaparece. La tabla resultante se comparte con `Arc` como hasta ahora y es inmutable.

**Avisos**
- **R10** Un valor que no se entiende avisa con el mismo formato que las demás claves, en su línea: «`keybind`: unknown key `foo` in `cmd+foo=copy`», «unknown modifier `hyper`», «`copy` takes no argument», «expected `shortcut=action`»; todos acaban con «in `<valor>`». Esa línea no cambia nada y las siguientes se aplican.
- **R11** **Conflicto**: dos líneas del usuario (desde el último `clear`) para la misma combinación con acciones distintas. Avisa en la línea de la segunda («`cmd+j` is already bound to `copy` at bamboo.conf:12; `paste` replaces it») y **prevalece la última**. La misma acción repetida, sobrescribir un atajo de por defecto y un `unbind` posterior no son conflicto.

**Recarga en caliente**
- **R12** Los cambios de `keybind` se aplican al guardar el archivo y con `reload_config`, sin reiniciar. `Settings` lleva la tabla (`Arc<Keybinds>`); `diff` marca `keybinds` solo si la tabla resultante cambia (un `keybind` que repite un atajo de por defecto no cambia nada), y `Gui` lee siempre la tabla de `Settings`.
- **R13** Una línea mal escrita no desactiva los atajos que ya funcionaban: se ignora esa línea y el resto de la tabla se reconstruye con la lista nueva.

**Herramientas y documentación**
- **R14** `keybind` sale de `PENDING`. `+show-config` escribe una línea `keybind = <atajo>=<acción>` por directiva (y `keybind = clear` donde lo hubiera) y la plantilla trae un ejemplo comentado. `bamboo-config` depende de `bamboo-input`, que no tiene dependencias.
- **R15** Se actualizan `atajos.md`, `configuracion.md` (la clave `keybind`, con las teclas y los modificadores), `docs/ejemplos/bamboo.conf` y `memoria.md` (técnica y registro).

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| `unbind` desactiva un atajo y `clear` quita todos los defaults | R6, R7, R8, R9 | Tests de `bamboo-input`: `with_directives` con `unbind` de un atajo de por defecto y de uno del usuario; `clear` deja la tabla vacía y lo escrito después se aplica; `clear` quita lo del usuario anterior; el orden importa. Tests de `bamboo-config`: la lista sale del archivo, también con `include` | Cumplido |
| La sintaxis | R1 a R5 | Tests de `bamboo-input`: cada modificador, alias y tecla de R2 y R3; `cmd+==copy` no es un atajo válido pero `cmd+equal=copy` sí; ida y vuelta de la forma canónica para todas las teclas | Cumplido |
| Los errores se avisan sin romper el resto | R4, R10, R13 | Tests de `bamboo-config`: cada error de R10 da un aviso en su línea y las demás líneas siguen; una acción de otro incremento no avisa; `send_text:` y las secuencias según «fuera de alcance» | Cumplido |
| Los conflictos se reportan como aviso | R11 | Tests de `bamboo-config`: dos acciones para la misma combinación avisan con la línea anterior y gana la última; misma acción, sobrescribir un default y `unbind` no avisan; `clear` reinicia el recuento | Cumplido |
| Los cambios se aplican con la recarga en caliente | R12, R13 | Tests de `bamboo-app`: `Settings` de un archivo con `keybind`; `diff` marca `keybinds` al cambiar la tabla y no al repetir un default | Cumplido |
| Se ve en la ventana real | R6 a R8, R12 | Manual: `keybind = cmd+k=unbind` y guardar (`cmd+k` ya no limpia), `keybind = cmd+j=copy` y `keybind = clear`, una línea mala (aviso en el título y el resto sigue) | Cumplido |
| `+show-config` y plantilla | R14 | Tests de `bamboo-config`: `effective` escribe las directivas en el orden del archivo y se vuelven a leer iguales; la plantilla trae `keybind` | Cumplido |
| Documentación | R15 | `atajos.md`, `configuracion.md`, `bamboo.conf`, `memoria.md` | Cumplido |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido |

## Decisiones que necesito que apruebes
1. **El analizador vive en `bamboo-input` y la configuración guarda las directivas ya analizadas** (`Vec<Directive>` en `Config`, `bamboo-config` depende de `bamboo-input`). Así el aviso sale en la línea del archivo, con el mensaje del error de verdad, y `+show-config` escribe la forma canónica. La alternativa (guardar texto y analizar en `bamboo-app`) pierde la línea y los avisos.
2. **`clear` también quita lo escrito antes por el usuario** (R6), no solo los de por defecto: se lee como «empezar de cero desde aquí». `keybind =` sin valor, en cambio, devuelve los de por defecto.
3. **En la configuración, `cmd` es siempre la tecla del sistema** (`Super`/`⌘`), también en Linux. La sustitución `cmd` → `ctrl+shift` es de la tabla de por defecto, no de lo que escribe el usuario: en Linux se escribe `ctrl+shift+c` y punto. Así un `.conf` dice lo mismo en cualquier máquina.
4. **`=`, `+` y `>` no se escriben como tecla**: se usan `equal`, `plus` y (en H7.3) el `>` solo separa pasos. Es lo que hace analizable `cmd+shift+=` sin ambigüedad, a cambio de que `cmd+==copy` sea un error.
5. **Las acciones de incrementos futuros se aceptan y se ignoran sin aviso** (como las claves de `PENDING`), y `send_text:` avisa de que aún no existe, porque ignorarlo en silencio dejaría al usuario sin saber por qué su atajo no manda nada. Las secuencias `a>b` se ignoran sin aviso hasta H7.3.
6. **Un conflicto es solo entre líneas del usuario** (R11). Redefinir un atajo de por defecto es el uso normal y no avisa.
