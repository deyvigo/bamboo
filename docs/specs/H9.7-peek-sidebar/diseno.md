# Diseño H9.7

Enlaces: [spec](spec.md), [H8.8](../H8.8-tab-bar-style/diseno.md) (pilas de las pestañas), [H9.2](../H9.2-sidebar-collapse/diseno.md) (ancho y animación), [H9.4](../H9.4-workspace-management/spec.md) (animaciones de la lista).

## Dónde se engancha
```
bamboo-ui      stack.rs: lugares en un eje con pilas y la activa fija           R7–R10 (decisión 5)
             TabStrip usa stack.rs (sin cambiar su comportamiento)
             Sidebar::layout(count, active, bar, scroll): pilas en vertical,     R7–R10
             SidebarHit::{ScrollUp, ScrollDown}, scroll_showing, max_scroll
bamboo-input   Action::PeekSidebar, cmd+shift+p                                  R1, R2
bamboo-render  set_sidebar_scroll(f32); set_sidebar_overlay(Option<f32>):         R3, R5, R11, R12
             ancho dibujado distinto del que aparta el terminal; entradas
             apiladas que se desvanecen; nombre en negrita
bamboo-app     peek.rs: cuándo empieza y termina asomar (sin winit)               R3–R6
             sidebar_scroll: BarScroll; rueda, clic en pilas, mostrar la activa  R13
```

## `bamboo-ui`

### `stack.rs` (decisión 5)
La parte de `TabStrip::layout` que no depende de ser horizontal pasa a una función pura sobre un eje:
```rust
pub struct Axis { pub origin: f32, pub room: f32, pub size: f32, pub extent: f32, pub count: usize, pub active: usize, pub scroll: f32 }
pub struct Placed { pub index: usize, pub pos: f32, pub natural: f32, pub visible: Range, pub stack: Option<End> }
pub enum End { Start, End }            // izquierda/arriba, derecha/abajo
pub fn place(axis: Axis) -> (Vec<Placed>, f32 /* scroll limitado */, f32 /* max_scroll */)
pub fn back_to_front(placed: &[Placed], active: usize) -> Vec<usize>
pub fn scroll_showing(axis: Axis, index: usize) -> f32
```
- Es el algoritmo de H8.8 tal cual: posición natural `i × size − scroll`, limitada por los bordes (o por el extremo de la activa cuando está fija), la activa con los bordes como únicos límites, y `cover` para el tramo visible según el orden de delante a detrás.
- `size` es la distancia de un elemento al siguiente y `extent` lo que mide dibujado: en las pestañas son iguales; en la barra lateral `extent` es el alto de la tarjeta y `size` añade el hueco, para que el tramo visible no cuente el hueco.
- `TabStrip` la llama con `pos = x` y `Stack::Left/Right` a partir de `End`. Los tests actuales de `TabStrip` no cambian: son la prueba de que la extracción no altera nada.
- `Range` se mueve a `stack.rs` (sigue reexportado desde `strip`), porque ahora lo usan las dos barras.

### `Sidebar`
- `Sidebar::layout(count, active, bar, scroll)`. El botón `New Space` sigue arriba y fijo. La zona de las entradas va desde debajo del botón (más el hueco) hasta el margen inferior.
- Cada entrada ocupa su alto más el hueco entre entradas (`size = entry + gap`, `extent = entry`), para que el hueco se mantenga al deslizar. La zona incluye el hueco tras la última, así que, desplazada del todo, la última acaba en el margen inferior. Con `stack::place` salen `pos`, `visible` y `stack` en vertical.
- Con el hueco, la entrada de delante de la pila de abajo siempre se ve más de la mitad, así que un clic ahí la elige; `ScrollDown` solo aparece cuando lo que asoma es menos de la mitad (por ejemplo, junto a la activa fija). Arriba sí es habitual (`ScrollUp`).
- `entries: Vec<Rect>` se mantiene (ahora con todas las entradas, no solo las que caben) y se añade `places: Vec<EntryPlace>` con `visible` (tramo vertical) y `stack`.
- `hit(x, y)`: el botón; luego, de delante a detrás, la entrada cuyo tramo visible contiene `y`. Si está en una pila, se ve menos de la mitad y no es la activa, `ScrollUp` o `ScrollDown`.
- `scroll`, `max_scroll` y `scroll_showing(index)` como en `TabStrip`.

## `bamboo-input`
`PeekSidebar` entra en `ACTIONS` después de `toggle_sidebar` y sale de `LATER_ACTIONS`. Su fila de atajos: `cmd+shift+p`, con la sustitución de siempre en Linux. Los tests que usaban `peek_sidebar` como ejemplo de acción pendiente pasan a usar otra (`move_sidebar`).

## `bamboo-render`
- **Desplazamiento.** `set_sidebar_scroll(f32)` guarda el valor que la disposición limita; `sidebar_layout_of` lo pasa a `Sidebar::layout` con la activa. `sidebar_shapes` dibuja en el orden de `back_to_front`.
- **Entradas apiladas.** Como H8.8 R10: la tarjeta, el icono y el texto se recortan al tramo visible, y la opacidad del icono y del texto baja con la parte tapada. Si se ve menos de la mitad del icono, solo queda la tarjeta recortada. El recorte vertical va en la instancia de la barra (`rows`, de 40 a 48 bytes, y en `bar.wgsl`); una forma `Shape::Rows(Option<Range>)` fija las filas de las formas que la siguen, para no tocar cada tipo de forma.
- **Transiciones de H9.4.** Las posiciones de partida de las animaciones de reordenar, abrir y cerrar (`sidebar_drawn`) se guardan ya con el desplazamiento aplicado, así que una entrada se desliza desde donde se veía. Mientras se desliza, su tramo visible se mueve con ella.
- **Negrita.** El `TextRun` del nombre y el del campo de renombrar pasan a `bold: true`. `bar_glyph_slot` ya pide la cara con el estilo que recibe; si la familia no tiene negrita, `Font` da la normal.
- **Asomar.** Hoy un solo ancho (`sidebar_pt`) hace dos cosas: aparta el terminal y la barra de pestañas, y dice dónde se dibuja la barra lateral. Se separan:
  - `sidebar_pt` sigue apartando el terminal (el replegado mientras se asoma).
  - `set_sidebar_overlay(Some(ancho_pt))` dibuja la barra lateral con ese ancho **después** del terminal y de la barra de pestañas, con un fondo opaco (el color de la barra sin la transparencia de `background-opacity`, para que no se lea el texto de debajo) y la línea vertical en su borde derecho. `None` vuelve al dibujo normal. La disposición del hit (`sidebar_layout_of`) usa el ancho dibujado.
  - Mientras hay superposición, el terminal no se marca entero para redibujar en cada frame: solo cambia la capa de la barra.

## `bamboo-app`

### `peek.rs` (sin winit, con tests)
```rust
pub struct Peek { held: Option<Held> }
struct Held { key: PhysicalKey, mods: BindMods }
impl Peek {
    pub fn start(&mut self, key, mods) -> bool;      // false si ya está asomada
    pub fn key_released(&mut self, key) -> bool;     // true: termina
    pub fn modifiers_changed(&mut self, now: BindMods) -> bool; // falta alguno del atajo
    pub fn end(&mut self) -> bool;                   // elegir ventana, foco, toggle
    pub fn is_active(&self) -> bool;
}
```
- `PhysicalKey` se representa con un tipo propio (el código de la tecla) para no depender de winit en los tests.
- La aplicación guarda la tecla física del evento que disparó la acción. Para eso `handle_key` pasa el `physical_key` del evento hasta `apply_action` (solo lo usa `PeekSidebar`).

### Eventos
- `WindowEvent::KeyboardInput` con `Released`: hoy se ignora; ahora, si hay asomado, se pasa a `key_released`. No va a los atajos ni al terminal, como hasta ahora.
- `ModifiersChanged`: además de guardar los modificadores, `modifiers_changed`.
- Teclas repetidas (`event.repeat`) de la tecla mantenida: no se procesan mientras se asoma.
- Al terminar (`Peek` devuelve `true`), la superposición vuelve al ancho replegado con la animación de `SidebarWidth` (una segunda instancia, `peek_width`, solo para el ancho dibujado) y, al acabar, `set_sidebar_overlay(None)`.
- `activate_window`, `new_window`, la pérdida del foco y `toggle_sidebar` llaman a `end`. `toggle_sidebar` con asomado: termina la superposición sin animarla y despliega de verdad desde el ancho asomado, de modo que el terminal se redimensiona una vez (H9.2 R8).
- El arrastre del borde (H9.2 R9) se desactiva mientras se asoma.
- Empezar a renombrar una ventana mientras se asoma despliega la barra de verdad (como `toggle_sidebar`): si no, al soltar el atajo el campo quedaría en la barra replegada.
- Sobre la barra asomada el programa no recibe el movimiento del ratón, aunque debajo esté la rejilla.
- `Peek` es genérico en la tecla (`Peek<PhysicalKey>` en la aplicación, `u32` en los tests). La tecla y los modificadores salen del `Trigger` del evento que disparó la acción (`pressed_key`), así que al final de una secuencia vale la última tecla.
- Mostrar la activa se dispara en `refresh_sidebar` cuando cambian la ventana activa o el número de ventanas; al arrancar, sin animación.

### Desplazamiento de la lista
- `sidebar_scroll: BarScroll` (el mismo tipo que la barra de pestañas, con su duración de 150 ms). En cada frame se pasa su valor a `set_sidebar_scroll`.
- `reveal_active_window()`: tras activar, abrir o cerrar una ventana, y al arrancar, desplaza hasta `scroll_showing(active)`.
- **Rueda** sobre la barra lateral (hoy no hace nada ahí): `LineDelta` desplaza un `size` por paso con animación; `PixelDelta` desplaza los píxeles verticales al momento. Un acumulador como el de la barra de pestañas para el trackpad no hace falta, porque se desplaza por píxeles.
- **Clic** en `ScrollUp`/`ScrollDown`: desplaza un `size` hacia ese lado.
- Al redimensionar la ventana o cambiar el número de ventanas, el valor se limita con `max_scroll` (como `limit_bar_scroll`).

## Alternativas descartadas
- **Copiar el algoritmo de pilas en `Sidebar`**: decisión 5.
- **Detectar el fin de asomar con un temporizador** (si no llega otra repetición en N ms, se suelta): depende de la frecuencia de repetición del sistema y no detecta soltar un modificador.
- **Redimensionar el terminal al asomar y devolverlo al soltar**: es lo que la historia pide evitar (y dos `SIGWINCH` por cada vistazo).
- **Fondo translúcido en la superposición**: con `background-opacity` el texto del terminal se leería a través de la barra.
