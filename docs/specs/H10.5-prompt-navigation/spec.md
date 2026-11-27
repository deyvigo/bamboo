# Spec H10.5 — Navegación por prompts

Historia: [incremento-10-zsh.md](../../historias/incremento-10-zsh.md#h105-navegación-por-prompts)

**Estado: Verificada**

## Alcance
1. La integración de zsh marca dónde empieza cada prompt y dónde empieza la salida de cada comando, con `OSC 133`.
2. `Terminal` guarda esas marcas en las filas, de modo que sobreviven al historial comprimido, al reflow y al redibujo del prompt.
3. `jump_to_prompt:±N` desplaza la vista al prompt anterior o siguiente.
4. `select_command_output` selecciona la salida del comando que está bajo el ratón.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Código de salida (`OSC 133;D`) y aviso de comando terminado | No se usan ahora; H10.4 dejó fuera el estado (decisión 2) |
| Marcas de bash y fish | No se inyecta nada en ellas; si un programa emite `OSC 133` por su cuenta, también vale |
| Saltar entre prompts con el ratón, o resaltar el prompt al pasar por encima | No se hace |
| Copiar directamente la salida | Se selecciona; `cmd+c` la copia (H6.2) |
| Búsqueda (`search`) | H11 |

## Requisitos

**Emitir las marcas (`shell-integration/zsh/bamboo.zsh`)**
- **R1** El inicio del prompt (`OSC 133;A`) se emite en `precmd`. Zsh ya ha pintado entonces el `%` de `PROMPT_SP` y ha vuelto al principio de la fila donde va el prompt (comprobado con zsh 5.9 tras un `printf foo`), así que la marca cae en esa fila (decisión 1). `PS1` no se toca.
- **R2** El inicio de la salida (`OSC 133;C`) se emite en `preexec`, cuando el comando empieza.
- **R3** Nada de esto escribe en la pantalla ni cambia el prompt.

**Guardar las marcas (`bamboo-term`)**
- **R4** `OSC 133;A` marca como **prompt** la fila del cursor, y `OSC 133;C` la marca como **salida**. Los parámetros extra (`;aid=…`, `;cl=m`) se ignoran. `OSC 133;B` y `OSC 133;D` se aceptan sin hacer nada ni registrarse como no soportados. En la pantalla alternativa no se marca nada.
- **R5** La marca es de la fila. Se guarda en la primera celda, con dos bits nuevos de `Cell::flags`, así que pasa al historial comprimido y por el reflow igual que la celda (decisión 3).
- **R6** La marca **no se pierde** cuando se escribe o se borra en la fila: al imprimir, al borrar la línea o parte de ella (`EL`), al borrar la pantalla desde o hasta el cursor (`ED 0`, `ED 1`) y al insertar, borrar o limpiar caracteres (`ICH`, `DCH`, `ECH`). Zsh y p10k redibujan así el prompt. Desaparece con la fila: al borrar la pantalla entera o el historial (`ED 2`, `ED 3`, `cmd+k`), con `ESC c` y cuando la fila sale del historial.

**Saltar (`bamboo-input`, `bamboo-term`, `bamboo-app`)**
- **R7** Acción `jump_to_prompt:N`, con `N` entero distinto de 0 (`-1`, `+1`, `-3`). Sale de las acciones «de incrementos posteriores». Atajos por defecto: `cmd+shift+up` (`-1`) y `cmd+shift+down` (`+1`). Solo en la pantalla principal, como `scroll_*`.
- **R8** `jump_to_prompt:-N` deja arriba de la vista la fila del N-ésimo prompt por encima de la primera fila de la vista; si hay menos, el más antiguo. `+N` hace lo mismo hacia abajo. Si ese prompt no puede quedar arriba porque está en las últimas filas, la vista vuelve al final y sigue la salida nueva, como `scroll_to_bottom`. Sin prompts en esa dirección no hace nada.

**Seleccionar la salida (`bamboo-input`, `bamboo-term`, `bamboo-app`)**
- **R9** Acción `select_command_output`, con el atajo `cmd+shift+a` por defecto (decisión 5). Solo en la pantalla principal.
- **R10** Un **comando** va desde una fila marcada como prompt hasta la anterior al siguiente prompt (o la última fila con texto, si es el último). Su **salida** va desde su fila marcada como salida hasta el final del comando, sin las filas en blanco del final. La acción selecciona por filas enteras la salida del comando bajo el ratón. Si el ratón no está sobre el terminal, o el comando no tiene salida, selecciona la del último comando que la tenga (decisión 4). Sin ninguno no hace nada. La selección queda como una hecha con el ratón: `cmd+c` la copia y se ve aunque la vista esté desplazada.

**Documentación**
- **R11** Se actualizan `integracion-zsh.md` (las secuencias emitidas), `atajos.md` (las acciones y sus atajos), `memoria.md` y la tabla de specs.

**Memoria**
- **R12** Las marcas son dos bits de una celda que ya existe (`Cell` sigue ocupando 8 bytes). Saltar y seleccionar recorren el historial sin copiarlo, desde la vista hacia fuera, y se detienen en cuanto encuentran lo que buscan.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| zsh emite `OSC 133` | R1–R3 | Tests de `bamboo-shell` con el zsh real en un terminal (`script`): `A` llega después del `%` de `PROMPT_SP` (tras un `printf foo`) y antes del texto del prompt; `C` antes de la salida del comando; `PS1` no cambia | Pasa |
| Marcas en el terminal | R4–R6 | Tests de `bamboo-term`: `A` y `C` marcan la fila del cursor; `B`, `D` y parámetros extra; pantalla alternativa; imprimir, `EL`, `ED 0/1`, `ICH`, `DCH`, `ECH` las conservan; `ED 2/3` y `ESC c` las quitan; las marcas pasan al historial, se leen tras comprimirlo y siguen a su línea en el reflow | Pasa |
| `jump_to_prompt:-1` y `+1` usan las marcas OSC 133 | R7, R8 | Tests de `bamboo-input` (sintaxis, atajos por defecto) y de `bamboo-term` (hacia atrás y adelante, `N` > 1, más allá del primero, cerca del final vuelve al final, sin marcas). Manual: varios comandos con salida larga, `cmd+shift+up` y `down` | Pasa |
| Seleccionar la salida del comando bajo el cursor | R9, R10 | Tests de `bamboo-term`: con el ratón en el prompt, en la salida y en otro comando; sin ratón; comando sin salida; último comando; blancos al final; en el historial. Manual: `ls -la`, ratón encima, `cmd+shift+a`, `cmd+c` y pegar | Pasa |
| Documentación | R11 | `integracion-zsh.md`, `atajos.md`, `memoria.md`, tabla de specs | Pasa |
| Memoria | R12 | Test de tamaño de `Cell`; `memoria.md` | Pasa |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa |

## Decisiones que necesito que apruebes
1. **`OSC 133;A` en `precmd`, sin tocar `PS1`.** Comprobado con zsh 5.9 en un terminal: tras `printf foo`, zsh pinta el `%` de `PROMPT_SP`, vuelve al principio de la fila nueva y *después* corre `precmd`, así que la marca cae en la fila del prompt. Kitty y Ghostty la meten dentro de `PS1`, lo que obliga a rehacerlo en cada prompt y a correr después de p10k. Si un `precmd` del usuario escribe una línea en blanco tras el nuestro, la marca queda en esa línea, justo encima del prompt; para saltar y seleccionar da igual.
2. **Solo `A` y `C`.** Son lo que usan el salto y la selección. `B` (fin del prompt) y `D;código` (fin del comando) no se emiten; si llegan de otro programa se aceptan sin hacer nada.
3. **La marca va en los bits de la primera celda de la fila** y se protege de las escrituras y los borrados parciales (R6). Así se comprime con el historial y sigue al reflow sin estructuras nuevas. Alternativa descartada: una tabla aparte de líneas marcadas, que habría que corregir al desplazar regiones, insertar o borrar líneas y en cada reflow.
4. **«Bajo el cursor» es el ratón**, porque el teclado no señala una fila del historial. Sin ratón sobre el terminal, la salida del último comando, que es lo que se busca casi siempre.
5. **`cmd+shift+a` para `select_command_output`** («all output»). No choca con ningún atajo de la tabla. En Linux se convierte en `ctrl+shift+a`.
6. **La rama sale de `main`** (`feat/prompt-navigation`).
