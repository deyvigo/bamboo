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
Como usuario, quiero moverme entre paneles y cambiar su tamaño con el teclado.
- **CA**: `focus_pane:left|right|up|down` y `resize_pane:±N`.
- **CA**: el PTY de cada panel se redimensiona al terminar el cambio.

### H13.3 Presupuesto
Como usuario, quiero que cada panel cuente como una pestaña en el presupuesto de memoria.
- **CA**: cada panel adicional ≤ 2 MB; los paneles no visibles no mantienen buffers de render.

## Control de memoria
- Verificar con `bamboo-bench` abriendo y cerrando paneles repetidamente.
