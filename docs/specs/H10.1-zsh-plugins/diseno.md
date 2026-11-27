# Diseño H10.1

Enlaces: [spec](spec.md), [H3.3](../H3.3-terminal-queries/spec.md) (consultas y cola de respuestas), [H8.6](../H8.6-tab-activity/spec.md) (actividad), [integracion-zsh.md](../../integracion-zsh.md), [arquitectura.md](../../arquitectura.md).

## Dónde se engancha
```
bamboo-term   ?2026 en set_private_mode; synchronized_since() -> Option<Instant>    R1
              DECRQM en csi_dispatch (intermedios "?$" y "$", acción 'p')        R5–R7
              XTSAVE/XTRESTORE ("?" con 's' y 'r'), saved_modes                  R7b
              unsupported!(...) en cada rama que ignora                            R10, R11
              tests de secuencias de zsh y plugins                                 R8, R9
bamboo-app    sync.rs: decide si el contenido del terminal se dibuja (sin winit)   R2–R4
              redraw(): sin update del terminal mientras sync.rs lo retiene;
              una espera hasta el límite de 1 s
bamboo-render update del terminal separado del resto de capas (ver abajo)         R2
scripts       zsh-plugins.sh, sync.sh, queries.sh (filas de DECRQM)               R12, R2, R5
```

## `bamboo-term`

### Salida sincronizada
- `synchronized: Option<Instant>` en `Terminal`. `?2026 h` lo pone a `Some(now)` si era `None` (una segunda `h` no alarga el plazo); `?2026 l` lo pone a `None`. `ESC c` también.
- `Terminal` no conoce el reloj en los tests: el instante entra por un `Clock` mínimo o, más simple, se guarda solo el booleano en `Terminal` y el instante lo pone la aplicación al ver el cambio. **Se elige lo segundo**: `Terminal::synchronized() -> bool` y la aplicación anota cuándo lo vio empezar. Así `bamboo-term` sigue sin depender del tiempo.
- No cambia el daño: las filas siguen acumulando daño mientras dura, y al dibujar se consume todo de una vez.

### DECRQM
- vte entrega `CSI ? 2026 $ p` con intermedios `?$` y `CSI 20 $ p` con `$`. Se añaden dos ramas antes de las existentes.
- `fn private_mode_state(mode) -> u8` (0, 1 o 2) junto a `set_private_mode`, para que un modo nuevo se añada en los dos sitios a la vez; un test recorre la lista de R5 y comprueba que activar cada modo cambia su respuesta de `2` a `1`.

### Registro
- `terminal/unsupported.rs`: `Seq` (CSI, modo, OSC, ESC, DCS) con `Display` y `log(&Seq)`, que llama a `tracing::debug!(target: "bamboo_term::unsupported", ...)`. `tracing` ya evita formatear si el nivel no está activo (comprueba `enabled!` antes); el formateo de la secuencia va dentro de un `Display` perezoso (`SeqDisplay { params, intermediates, action }`) para no construir un `String`.
- Ramas: el `_ => {}` de `csi_dispatch` y de las ramas con intermedios, los modos desconocidos de `set_private_mode` y `set_ansi_mode`, `osc_dispatch` (solo el número de OSC y `?` si es consulta), `esc_dispatch`, y `hook` de DCS (solo los intermedios y la acción).
- Test: un `Subscriber` mínimo propio que guarda el campo `seq`, y un contador de formateos (solo en tests) para comprobar que sin suscriptor no se formatea nada. Los `DCS` solo muestran intermedios y acción, y el espacio intermedio se escribe `SP`.

### Tests de secuencias de zsh (R8, R9)
Una sección `// --- zsh and its plugins (H10.1) ---` en los tests de `terminal.rs`, con las secuencias escritas a mano a partir de grabaciones de zsh 5.9 con p10k (con `script`, sin guardarlas) y de lo que emiten fzf y los plugins, en una pantalla de 5×20. Cada test compara la pantalla entera (texto y, cuando importa, estilo y cursor), así un carácter de más (R9) falla.

## `bamboo-app`

### `sync.rs` (sin winit, con tests)
```rust
pub struct SyncGate { since: Option<Instant> }
impl SyncGate {
    /// Called on each output of the active tab and before drawing.
    pub fn observe(&mut self, synchronized: bool, now: Instant);
    /// Whether the terminal's content may be drawn now.
    pub fn may_draw(&self, now: Instant) -> bool;   // false while synchronized and < 1 s
    /// When to wake up to draw anyway, if held.
    pub fn deadline(&self, now: Instant) -> Option<Instant>;
    /// Another terminal is shown.
    pub fn reset(&mut self);
}
```
- Uno en la aplicación, para la pestaña activa; al cambiar de pestaña (o de ventana) se reinicia con `reset`, así que las pestañas de fondo no retienen nada (R4). Si el límite pasa, `may_draw` es `true` hasta que `observe` vea `false` y luego `true` otra vez (R3).
- `redraw()`: si `may_draw` es `false`, no se llama a la parte del renderer que lee el terminal y se programa un redibujo en `deadline` (el mismo mecanismo que usan el parpadeo y los avisos, `ControlFlow::WaitUntil`).

### Renderer
`GridRenderer::prepare` se parte en `prepare_cells` (filas dañadas, selección, ligaduras rotas y cursor) y el resto (aviso, barra de pestañas). `Renderer::set_terminal_held(bool)` marca la rejilla como retenida: `prepare` se salta `prepare_cells` y el frame se dibuja con las instancias de antes. El daño del terminal no se consume, así que al soltar se dibuja todo lo que cambió. Si hay que reconstruir todas las filas (`force_all`: tamaño, fuente, colores), no se retiene, porque las instancias viejas ya no valen.

`App::redraw` llama a `observe` con el terminal bloqueado, guarda si retiene (`terminal_held`) y se lo pasa al renderer. `advance_sync`, en `about_to_wait`, devuelve el límite mientras retiene y, cuando pasa, pide un redibujo.

## `scripts`

### `zsh-plugins.sh`
- `root=${TMPDIR:-/tmp}/bamboo-zsh-plugins`; `root/<setup>/` es el `ZDOTDIR` y `root/src/` los clones (`git clone --depth 1`), reutilizados entre ejecuciones.
- Escribe un `.zshenv` vacío, un `.zshrc` con el *instant prompt* de p10k arriba, `.p10k.zsh` copiado de `powerlevel10k/config/p10k-lean.zsh`, y `HISTFILE` y la caché de p10k (`XDG_CACHE_HOME`) dentro de `root/<setup>/`, para que nada se escriba en `$HOME`.
- `exec env -i HOME="$HOME" TERM="$TERM" ... ZDOTDIR=… zsh -i`, conservando las variables del terminal (`TERM`, `COLORTERM`, `TERM_PROGRAM`, `LANG`, `PATH`).
- Comprueba `git` y avisa si falta `fzf` (sin instalarlo).

### `sync.sh`
Dibuja 20 líneas con una pausa de 50 ms entre ellas, dentro de `?2026 h`/`l` y después sin ellas, para ver la diferencia.

## Lista de comprobación manual (R13)
En cada entorno (`omz`, `zinit`) y con la configuración real del usuario, en Bamboo, con `RUST_LOG=bamboo_term::unsupported=debug`:

1. Abrir una pestaña: el *instant prompt* aparece al momento y el prompt definitivo lo sustituye sin salto ni parpadeo.
2. Escribir un comando: el resaltado cambia de color al escribir; una ruta existente se subraya.
3. Sugerencia: aparece atenuada; `→` la acepta; borrar la quita sin restos.
4. `cd <tab>`: fzf-tab abre bajo el prompt, navegar, `esc` y `enter`; la pantalla queda limpia.
5. Modo vi: `esc` cambia a bloque, `i` a barra; al ejecutar vuelve al cursor configurado.
6. Prompt de dos líneas y `RPROMPT`: alineados con la ventana a distintos anchos; redimensionar la ventana con el prompt visible (zsh lo vuelve a dibujar; con el reflow de H6.5 no debe quedar duplicado).
7. `ctrl+l`, `clear`, una salida sin salto de línea final (`printf foo`) y el `%` de `PROMPT_SP`.
8. Iconos de Nerd Font y emoji en el prompt: el cursor queda donde zsh cree.
9. Comando largo que ocupa varias líneas y su edición.
10. `git status` en un repo (segmento de git de p10k, asíncrono).
11. Revisar el registro de lo no soportado y anotar cada secuencia: se añade, se ignora con motivo o se aplaza.

### Desviaciones
La lista pasó entera en los tres entornos (`omz`, `zinit` y la configuración del usuario, con `fzf` instalado). El registro de lo no soportado recogió esto:

| Secuencia | Veces | Qué es | Decisión |
|---|---|---|---|
| `OSC 7` | 40 | Directorio actual (oh-my-zsh, p10k) | Aplazada a H10.3 y H10.4, que la usan. **Añadida en [H10.3](../H10.3-inherit-directory/spec.md)** |
| `CSI ? 12 h`/`l` | 29 | Parpadeo del cursor (att610), del modo vi y de vim | Se ignora: DECSCUSR ya dice si parpadea, y la configuración (`cursor-style-blink`) manda sobre el parpadeo. Si se añade, que no pise la configuración |
| `CSI ? 7 s` / `CSI ? 7 r` | 2 y 2 | XTSAVE y XTRESTORE del ajuste de línea (fzf) | **Añadida (R7b)**: sin ella, un programa que apaga el ajuste y confía en restaurarlo lo deja apagado |
| `CSI > 4 ; n m` | 3 | modifyOtherKeys de xterm (fzf, vim) | Se ignora: Bamboo ofrece el protocolo de teclado de kitty (H3.5); sin respuesta, los programas siguen con las teclas normales |
| `CSI ? 4 m`, `CSI 0 % m` | 1 y 1 | Consulta de modifyOtherKeys y su reinicio | Se ignoran por lo mismo |
| `CSI 22 ; n t` / `CSI 23 ; n t` | 2 y 2 | Guardar y restaurar el título en una pila (vim) | Aplazada: es de los títulos (H8.4); hoy el título vuelve con el siguiente `OSC 2` del prompt |
| `DCS z` | 1 | Desconocida | Se ignora |


## Alternativas descartadas
- **Copiar la rejilla al empezar una actualización sincronizada y dibujar la copia**: duplica la memoria de la rejilla por pestaña; retener el frame anterior en la GPU no cuesta nada.
- **Instante dentro de `Terminal`**: obligaría a `bamboo-term` a leer el reloj o a recibirlo en cada `advance`.
- **Grabar sesiones reales de zsh como fixtures**: decisión 6 de la spec.
- **Probar con la configuración del usuario solamente**: no cubre zinit, fzf-tab ni zsh-syntax-highlighting, que no tiene instalados.
