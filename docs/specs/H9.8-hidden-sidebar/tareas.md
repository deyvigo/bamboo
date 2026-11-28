# Tareas H9.8

Spec: [spec.md](spec.md) · Diseño: [diseno.md](diseno.md)

- [x] Aprobar las decisiones de la spec

**A. Configuración (`bamboo-config`)**
- [x] `sidebar_visible` y la clave `sidebar-visible`, con tests; fuera de `PENDING` (R1)

**B. Ancho (`bamboo-ui`)**
- [x] `Dock` con tests (R2, R4, R5)

**C. Renderer (`bamboo-render`)**
- [x] Ancho 0 sin formas de la barra; sin botón de plegar; tests (R2, R7)

**D. Aplicación (`bamboo-app`)**
- [x] `Settings::sidebar_visible`; el renderer recibe el ancho del `Dock`; recarga en caliente (R2, R4, R6)
- [x] `toggle_sidebar` y el arrastre del borde con la barra oculta (R3, R8)
- [x] Asomar desde 0; renombrar asomada, oculta o replegada (R7, R10)

**Cierre**
- [x] Comprobación manual (R2–R10)
- [x] Documentación: `configuracion.md`, `interfaz.md`, `atajos.md`, `memoria.md`, tabla de specs (R11, R12)
- [x] Marcar H9.8 como verificada en la spec, `specs/README.md` y este archivo
- [x] fmt, clippy, test y CI en verde
