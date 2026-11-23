# Diseño H3.2

## Dónde vive cada cosa
`Terminal.grid` sigue siendo siempre la pantalla **activa**. La pantalla principal, mientras se usa la alternativa, se guarda aparte:

```
struct Inactive { grid: Grid, saved: SavedCursor }
inactive: Option<Inactive>   // Some mientras la pantalla alternativa está activa
```

- Entrar: `Terminal.grid` se sustituye por una rejilla en blanco y la principal pasa a `inactive`, junto con su cursor guardado. La rejilla alternativa se crea en ese momento.
- Salir: la rejilla activa (la alternativa) se descarta, y `inactive` vuelve a ser `grid` y `saved`. La memoria se libera al salir (R4).
- `inactive.is_some()` es "pantalla alternativa activa" (R10). No hace falta otra bandera.

El cursor guardado por pantalla (R5) sale solo de esto: `self.saved` es el de la pantalla activa, y el de la otra vive en `inactive`.

## Entrar y salir
Tres pares de modos, con una sola función de cada tipo:

| Modo | Al entrar | Al salir |
|---|---|---|
| `?1049` | `save_cursor()` en la principal y luego cambiar | cambiar y luego `restore_cursor()` |
| `?1047`, `?47` | cambiar | cambiar |
| `?1048` | `save_cursor()` | `restore_cursor()` |

`enter_alternate()` y `leave_alternate()` ignoran la llamada si ya están en ese estado (R6). Ambas dejan la región en toda la pantalla, desactivan DECOM, anulan la espera de ajuste y dañan todas las filas (R7, R10). En `?1049 l`, la restauración posterior devuelve DECOM y la posición guardados.

## Redimensionar y reiniciar
- `resize` redimensiona la rejilla activa como hasta ahora. Si hay una inactiva, la redimensiona con el mismo criterio, calculando las filas que se descartan arriba con la fila de su cursor guardado, y recorta ese cursor (R8).
- `reset` (`ESC c`) descarta la alternativa si existe, devuelve la principal y la borra (R9).

## Memoria
La rejilla alternativa cuesta `filas × columnas × 8` bytes (15 KB con 24×80, unos 100 KB con una ventana grande de 60×200) y solo existe mientras se usa. El test de `dhat` comprueba tres cosas: que entrar sube la memoria viva en una rejilla, que salir la devuelve al valor anterior, y que mil ciclos de entrada y salida no la hacen crecer.

## Alternativas descartadas
- **Mantener dos rejillas siempre y cambiar un índice**: la historia pide asignarla al entrar y liberarla al salir; con una ventana grande son cientos de KB reservados para algo que casi siempre está vacío.
- **Una rejilla con el doble de filas**: complica todos los accesos y cada recorrido.
- **Un cursor guardado compartido entre pantallas**: ver la decisión 2 de la spec.
- **Conservar el contenido de la alternativa (`?47`)**: ver la decisión 1 de la spec.
