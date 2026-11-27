# Tareas H10.1

Spec: [spec.md](spec.md) · Diseño: [diseno.md](diseno.md)

- [x] Aprobar las decisiones de la spec

**A. Terminal (`bamboo-term`)**
- [x] `?2026` y `synchronized()`, con tests (R1)
- [x] DECRQM privado y ANSI, `private_mode_state`, con tests (R5–R7)
- [x] Registro de lo no soportado con `tracing`, perezoso, con tests (R10, R11)
- [x] Tests de las secuencias de zsh y sus plugins; corregir lo que falle (R8, R9)

**B. Aplicación (`bamboo-app`, `bamboo-render`)**
- [x] `sync.rs` con tests: en curso, terminada, límite de 1 s, otra pestaña (R2–R4)
- [x] `redraw()` retiene el contenido del terminal y despierta en el límite; el resto se sigue dibujando (R2, R3)

**C. Scripts**
- [x] `scripts/zsh-plugins.sh` (`omz`, `zinit`, `clean`) (R12)
- [x] `scripts/sync.sh` y filas de DECRQM en `scripts/queries.sh` (R2, R5)

**Cierre**
- [x] Comprobación manual con la lista del diseño; desviaciones anotadas (R13)
- [x] XTSAVE y XTRESTORE de los modos privados, con tests (R7b, tras la comprobación)
- [x] Documentación: `integracion-zsh.md`, `memoria.md`, tabla de specs (R14)
- [x] Memoria: sin `footprint`, por decisión del usuario; anotado en `memoria.md` (R15)
- [x] Marcar H10.1 como verificada en la spec, `specs/README.md` y este archivo
- [x] fmt, clippy, test y CI en verde
