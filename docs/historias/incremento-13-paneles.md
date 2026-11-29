# Incremento 13 (opcional) — Divisiones de panel

**Demo**: dividir una pestaña en dos paneles, moverse entre ellos con el teclado y cerrar uno.

**Depende de**: incremento 12.

## Historias

### H13.1 Dividir
Como usuario, quiero dividir una pestaña en paneles horizontales o verticales.
- **CA**: acciones `split_right`, `split_down` y `close_pane`.
- **CA**: cada panel es una sesión independiente que hereda el directorio actual.
- **Nota**: además, `split` divide como el diseño *dwindle* de Hyprland, y cada panel lleva un borde redondeado configurable. Spec: [H13.1](../specs/H13.1-split-panes/spec.md).

### H13.2 Mover y redimensionar
Como usuario, quiero moverme entre paneles con el teclado y cambiar su tamaño con el ratón.
- **CA**: `focus_pane:left|right|up|down`.
- **CA**: el tamaño se cambia arrastrando la línea entre dos paneles, como el borde de la barra lateral (en lugar de `resize_pane:±N`, a petición del usuario).
- **CA**: el PTY de cada panel se redimensiona con el cambio (a petición del usuario; al principio era al terminar).
- **CA**: con un modificador, la rueda o el clic derecho arrastrando sobre un panel lo redimensionan.
- **Nota**: spec: [H13.2](../specs/H13.2-pane-focus-resize/spec.md).

### H13.3 Presupuesto
Como usuario, quiero que cada panel cuente como una pestaña en el presupuesto de memoria.
- **CA**: cada panel adicional ≤ 2 MB; los paneles no visibles no mantienen buffers de render.
- **Nota**: spec: [H13.3](../specs/H13.3-pane-budget/spec.md).

## Control de memoria
- Verificar con `bamboo-bench` abriendo y cerrando paneles repetidamente.
