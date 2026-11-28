# Bamboo

Bamboo es un emulador de terminal escrito en Rust, pensado para ser rápido, configurable y ligero en memoria.

## Características

- **Pestañas** en la parte superior.
- **Barra lateral de ventanas** desplegable, a la izquierda por defecto y configurable a la derecha. Se muestra y oculta con un atajo de teclado.
- **Configuración en un archivo `.conf`**: fuente, colores, márgenes, pestañas, barra lateral y atajos.
- **Atajos de teclado** por defecto, totalmente redefinibles, con secuencias tipo leader.
- **Integración con zsh** que respeta plugins y temas (oh-my-zsh, zinit, powerlevel10k, autosuggestions, syntax-highlighting).
- **Ligaduras tipográficas** (`->`, `=>`, `!=`, `===`…) con fuentes que las soporten.
- **Bajo consumo de RAM**: presupuesto medido en cada incremento.

## Índice

| Documento | Contenido |
|---|---|
| [arquitectura.md](arquitectura.md) | Stack, crates, modelo de dominio y flujo de un frame |
| [interfaz.md](interfaz.md) | Layout, pestañas y barra lateral de ventanas |
| [configuracion.md](configuracion.md) | Referencia completa del archivo `.conf` |
| [atajos.md](atajos.md) | Sintaxis de `keybind`, acciones y atajos por defecto |
| [integracion-zsh.md](integracion-zsh.md) | Cómo Bamboo se integra con zsh y sus plugins |
| [tipografia.md](tipografia.md) | Fuentes, fallback y ligaduras |
| [memoria.md](memoria.md) | Presupuesto de RAM, técnicas y mediciones |
| [rendimiento.md](rendimiento.md) | Latencia de tecleo: qué se mide, cómo y resultados |
| [roadmap.md](roadmap.md) | Incrementos y estado |
| [historias/](historias/) | Una historia de usuario por incremento, con demo y criterios de aceptación |
| [specs/](specs/README.md) | Specs SDD por historia: requisitos, diseño y tareas |
| [ejemplos/bamboo.conf](ejemplos/bamboo.conf) | Archivo de configuración de ejemplo |

## Cómo se construye

El desarrollo es **incremental**: cada incremento termina con una demo ejecutable y un control de memoria. Nunca se rompe lo que ya funcionaba. Ver [roadmap.md](roadmap.md).

## Plataformas

macOS es la plataforma principal. La arquitectura es multiplataforma y Linux es la segunda plataforma objetivo. En Linux, el modificador `cmd` de los atajos se sustituye por `ctrl+shift`.
