# Diseño H10.5

Enlaces: [spec](spec.md), [H10.3](../H10.3-inherit-directory/diseno.md) (primer hook), [H6.2](../H6.2-selection-clipboard/spec.md) (selección por líneas absolutas), [H6.3](../H6.3-low-memory-history/spec.md) (historial comprimido), [H6.5](../H6.5-reflow/spec.md) (reflow), [H7.2](../H7.2-keybind-config/spec.md) (acciones).

## Dónde se engancha
```
shell-integration/zsh/bamboo.zsh   _bamboo_precmd: OSC 133;A                                  R1, R3
                                   _bamboo_preexec: OSC 133;C                                 R2
bamboo-term   cell.rs: Cell::PROMPT, Cell::OUTPUT (Cell::MARKS)                               R5
              osc_dispatch: 133 A/B/C/D                                                       R4
              print, erase_in_line, erase_in_display 0/1, ICH/DCH/ECH conservan las marcas     R6
              terminal/prompts.rs: jump_to_prompt(n), select_command_output(row)             R8, R10
bamboo-input  Action::JumpToPrompt(i16), Action::SelectCommandOutput; atajos por defecto      R7, R9
bamboo-app    run_action: llama a las dos y redibuja; la fila del ratón sale de Pointer       R8, R10
```

## `bamboo.zsh`
```zsh
_bamboo_precmd() {
    'builtin' 'printf' '\e]133;A\e\\'
    _bamboo_report_pwd
    (( ${chpwd_functions[(Ie)_bamboo_report_pwd]} )) || chpwd_functions+=(_bamboo_report_pwd)
}
_bamboo_preexec() { 'builtin' 'printf' '\e]133;C\e\\' }
```
- `preexec_functions` recibe `_bamboo_preexec` al cargar, como `precmd_functions`.
- Orden comprobado con zsh 5.9 bajo `script`: `foo` · `%` de `PROMPT_SP` y espacios · `CR` `SP` `CR` · salida de `precmd` · `CR` `CSI J` · prompt. Los tests lo fijan igual: zsh interactivo en un pseudo-terminal (`script -q /dev/null`), porque sin terminal zsh no pinta `PROMPT_SP`.

## `bamboo-term`

### Bits
- `Cell::PROMPT = 32`, `Cell::OUTPUT = 64`, `Cell::MARKS = PROMPT | OUTPUT`. Solo cuentan en la columna 0.
- `fn mark_row(&mut self, mark)`: `self.grid.row_mut(row)[0].flags |= mark`, con el cursor en la pantalla principal.

### Conservarlas (R6)
`row_marks(row)` lee `row[0].flags & MARKS` antes de escribir y `restore_marks(row, marks)` las vuelve a poner después. Lo usan `print`, `erase_in_line`, `insert_blanks`, `delete_chars` y `erase_chars`. `erase_in_display` 0 y 1 guarda las de todas las filas marcadas de la pantalla, borra y las repone. `ED 2`, `ED 3`, `reset` y `clear_history` no lo usan.

El historial guarda los blancos con banderas (H6.3), así que una fila cuyo prompt empieza con un blanco conserva la marca. El reflow quita solo `WRAPLINE`, y la columna 0 de una línea lógica sigue siendo la primera de su primera fila nueva.

### `terminal/prompts.rs`
- Las filas se recorren por **línea absoluta** (la de la selección): `line_cell(line, 0)` lee de la pantalla o del historial (con su caché de dos bloques).
- `jump_to_prompt(n) -> bool`: desde la línea de arriba de la vista, `n` marcas `PROMPT` hacia atrás o adelante, sin contar la propia; luego `set_display_offset` para dejarla arriba (lo que ya limita a los extremos y vuelve a seguir la salida con 0).
- `select_command_output(view_row: Option<usize>) -> bool`: con la fila del ratón, sube hasta el `PROMPT` anterior (o el principio) y baja hasta el siguiente; dentro, busca `OUTPUT`. Sin fila, o sin salida, recorre desde el final hacia atrás hasta el primer comando con salida. Quita las filas en blanco del final y crea una `Selection` de tipo `Line` entre esas dos líneas.

## `bamboo-input`
- `JumpToPrompt(i16)` se lee como `goto_tab:N` pero con signo y sin 0; `jump_to_prompt` sale de `LATER_ACTIONS`. `SelectCommandOutput` sin parámetro. Las dos, en `main_screen_only`.

## Alternativas descartadas
- **`A` dentro de `PS1`** (kitty, Ghostty): hay que rehacerlo en cada prompt y correr después de los temas que lo reconstruyen (p10k). En `precmd` ya cae en la fila correcta (decisión 1).
- **Una tabla de líneas marcadas en `Terminal`**: decisión 3 de la spec.
- **Seleccionar con un gesto del ratón** (como kitty): no lo pide la historia; la acción se puede atar a lo que se quiera.
