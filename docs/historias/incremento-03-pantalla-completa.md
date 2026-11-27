# Incremento 3 — Aplicaciones a pantalla completa

**Demo**: abrir y usar `vim`, `htop`, `less` y `man` sin artefactos, y volver a la shell intacta.

**Depende de**: incremento 2.

El orden de las historias es el de la implementación: cada una desbloquea a la siguiente. El reflow (antes H3.2) pasó al incremento 6, junto con el historial: ver [H6.5](incremento-06-historial.md#h65-reflow).

## Historias

### H3.1 Regiones de scroll y modos
Como usuario, quiero que las aplicaciones que dividen la pantalla (`less`, `vim`) se dibujen bien, con su región de scroll y sus modos de pantalla.
- **CA**: región de scroll (`CSI r`, DECSTBM): el scroll, `IL` y `DL` actúan solo dentro de la región; `SU` y `SD` desplazan la región.
- **CA**: modos DECAWM (ajuste de línea) y DECOM (origen relativo a la región).
- **CA**: `ESC 7` y `ESC 8` guardan y restauran el cursor, con su estilo. La forma del cursor (DECSCUSR) no se guarda: es del terminal, como en xterm.
- **CA**: borrado selectivo (`DECSED`, `DECSEL`).

### H3.2 Pantalla alternativa
Como usuario, quiero usar aplicaciones a pantalla completa y volver a la shell con su contenido intacto.
- **CA**: pantalla alternativa con `?1049`, `?1047` y `?47`: entrar y salir sin perder la principal ni la posición del cursor.
- **CA**: la pantalla alternativa se asigna al entrar y se libera al salir; verificado con `dhat`.

### H3.3 Consultas del terminal
Como usuario, quiero que las aplicaciones puedan consultar al terminal y recibir respuesta correcta.
- **CA**: canal de respuestas del terminal al PTY.
- **CA**: respuestas a DA1, DA2, XTVERSION, tamaño de ventana y OSC 10/11 (colores de fondo y texto).
- **CA**: pasan las secciones básicas de `vttest`.

### H3.4 Teclas de aplicación y ratón
Como usuario, quiero que `vim` y `htop` reciban las flechas en modo aplicación, el ratón y el foco.
- **CA**: DECCKM (flechas de aplicación) y teclado numérico de aplicación.
- **CA**: reporte de ratón (click, arrastre y rueda), con los formatos normal y SGR (`?1000`, `?1002`, `?1003`, `?1006`).
- **CA**: reporte de foco (`?1004`), pendiente de H2.2.
- **CA**: la demo del incremento (`vim`, `htop`, `less`, `man`) se ejecuta de principio a fin.

### H3.5 Protocolo de teclado ampliado
Como usuario, quiero que las aplicaciones puedan distinguir `shift+Enter` de `Enter` y otras teclas ambiguas, para hacer un salto de línea en Claude Code.
- **CA**: protocolo de teclado de kitty, nivel «desambiguar» (`CSI > u`, `CSI < u`, `CSI = u`, `CSI ? u`).
- **CA**: las aplicaciones que no lo piden reciben los mismos bytes que antes.

## Control de memoria
- La pantalla alternativa se asigna al entrar y se libera al salir de `vim`; verificado con `dhat`.
- Medir el RSS con `vim` abierto y tras cerrarlo, y registrarlo en [memoria.md](../memoria.md).
