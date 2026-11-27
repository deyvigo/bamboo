# Diseño H4.6

Enlaces: [configuracion.md](../../configuracion.md), [spec](spec.md), [H2.4](../H2.4-cursor-animation/spec.md), [H4.2](../H4.2-config-reload/diseno.md).

## Dónde va cada cosa
```
.conf ──► bamboo-config: Config { cursor_blink_style: BlinkStyle }   (enum propio, como CursorShape)
                │
                ▼
        bamboo-app: Settings { blink_style: bamboo_render::BlinkStyle }   (Changes { blink_style })
                │
   ┌────────────┴──────────────┐
   ▼                           ▼
Renderer::set_blink_style   Blink::set_transition(blink_transition(style)) + restart_blink
```

## `bamboo-config`
- `Config` gana `cursor_blink_style` con un enum `BlinkStyle { Blink, Expand }` (`Default` = `Blink`), porque `bamboo-config` no depende de `bamboo-render`.
- Una clave nueva `cursor-blink-style` en `KEYS`, igual que `cursor-style`: `values: "blink or expand"`, `Reload::Live`, `show` imprime `blink` o `expand`.

## `bamboo-app`
- `Settings` gana `blink_style` (el tipo del renderer) y `Changes` gana `blink_style`; `diff` lo compara.
- `CURSOR_BLINK_STYLE` deja de ser una constante: `Gui::new` usa `settings.blink_style` para `renderer.set_blink_style` y para `Blink::new(.., blink_transition(style), ..)`.
- `Blink` gana `set_transition(&mut self, Duration)`. `apply_settings`, con `changes.blink_style`, llama a `renderer.set_blink_style`, `blink.set_transition(blink_transition(style))` y `restart_blink()` (cursor a tamaño completo, sin transición, intervalo reiniciado).
- `Renderer::set_blink_style` ya existe: pone `cursor_key = None`, así que el siguiente `prepare` reescribe solo el buffer del cursor (con o sin los pasos de la animación). No hace falta nada más en `bamboo-render`.

## Alternativas descartadas
- **Un booleano `cursor-blink-expand`:** menos claro y no deja sitio a un tercer estilo.
- **Leer el estilo en cada frame desde `Settings`:** el renderer ya guarda el suyo; basta pasárselo cuando cambia.

## Lo que quedó al implementarlo
- `bamboo-config`: enum `BlinkStyle` (`Blink` por defecto, `Expand`) y la clave `cursor-blink-style`, con el mismo patrón que `cursor-style`. El valor se compara tal cual: `Expand` con mayúscula es inválido.
- `bamboo-app`: `Settings.blink_style` y `Changes.blink_style`; `CURSOR_BLINK_STYLE` dejó de existir. `Blink::set_transition` cambia el tiempo de la transición y `apply_settings` lo acompaña de `restart_blink()`.
- `bamboo-render` no cambió: `set_blink_style` ya reescribía solo el buffer del cursor; solo se añadieron dos tests.
- **Medido:** `footprint` en `release` con el cursor parpadeando y la ventana con foco, tres rondas: `blink` 78,40, 78,41 y 78,28 MB; `expand` 78,41, 78,35 y 78,43 MB. Sin diferencia. La CPU es la de H2.4.

