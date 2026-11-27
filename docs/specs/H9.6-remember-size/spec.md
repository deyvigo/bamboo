# Spec H9.6 — Recordar el tamaño

Historia: [incremento-09-barra-lateral.md](../../historias/incremento-09-barra-lateral.md#h96-ancho)

**Estado: En curso**

## Alcance
Al cerrar Bamboo se guardan el **tamaño de la ventana** y el **ancho de la barra lateral**, con si estaba replegada; al abrirlo otra vez, la ventana y la barra vuelven a como estaban. La historia pedía solo el ancho de la barra; el usuario pidió también el tamaño de la ventana. Los límites y el arrastre de la barra llegaron con [H9.2](../H9.2-sidebar-collapse/spec.md).

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Posición de la ventana y pantalla completa | No se hace, como decidió el usuario: la ventana se abre donde la pone macOS |
| Ventanas de la barra lateral, pestañas, directorios, nombres; `window-save-state` | [H12](../../historias/incremento-12-release.md) |
| Una clave de configuración para no guardar el tamaño | [H12](../../historias/incremento-12-release.md) (`window-save-state = never` lo cubrirá) |

## Requisitos
**Archivo de estado**
- **R1** El estado vive en `$XDG_STATE_HOME/bamboo/state.conf`, o en `~/.local/state/bamboo/state.conf` si esa variable no está o está vacía. No es la configuración: el usuario no lo edita y no se vigila.
- **R2** Formato de líneas `clave = valor`, como la configuración: `window-width` y `window-height` (points del área de la ventana), `sidebar-width` (points) y `sidebar-folded` (`true` o `false`). Una línea que no se entiende, o un valor fuera de rango (no finito, ≤ 0 o mayor de 100 000), se ignora sin avisar al usuario (solo en el registro); el resto se aplica.
- **R3** Se escribe de forma atómica (un archivo temporal y `rename`), creando la carpeta si no existe. Si no se puede escribir, se anota en el registro y Bamboo termina igual.

**Guardar**
- **R4** Al terminar la aplicación, por cualquier camino (cerrar la ventana, cerrar la última pestaña o ventana, `quit` cuando exista), se guarda el estado.
- **R5** El tamaño de la ventana se guarda solo si no está a pantalla completa; a pantalla completa se conserva el que había en el archivo.
- **R6** De la barra se guarda el ancho al que se despliega (el último por encima del mínimo, el que recupera `toggle_sidebar`) y si está replegada. Si se cierra mientras se anima o se arrastra, cuenta a dónde iba.

**Restaurar**
- **R7** Al arrancar, con un tamaño guardado, la ventana se abre con ese tamaño en lugar del de 80 × 24; el terminal toma las filas y columnas que caben. macOS la ajusta si no cabe en la pantalla, y nunca baja del tamaño mínimo.
- **R8** La barra arranca replegada o desplegada según lo guardado, y al desplegarse va al ancho guardado, acotado entre el mínimo y el máximo. Sin estado, arranca replegada y se despliega al máximo, como en H9.2.

**Documentación**
- **R9** Se actualizan `interfaz.md`, `configuracion.md` (dónde está el archivo de estado) y la tabla de specs.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| El ancho de la barra se recuerda | R2, R6, R8 | Tests de leer y escribir el estado (ida y vuelta, líneas malas, rangos) y de `SidebarWidth` restaurada (replegada y desplegada, fuera de límites). En la app: desplegar, arrastrar a 120 pt, cerrar y abrir: arranca desplegada a 120 pt | Tests en verde. En la app con eventos sintéticos: sin estado, desplegar y cerrar guarda 200 pt desplegada y la siguiente arranca desplegada (60 columnas); con 120 pt replegada guardado, arranca replegada y despliega a 120 pt (89 columnas). Manual pendiente |
| El tamaño de la ventana se recuerda | R5, R7 | En la app: cambiar el tamaño, cerrar y abrir: mismo tamaño y filas y columnas que caben. A pantalla completa no se guarda | Con un estado de 900 × 600 escrito a mano, la ventana se abre de 1800 × 1200 px a escala 2 (33 × 99). Manual pendiente (cambiar el tamaño a mano, pantalla completa) |
| Archivo de estado | R1 a R4 | Tests de la ruta (`XDG_STATE_HOME`, vacía, `HOME`) y de la escritura atómica en una carpeta temporal. En la app: se crea al cerrar por cada camino | Tests en verde. En la app: se crea al cerrar la última pestaña con `cmd+w`. Manual pendiente (botón de cerrar la ventana) |
| Documentación | R9 | `interfaz.md`, `configuracion.md`, tabla de specs | Hecho |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | En local en verde; CI pendiente |

## Decisiones
1. **Ventana y barra, solo el tamaño**, como eligió el usuario: la posición puede quedar en un monitor que ya no está.
2. **Archivo de estado aparte**, en la carpeta XDG de estado: lo que Bamboo escribe no se mezcla con lo que escribe el usuario ni dispara la recarga de la configuración.
3. **Guardar solo al salir**: una escritura por sesión. Si Bamboo termina de golpe (un `kill -9`), se pierde el último cambio, y se abre con el tamaño anterior.
4. **Sin clave para desactivarlo** hasta H12, donde `window-save-state` controlará todo lo que se restaura.
