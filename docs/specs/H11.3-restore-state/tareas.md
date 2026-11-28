# Tareas H11.3

Spec: [spec.md](spec.md) · Diseño: [diseno.md](diseno.md)

- [x] Aprobar las decisiones de la spec

**A. Configuración (`bamboo-config`)**
- [x] `window-save-state` (`always` / `never`, defecto `never`), con tests (R1)

**B. Aplicación (`bamboo-app`)**
- [x] `session_state.rs`: formato, lectura tolerante, codificación, límites, guardar y borrar, con tests (R6, R8, R9)
- [x] Guardar al cerrar con `always`; borrar con `never` y al cerrar la última pestaña (R3–R5)
- [x] Restaurar al abrir: espacios, pestañas, nombres, colores, carpetas, activos (R7, R8)

**Cierre**
- [x] Comprobación manual
- [x] Documentación: `configuracion.md`, `interfaz.md`, historia, tabla de specs (R10)
- [x] Marcar H11.3 como verificada en la spec, `specs/README.md` y este archivo
- [x] fmt, clippy, test y CI en verde
