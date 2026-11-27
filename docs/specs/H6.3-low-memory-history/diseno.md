# Diseño H6.3

Enlaces: [spec](spec.md), [arquitectura.md](../../arquitectura.md), [memoria.md](../../memoria.md), [H6.1](../H6.1-scrolling/diseno.md), [H6.2](../H6.2-selection-clipboard/diseno.md).

## Dónde se engancha
Todo está en `crates/bamboo-term/src/history.rs`; el resto del terminal sigue llamando a la misma API.

```
History (pub(crate))                              antes                      ahora
  push(&[Cell]) -> bool                           igual                      recorta, añade al bloque abierto, cierra a las 128 filas
  cell(index, col) -> Cell                        igual                      bloque abierto, caché o descomprime
  len / cap / discarded / clear / set_cap         igual                      cuentan filas, no bloques
  set_limit(bytes) / bytes() / release_cache()    nuevo                      R5, R7, R3
Terminal                                          set_scrollback_lines       + set_scrollback_limit, history_bytes
bamboo-config   scrollback-limit (tamaño)           PENDING                    Config.scrollback_limit: u64 bytes
bamboo-app      Settings.scrollback_limit           —                          set_scrollback_limit junto a set_scrollback_lines
```

## El almacén
```
History {
    sealed: VecDeque<Packed>,     bloques cerrados, siempre de 128 filas
    open: Rows,                   el bloque abierto, sin comprimir
    skip: usize,                  filas descartadas por delante del primer bloque
    base: u64,                    número del primer bloque cerrado, para la caché
    cache: RefCell<[Option<(u64, Rows)>; 2]>
    cap, limit, discarded, bytes
}
Rows   { cells: Vec<Cell>, ends: Vec<u32> }        las celdas de varias filas seguidas y dónde acaba cada una
Packed { data: Box<[u8]>, ends: Box<[u32]> }       las celdas en planos y comprimidas
```
- **Índice.** Todos los bloques cerrados tienen 128 filas, así que la fila `i` del historial está en el bloque `(i + skip) / 128`, en la posición `(i + skip) % 128`, sin buscar. Si el número de bloque es `sealed.len()`, es el abierto.
- **Descartar.** La fila más antigua se descarta con `skip += 1` y `discarded += 1`: no se toca ningún dato. Cuando `skip` llega a 128, el primer bloque se libera (`pop_front`, `skip -= 128`, `base += 1`). Así el tope en líneas es exacto sin recomprimir, a costa de conservar hasta un bloque de filas ya descartadas. Si solo existe el bloque abierto y se descarta todo, se vacía.
- **Cerrar.** `push` añade la fila recortada a `open`. Al llegar a 128 filas, `pack(open)` produce un `Packed` y `open` empieza vacío.
- **Bytes.** `bytes` es la suma de `data.len() + 4 · ends.len()` de los bloques cerrados y de `8 · cells.len() + 4 · ends.len()` del abierto, que se actualiza en cada `push` y al liberar un bloque. Mientras `bytes > limit` y quedan filas, se descarta la más antigua; `bytes` solo baja al liberar un bloque, así que el historial baja hasta un bloque por debajo del tope.

## El códec
`pack(rows)`: las celdas pasan a `n × 8` bytes (carácter `u32`, estilo `u16` y marcas `u16`, little endian) y se escriben por planos: `plane[p][i] = byte p de la celda i`. El resultado se comprime con `lz4_flex::block::compress`. `unpack` descomprime con el tamaño original (`n × 8`, que se sabe por `ends.last()`) y deshace los planos. Las dos funciones son puras y sin `unsafe`, y se prueban con la ida y vuelta.

## La caché
`cell(&self, …)` necesita guardar el bloque descomprimido sin `&mut self`: la caché va en un `RefCell` (el terminal está detrás de un `Mutex`, que solo exige `Send`). Dos ranuras con reemplazo alterno. Una celda de un bloque ya descomprimido solo cuesta un préstamo del `RefCell` y dos índices. `release_cache()` la vacía y la llama `Terminal` al volver la vista al final y al vaciar el historial; un bloque que se libera la invalida por su número.

## Configuración
`scrollback-limit` se lee con una función `size` junto a `integer` y `number` de `keys.rs`: dígitos y una unidad opcional, 1024 de factor, de `0` a `4GB`. `show` escribe el valor con la mayor unidad que lo divide exacto, de modo que `parse(effective(config))` da el mismo `Config`.

## Alternativas descartadas
- **LZ4 sin reordenar:** 5,8 y 7,0 MB en el peor caso; ver la spec.
- **Comprimir cada fila:** ahorra el bloque abierto pero comprime peor (una fila de 200 celdas apenas repite nada) y deja una cabecera por fila.
- **Contar los bytes fila a fila:** obliga a recomprimir el bloque al descartar una fila; descartar por bloques es gratis.
- **Un `lz4` de C:** más rápido, pero una dependencia nativa y `unsafe` para algo que ya cuesta unos 4 ms.
- **Una caché con política LRU más grande:** nada lo pide; 2 bloques cubren una vista que cruza el límite.
- **Descomprimir todo el historial al desplazarse:** deshace el ahorro.
