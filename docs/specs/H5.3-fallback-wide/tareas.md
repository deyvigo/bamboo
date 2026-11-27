# Tareas H5.3

- [x] Aprobar las decisiones de la spec
- [x] `scripts/wide.sh` para probar a mano los caracteres anchos

**A. Ancho doble**
- [x] `bamboo-term`: `unicode-width`, flags `WIDE`/`SPACER` e impresión de pares, con tests (R1 a R3)
- [x] `bamboo-term`: mitades huérfanas en escritura, `ECH`, `EL`, `ED`, `ICH`, `DCH`, borrado selectivo y redimensionado, con tests (R4, R5)
- [x] `bamboo-font`: `Font::shape` con celdas anchas y la tinta repartida en el par, con tests (R6)
- [x] `bamboo-render`: celdas `WIDE`/`SPACER` en `shape_row`, con tests con la GPU (R6, R8)
- [x] `bamboo-render` y `grid.wgsl`: el cursor sobre el par, con tests (R7)
- [x] Documentación de la fase A
- [x] Comprobación manual de la fase A con `scripts/wide.sh` y CI en verde

**B. Fallback y aviso**
- [x] Sonda de CoreText para el respaldo del sistema (decisión 2): sirve para elegir y para dibujar, no para abrir el archivo
- [x] `bamboo-font`: varias familias, apertura perezosa y orden de búsqueda, con tests (R9, R10, R15)
- [x] `bamboo-font`: run partido por fuente y `Part` con índice de fuente, con tests (R11, R12)
- [x] `bamboo-app`: avisos de familia ausente en el log y el título, con tests (R13)
- [x] `bamboo +list-fonts`, con tests (R14)
- [x] Documentación de la fase B
- [x] Comprobación manual de la fase B con `scripts/wide.sh` y una familia inexistente, y CI en verde

**C. Emoji en color**
- [x] `bamboo-font`: rasterizar a RGBA y escalar al par, con tests (R16, R17, R20)
- [x] `bamboo-render`: atlas de color perezoso, bit en la instancia y `grid.wgsl`, con tests con la GPU (R16, R18, R19)
- [x] Documentación (R21), comprobación manual y `footprint` sin y con emoji
- [x] fmt, clippy, test y CI en verde de cada fase
