# Tareas H10.2

Spec: [spec.md](spec.md) · Diseño: [diseno.md](diseno.md)

- [x] Aprobar las decisiones de la spec

**A. Scripts (`shell-integration/zsh/`)**
- [x] `.zshenv` y `bamboo.zsh` (R5, R8–R11); sin `always`, decisión 7

**B. `bamboo-shell`**
- [x] Archivos en el binario, `resources_dir_with` e `install`, con tests (R1, R2)
- [x] `zsh_env` e `Injection`, con tests (R3, R4)
- [x] Tests con el zsh real: orden y número de cargas, `ZDOTDIR` restaurado, sin salida, alias y funciones, `bamboo.zsh` dos veces, shells hijas, archivos del usuario intactos (R5–R12)

**C. Lanzar la shell (`bamboo-pty`, `bamboo-app`)**
- [x] `SpawnOptions::env_remove`, con test (R4)
- [x] `Session::spawn` instala e inyecta con zsh; sin inyección y con `warn` si no se puede instalar (R2–R4)

**Cierre**
- [x] Comprobación manual en Bamboo con la configuración real del usuario (R12)
- [x] Documentación: `integracion-zsh.md`, `arquitectura.md`, `memoria.md`, tabla de specs (R13, R14)
- [x] Marcar H10.2 como verificada en la spec, `specs/README.md` y este archivo
- [x] fmt, clippy, test y CI en verde
