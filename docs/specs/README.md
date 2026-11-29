# Specs (SDD ligero)

Bamboo se desarrolla con **desarrollo guiado por especificación**: la spec se escribe y se revisa antes del código, y cada criterio de aceptación (CA) se enlaza a una verificación concreta.

## Flujo

```
historia → spec → diseño → tareas → implementación → verificación
```

| Paso | Archivo | Contenido |
|---|---|---|
| Historia | [historias/](../historias/) | El *qué* de alto nivel y sus CA. |
| Spec | `spec.md` | Alcance, fuera de alcance, requisitos numerados (`R1…`) y tabla **CA → verificación**. |
| Diseño | `diseno.md` | Decisiones técnicas y alternativas descartadas. Enlaza a [arquitectura.md](../arquitectura.md) y [memoria.md](../memoria.md). |
| Tareas | `tareas.md` | Checklist ordenada; cada tarea cita los `R*` que cubre. |

## Reglas

- Una carpeta por historia: `docs/specs/H<inc>.<n>-<slug>/`.
- Si la implementación obliga a cambiar un requisito, se actualiza primero la spec.
- Una historia está terminada cuando todas las filas de verificación de su spec pasan. Esto se suma a la "Definición de terminado" de [roadmap.md](../roadmap.md).

## Specs

| Historia | Carpeta | Estado |
|---|---|---|
| H0.1 Workspace y CI | [H0.1-workspace-ci](H0.1-workspace-ci/spec.md) | Verificada |
| H0.2 Ventana nativa | [H0.2-native-window](H0.2-native-window/spec.md) | Verificada |
| H0.3 Reporte de tests en la CI | [H0.3-ci-test-report](H0.3-ci-test-report/spec.md) | Verificada |
| H1.1 Shell en un PTY | [H1.1-pty-shell](H1.1-pty-shell/spec.md) | Verificada |
| H1.2 Texto en una rejilla | [H1.2-text-grid](H1.2-text-grid/spec.md) | Verificada |
| H1.3 Tamaño del terminal | [H1.3-terminal-size](H1.3-terminal-size/spec.md) | Verificada |
| H1.4 Cierre de sesión | [H1.4-shell-exit](H1.4-shell-exit/spec.md) | Verificada |
| H2.1 Colores y estilos | [H2.1-colors-styles](H2.1-colors-styles/spec.md) | Verificada |
| H2.2 Cursor | [H2.2-cursor](H2.2-cursor/spec.md) | Verificada |
| H2.3 `option` como Meta | [H2.3-option-as-meta](H2.3-option-as-meta/spec.md) | Verificada |
| H2.4 Animación del parpadeo | [H2.4-cursor-animation](H2.4-cursor-animation/spec.md) | Verificada |
| H3.1 Regiones de scroll y modos | [H3.1-scroll-regions](H3.1-scroll-regions/spec.md) | Verificada |
| H3.2 Pantalla alternativa | [H3.2-alt-screen](H3.2-alt-screen/spec.md) | Verificada |
| H3.3 Consultas del terminal | [H3.3-terminal-queries](H3.3-terminal-queries/spec.md) | Verificada |
| H3.4 Teclas de aplicación y ratón | [H3.4-app-keys-mouse](H3.4-app-keys-mouse/spec.md) | Verificada |
| H3.5 Protocolo de teclado ampliado | [H3.5-kitty-keyboard](H3.5-kitty-keyboard/spec.md) | Verificada |
| H4.1 Archivo de configuración | [H4.1-config-file](H4.1-config-file/spec.md) | Verificada |
| H4.2 Recarga en caliente | [H4.2-config-reload](H4.2-config-reload/spec.md) | Verificada |
| H4.3 Errores claros | [H4.3-config-errors](H4.3-config-errors/spec.md) | Verificada |
| H4.4 Temas e include | [H4.4-config-themes](H4.4-config-themes/spec.md) | Verificada |
| H4.5 Transparencia | [H4.5-background-opacity](H4.5-background-opacity/spec.md) | Verificada |
| H4.6 Estilo del parpadeo del cursor | [H4.6-cursor-blink-style](H4.6-cursor-blink-style/spec.md) | Verificada |
| H4.7 Un solo velo de transparencia | [H4.7-single-veil](H4.7-single-veil/spec.md) | Verificada |
| H5.1 Ligaduras | [H5.1-ligatures](H5.1-ligatures/spec.md) | Verificada |
| H5.2 Edición con ligaduras | [H5.2-ligature-break](H5.2-ligature-break/spec.md) | Verificada |
| H5.3 Fallback, emoji y CJK | [H5.3-fallback-wide](H5.3-fallback-wide/spec.md) | Verificada |
| H5.4 Líneas y separadores | [H5.4-procedural-lines](H5.4-procedural-lines/spec.md) | Verificada |
| H5.5 Métricas de fuente | [H5.5-font-metrics](H5.5-font-metrics/spec.md) | Verificada |
| H6.1 Desplazamiento | [H6.1-scrolling](H6.1-scrolling/spec.md) | Verificada |
| H6.2 Selección y portapapeles | [H6.2-selection-clipboard](H6.2-selection-clipboard/spec.md) | Verificada |
| H6.3 Historial de bajo consumo | [H6.3-low-memory-history](H6.3-low-memory-history/spec.md) | Verificada |
| H6.4 Volcados enormes | [H6.4-huge-dumps](H6.4-huge-dumps/spec.md) | Verificada |
| H6.5 Reflow | [H6.5-reflow](H6.5-reflow/spec.md) | Verificada |
| H7.1 Atajos por defecto | [H7.1-default-keybinds](H7.1-default-keybinds/spec.md) | Verificada |
| H7.2 Redefinición | [H7.2-keybind-config](H7.2-keybind-config/spec.md) | Verificada |
| H7.3 Secuencias leader | [H7.3-key-sequences](H7.3-key-sequences/spec.md) | Verificada |
| H7.4 Enviar texto | [H7.4-send-text](H7.4-send-text/spec.md) | Verificada |
| H7.5 Introspección | [H7.5-keybind-introspection](H7.5-keybind-introspection/spec.md) | Verificada |
| H7.7 Pantalla completa | [H7.7-fullscreen](H7.7-fullscreen/spec.md) | Verificada |
| H7.8 Avisos en pantalla | [H7.8-on-screen-notices](H7.8-on-screen-notices/spec.md) | Verificada |
| H8.1 Abrir pestañas | [H8.1-open-tabs](H8.1-open-tabs/spec.md) | Verificada |
| H8.2 Cerrar pestañas | [H8.2-close-tabs](H8.2-close-tabs/spec.md) | Verificada |
| H8.3 Cambiar de pestaña | [H8.3-switch-tabs](H8.3-switch-tabs/spec.md) | Verificada |
| H8.4 Títulos | [H8.4-tab-titles](H8.4-tab-titles/spec.md) | Verificada |
| H8.5 Renombrar y reordenar | [H8.5-rename-reorder-tabs](H8.5-rename-reorder-tabs/spec.md) | Verificada |
| H8.6 Actividad | [H8.6-tab-activity](H8.6-tab-activity/spec.md) | Verificada |
| H8.7 Muchas pestañas | [H8.7-many-tabs](H8.7-many-tabs/spec.md) | Verificada |
| H8.8 Estilo de la barra | [H8.8-tab-bar-style](H8.8-tab-bar-style/spec.md) | Verificada |
| H8.10 Fuente de las barras | [H8.10-bar-font](H8.10-bar-font/spec.md) | Verificada |
| H8.11 Bordes de las barras | [H8.11-bar-borders](H8.11-bar-borders/spec.md) | Verificada |
| H9.1 Lista de ventanas | [H9.1-window-list](H9.1-window-list/spec.md) | Verificada |
| H9.2 Replegar la barra lateral | [H9.2-sidebar-collapse](H9.2-sidebar-collapse/spec.md) | Verificada |
| H9.4 Gestión de ventanas | [H9.4-workspace-management](H9.4-workspace-management/spec.md) | Verificada |
| H9.5 Navegación con teclado | [H9.5-workspace-navigation](H9.5-workspace-navigation/spec.md) | Verificada |
| H9.6 Recordar el tamaño | [H9.6-remember-size](H9.6-remember-size/spec.md) | Verificada |
| H9.7 Asomar la barra lateral | [H9.7-peek-sidebar](H9.7-peek-sidebar/spec.md) | Verificada |
| H9.8 Ocultar la barra lateral | [H9.8-hidden-sidebar](H9.8-hidden-sidebar/spec.md) | Verificada |
| H9.9 Recordar la posición | [H9.9-remember-position](H9.9-remember-position/spec.md) | Verificada |
| H10.1 Plugins y temas | [H10.1-zsh-plugins](H10.1-zsh-plugins/spec.md) | Verificada |
| H10.2 Inyección automática | [H10.2-zsh-injection](H10.2-zsh-injection/spec.md) | Verificada |
| H10.3 Directorio heredado | [H10.3-inherit-directory](H10.3-inherit-directory/spec.md) | Verificada |
| H10.4 Actividad en la barra lateral | [H10.4-window-activity](H10.4-window-activity/spec.md) | Verificada |
| H10.5 Navegación por prompts | [H10.5-prompt-navigation](H10.5-prompt-navigation/spec.md) | Verificada |
| H10.6 Control de la integración | [H10.6-shell-integration-control](H10.6-shell-integration-control/spec.md) | Verificada |
| H11.1 Búsqueda | [H11.1-search](H11.1-search/spec.md) | Verificada |
| H11.2 Enlaces | [H11.2-links](H11.2-links/spec.md) | Verificada |
| H11.3 Restaurar estado | [H11.3-restore-state](H11.3-restore-state/spec.md) | Verificada |
| H11.5 Texto en composición | [H11.5-ime-preedit](H11.5-ime-preedit/spec.md) | Verificada |
| H12.1 Latencia | [H12.1-latency](H12.1-latency/spec.md) | Verificada |
| H12.2 Presupuesto de memoria | [H12.2-memory-budget](H12.2-memory-budget/spec.md) | Verificada |
| H12.3 Instalación | [H12.3-app-bundle](H12.3-app-bundle/spec.md) | Verificada |
| H12.4 Diagnóstico | [H12.4-diagnostics](H12.4-diagnostics/spec.md) | Verificada |
| H12.5 Ventana en macOS | [H12.5-macos-window](H12.5-macos-window/spec.md) | Verificada |
| H12.6 Cursor sin frames | [H12.6-cursor-layer](H12.6-cursor-layer/spec.md) | Verificada |
| H13.1 Dividir en paneles | [H13.1-split-panes](H13.1-split-panes/spec.md) | Verificada |
| H13.2 Mover el foco y redimensionar paneles | [H13.2-pane-focus-resize](H13.2-pane-focus-resize/spec.md) | Verificada |
| H13.3 Presupuesto de los paneles | [H13.3-pane-budget](H13.3-pane-budget/spec.md) | Verificada |

### Estados

| Estado | Significado |
|---|---|
| Spec | La spec está escrita; aún no hay código. |
| En curso | Hay implementación, pero alguna fila de verificación no pasa o está pendiente. |
| Verificada | Todas las filas de verificación de la spec pasan. |

Al cambiar el estado de una historia, actualiza esta tabla, la columna "Estado" de su `spec.md` y su `tareas.md`.
