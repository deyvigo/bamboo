# Tareas H10.6

Spec: [spec.md](spec.md) · Diseño: [diseno.md](diseno.md)

- [x] Aprobar las decisiones de la spec

**A. Configuración (`bamboo-config`)**
- [x] `ShellIntegration` y la clave `shell-integration`, con tests; fuera de `PENDING` (R1)

**B. `bamboo-shell`**
- [x] `RESOURCES`; `zsh_env` sin mirar el programa (R2–R5)
- [x] Tests con el zsh real: carga manual sin inyección, con inyección y en una zsh hija (R6–R8)

**C. Lanzar la shell (`bamboo-app`)**
- [x] `Settings::shell_integration`; `environment` con tests e `inject` con la clave (R2–R5)

**Cierre**
- [x] Comprobación manual (R4, R6)
- [x] Documentación: `integracion-zsh.md`, `configuracion.md`, `memoria.md`, tabla de specs (R9, R10)
- [x] Marcar H10.6 como verificada en la spec, `specs/README.md` y este archivo
- [x] fmt, clippy, test y CI en verde
