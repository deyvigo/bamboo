# Spec H8.3 — Cambiar de pestaña

Historia: [incremento-08-pestanas.md](../../historias/incremento-08-pestanas.md#h83-cambiar-de-pestaña)

**Estado: Verificada**

## Alcance
Las acciones `next_tab`, `previous_tab` y `goto_tab:N` cambian la pestaña activa desde el teclado, con atajos por defecto (`cmd+shift+]`, `cmd+shift+[`, `cmd+1` … `cmd+9`). El clic en una pestaña ya existe desde [H8.1](../H8.1-open-tabs/spec.md) (decisión 2 de esa spec).

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Ver la pestaña activa cuando no cabe en la barra | [H8.7](../../historias/incremento-08-pestanas.md#h87-muchas-pestañas): hasta entonces se activa aunque no se dibuje |
| `ctrl+tab` / `ctrl+shift+tab` como atajos por defecto | No se hace: se pueden poner con `keybind` |
| Volver a la pestaña anterior (`last_tab`) | No se hace |
| Reordenar | [H8.5](../../historias/incremento-08-pestanas.md#h85-renombrar-y-reordenar) |

## Requisitos
**Acciones (`bamboo-input`)**
- **R1** `Action::NextTab` (`next_tab`, «Shows the tab on the right, or the first one after the last») y `Action::PreviousTab` (`previous_tab`, «Shows the tab on the left, or the last one before the first»). Salen de `LATER_ACTIONS` y van después de `close_tab` en `ACTIONS`. Sin argumento.
- **R2** `Action::GotoTab(n)` (`goto_tab:N`, con `N` un entero desde 1): «Shows the tab at position <n>, or the last one if there are fewer». Sale de `LATER_ACTIONS`. Sin argumento, con `0`, con un número que no cabe en 16 bits o con algo que no es un número, la línea avisa: «`goto_tab` needs a tab number from 1, as in `goto_tab:3`». Se escribe `goto_tab:N` (sin ceros a la izquierda) en `+show-config` y `+list-keybinds`. `+list-actions` lo muestra como `goto_tab:<n>` justo después de `previous_tab`, y `+list-keybinds` agrupa los `goto_tab` en ese lugar, ordenados por `N`.
- **R3** Atajos por defecto: `cmd+shift+]` → `next_tab`, `cmd+shift+[` → `previous_tab`, `cmd+1` … `cmd+9` → `goto_tab:1` … `goto_tab:9`. En Linux, la sustitución de siempre (`ctrl+shift+…`). Ninguna es de `main_screen_only`: valen dentro de `vim` y `less`. Se redefinen, se desactivan y acaban secuencias como cualquier otra acción.

**Disposición (`bamboo-ui`)**
- **R4** `Tabs::next_index()` y `previous_index()` dan la de la derecha y la de la izquierda **dando la vuelta** (después de la última, la primera). `Tabs::index_at(n)` da la pestaña `n` contando desde 1, o la última si hay menos.

**Aplicación (`bamboo-app`)**
- **R5** Cada acción activa la pestaña que indica con lo que hace activar ([H8.1](../H8.1-open-tabs/spec.md) R12: tamaño, foco, redibujo, secuencia cancelada). Si ya es la activa (una sola pestaña, `goto_tab` a la actual) no pasa nada: ni redibujo ni informe de foco.

**Documentación**
- **R6** Se actualizan `atajos.md` (las notas de pestañas y `goto_tab`), `interfaz.md` y la tabla de specs. Sin estructuras nuevas: `memoria.md` lo dice en una línea.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| `next_tab`, `previous_tab` y `goto_tab:N` funcionan | R1 a R5 | Tests de `bamboo-input`: los atajos por defecto de las dos plataformas; los nombres se leen y se escriben; `goto_tab` con `0`, sin número, `x`, `70000` avisa; el orden de los listados. Tests de `bamboo-config`: las líneas ya no se ignoran. Tests de `Tabs`: la vuelta en los dos sentidos, una sola pestaña, `index_at` por encima del número de pestañas. Manual: cuatro pestañas, `cmd+shift+]` y `cmd+shift+[` dan la vuelta; `cmd+2` y `cmd+9` (la última); dentro de `vim`; `keybind = ctrl+a>n=next_tab` | Cumplido |
| Documentación | R6 | `atajos.md`, `interfaz.md`, `memoria.md` | Cumplido |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido |

## Decisiones
1. **`next_tab` y `previous_tab` dan la vuelta**, como en Terminal.app, iTerm2 y Ghostty: con el mismo atajo se recorren todas.
2. **`goto_tab:N` con menos de `N` pestañas va a la última**, como en Ghostty: `cmd+9` es siempre «la última» con hasta 9 pestañas, como en los navegadores. Ir a una que no existe no hace nada útil.
3. **`goto_tab` cuenta desde 1**, como los atajos y la barra.
4. **La rama sale de `main`** (`feat/switch-tabs`).
