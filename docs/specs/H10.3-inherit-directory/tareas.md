# Tareas H10.3

Spec: [spec.md](spec.md) · Diseño: [diseno.md](diseno.md)

- [x] Aprobar las decisiones de la spec (la 5 cambiada: las ventanas nuevas no heredan)

**A. zsh (`shell-integration/zsh/bamboo.zsh`)**
- [x] `_bamboo_report_pwd` en `precmd` y `chpwd`, con tests de `bamboo-shell` (R1, R2)

**B. Terminal (`bamboo-term`)**
- [x] `OSC 7` y `current_directory()`, con tests; fuera del registro de lo no soportado (R3)

**C. Configuración (`bamboo-config`)**
- [x] `working-directory` con tests; fuera de `PENDING` (R5)

**D. Lanzar la shell (`bamboo-pty`, `bamboo-app`)**
- [x] `SpawnOptions::cwd` y `Pty::cwd()`, con tests (R6, R7)
- [x] `directory.rs` con tests: `choose` e `is_local` (R4, R6–R9)
- [x] `spawn_session`: `new_tab` hereda; la primera sesión y `new_window` empiezan como al abrir Bamboo (R6–R9)

**Cierre**
- [x] Comprobación manual (R6–R9)
- [x] Documentación: `integracion-zsh.md`, `configuracion.md`, `memoria.md`, diseño de H10.1, tabla de specs (R10, R11)
- [x] Marcar H10.3 como verificada en la spec, `specs/README.md` y este archivo
- [x] fmt, clippy, test y CI en verde
