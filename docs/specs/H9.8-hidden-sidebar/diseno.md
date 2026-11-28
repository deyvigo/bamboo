# Diseño H9.8

Enlaces: [spec](spec.md), [H9.2](../H9.2-sidebar-collapse/diseno.md) (ancho, plegar, arrastre), [H9.6](../H9.6-remember-size/spec.md) (estado guardado), [H9.7](../H9.7-peek-sidebar/diseno.md) (asomar), [H9.4](../H9.4-workspace-management/spec.md) (renombrar), [arquitectura.md](../../arquitectura.md).

## Dónde se engancha
```
bamboo-config   config.rs: sidebar_visible: bool; keys.rs: Key "sidebar-visible"; fuera de PENDING   R1
bamboo-ui       sidebar_width.rs: Dock (ancho que ocupa la barra: el de SidebarWidth u oculta)    R2, R4, R5, R7
bamboo-render   tab_bar.rs: ancho 0 sin formas de la barra; sin botón de plegar con hidden_toggle  R2, R7
bamboo-app      settings.rs: sidebar_visible                                                      R1
                app.rs: dock en lugar de leer self.sidebar para el renderer; toggle, asomo,
                        arrastre, guardar, renombrar                                              R2–R10
```

## El ancho que ocupa la barra (`bamboo-ui`)
Hoy `App::sidebar: SidebarWidth` es a la vez lo que se guarda (H9.6) y lo que se le da al renderer. Con la barra oculta lo guardado no debe cambiar (R5), así que se separan:

```rust
/// How wide the sidebar is in the window: as its SidebarWidth says, or hidden, gliding
/// between the two when the configuration changes.
pub struct Dock {
    hidden: bool,
    /// The glide to or from 0 after the configuration changed; `None` when settled.
    glide: Option<SidebarWidth>,
}
impl Dock {
    pub fn new(hidden: bool) -> Self;
    pub fn hidden(&self) -> bool;
    /// Hides or shows it, gliding from where it is at `now` (`shown` is the width of the
    /// SidebarWidth) in `duration`. Returns whether it changed.
    pub fn set_hidden(&mut self, hidden: bool, shown: f32, now: Instant, duration: Duration) -> bool;
    /// The width at `now`, given the width of the SidebarWidth at `now`.
    pub fn value(&self, shown: f32, now: Instant) -> f32;
    pub fn animating(&self, now: Instant) -> bool;
    pub fn settle(&mut self, now: Instant) -> bool;
}
```
- La glide es un `SidebarWidth` con mínimo 0 que va de `shown` a 0 (ocultar) o de 0 a `shown` (mostrar). Al mostrar, si `SidebarWidth` también se mueve no hay conflicto: la `glide` apunta a su `target()`.
- `App` usa `dock.value(self.sidebar.value(now), now)` en `step_sidebar`, `sync_size` y al crear la ventana, y `advance_sidebar` sigue también la glide del `Dock`. `self.sidebar` no se toca al ocultar: `save_state` guarda lo mismo de siempre (R5).
- Tests: ocultar y mostrar en medio de una glide; valor con duración 0; `settle`.

## Asomar desde 0 (R7, R10)
- `start_peek`: con la barra oculta asoma siempre (no mira `self.sidebar.folded()`), y el `SidebarWidth` del asomo se crea con mínimo 0, así que sale del borde y vuelve a 0 al cerrar.
- `Renderer::set_sidebar_toggle(false)` (nuevo) quita el botón de plegar; `sidebar_toggle_rect` devuelve `None` y el clic no llega.
- Renombrar asomada (oculta o replegada) o con `rename_workspace` y la barra oculta: `App` gana `peek_held_by_rename: bool`. `start_window_rename` lo pone y abre el asomo si no lo estaba, o lo ensancha si el nombre no cabe (al máximo), en lugar de desplegar de verdad como en H9.7; `step_peek` trata el asomo como activo mientras lo esté, y soltar el atajo no lo cierra. Al terminar la edición (guardar o cancelar) se quita y, si ya no se mantiene `cmd+shift+p`, el asomo se cierra. Con la barra replegada sin asomar, `rename_workspace` sigue desplegándola de verdad, como hoy.

## Resto (`bamboo-app`)
- `toggle_sidebar`: con la barra oculta, vuelve sin hacer nada (R8).
- `pointer_on_edge`: falso con la barra oculta (R3).
- `apply_settings`: si `sidebar_visible` cambia, termina el asomo, `dock.set_hidden(...)` y `step_sidebar` (R4).
- `update_min_window_size` ya suma `renderer.sidebar_width()`, que es 0 (R6).
- Los atajos de ventanas no miran la barra (R9): no cambian.

## Renderer (R2)
`set_sidebar(0.0)` ya es «sin barra» para la fila de pestañas y el terminal. Falta comprobar con un test que con ancho dibujado 0 `sidebar_shapes` no deja ninguna forma (la línea vertical se dibujaría en `x = -1`) y que la línea horizontal empieza en 0; si no, se sale antes cuando el ancho es 0.

## Alternativas descartadas
- **Fijar el mínimo de `SidebarWidth` a 0 al ocultar**: cambia el ancho replegado que se guarda y el que se recupera al volver a mostrarla.
- **Ocultarla al instante al recargar**: cambia el tamaño del terminal sin la animación que tiene todo lo demás de la barra.
- **Que `toggle_sidebar` alterne la clave en memoria**: descartado por el usuario (decisión 2).
