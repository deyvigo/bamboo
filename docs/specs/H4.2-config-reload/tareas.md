# Tareas H4.2

- [x] `bamboo-config`: `candidate_paths`, `read_config` y el campo `reload` de la tabla de claves; la plantilla lo muestra (R1, R15)
- [x] `bamboo-app`: `Debounce` con instantes sintéticos y su uso con `WaitUntil` en el bucle, con tests (R2)
- [x] `bamboo-app`: vigilante con `notify` (callback, filtro por nombre, `UserEvent::ConfigChanged`), con tests con un directorio temporal (R1–R3)
- [x] `bamboo-app`: `SIGUSR2` con `signal-hook`, con test (R16)
- [x] `bamboo-app`: `Settings::diff` y `Changes`, con tests (R4–R6)
- [x] `bamboo-render`: `set_colors`, `set_padding_pt`, `set_font_size`, `atlas_resets`, con tests de píxeles y de contadores (R7–R9)
- [x] `bamboo-term`: el estilo por defecto nuevo mueve el actual solo si no lo cambió un programa, con tests (R11)
- [x] `bamboo-app`: `reload_config` conectado al evento y aplicando los cambios; conservar la configuración si falta el archivo (R4–R10)
- [x] Actualizar `configuracion.md` y la plantilla (R15)
- [x] Comprobación manual en la ventana real, con `vim` y otro editor, y la latencia (R4–R9, R13)
- [x] `footprint` y CPU en reposo (R14)
- [x] fmt, clippy, test y CI en verde (todos)
