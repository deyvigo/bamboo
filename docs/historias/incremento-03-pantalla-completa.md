# Incremento 3 — Aplicaciones a pantalla completa

**Demo**: abrir y usar `vim`, `htop`, `less` y `man` sin artefactos, y volver a la shell intacta.

**Depende de**: incremento 2.

## Historias

### H3.1 Pantalla alternativa y edición de líneas
Como usuario, quiero usar aplicaciones a pantalla completa y volver a la shell con su contenido intacto.
- **CA**: pantalla alternativa (entrar y salir sin perder la principal).
- **CA**: regiones de scroll, inserción y borrado de líneas y caracteres, borrado selectivo.
- **CA**: modos DECCKM, DECAWM y DECOM; reporte de ratón (click, arrastre, rueda).

### H3.2 Reflow
Como usuario, quiero que el contenido se reacomode al cambiar el ancho de la ventana.
- **CA**: las líneas largas de la pantalla principal se re-envuelven al estrechar y ensanchar.
- **CA**: el cursor y el historial permanecen coherentes tras el reflow.

### H3.3 Consultas del terminal
Como usuario, quiero que las aplicaciones puedan consultar al terminal y recibir respuesta correcta.
- **CA**: respuestas a DA1, DA2, XTVERSION, tamaño de ventana y OSC 10/11 (colores de fondo y texto).
- **CA**: pasan las secciones básicas de `vttest`.

## Control de memoria
- La pantalla alternativa se asigna al entrar y se libera al salir de `vim`; verificado con `dhat`.
