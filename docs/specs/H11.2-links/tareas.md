# Tareas H11.2

Spec: [spec.md](spec.md) · Diseño: [diseno.md](diseno.md)

- [x] Aprobar las decisiones de la spec

**A. Terminal (`bamboo-term`)**
- [x] `Style::link` y `LinkTable`; `OSC 8` con `id`, URI inválido, tabla llena, `ESC c` (R1, R2)
- [x] Líneas lógicas en un módulo común; detectar URLs (R3)
- [x] `link_at`: `OSC 8` antes que lo detectado, celdas en la vista (R4)

**B. Renderer (`bamboo-render`)**
- [x] `set_link_hover`: subrayado de las celdas señaladas, con tests (R5)

**C. Aplicación (`bamboo-app`)**
- [x] `cmd` y el puntero: enlace señalado y mano (R5)
- [x] `cmd+clic` abre con `open`, `file://` en Finder; esquemas permitidos (R6, R7)

**Cierre**
- [x] Comprobación manual
- [x] Documentación: `atajos.md`, `interfaz.md`, `memoria.md`, tabla de specs (R8, R9)
- [x] Marcar H11.2 como verificada en la spec, `specs/README.md` y este archivo
- [x] fmt, clippy, test y CI en verde
