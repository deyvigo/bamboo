# Tareas H10.5

Spec: [spec.md](spec.md) · Diseño: [diseno.md](diseno.md)

- [x] Aprobar las decisiones de la spec

**A. zsh (`shell-integration/zsh/bamboo.zsh`)**
- [x] `A` en `precmd` y `C` en `preexec`; tests de `bamboo-shell` (R1–R3)

**B. Terminal (`bamboo-term`)**
- [x] `Cell::PROMPT` y `Cell::OUTPUT`; `OSC 133`; conservarlas en escrituras y borrados parciales; tests, también de historial y reflow (R4–R6)
- [x] `jump_to_prompt` y `select_command_output`, con tests (R8, R10)

**C. Acciones (`bamboo-input`, `bamboo-app`)**
- [x] `JumpToPrompt` y `SelectCommandOutput`, atajos por defecto, con tests (R7, R9)
- [x] La aplicación las ejecuta con la fila del ratón (R8, R10)

**Cierre**
- [x] Comprobación manual (R7–R10)
- [x] Documentación: `integracion-zsh.md`, `atajos.md`, `memoria.md`, tabla de specs (R11, R12)
- [x] Marcar H10.5 como verificada en la spec, `specs/README.md` y este archivo
- [x] fmt, clippy, test y CI en verde
