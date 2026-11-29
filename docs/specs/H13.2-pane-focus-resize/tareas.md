# Tareas H13.2

Spec: [spec.md](spec.md) · Diseño: [diseno.md](diseno.md)

- [x] Aprobar las decisiones de la spec

**A. Árbol de paneles (`bamboo-ui`)**
- [x] `neighbor`: el vecino en cada dirección; tests (R2)
- [x] `divider_at` y `drag`: la línea bajo un punto, mover su proporción con el límite de tamaño; tests (R5–R7)

**B. Acción y atajos (`bamboo-input`)**
- [x] `focus_pane:left|right|up|down`, listado y errores; atajos por defecto; tests (R1, R4)

**C. App**
- [x] `focus_pane` (R3)
- [x] Arrastrar la línea: cursor, pulsar, mover, soltar (R5–R7, R9)
- [x] Redimensionar los terminales mientras se arrastra (R8)
- [x] Borrar el prompt antes del reflow para que la shell lo dibuje sin copias; tests (R12)
- [x] `edge_dividers`, `divider_position`; tests. Modificador + rueda y + botón derecho (R11)

**Cierre**
- [x] Comprobación manual
- [x] Documentación (R10)
- [x] Marcar H13.2 como verificada en la spec, `specs/README.md` y este archivo
- [x] fmt, clippy, test y CI en verde
