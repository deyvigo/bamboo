# Incremento 12 — Rendimiento, memoria y distribución (v0.1)

**Demo**: instalar `Bamboo.app`, abrir 50 pestañas y verificar el presupuesto de RAM.

**Depende de**: incrementos 0–11.

## Historias

### H12.1 Latencia
Como usuario, quiero baja latencia de tecleo.
- **CA**: menos de 10 ms desde la entrada hasta el frame en hardware moderno.
- **CA**: `bamboo-bench` mide y registra la latencia.

### H12.2 Presupuesto de memoria
Como usuario, quiero que Bamboo cumpla el presupuesto de memoria completo.
- **CA**: se cumplen todos los objetivos de [memoria.md](../memoria.md).
- **CA**: `bamboo-bench` se ejecuta en la CI y una regresión de RSS superior al 10 % la falla.
- **CA**: sin fugas en `dhat` ni en Instruments (Leaks).
- **CA**: decisión documentada sobre el asignador (`mimalloc` o sistema).

### H12.3 Instalación
Como usuario, quiero instalar Bamboo como aplicación.
- **CA**: `Bamboo.app` firmada, con scripts de integración dentro del paquete. Sin terminfo propio: Bamboo usa `TERM=xterm-256color`, que tienen todos los sistemas (decisión de [H12.3](../specs/H12.3-app-bundle/spec.md)).
- **CA** (de [H12.5](../specs/H12.5-macos-window/spec.md) R6): con el `.app`, abrirlo desde Spotlight, Finder u `open -a Bamboo` sin ventana abre una (evento «reopen») y con ventana la trae al frente, sin lanzar un segundo proceso.
- **Nota**: firma *ad hoc* hasta tener un Developer ID; sin DMG. Spec: [H12.3](../specs/H12.3-app-bundle/spec.md).

### H12.4 Diagnóstico
Como usuario, quiero logs de diagnóstico.
- **CA**: `BAMBOO_LOG=debug` activa los logs con `tracing`.

### H12.5 Comportamiento de ventana en macOS
Como usuario de macOS, quiero que cerrar la ventana se comporte como en el resto de aplicaciones del sistema.
- **CA**: la X roja cierra la ventana y Bamboo sigue ejecutándose, con su icono en el Dock; `cmd+q` termina el proceso.
- **CA**: hacer clic en el icono del Dock sin ventanas abiertas crea una ventana nueva.
- **CA**: sin ventanas, se liberan la superficie y los recursos de GPU para mantener la memoria baja.
- **CA**: opción `quit-after-last-window-closed` (por defecto `false` en macOS) para quien prefiera terminar al cerrar la última ventana.
- **Nota**: hasta entonces, cerrar la ventana terminaba el proceso (decisión tomada en [H0.2](../specs/H0.2-native-window/diseno.md)). Spec: [H12.5](../specs/H12.5-macos-window/spec.md).

### H12.6 Cursor sin frames (posterior a la v0.1)
Como usuario, quiero que el cursor parpadee sin que Bamboo retenga memoria gráfica.
- **CA**: el parpadeo lo anima Core Animation (una capa sobre la ventana), sin presentar frames de Metal mientras no cambia nada más.
- **CA**: con la ventana enfocada y el cursor parpadeando, el `footprint` queda como sin foco (hoy 82 frente a 40 MB, excepción de [H2.2](../specs/H2.2-cursor/spec.md) revisada en [H12.2](../specs/H12.2-memory-budget/spec.md)).
- **CA**: se conservan las formas del cursor, el estilo `expand` y sus colores.
- **Nota**: solo en macOS; en Linux el cursor sigue parpadeando con frames. Spec: [H12.6](../specs/H12.6-cursor-layer/spec.md).

## Control de memoria
- Medición final con 1, 10 y 50 pestañas y tras cerrarlas todas; registrar en [memoria.md](../memoria.md).
