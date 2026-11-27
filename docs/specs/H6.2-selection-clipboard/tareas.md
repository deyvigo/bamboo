# Tareas H6.2

- [x] Aprobar las decisiones de la spec
- [x] `scripts/select.sh` para probar a mano

**A. Modelo (`bamboo-term`)**
- [x] `History.discarded`, `Point`, `Selection` y la conversión de la vista a líneas absolutas, con tests (R1, R2)
- [x] Expansión por palabra y por línea, y el arrastre, con tests (R4, R5)
- [x] `selection_text` y los rangos por fila de la vista, con tests (R6)
- [x] Borrar la selección con tecla, tamaño, pantalla alternativa, `CSI 3 J` y `ESC c`, con tests (R3)
- [x] `InputModes.bracketed_paste` (`?2004`), con tests (R13)
- [x] Test de `dhat` de la selección (R19)

**B. Configuración (`bamboo-config`)**
- [x] `selection-background` y `paste-warn-lines`: plantilla, `+show-config`, en caliente, fuera de `PENDING`, con tests (R16, R17)

**C. Renderer (`bamboo-render`)**
- [x] Fondo de selección y redibujar solo las filas cuyo rango cambia, con tests con la GPU (R17)
- [x] Romper la ligadura que cruza un borde, con tests con la GPU (R18)

**D. Entrada y portapapeles (`bamboo-input`, `bamboo-app`)**
- [x] `paste_bytes`, con tests (R14)
- [x] `Selector` en `pointer.rs`: arrastre, clics múltiples, `shift` con reporte, desplazar fuera, con tests (R7 a R10)
- [x] `Clipboard` y `arboard`, con tests con uno falso (R11, R12)
- [x] `cmd`+`c`, `cmd`+`v`, volver al final y el aviso de varias líneas, con tests (R11, R15, R16)

**E. Crecer con el teclado (R21)**
- [x] `bamboo-term`: `select_extend` y que la vista siga al extremo, con tests
- [x] `bamboo-input`: `extend_key`, con tests
- [x] `bamboo-app`: `shift`+flechas con selección en `handle_key`

**Cierre**
- [x] Documentación (`configuracion.md`, `atajos.md`, `tipografia.md`, `bamboo.conf`) (R20)
- [x] `footprint` (R19)
- [x] Comprobación manual con `scripts/select.sh`
- [x] Marcar H6.2 como verificada en la historia, la spec y `specs/README.md`
- [x] fmt, clippy, test y CI en verde de cada fase
