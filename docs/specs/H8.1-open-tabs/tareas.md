# Tareas H8.1

Spec: [spec.md](spec.md) · Diseño: [diseno.md](diseno.md)

- [x] `bamboo-input`: `Action::NewTab`, `new_tab` en `ACTIONS`, `cmd+t` por defecto, tests (R1)
- [x] `bamboo-config`: la línea `new_tab` ya no se ignora, tests (R1)
- [x] `bamboo-ui`: `Tabs<T>` y `TabStrip` con tests (R2, R3)
- [x] `bamboo-render`: uniformes con offset dinámico, origen de la rejilla bajo la barra, shader sin leer el atlas en el hueco en blanco (R4)
- [x] `bamboo-render`: `set_tab_bar`, `write_tab_bar`, colores, `invalidate`, tests fuera de pantalla (R5 a R7)
- [x] `bamboo-app`: `Session`, eventos con id, `Gui` con `Tabs<Session>` (R8, R9, R14)
- [x] `bamboo-app`: `new_tab`, clic en la barra, activar con ajuste perezoso y foco (R10 a R12)
- [x] `bamboo-app`: configuración a todas las pestañas, tamaño inicial y mínimo con la barra, coordenadas del ratón (R13, R15)
- [x] Documentación: `atajos.md`, `interfaz.md`, `arquitectura.md`, `memoria.md`, tabla de specs (R17)
- [x] `cargo fmt`, `clippy`, `test`
- [x] Verificación manual y `footprint` (R16)
