# Diseño H7.8

Enlaces: [spec](spec.md), [H2.2](../H2.2-cursor/spec.md) (el buffer del cursor), [H7.3](../H7.3-key-sequences/diseno.md), [atajos.md](../../atajos.md), [memoria.md](../../memoria.md).

## Dónde se engancha
```
bamboo-render  GridRenderer { notice_buffer: Option<Buffer>, notice: Option<String>,
                            notice_instances: u32, notice_dirty: bool }           R1, R5
             set_notice(Option<&str>) → notice_dirty                              R1
             prepare: si notice_dirty, write_notice (moldea y sube)              R2 a R4
             draw: rejilla → cursor → aviso                                       R1
             Renderer::set_notice                                                 R1
bamboo-config  notice-duration → Config.notice_duration: Duration                    R13
bamboo-app     Settings.notice_duration                                              R13
             notices.rs: Notices { sequence, flash: Option<(String, Instant)> }   R6, R7
             Gui: notices, refresh_notice() → renderer.set_notice si cambió      R8 a R10
             about_to_wait: notices.deadline()                                    R10
```

## `bamboo-render`
- **Instancias.** Las celdas del aviso usan `CellInstance` tal cual: `col`/`row` de la rejilla (la última fila y las últimas columnas), el glifo del atlas, `fg` = fondo por defecto, `bg` = texto por defecto con alfa 255 y sin decoraciones ni cursor. El shader no cambia.
- **Texto.** `write_notice` arma `" {texto} "`, lo corta a `min(32, cols)` celdas (con `…` en la última si sobra; los caracteres anchos cuentan dos), lo moldea con `font.shape` en la cara normal (sin cortes ni bordes) y pide cada glifo a `atlas`/`color_atlas` con `slot_for` como hace `cell_instance`. Si el atlas está lleno, el glifo va en blanco (el aviso no vacía el atlas).
- **Cuándo se reconstruye.** `notice_dirty` se pone con `set_notice` (si el texto cambia) y en los mismos sitios que ponen `force_all` (atlas vaciado, fuente, tamaño, métricas, pesos, colores, opacidad, `resize_grid`), porque esas son las cosas que cambian sus glifos, sus colores o su posición.
- **Buffer.** Se crea en el primer `write_notice` con capacidad para 32 instancias y se queda; quitar el aviso solo pone `notice = None`. `draw` lo dibuja solo si hay aviso.

## `bamboo-app`
- **`Notices`** es un struct sin winit (como `Sequencer`): la secuencia (`Option<String>`) y el aviso breve (`Option<(String, Instant)>`). `current()` da la secuencia o el breve; `deadline()` es el plazo del breve si lo hay; `expire(now)` quita el breve vencido y dice si `current()` cambió.
- **`Gui`.** Guarda `notices` y el texto que tiene el renderer. `refresh_notice()` (llamado donde hoy se llama a `refresh_title` por la secuencia, al copiar y al vencer el plazo) pone `notices.set_sequence(sequencer.pending_text())`, compara `current()` con lo último enviado y, si cambió, llama a `renderer.set_notice` y pide un fotograma.
- **Título.** `title_with_sequence` desaparece y `refresh_title` vuelve a ser solo los avisos de la configuración y las fuentes.
- **Copiar.** `Action::Copy` usa el `bool` de `copy_selection`: si es `true` y `settings.notice_duration` no es cero, `notices.flash("Copied", now, duración)`.
- **Configuración.** `notice-duration` reutiliza `duration` y `duration_text` de `keybind-sequence-timeout` con su propio máximo.

## Alternativas descartadas
- **Pastilla flotante** con su propio pipeline y posición en píxeles: ver la decisión 1.
- **Escribir el aviso en las instancias de la rejilla** (sustituyendo celdas): obliga a reconstruir las filas al quitarlo y a mezclarlo con la selección y las ligaduras.
- **Un temporizador propio** para el aviso breve: el plazo entra en el `min` de `about_to_wait` como el parpadeo y la recarga.
