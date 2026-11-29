# Tareas H12.4

Spec: [spec.md](spec.md) · Diseño: [diseno.md](diseno.md)

- [x] Aprobar las decisiones de la spec

**A. `bamboo-config`**
- [x] `log-level`, con tests (R2b)

**B. `bamboo-app`**
- [x] `logging.rs`: filtro de `BAMBOO_LOG`, con tests (R1–R3)
- [x] Archivo: rotación, tope, sin carpeta, con tests (R4–R7, R11)
- [x] Hook de `panic` (R8)
- [x] `log-level` en caliente; `BAMBOO_LOG` gana (R2b)
- [x] Revisar los `debug!`/`trace!` (R9)

**Cierre**
- [x] Comprobación manual (Finder, Console.app, rotación, privacidad)
- [x] Documentación: `configuracion.md`, `rendimiento.md`, `integracion-zsh.md`, historia, tabla de specs (R10)
- [x] Marcar H12.4 como verificada en la spec, `specs/README.md` y este archivo
- [x] fmt, clippy, test y CI en verde
