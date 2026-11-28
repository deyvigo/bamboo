# Spec H9.8 — Ocultar la barra lateral

Historia: [incremento-09-barra-lateral.md](../../historias/incremento-09-barra-lateral.md#h98-ocultar-la-barra-lateral)

**Estado: Verificada**

## Alcance
Hoy la barra lateral se ve siempre: desplegada, o replegada en su columna de iconos de 36 pt (H9.2). Esta historia añade `sidebar-visible = false`, que la oculta del todo: la barra de pestañas y el terminal ocupan todo el ancho de la ventana. La barra sigue existiendo y se puede asomar con `peek_sidebar` (H9.7); los atajos de ventanas (crear, cerrar, renombrar, cambiar) funcionan igual.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| `sidebar-position`, `sidebar-width` y `sidebar-show-cwd` | Siguen pendientes (H9.3 y otras) |
| Mostrarla u ocultarla con un atajo sin tocar el `.conf` | No se pide: `toggle_sidebar` no hace nada mientras está oculta (decisión 2) |
| Un aviso de actividad de ventanas (H10.4) fuera de la barra | Con la barra oculta, las marcas solo se ven al asomarla |

## Requisitos

**Configuración (`bamboo-config`)**
- **R1** La clave `sidebar-visible = true | false`, por defecto `true`, sale de la lista de pendientes. Se aplica al guardar, en caliente. Otro valor es un error de configuración (H4.3) y deja el anterior; `sidebar-visible =` vuelve a `true`. Aparece en `+show-config` y en la plantilla.

**Barra oculta (`bamboo-app`, `bamboo-render`)**
- **R2** Con `false`, la barra lateral no se dibuja ni ocupa sitio: la barra de pestañas y el terminal empiezan en el borde izquierdo de la ventana. No se dibujan la línea vertical ni el botón de plegar; la línea horizontal bajo las pestañas recorre todo el ancho. Con los botones de la ventana (fuera de pantalla completa), la fila de pestañas empieza después de ellos, como con una barra más estrecha que ellos (H9.2).
- **R3** El borde izquierdo de la ventana no se puede arrastrar para darle ancho: no hay cursor de redimensionar ni arrastre.
- **R4** Al guardar `false` con Bamboo abierto, la barra se desliza hasta 0 con `sidebar-animation`, y al guardar `true` vuelve a como estaba (replegada o desplegada, con su ancho); en los dos casos el terminal toma su tamaño nuevo una sola vez, al terminar (H9.2). Si estaba asomada, deja de asomar.
- **R5** Mientras está oculta no se guarda nada nuevo de ella al cerrar Bamboo: el ancho y si estaba replegada siguen siendo los de antes de ocultarla (H9.6), y al volver a `true` (o al abrir con `true`) se recuperan.
- **R6** El tamaño mínimo de la ventana deja de contar la barra.

**Atajos y ratón**
- **R7** `peek_sidebar` mantenido asoma la barra desde el borde izquierdo, desde 0 hasta su último ancho desplegado, por encima del terminal y de la barra de pestañas, con `sidebar-animation`, igual que replegada (H9.7). Se cierra deslizándose hasta 0 en los mismos casos (soltar, elegir o abrir una ventana, perder el foco). Asomada se ve y responde como en H9.7, sin el botón de plegar.
- **R8** `toggle_sidebar` no hace nada mientras está oculta, tampoco asomada.
- **R9** `new_workspace`, `close_workspace`, `next_workspace`, `previous_workspace` y `goto_workspace:N` funcionan igual que con la barra visible.
- **R10** Renombrar una ventana mientras la barra está asomada (doble clic en una entrada, `Rename Space` del menú, `rename_workspace`), o con `rename_workspace` con la barra oculta, deja la barra asomada mientras dura la edición, aunque se suelte `cmd+shift+p`, al menos tan ancha como para editar el nombre. Al terminar (`enter`, `escape`, clic fuera) se cierra como un asomo si ya no se mantiene el atajo. Vale igual con la barra replegada que oculta: **cambia H9.7**, donde renombrar asomada la desplegaba de verdad y el terminal cambiaba de tamaño (decisión 3).

**Documentación**
- **R11** Se actualizan `configuracion.md` (la clave), `interfaz.md`, `atajos.md` (`toggle_sidebar` y `peek_sidebar` con la barra oculta), `memoria.md` y la tabla de specs.

**Memoria**
- **R12** Un `bool` más en la configuración y en la aplicación; ocultarla no libera ni reserva nada (la barra se sigue construyendo para asomarla).

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| La clave | R1 | Tests de `bamboo-config`: `true`, `false`, vacío, un valor erróneo (mensaje y valor anterior), `+show-config`, plantilla, ya no está en `PENDING` | Pasa (tests de `bamboo-config`) |
| `sidebar-visible = false` oculta la barra | R2, R3, R6 | Tests de `bamboo-render`: con ancho 0 la barra no deja ninguna forma; más estrecha que sus iconos (asomando desde 0), nada sale de su ancho. El botón de plegar se quita con `set_sidebar_toggle(false)` y el borde no se arrastra (`pointer_on_edge`), sin test propio por depender de la ventana. Manual: con `false`, pestañas y terminal ocupan todo el ancho, la fila de pestañas empieza tras los botones de la ventana, el borde izquierdo no se arrastra | Pasa (tests; manual del usuario en Bamboo) |
| En caliente y recordada | R4, R5 | Tests de `Dock` en `bamboo-ui`: ocultar y mostrar deslizándose, darse la vuelta a mitad, sin duración; el `SidebarWidth` no se toca, así que lo guardado no cambia. Test de `Settings::diff` con la clave. Manual: guardar `false` y `true` con Bamboo abierto, el terminal se redimensiona una vez; cerrar oculta y abrir con `true` recupera replegada o desplegada | Pasa (tests; manual del usuario en Bamboo) |
| `peek_sidebar` y los demás atajos siguen funcionando | R7–R10 | Manual (la lógica vive en la ventana): `cmd+shift+p` la asoma y se cierra al soltar; `cmd+shift+b` no hace nada; `cmd+n`, `cmd+shift+w`, `cmd+alt+up/down`, `cmd+ctrl+N`; renombrar desde el menú y con doble clic con la barra asomada (oculta y replegada) y con `rename_workspace`: queda asomada hasta terminar, sin redimensionar el terminal | Pasa (manual del usuario en Bamboo: asomar, `cmd+shift+b` sin efecto, atajos de ventanas, renombrar asomada oculta y replegada) |
| Documentación | R11 | `configuracion.md`, `interfaz.md`, `atajos.md`, `memoria.md`, tabla de specs | Hecho (también la nota en H9.7 R5) |
| Memoria | R12 | `memoria.md` | Hecho: nada crece con el uso; sin `footprint` |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa (fmt, clippy y test en local; CI al abrir la PR) |

## Decisiones que necesito que apruebes
1. **La clave es `sidebar-visible`** (aprobado): la que ya estaba en `configuracion.md` como pendiente. Su descripción pasa de «estado inicial» a «si la barra se ve».
2. **`toggle_sidebar` no hace nada con la barra oculta** (aprobado). Tampoco hay botón de plegar al asomarla.
3. **Renombrar con la barra asomada la deja asomada hasta terminar la edición** (aprobado y ampliado por el usuario): con la barra oculta y también replegada, en lugar de desplegarla de verdad como en H9.7. Se actualiza la documentación de H9.7.
4. **El asomo parte de 0**, no de la columna de iconos: la barra sale del borde de la ventana (aprobado).
5. **La historia es H9.8**, en el incremento 9, y la rama sale de `main` (`feat/hidden-sidebar`) (aprobado).
