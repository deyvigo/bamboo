# Roadmap

Desarrollo incremental: cada incremento termina con una **demo ejecutable** y un **control de memoria**. Los incrementos se construyen uno sobre otro sin romper lo anterior.

| # | Incremento | Demo | Estado |
|---|---|---|---|
| 0 | [Esqueleto](historias/incremento-00-esqueleto.md) | Ventana con fondo de color | Terminado |
| 1 | [Una shell que funciona](historias/incremento-01-shell.md) | Escribir `ls` y ver la salida | Terminado |
| 2 | [Colores y cursor](historias/incremento-02-colores-cursor.md) | `ls --color`, truecolor, cursores | Terminado |
| 3 | [Aplicaciones a pantalla completa](historias/incremento-03-pantalla-completa.md) | `vim`, `htop`, `less` | En curso: falta `vttest` (H3.3), aplazado hasta el tamaño de fuente |
| 4 | [Configuración `.conf` básica](historias/incremento-04-config.md) | Cambiar fuente y colores en caliente | Pendiente |
| 5 | [Tipografía y ligaduras](historias/incremento-05-tipografia.md) | `-> => != ===` ligados | Pendiente |
| 6 | [Historial, selección y portapapeles](historias/incremento-06-historial.md) | Scroll, copiar y pegar | Pendiente |
| 7 | [Atajos configurables](historias/incremento-07-atajos.md) | Redefinir atajos en el `.conf` | Pendiente |
| 8 | [Pestañas](historias/incremento-08-pestanas.md) | Varias pestañas con `cmd+t` | Pendiente |
| 9 | [Barra lateral de ventanas](historias/incremento-09-barra-lateral.md) | Ventanas a la izquierda, desplegable | Pendiente |
| 10 | [Integración con zsh](historias/incremento-10-zsh.md) | Plugins + estado en la barra | Pendiente |
| 11 | [Comodidades](historias/incremento-11-comodidades.md) | Búsqueda, URLs, restaurar estado | Pendiente |
| 12 | [Rendimiento y distribución](historias/incremento-12-release.md) | `uTrr.app` v0.1 con presupuesto de RAM | Pendiente |
| 13 | [Divisiones de panel (opcional)](historias/incremento-13-paneles.md) | Paneles dentro de una pestaña | Opcional |

## Hitos visibles

| Hito | Incrementos | Resultado |
|---|---|---|
| Shell usable | 0–3 | Una terminal funcional, con colores y apps a pantalla completa |
| Personalizable | 4–7 | Fuente, ligaduras, tema y atajos propios |
| Layout completo | 8–9 | Pestañas y barra lateral desplegable |
| Experiencia zsh | 10–11 | Plugins, estado y restauración |
| Release 0.1 | 12 | Aplicación empaquetada dentro del presupuesto de memoria |

## Definición de terminado (por incremento)

1. Todas las historias del incremento cumplen sus criterios de aceptación.
2. La demo se ejecuta de principio a fin.
3. `cargo fmt`, `clippy` y `test` pasan.
4. El RSS se mide y se registra en [memoria.md](memoria.md) sin superar el presupuesto.
