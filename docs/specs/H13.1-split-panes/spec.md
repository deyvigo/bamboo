# Spec H13.1 — Dividir en paneles

Historia: [incremento-13-paneles.md](../../historias/incremento-13-paneles.md#h131-dividir)

**Estado: Verificada**

## Alcance
Una pestaña se divide en paneles, cada uno con su propia shell. Se divide como el diseño *dwindle* de Hyprland: cada división parte el panel activo en dos mitades, a lo largo de su lado más largo, y el panel nuevo queda a la derecha o debajo con el foco; así, dividiendo una y otra vez, los paneles se van haciendo cada vez más pequeños, en espiral. Cada panel lleva un borde redondeado, también si es el único de la pestaña, que se puede ocultar y al que se le cambian el color y el grosor.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Moverse entre paneles con el teclado y cambiar su tamaño | [H13.2](../../historias/incremento-13-paneles.md#h132-mover-y-redimensionar) |
| Arrastrar la línea entre dos paneles con el ratón | [H13.2](../H13.2-pane-focus-resize/spec.md) |
| Medir el coste de cada panel y soltar los buffers de los que no se ven | [H13.3](../../historias/incremento-13-paneles.md#h133-presupuesto) (aquí solo no se reservan para pestañas que no se ven) |
| Restaurar los paneles con `window-save-state` | Decisión 7 |
| Atenuar el texto de los paneles sin foco, mover un panel a otra pestaña, hacer zoom en uno | No se piden |

## Requisitos

**Dividir (`bamboo-input`, `bamboo-app`)**
- **R1** Acciones nuevas: `split` divide el panel activo a lo largo de su lado más largo (si es más ancho que alto, a la derecha; si no, abajo), como *dwindle*; `split_right` y `split_down` dividen siempre en esa dirección (decisión 1).
- **R2** El panel activo se queda con la mitad izquierda o de arriba y el nuevo con la otra mitad; el nuevo recibe el foco. Cada división se guarda como un nodo de un árbol binario con su dirección y su proporción (50 % hasta H13.2).
- **R3** El panel nuevo es una sesión independiente (su `Terminal`, su PTY, su shell), que arranca en el directorio del panel activo como una pestaña nueva hoy (H10.3, `working-directory`).
- **R4** Un panel no se divide si alguna de sus mitades se quedaría con menos de 10 columnas o 3 filas: no pasa nada y se avisa con el aviso de abajo a la derecha («Too small to split»).
- **R5** Atajos por defecto (decisión 2): `cmd+d` → `split`, `cmd+shift+d` → `split_down`, `cmd+alt+d` → `split_right`. `cmd+w` pasa a `close_pane` y `close_tab` queda en `cmd+alt+w`.

**Cerrar**
- **R6** `close_pane` cierra el panel activo y su hermano ocupa el sitio de los dos; el foco pasa al panel que ocupa ese sitio (el más cercano dentro del hermano). Con un solo panel, cierra la pestaña, como `close_tab`.
- **R7** Si en el panel corre un programa (no la shell en su prompt), se pregunta antes, como al cerrar una pestaña (H8.2). Cerrar una pestaña, un espacio o la ventana pregunta por los programas de todos sus paneles.
- **R8** Cuando termina la shell de un panel, el panel se cierra como con `close_pane` (sin preguntar); con el último, la pestaña.

**Foco y ratón**
- **R9** Un clic en un panel le da el foco (y no hace nada más ese clic, salvo con `mouse` reportado: decisión 5). Lo que se teclea, se pega, se busca (`cmd+f`) y los atajos de la terminal (`clear_screen`, saltos de prompt, selección de salida…) van al panel activo.
- **R10** La rueda sobre un panel sin foco recorre el historial de ese panel, sin quitarle el foco al activo; si su programa usa el ratón o la pantalla alternativa, no hace nada hasta que se le da el foco. La selección, los enlaces con `cmd` y el ratón reportado a los programas son del panel con foco (un clic en otro panel primero le da el foco, R9); una selección no sale de su panel (el arrastre fuera de él hace autoscroll en ese panel, como fuera de la ventana hoy). *Ajustado al implementar*: la primera versión de R10 mandaba todo al panel bajo el puntero, pero como el primer clic en otro panel solo le da el foco, solo la rueda lo necesita.
- **R11** Solo el panel activo dibuja el cursor como hoy (relleno, parpadeando); los demás lo dibujan hueco, como con la ventana sin foco.

**Pestañas**
- **R12** El título de la pestaña es el del panel activo. La marca de actividad de una pestaña que no se ve se enciende con la salida de cualquiera de sus paneles. Al abrir una pestaña nueva, hereda el directorio del panel activo.
- **R13** Al cambiar el tamaño de la ventana, la fuente, el padding o la barra lateral, cada panel recalcula su rejilla y su PTY recibe su tamaño nuevo.

**Borde (`bamboo-config`, `bamboo-render`)**
- **R14** Cada panel se dibuja dentro de un rectángulo redondeado (`pane-border-radius`) con borde, separado `pane-gap` de los bordes de la zona del terminal y de sus vecinos (decisión 3); `window-padding-x/y` queda entre el borde y el texto. Con un solo panel, el borde rodea toda la zona del terminal.
- **R15** Claves nuevas, todas en caliente:
  - `pane-border = true|false` (por defecto `true`) lo muestra u oculta;
  - `pane-border-color` (por defecto el de `tab-bar-border`, o su tono derivado) es el color del panel activo;
  - `pane-border-inactive-color` el de los demás (por defecto, `pane-border-color` mezclado al 40 % con el fondo, decisión 4);
  - `pane-border-width` (de 0.5 a 8 pt, por defecto 1) su grosor;
  - `pane-border-radius` (de 0 a 24 pt, por defecto 8) el radio de las esquinas;
  - `pane-gap` (de 0 a 32 pt, por defecto 4) la separación alrededor de cada panel: entre dos paneles queda la misma `pane-gap` que hasta el borde de la zona.

  Sin borde, la separación se mantiene y el fondo del terminal la rellena; con `pane-gap = 0` y sin borde, los paneles se tocan.

**Render**
- **R16** Se dibujan todos los paneles de la pestaña activa en cada frame que cambia, cada uno con su rejilla, en su sitio. Un panel cuyo terminal no cambió no reconstruye filas. Las pestañas que no se ven no tienen buffers de render, como hoy.

**Animación** (añadida a petición del usuario)
- **R18** Al dividir, el panel activo encoge hasta su mitad y el nuevo crece desde la línea de corte; al cerrar, el vecino crece hasta ocupar el sitio y el borde del panel cerrado encoge hacia su centro. Dura 180 ms y se frena al final, como las pestañas. Cada terminal toma su tamaño final al empezar (su shell recibe un solo cambio de tamaño); lo que se mueve son los bordes y la parte del texto que se ve, recortada al rectángulo de cada panel. Cambiar de pestaña la corta.

**Documentación**
- **R17** `atajos.md` (acciones y atajos), `configuracion.md` (claves), `interfaz.md` (paneles y borde), `memoria.md`, la historia y la tabla de specs.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| `split`, `split_right`, `split_down` y `close_pane` | R1–R8 | Tests del árbol de paneles (dividir según el lado más largo, forzar dirección, rectángulos, cerrar y que el hermano ocupe el sitio, foco tras cerrar, mínimo de tamaño). Tests de los atajos por defecto. Manual: dividir varias veces y ver la espiral; cerrar en distinto orden; `exit` en un panel; pregunta con un programa en marcha | Pasa: tests del árbol y de los atajos; manual |
| Cada panel es una sesión que hereda el directorio | R3, R12 | Manual: `cd` a una carpeta, dividir y ver `pwd` en el nuevo | Pasa: manual |
| Foco y ratón | R9–R11 | Manual: clic para cambiar de panel, escribir, seleccionar, rueda, enlaces y `vim` con ratón en un panel que no es el activo | Pasa: manual |
| Borde redondeado configurable | R14, R15 | Tests de las claves (defecto, rango, plantilla) y de los rectángulos del borde. Manual con uno y varios paneles, cambiando las seis claves en caliente | Pasa: tests de las claves y del borde en píxeles; manual |
| Redimensionar | R13, R16 | Manual: cambiar el tamaño de la ventana y de la fuente con varios paneles; `tput cols` en cada uno | Pasa: manual |
| Animación al dividir y cerrar | R18 | Tests de interpolar y colapsar rectángulos y del recorte del texto en el renderer. Manual: dividir y cerrar varias veces | Pasa: tests de los rectángulos y del recorte; manual |
| Documentación | R17 | Archivos citados | Hecho |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | fmt, clippy y test en verde; CI al subir |

## Decisiones (aprobadas por el usuario)
1. **`split` como dwindle y además las dos direcciones fijas.** `split` decide por la forma del panel en píxeles al dividir (más ancho que alto → a la derecha), como Hyprland; la dirección queda fija después aunque la ventana cambie de forma. `split_right` y `split_down` cumplen lo que pide la historia y sirven cuando se quiere otra dirección.
2. **Atajos**: `cmd+d` divide (dwindle), `cmd+shift+d` abajo y `cmd+alt+d` a la derecha. `cmd+w` cierra el panel, como en iTerm2 y Ghostty: con un solo panel hace lo de hoy (cerrar la pestaña). `close_tab` pasa a `cmd+alt+w` para cerrar la pestaña entera con sus paneles.
3. **Radio y separación configurables**, a petición del usuario: `pane-border-radius` (8 pt) y `pane-gap` (4 pt).
4. **Dos colores**, a petición del usuario: `pane-border-color` para el panel activo y `pane-border-inactive-color` para los demás, que por defecto es el primero mezclado con el fondo.
5. **El clic que da el foco a un panel no se pasa al programa** ni empieza una selección, para no mover el cursor de `vim` o seleccionar sin querer. Con el panel ya activo, el clic hace lo de siempre.
6. **Arquitectura**: el árbol de paneles y sus rectángulos son código puro en `bamboo-ui` (`panes.rs`), con tests. El renderer separa lo que hoy guarda de un terminal (buffers de instancias, filas, cursor, selección, búsqueda, enlaces, preedit, origen) en un `PaneView` por panel visible, y comparte fuente, atlas, pipeline y barras. El borde se dibuja con el pipeline de la barra (rectángulos redondeados con borde), con el grosor por instancia.
7. **`window-save-state` guarda cada pestaña con el directorio de su panel activo**; los paneles no se restauran en esta historia (sería una historia aparte).
8. **La rama sale de `main`** (`feat/split-panes`).
