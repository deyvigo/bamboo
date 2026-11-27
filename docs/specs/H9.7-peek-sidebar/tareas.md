# Tareas H9.7

Spec: [spec.md](spec.md) · Diseño: [diseno.md](diseno.md)

- [x] Aprobar las decisiones de la spec

**A. Pilas en un eje (`bamboo-ui`)**
- [x] `stack.rs` con `place`, `back_to_front` y `scroll_showing`, con tests propios (R8, R9, R10)
- [x] `TabStrip` sobre `stack.rs`, con sus tests sin cambios (decisión 5)
- [x] `Sidebar::layout` con desplazamiento y pilas, `hit` con `ScrollUp`/`ScrollDown`, `scroll_showing`, con tests (R7 a R10)

**B. Acción (`bamboo-input`, `bamboo-config`)**
- [x] `PeekSidebar`, su lugar en los listados y `cmd+shift+p`, con tests; las líneas ya no se ignoran (R1, R2)

**C. Dibujo (`bamboo-render`)**
- [ ] `set_sidebar_scroll`, orden de dibujo y entradas apiladas que se desvanecen, con recorte vertical, con tests (R11)
- [ ] Transiciones de H9.4 con el desplazamiento aplicado (R11)
- [ ] Nombre y campo de renombrar en negrita, con test (R12)
- [ ] `set_sidebar_overlay`: ancho dibujado separado del que aparta el terminal, fondo opaco, encima de todo, con tests (R3, R5)

**D. Aplicación (`bamboo-app`)**
- [ ] `peek.rs` con tests: pulsar, repetir, soltar la tecla o un modificador, terminar por ventana, foco o `toggle_sidebar` (R3 a R6)
- [ ] Eventos: `Released`, `ModifiersChanged`, repeticiones, foco; animación del ancho asomado; `toggle_sidebar` a mitad; sin arrastre del borde (R3 a R6)
- [ ] `sidebar_scroll`: mostrar la activa, rueda y trackpad, clic en las pilas, límite al cambiar tamaño o número (R13)

**Cierre**
- [ ] Documentación: `atajos.md`, `interfaz.md`, `memoria.md`, tabla de specs (R14)
- [ ] Memoria: `footprint` con 30 ventanas, desplazando y asomando (R15)
- [ ] Comprobación manual (todas las filas manuales de la spec)
- [ ] Marcar H9.7 como verificada en la spec, `specs/README.md` y este archivo
- [ ] fmt, clippy, test y CI en verde de cada fase
