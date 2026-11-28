# Arquitectura

## Stack

| Área | Crate | Motivo |
|---|---|---|
| Ventana y eventos | `winit` 0.30 | Ventanas nativas, teclado, IME, DPI |
| Render GPU | `wgpu` (solo backend Metal en macOS) | Rápido, poca huella con features mínimas |
| Shaping y ligaduras | `rustybuzz` / `harfrust` + `swash` | Shaping completo, `calt` / `liga` |
| Descubrimiento de fuentes | `fontdb` | Buscar familias instaladas por nombre |
| Parser VT | `vte` | Máquina de estados ANSI/VT robusta |
| Grid / estado | propio (`bamboo-term`) | Control total de memoria, scrollback y reflow |
| PTY | `rustix` (openpty) | Lanzar zsh con pseudo-terminal |
| Concurrencia | hilo por PTY + `crossbeam-channel` | Sin runtime async, poca memoria |
| Config | parser propio + `notify` | Formato `clave = valor`, recarga en caliente |
| Portapapeles | `arboard` | Copiar y pegar |
| Memoria | `memmap2`, `lz4_flex`, `dhat` | Ver [memoria.md](memoria.md) |
| Logs y errores | `tracing`, `thiserror`, `anyhow` | — |

## Estructura del repositorio

```
Bamboo/
├── Cargo.toml                 workspace
├── crates/
│   ├── bamboo-app/              binario: main, event loop, orquestación
│   ├── bamboo-config/           parser .conf, defaults, validación, hot-reload
│   ├── bamboo-term/             grid, celdas, cursor, scrollback, parser vte
│   ├── bamboo-pty/              PTY, spawn de shell, resize (TIOCSWINSZ)
│   ├── bamboo-font/             carga de fuentes, fallback, shaping, atlas
│   ├── bamboo-render/           wgpu: celdas, glifos, cursor, UI
│   ├── bamboo-ui/               layout: ventanas, pestañas, barra lateral
│   ├── bamboo-input/            teclas → bytes, keybindings, acciones
│   ├── bamboo-shell/            integración zsh (scripts embebidos, OSC 7/133)
│   └── bamboo-bench/            latencia, throughput y RSS
├── shell-integration/zsh/     .zshenv y bamboo.zsh, incluidos en el binario por bamboo-shell
└── docs/
```

## Modelo de dominio

```
App
 └── Window (ventana nativa del SO)
      ├── Sidebar (izquierda por defecto, configurable; desplegable) → lista de Ventanas
      ├── TabBar (arriba, junto a la barra lateral)
      └── Workspace[]  ("ventana" de la barra lateral)
           └── Tab[]
                └── Pane (árbol de splits, incremento opcional)
                     └── Session { pty, term: Terminal, title, cwd, exit_status }
```

- **Session**: un proceso shell + su PTY + su `Terminal`. Un hilo lector por PTY parsea bytes y avisa al hilo principal mediante `EventLoopProxy`, con el id de la sesión (`bamboo-app/src/session.rs`).
- **Pestañas**: `bamboo-ui` guarda la lista y la activa (`Tabs<T>`) y coloca la barra (`TabStrip`), sin winit ni wgpu. Hay **un** renderer por ventana, que dibuja la pestaña activa; las demás solo conservan su `Terminal` y su PTY, y se ajustan al tamaño de la ventana al volver a mostrarse ([H8.1](specs/H8.1-open-tabs/spec.md)).
- **Terminal**: aplica las acciones de `vte::Perform` sobre el grid. Mantiene pantalla principal y alternativa, scrollback (bloques de filas comprimidos con LZ4, ver [memoria.md](memoria.md)), atributos SGR y modos (DECCKM, bracketed paste, ratón, foco…).
- **Reflow**: al cambiar el número de columnas, `Terminal::resize` re-envuelve la pantalla principal y su historial (`bamboo-term/src/reflow.rs`): une las filas marcadas con `WRAPLINE` en líneas lógicas, las parte al nuevo ancho sin partir los caracteres anchos y recoloca los cursores y la vista sobre su carácter. La pantalla alternativa no se re-envuelve. Va en el hilo que llama a `resize`, que es el principal ([H6.5](specs/H6.5-reflow/spec.md)).
- **Render**: solo dibuja si hay *damage*. Construye instancias de celdas (fondo + glifo) en un buffer reutilizable y dibuja en 2-3 draw calls. La UI (pestañas, barra lateral) usa el mismo pipeline: la barra de pestañas son dos capas de instancias más (fondo y texto), cada una con su bloque de uniformes (offset dinámico).

## Flujo de un frame

1. Eventos de winit (teclado, ratón, resize) → `bamboo-input` → acción interna o bytes al PTY. Las teclas pasan primero por `Keybinds` (tabla de atajos: usuario, defaults) y solo si no coinciden se codifican con `encode`.
2. Bytes del PTY → `vte::Parser` (en trozos de 8 KB; el lector cede el `Terminal` a la interfaz entre trozos) → `Terminal` → marca *damage*.
3. `RedrawRequested` (como mucho uno por refresco de la pantalla, contado por Bamboo, salvo el eco de una tecla y un cambio de tamaño; la presentación es `Immediate`) → `bamboo-ui` calcula el layout → `bamboo-font` shapea las líneas dañadas → `bamboo-render` dibuja.

De la tecla al frame entregado a macOS, la parte de Bamboo tarda unos pocos milisegundos; las medidas y cómo repetirlas están en [rendimiento.md](rendimiento.md) ([H12.1](specs/H12.1-latency/spec.md)).

## Principios

- **Memoria primero**: toda estructura de datos se diseña con el presupuesto de [memoria.md](memoria.md) en mente.
- **Sin runtime async**: hilos simples y canales.
- **Nada se renderiza si no cambió**: damage tracking por línea.
- **Configuración como fuente de verdad**: todo valor visual sale de `bamboo-config`; cambiarlo en caliente no requiere reinicio salvo indicación.
