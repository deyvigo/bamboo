# Incremento 5 — Tipografía de calidad y ligaduras

**Demo**: `echo '-> => != === >= <= |>'` muestra ligaduras; un prompt con iconos Nerd Font y emoji se ve correcto.

**Depende de**: incremento 4.

## Historias

### H5.1 Ligaduras
Como usuario, quiero ver las ligaduras de mi fuente de programación.
- **CA**: ligaduras activas con Fira Code y JetBrains Mono.
- **CA**: `font-features = -liga, -calt` las desactiva en caliente.
- **CA**: una ligadura de N caracteres ocupa N celdas y se dibuja una sola vez.

### H5.2 Edición con ligaduras
Como usuario, quiero que la ligadura se rompa bajo el cursor para editar con claridad.
- **CA**: `font-ligatures-cursor = break` rompe la ligadura bajo el cursor; `keep` la mantiene.
- **CA**: las selecciones parciales rompen la ligadura afectada.

### H5.3 Fallback, emoji y CJK
Como usuario, quiero emoji, CJK e iconos Nerd Font con fallback automático y ancho correcto.
- **CA**: los caracteres de doble ancho ocupan 2 celdas.
- **CA**: el orden de `font-family` define el fallback; luego fuente del sistema.
- **CA**: aviso claro si una familia configurada no existe.

### H5.4 Líneas y separadores
Como usuario, quiero que las líneas de caja y los separadores powerline encajen sin huecos.
- **CA**: box drawing (U+2500–U+259F) y separadores powerline dibujados proceduralmente.

### H5.5 Métricas de fuente
Como usuario, quiero ajustar `line-height`, `letter-spacing` y los pesos de la fuente.
- **CA**: los cambios se aplican en caliente y recalculan filas y columnas del PTY.

## Control de memoria
- Fuentes con `mmap`; fallbacks cargados de forma perezosa.
- Sin emoji en pantalla no existe el atlas de color.
- Caché de shaping acotada (LRU).
- Registrar RSS. **Objetivo: ≤ 40 MB.**
