# Tareas H11.5

Spec: [spec.md](spec.md) · Diseño: [diseno.md](diseno.md)

- [x] Aprobar las decisiones de la spec

**A. Renderer (`bamboo-render`)**
- [x] `set_preedit` y las celdas del cursor leídas a través de la composición, con tests (R1, R2)
- [x] La composición en `field_shapes`, con tests (R5)

**B. Aplicación (`bamboo-app`)**
- [x] `Ime::Preedit` al terminal o al campo; limpiar al cambiar de pestaña, de ventana y de foco (R1, R3, R5)
- [x] `set_ime_cursor_area` en la celda del cursor (R4)

**Cierre**
- [x] Comprobación manual
- [x] Documentación: `atajos.md`, `interfaz.md`, tabla de specs (R6)
- [x] Marcar H11.5 como verificada en la spec, `specs/README.md` y este archivo
- [x] fmt, clippy, test y CI en verde
