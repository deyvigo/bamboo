# Spec H8.11 — Bordes de las barras

Historia: [incremento-08-pestanas.md](../../historias/incremento-08-pestanas.md#h811-bordes-de-las-barras)

**Estado: Verificada**

## Alcance
Correcciones pedidas por el usuario tras usar la v0.1:
1. El redondeo y el grosor de los bordes de las barras, y el redondeo y el borde de los iconos de la barra lateral, se configuran en el `.conf`. Hoy son fijos: 6 pt de radio en las cajas, 4 pt en los iconos y 1 pt de borde.
2. Sobre el contenido de un panel, el puntero es el de texto (una I), como en Terminal.app, iTerm2 y Ghostty. Hoy es la flecha.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| `tab-bar-height`, `tab-show-close-button` | H8.9 |
| El borde de los paneles | Ya lo dan `pane-border-*` (H13.1) |
| Elegir la forma del puntero (`mouse-shape` en Ghostty, `OSC 22`) | No previsto |

## Requisitos

**Configuración (`bamboo-config`)**, todas con recarga en caliente y, sin ellas, el aspecto de hoy:
- **R1** `bar-radius`: el radio de las esquinas, en puntos, de 0 a 18 (defecto 6). Lo usan las pestañas y su zona, el cuadrado del `+` de las pestañas, el botón `New Space`, las entradas de la barra lateral y la caja de búsqueda. Nunca pasa de la mitad del lado más corto de la caja.
- **R2** `bar-border-width`: el grosor de todos los bordes de las barras, en puntos, de 0 a 4 (defecto 1); `0` los quita. Es el de la pestaña activa y las que tienen el ratón encima, la zona de pestañas, el aro de la `×`, las entradas de la barra lateral, el botón `New Space`, el `+` de las pestañas, los iconos con borde y la caja de búsqueda. Fuera de 0, como mínimo un píxel.
- **R3** `sidebar-icon-radius`: el radio de las esquinas de los iconos con la letra de cada ventana, en puntos, de 0 a 12 (defecto 4). Como en R1, nunca pasa de la mitad del icono.
- **R4** `sidebar-icon-border`: un color. Con él, cada icono lleva un borde de ese color, del grosor de `bar-border-width`. Sin él, no hay borde, como hoy.

**Dibujo (`bamboo-render`)**
- **R5** El cuadrado del `+` de las pestañas muestra, con el ratón encima, el borde de `tab-bar-border`, como el botón `New Space` de la barra lateral.

**Puntero (`bamboo-app`)**
- **R6** Sobre las celdas de un panel y su relleno el puntero es el de texto. Sobre la barra de pestañas, la barra lateral y los huecos entre paneles, la flecha. No cambian la mano sobre un enlace con `cmd` ni los cursores de redimensionar sobre el borde de la barra lateral o las líneas entre paneles.

**Documentación**
- **R7** `configuracion.md` (las claves), `ejemplos/bamboo.conf`, `interfaz.md`, la historia y la tabla de specs.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Las claves se leen, se validan y se recargan | R1–R4 | Tests de `bamboo-config` (valores, rangos, defecto, plantilla) y de los ajustes de la app (son un cambio de colores, que se aplica al recargar) | Cumplido |
| El dibujo las sigue | R1–R5 | Tests de las formas de la barra: el radio llega a las pestañas, su zona y el `+`, con el tope de la mitad; el `+` con borde solo con el ratón encima; el borde y el radio de los iconos; el grosor mínimo y el `0` | Cumplido |
| Puntero de texto | R6 | Test de qué puntero toca (borde, enlace, panel, resto); manual | Cumplido |
| Se ve bien | todos | Manual (usuario) con `bar-radius = 12`, `bar-border-width = 2`, `sidebar-icon-radius = 9`, `sidebar-icon-border` y recargando con otros valores | Cumplido |
| Documentación | R7 | `configuracion.md`, `ejemplos/bamboo.conf`, `interfaz.md`, la historia y `specs/README.md` | Cumplido |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido en local; CI al subir |

## Decisiones (aprobadas por el usuario)
1. **Dos claves de radio**: una para todas las cajas de las barras (las pestañas incluidas, para que sigan iguales que las entradas de la barra lateral) y otra para los iconos.
2. **Un solo grosor** para todos los bordes de las barras: el dibujo ya los comparte.
3. **El borde de los iconos es opcional** y por defecto no hay, como hoy; su grosor es el de los demás.
4. **El `+` de las pestañas** muestra borde solo con el ratón encima, como `New Space`.
5. **El puntero de texto** solo sobre los paneles; la flecha sobre las barras y los huecos.
