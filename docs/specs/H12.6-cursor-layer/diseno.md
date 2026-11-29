# Diseño H12.6

Enlaces: [spec](spec.md), [H2.2](../H2.2-cursor/spec.md) y [H2.4](../H2.4-cursor-animation/spec.md) (cursor y parpadeo), [H4.6](../H4.6-cursor-blink-style/spec.md) (`expand`), [H12.2](../H12.2-memory-budget/spec.md).

## Piezas
```
bamboo-render  grid.wgsl: Uniforms.flags; con CURSOR_ONLY, transparente fuera del cursor        R6
               GridRenderer: cursor_in_layer (la rejilla no dibuja el cursor del panel activo);
                   cursor_layer() -> Option<CursorLayer> con el rectángulo en píxeles, la
                   generación (sube al reescribir el cursor) y si es un subrayado; None si
                   no se puede (R2); prepare_cursor_layer(rect) escribe un bloque de
                   uniformes propio (superficie = el rectángulo, origen desplazado) y
                   draw_cursor_layer(pass) dibuja las instancias del cursor
               Renderer: attach_cursor_layer(CAMetalLayer) crea una superficie de wgpu sobre
                   ella; present_cursor_layer(rect) la configura a ese tamaño y dibuja
bamboo-app     cursor_layer.rs: CursorLayerHost (en macOS la CAMetalLayer, hija de la capa   R4, R5
                   de Metal de la ventana; en otros sistemas no hay) con show y hide en una
                   CATransaction sin acciones, y las animaciones (CAKeyframeAnimation)
               app.rs: enter_cursor_layer y leave_cursor_layer                                  R1–R3
```

## Coordenadas
El renderer da el rectángulo en píxeles de la superficie desde arriba a la izquierda. La capa se coloca en puntos (`/ escala`) dentro de la capa de Metal de la ventana; si su contenido no está invertido (`contentsAreFlipped`), `y = alto − y − h`. Al cambiar el tamaño de la ventana o la escala, el cursor vuelve a la rejilla.

## Animaciones
`blink`: `CAKeyframeAnimation` de `opacity`, `calculationMode = discrete`, valores `[0, 1]`, tiempos `[0, 0.5, 1]`, duración 1,06 s. `expand`: `CAKeyframeAnimation` de `bounds.size.height` (o `.width`), valores `[h, 0, 0, h, h]`, tiempos `[0, 150/1060, 530/1060, 680/1060, 1]`, con `easeInEaseOut` en los tramos que cambian; `contentsGravity = center` y `masksToBounds` recortan sin escalar. Las dos con `repeatCount = ∞`, empezando al añadirlas, que es el instante del primer apagado.

## Pasar y volver
En `advance_blink`, cuando el parpadeo cambia a apagado y se cumplen las condiciones (sin animación de paneles, sin texto en composición, sin sincronización retenida, y `cursor_layer()` da un rectángulo), la app dibuja el cursor en la capa, la muestra con la animación y pide un frame con `cursor_in_layer`. Mientras está en la capa, `advance_blink` no devuelve plazo. En cada frame, después de `update`, si `cursor_layer()` ya no es el mismo (rectángulo, generación o forma), o ya no existe, vuelve a la rejilla en ese mismo frame. `restart_blink`, perder el foco, un tamaño nuevo y un cambio de escala vuelven siempre.

## Orden
1. Shader y `GridRenderer` con tests (rejilla sin cursor, la capa igual que el cursor).
2. `Renderer` con la superficie de la capa.
3. `cursor_layer.rs` y la lógica de pasar y volver, con tests de la parte sin ventana.
4. Medir; si no cumple, descartar.
