# Spec H9.5 — Navegación con teclado

Historia: [incremento-09-barra-lateral.md](../../historias/incremento-09-barra-lateral.md#h95-navegación-con-teclado)

**Estado: Verificada**

## Alcance
Las acciones `next_workspace`, `previous_workspace` y `goto_workspace:N` cambian la ventana activa de la barra lateral desde el teclado, con atajos por defecto (`cmd+alt+down`, `cmd+alt+up`, `cmd+ctrl+1` … `cmd+ctrl+9`, como ya anuncia [atajos.md](../../atajos.md)). Es el equivalente para ventanas de [H8.3](../H8.3-switch-tabs/spec.md). El clic en una entrada ya existe desde [H9.1](../H9.1-window-list/spec.md).

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Mostrar el atajo de `goto_workspace` en cada entrada de la barra lateral, como hacen las pestañas | No se hace ahora (decisión 4) |
| Volver a la ventana anterior (`last_workspace`) | No se hace |
| Asomar la barra al cambiar de ventana con ella replegada | [H9.7](../../historias/incremento-09-barra-lateral.md#h97-asomar) |
| Ver la entrada activa cuando la lista no cabe en la barra | Cuando exista el desplazamiento de la barra lateral; hasta entonces se activa aunque no se vea |

## Requisitos
**Acciones (`bamboo-input`)**
- **R1** `Action::NextWorkspace` (`next_workspace`, «Shows the window below in the sidebar, or the first one after the last») y `Action::PreviousWorkspace` (`previous_workspace`, «Shows the window above in the sidebar, or the last one before the first»). Salen de `LATER_ACTIONS` y van después de `close_workspace` en `ACTIONS`, como `next_tab` y `previous_tab` van después de `close_tab`. Sin argumento.
- **R2** `Action::GotoWorkspace(n)` (`goto_workspace:N`, con `N` un entero desde 1): «Shows the window at position <n> in the sidebar, or the last one if there are fewer». Sale de `LATER_ACTIONS`. Sin argumento, con `0`, con un número que no cabe en 16 bits o con algo que no es un número, la línea avisa: «`goto_workspace` needs a window number from 1, as in `goto_workspace:3`». Se escribe `goto_workspace:N` (sin ceros a la izquierda) en `+show-config` y `+list-keybinds`. `+list-actions` lo muestra como `goto_workspace:<n>` justo después de `previous_workspace`, y `+list-keybinds` agrupa los `goto_workspace` en ese lugar, ordenados por `N`.
- **R3** Atajos por defecto en macOS: `cmd+alt+down` → `next_workspace`, `cmd+alt+up` → `previous_workspace`, `cmd+ctrl+1` … `cmd+ctrl+9` → `goto_workspace:1` … `goto_workspace:9`. En Linux, `ctrl+shift+alt+down` y `ctrl+shift+alt+up` (la sustitución de siempre), y `ctrl+alt+1` … `ctrl+alt+9` para `goto_workspace` (decisión 2). Ninguna es de `main_screen_only`: valen dentro de `vim` y `less`. Se redefinen, se desactivan y acaban secuencias como cualquier otra acción.

**Disposición (`bamboo-ui`)**
- **R4** Sin cambios: la lista de ventanas ya es un `Tabs<WindowSlot>`, que tiene `next_index()`, `previous_index()` (dando la vuelta) e `index_at(n)` desde [H8.3](../H8.3-switch-tabs/spec.md) R4.

**Aplicación (`bamboo-app`)**
- **R5** Cada acción activa la ventana que indica con lo mismo que hace el clic en la barra lateral (`activate_window`): se deja la ventana actual (se guarda el nombre que se esté editando, se informa de la pérdida de foco si el programa lo pidió) y se muestra la nueva con su pestaña activa. Si ya es la activa (una sola ventana, `goto_workspace` a la actual) no pasa nada: ni redibujo ni informe de foco.
- **R6** Funcionan igual con la barra lateral desplegada, replegada a su columna de iconos o con la entrada fuera de la vista.

**Documentación**
- **R7** Se actualizan `atajos.md` (la nota de ventanas y la de Linux), `interfaz.md` y la tabla de specs. Sin estructuras nuevas: `memoria.md` lo dice en una línea.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Acciones y atajos | R1 a R3 | Tests de `bamboo-input`: los atajos por defecto de las dos plataformas, sin choques con los existentes (el test de la tabla ya lo comprueba); los nombres se leen y se escriben; `goto_workspace` con `0`, sin número, `x`, `70000` avisa; el orden de los listados. Tests de `bamboo-config`: las líneas ya no se ignoran | Pasa (tests de `bamboo-input` y `bamboo-config`) |
| La vuelta y `index_at` | R4 | Los tests de `Tabs` de H8.3 (no cambian) | Pasa (tests de `Tabs`, sin cambios) |
| En la ventana | R5, R6 | Manual: tres ventanas, `cmd+alt+down` y `cmd+alt+up` dan la vuelta; `cmd+ctrl+2` y `cmd+ctrl+9` (la última); con una sola ventana no parpadea; dentro de `vim`; con la barra replegada; con el nombre de una ventana en edición; `keybind = ctrl+a>w=next_workspace` | Pasa (a mano) |
| Documentación | R7 | `atajos.md`, `interfaz.md`, `memoria.md` | Pasa |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa |

## Decisiones que necesito que apruebes
1. **Los atajos de macOS son los que ya anuncia `atajos.md`** (`cmd+alt+down/up`, `cmd+ctrl+1…9`). Abajo y arriba porque la lista es vertical. Ninguno choca con los atajos por defecto actuales ni con los del sistema.
2. **En Linux, `goto_workspace` va en `ctrl+alt+1…9`.** La sustitución de siempre (`cmd` → `ctrl+shift`) convertiría `cmd+ctrl+1` en `ctrl+shift+1`, que ya es `goto_tab:1`. `ctrl+alt+N` no lo usa ningún atajo de Bamboo y no escribe texto en la shell. Es la misma solución que `close_workspace` (`ctrl+alt+shift+w`).
3. **`next_workspace` y `previous_workspace` dan la vuelta y `goto_workspace:N` con menos de `N` ventanas va a la última**, igual que las pestañas (decisiones 1 y 2 de [H8.3](../H8.3-switch-tabs/spec.md)).
4. **Sin el atajo dibujado en las entradas de la barra lateral.** Las pestañas muestran `⌘1`, `⌘2`… pero la entrada de una ventana ya lleva icono, nombre y carpeta, y en la columna de iconos no cabe. Se puede añadir después sin cambiar nada de esta historia.
5. **La rama sale de `main`** (`feat/workspace-navigation`).
