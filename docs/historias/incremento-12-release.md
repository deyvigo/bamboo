# Incremento 12 — Rendimiento, memoria y distribución (v0.1)

**Demo**: instalar `uTrr.app`, abrir 50 pestañas y verificar el presupuesto de RAM.

**Depende de**: incrementos 0–11.

## Historias

### H12.1 Latencia
Como usuario, quiero baja latencia de tecleo.
- **CA**: menos de 10 ms desde la entrada hasta el frame en hardware moderno.
- **CA**: `utrr-bench` mide y registra la latencia.

### H12.2 Presupuesto de memoria
Como usuario, quiero que uTrr cumpla el presupuesto de memoria completo.
- **CA**: se cumplen todos los objetivos de [memoria.md](../memoria.md).
- **CA**: `utrr-bench` se ejecuta en la CI y una regresión de RSS superior al 10 % la falla.
- **CA**: sin fugas en `dhat` ni en Instruments (Leaks).
- **CA**: decisión documentada sobre el asignador (`mimalloc` o sistema).

### H12.3 Instalación
Como usuario, quiero instalar uTrr como aplicación.
- **CA**: `uTrr.app` firmada, con terminfo incluido y scripts de integración dentro del paquete.

### H12.4 Diagnóstico
Como usuario, quiero logs de diagnóstico.
- **CA**: `UTRR_LOG=debug` activa los logs con `tracing`.

## Control de memoria
- Medición final con 1, 10 y 50 pestañas y tras cerrarlas todas; registrar en [memoria.md](../memoria.md).
