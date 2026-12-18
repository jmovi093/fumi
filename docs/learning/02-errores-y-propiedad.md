# 02 — Errores, `?` y propiedad

Codigo: `crates/fumi-core/src/error.rs` y `collection.rs`.

- **`Result<T, E>`** es un valor, no una excepcion. `?` devuelve el error al que llamo, convirtiendolo
  con `From` si hace falta. En `fumi-server/src/error.rs`, `From<fumi_core::Error> for ApiError`
  decide el codigo HTTP en un solo lugar.
- **`thiserror`** escribe por nosotros `Display` y `Error` a partir de los atributos `#[error("...")]`.
- **Trait propio sobre tipo ajeno.** `IoContext::at(path)` agrega un metodo a `std::io::Result`.
- **Prestamos.** `Chain<'a>` guarda referencias a los niveles y a la peticion; el `'a` dice que no
  puede vivir mas que ellos. Asi no se clona nada para armar una peticion.

# 03 — Async

Codigo: `run.rs`, `http.rs`, `fumi-server/src/state.rs`.

- `async fn` devuelve un *future*: no hace nada hasta que alguien hace `.await`.
- `tokio` es quien los ejecuta. `#[tokio::main]` y `#[tokio::test]` crean el motor.
- `Arc<Mutex<Session>>`: `Arc` permite varios duenos entre tareas, `Mutex` que solo una escriba.
  Se usa el `Mutex` de tokio porque el candado se mantiene durante un `.await`.
