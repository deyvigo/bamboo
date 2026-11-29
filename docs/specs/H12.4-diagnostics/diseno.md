# Diseño H12.4

Enlaces: [spec](spec.md), [H12.1](../H12.1-latency/spec.md) (medidas en el registro).

## Dónde se engancha
```
bamboo-app   logging.rs (nuevo): filter(BAMBOO_LOG) -> Targets o aviso; LogFile        R1–R2, R4–R7, R11
                 (abrir con rotación, BufWriter, tope); init con dos capas fmt
                 (stderr con ANSI si es una terminal, archivo sin ANSI);
                 panic_message(info) y el hook                                         R8
             main.rs: init_logging pasa a logging::init                               R3
```

## El archivo
- `LogFile` implementa `MakeWriter` de `tracing-subscriber`: un `Mutex<State>` con el `BufWriter<File>`, los bytes escritos y si ya se cortó. Al cruzar 10 MB escribe `-- log capped at 10 MB, nothing more until Bamboo restarts --` y descarta lo siguiente.
- `open(dir)`: `create_dir_all`, `rename(bamboo.log -> bamboo.previous.log)` si existe, `File::create(bamboo.log)`. Recibe la carpeta para probarlo con una temporal.
- El `BufWriter` se vacía tras cada evento (`flush` al soltar el escritor de cada línea): un `panic` o `kill` no pierde lo último.

## El `panic`
`std::panic::set_hook` con un hook que hace `tracing::error!(target: "bamboo_app::panic", "{message} at {file}:{line}")` y luego llama al hook anterior (que lo escribe en stderr).
