# Tareas H11.1

Spec: [spec.md](spec.md) · Diseño: [diseno.md](diseno.md)

- [x] Aprobar las decisiones de la spec

**A. Terminal (`bamboo-term`)**
- [x] `Pattern` y líneas lógicas: mayúsculas, anchos, `WRAPLINE`, `WRAP_PAD`, blancos finales (R4–R6)
- [x] Lectura de un bloque sin la caché, con contador para los tests (R10)
- [x] `search`, `search_step`, contador, mover la vista, cerrar con selección (R7–R9, R12)
- [x] `fill_search_rows`; reflow; test ignorado de tiempo (R11, R12, R15)

**B. Configuración (`bamboo-config`)**
- [x] `search-background` y `search-current-background`, con tests (R13)

**C. Renderer (`bamboo-render`)**
- [x] Fondo de las coincidencias y de la actual, con tests (R11)
- [x] La caja: campo y contador (R1)

**D. Aplicación (`bamboo-app`)**
- [x] Abrir, cerrar, teclas, último texto por pestaña (R1–R3, R8)

**Cierre**
- [x] Comprobación manual
- [x] Documentación: `atajos.md`, `configuracion.md`, `interfaz.md`, `memoria.md`, tabla de specs (R14, R15)
- [x] Marcar H11.1 como verificada en la spec, `specs/README.md` y este archivo
- [x] fmt, clippy, test y CI en verde
