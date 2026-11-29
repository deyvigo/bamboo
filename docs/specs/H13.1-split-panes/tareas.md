# Tareas H13.1

Spec: [spec.md](spec.md) · Diseño: [diseno.md](diseno.md)

- [x] Aprobar las decisiones de la spec

**A. Árbol de paneles (`bamboo-ui`)**
- [x] `PaneTree`: dividir (auto y fija), mínimo de tamaño, cerrar, foco tras cerrar, rectángulos con separación, panel bajo un punto; tests (R1, R2, R4, R6)

**B. Configuración y atajos**
- [x] Acciones `split`, `split_right`, `split_down`, `close_pane`; atajos por defecto; tests (R1, R5)
- [x] `pane-border`, `pane-border-color`, `pane-border-inactive-color`, `pane-border-width`, `pane-border-radius`, `pane-gap`; tests (R15)

**C. Render**
- [x] `PaneView` por panel visible, con un panel igual que hoy (R16)
- [x] Varios paneles en su sitio; cursor hueco en los que no tienen foco (R11, R16)
- [x] Bordes redondeados (R14, R15)

**D. App**
- [x] `Tab` con árbol de paneles y sus sesiones; título, actividad, directorio (R3, R12)
- [x] Dividir, cerrar, preguntar, fin de shell (R1–R8)
- [x] Foco por clic; teclado al activo; ratón al panel bajo el puntero (R9–R11)
- [x] Redimensionar todos los paneles (R13)

**Cierre**
- [x] Comprobación manual
- [x] Documentación (R17)
- [x] Marcar H13.1 como verificada en la spec, `specs/README.md` y este archivo
- [x] fmt, clippy, test y CI en verde
