# Diseño H3.1

## Estado nuevo en `Terminal`
| Campo | Tipo | Por qué |
|---|---|---|
| `scroll_top`, `scroll_bottom` | `usize` | La región (R1). Inclusivas, desde 0. Por defecto `0` y `rows - 1`. |
| `auto_wrap` | `bool` | DECAWM (R8). Por defecto `true`. |
| `origin_mode` | `bool` | DECOM (R9). |
| `saved` | `SavedCursor` | Sustituye a `saved_cursor: Cursor` (R10): posición, `Style`, `pending_wrap`, `origin_mode`. |
| `protect_new` | `bool` | DECSCA (R11): los caracteres que se escriban quedan protegidos. |

`Cell::flags` define `PROTECTED = 1`. La celda sigue en 8 bytes (R14). `blank()` devuelve siempre `flags = 0`.

## El desplazamiento pasa por una función
Hoy `line_feed`, `reverse_index`, `insert_lines` y `delete_lines` llaman a `grid.scroll_up/scroll_down` con el rango de toda la pantalla. Pasan a usar dos funciones privadas que conocen la región:

- `scroll_region_up(top, count)` y `scroll_region_down(top, count)`: desplazan las filas `top..=scroll_bottom` y dañan solo ese rango (R13).
- `line_feed`: si `cursor.row == scroll_bottom`, `scroll_region_up(scroll_top, 1)`; si `cursor.row + 1 == rows`, nada; si no, `move_cursor(row + 1)`. `reverse_index` es simétrico (R4).
- `IL` y `DL`: si el cursor está en `scroll_top..=scroll_bottom`, `scroll_region_down/up(cursor.row, n)` y columna 0 (R5); si no, nada.
- `SU` y `SD`: `scroll_region_up/down(scroll_top, n)` (R6).

`Grid::scroll_up/scroll_down` ya reciben un rango de filas: no cambian.

## Movimiento del cursor
`move_cursor(row, col)` sigue recortando a la pantalla. Se añade un recorte previo en los llamadores que lo piden:
- `CUU`, `CUD`, `CNL` y `CPL` calculan el destino y lo recortan al margen cuando el cursor está en la zona que lo respeta (R7).
- `CUP`, `HVP` y `VPA` suman `scroll_top` y recortan a la región cuando `origin_mode` (R9). Una función `origin_row()` da `scroll_top` o `0`.

## DECAWM
`print` solo marca `pending_wrap` si `auto_wrap`. Con él desactivado, escribir en la última columna sobrescribe esa celda y el cursor no avanza (R8).

## Guardar y restaurar
`SavedCursor` se rellena con `ESC 7` y `CSI s`, y se aplica con `ESC 8` y `CSI u`. Al restaurar, el lápiz vuelve a ser el guardado y `pen_index` se invalida para que se vuelva a internar (R10). La posición se recorta a la pantalla actual, como ya hace `resize`.

## Borrado selectivo
`erase_in_display` y `erase_in_line` reciben un `selective: bool`. Con él, cada celda a borrar se sustituye por `blank()` solo si `flags & PROTECTED == 0`. Sin él, el comportamiento no cambia. DECSED y DECSEL son `CSI ? Ps J` y `CSI ? Ps K`, que hoy se ignoran. `print` pone `flags = PROTECTED` si `protect_new`.

## Alternativas descartadas
- **Región como parámetro de `Grid`**: el rango de filas que ya reciben `scroll_up` y `scroll_down` basta.
- **Tabla aparte para las celdas protegidas**: memoria por línea para algo que casi nadie usa; el bit de `flags` es gratis.
- **Guardar la forma del cursor con `ESC 7`**: ver la decisión 1 de la spec.
- **Reiniciar la región con cada redimensionado preservándola cuando sea posible**: ninguna aplicación espera que sobreviva; xterm la reinicia.

## Pruebas
Los tests son de `bamboo-term`, con una pantalla de pocas filas para leer el resultado como texto (el ayudante `text(&terminal, row)` ya existe). `scripts/regions.sh` es la comprobación manual: dibuja cabecera y pie, desplaza el cuerpo, y recorre DECOM, DECAWM y el cursor guardado imprimiendo en cada paso lo que debería verse.
