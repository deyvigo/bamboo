# Tareas H8.10

Spec: [spec.md](spec.md) · Diseño: [diseno.md](diseno.md)

- [x] Aprobar las decisiones de la spec

**A. Configuración**
- [x] `bar-font-family` con `system`, tests (R1)

**B. Fuente (`bamboo-font`)**
- [x] Fuente de interfaz del sistema, con negrita y respaldo; tests (R2, R3)
- [x] `shape_line` y rasterizado por glifo; tests (R5, R6)

**C. Dibujo (`bamboo-render`, `bamboo-app`)**
- [x] Atlas por glifo y `TextRun` proporcional; centrar y cortar con `…`; tests (R5, R6, R8)
- [x] Campo de renombrar: cursor; tests (R7)
- [x] La aplicación carga la fuente de la clave y la recarga (R1, R4)

**Cierre**
- [x] Comprobación manual (el `footprint` no se midió, por decisión del usuario) (R10)
- [x] Documentación (R9)
- [x] Marcar H8.10 como verificada en la spec, `specs/README.md` y este archivo
- [x] fmt, clippy, test y CI en verde
