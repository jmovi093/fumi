//! Formato `.bru`: lectura y escritura sin perdidas.
//!
//! Dos niveles:
//! - [`BruFile`]: la lista de bloques tal como estan en el archivo.
//! - [`model`]: vistas tipadas (peticion, entorno) que se leen de esos bloques
//!   y se vuelven a aplicar encima, tocando solo lo que cambio.

mod block;
mod dict;
pub mod model;

pub use block::{Block, BlockKind, BruFile};
pub use dict::{Entry, parse_entries, write_entries};
