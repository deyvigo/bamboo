# Tareas H6.5

- [x] Aprobar las decisiones de la spec

**A. Historial (`bamboo-term`)**
- [x] Recorrer el historial por filas, descomprimiendo cada bloque una vez, y construir uno nuevo con los mismos topes y `discarded` coherente, con tests (R7, R10)

**B. Reflow (`bamboo-term`)**
- [x] Líneas lógicas: unir (`WRAPLINE`, quitar `WRAP_PAD`) y partir al nuevo ancho con los blancos finales, las marcas y los estilos, con tests (R1, R2, R3)
- [x] Caracteres de ancho doble en el borde y con una columna, con tests de 1 a 20 columnas (R4)
- [x] Seguir cursor, cursor guardado y fila de arriba de la vista como (línea lógica, desplazamiento), con tests (R5)
- [x] Colocar el contenido en la pantalla y el historial: anclaje, desbordes, `display_offset`, cambio solo de filas y pantalla alternativa, con tests (R6, R7, R8, R9)
- [x] Ida y vuelta (R11)
- [x] Actualizar los tests de `Terminal` que fijaban el recorte

**C. Medida**
- [x] Medida de 10 000 × 200 y test de `dhat` (R10)

**Cierre**
- [x] Documentación (`arquitectura.md`, `memoria.md`, doc de `resize`) (R12)
- [x] Comprobación manual en la ventana real
- [x] Marcar H6.5 como verificada en la historia, la spec y `specs/README.md`
- [x] fmt, clippy, test y CI en verde
