# Diseño H8.4

Enlaces: [spec](spec.md), [H8.1](../H8.1-open-tabs/diseno.md), [H8.2](../H8.2-close-tabs/diseno.md) (`foreground_process`).

## Dónde se engancha
```
bamboo-term   Terminal.{title, icon_name}: Option<String>; osc_dispatch 0/1/2   R1
            tab_title() = title o icon_name; reset quita los dos
bamboo-pty    Pty::foreground() -> ProcessInfo { pid, name, cwd }                R2
bamboo-ui     title.rs: TitleFormat::parse / expand / tab_title, TitleVars        R3, R5
            ProgramTitle::observe(at_prompt, title)                            R5
bamboo-config Config.tab_title_format: String (validada con TitleFormat)         R4
bamboo-app    Settings.tab_title: TitleFormat                                    R4
            Session { shell, title, title_due, program_title }, make_title     R5, R6
            update_tab_title(index), update_tab_titles, advance_titles        R6, R7
            about_to_wait: min de title_due                                     R6
```

## `bamboo-term`
`osc_dispatch` reconoce `0`, `1` y `2` antes de las consultas de colores. `vte` parte los parámetros por `;`: el texto es la unión de los parámetros 1.. con `;`. El título y el nombre del icono son dos `Option<String>` (como mucho 256 caracteres cada uno): no crecen con el uso.

## `bamboo-pty`
`proc_pidinfo(pid, PROC_PIDVNODEPATHINFO, 0, &info, size)` llena `proc_vnodepathinfo`: dos `vnode_info_path` (directorio actual y raíz), cada uno un `vnode_info` de 152 bytes seguido de la ruta (`MAXPATHLEN` = 1024). La ruta del directorio actual empieza en el byte 152. Se lee con un buffer de bytes del tamaño de la estructura (2352), sin declararla entera.

## `bamboo-ui`
`TitleFormat` guarda las piezas (`Text(String)` o `Var(Var)`). `has_title()` dice si lleva `{title}`, y `tab_title(vars)` es la regla de R5, que así se prueba sin ventana ni PTY. `home_relative(cwd, home)` escribe `~` y `~/…`; un inicio en `/` no se abrevia. `bamboo-config` depende de `bamboo-ui` solo para validar el formato, y guarda el texto (así `+show-config` lo escribe tal cual).

## `bamboo-app`
- **Programación.** `session_output(id)` pone `title_due = now + 100 ms` si no estaba; `about_to_wait` llama a `advance_titles()`, que rehace los títulos vencidos y devuelve el siguiente plazo para el `min` de siempre.
- **Refresco.** `Session::make_title`: `pty.foreground()`; está en el prompt si su `pid` es el de la shell. `terminal.tab_title()` bajo el candado, `ProgramTitle::observe` y `TitleFormat::tab_title`. Mientras el sistema no dice qué corre (la shell está arrancando) da `None` y la pestaña sigue con el nombre de la shell.
- **`ProgramTitle`** guarda el título OSC que había la última vez que se vio el prompt (un `Option<String>`). `Session.entered` (un `Cell<bool>`) se pone cuando `write_to_shell` manda un `\r` o un `\n`: hasta entonces, en el prompt se ve el título de la shell. Como el refresco va 100 ms detrás de la salida, el prompt que pinta la shell al acabar un comando siempre se ve antes que el comando siguiente. `update_tab_title(index)` lo guarda si cambió; solo entonces se llama a `refresh_tab_bar()`. Las etiquetas de la barra pasan a ser `session.title`.
- **Al abrir, cerrar y recargar** `tab-title-format`, se rehacen todas (el `{index}` de las demás puede cambiar).

## Alternativas descartadas
- **Un sondeo cada segundo**: decisión 2.
- **`Terminal` avisando del cambio de título con un evento propio**: el título se lee ya en el refresco tras la salida, que es cuando puede haber cambiado.
- **Declarar `proc_vnodepathinfo` completa en Rust**: solo hace falta la ruta; un buffer y un desplazamiento documentado bastan.
