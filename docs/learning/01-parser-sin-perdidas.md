# 01 — Parser: `&str`, `String`, enums y `Option`

Codigo: `crates/fumi-lang/src/block.rs` y `dict.rs`.

- **`&str` vs `String`.** `&str` es una vista prestada sobre texto que vive en otro lado; `String`
  es texto propio. `header()` devuelve `Option<(&str, char)>`: no copia el nombre, apunta dentro de
  la linea. Se vuelve `String` recien cuando hay que guardarlo en un `Block`.
- **`Option` en vez de null.** `header()` devuelve `None` si la linea no abre un bloque, y el
  compilador obliga a tratar ese caso. `let Some(..) = .. else { continue }` es la forma corta.
- **`enum` + `match`.** `BlockKind` solo puede ser Dict, Text o List. Si se agrega una variante,
  el compilador senala cada `match` que falta.
- **`#[derive(...)]`.** Genera codigo: `PartialEq` permite comparar modelos, y de eso depende la
  escritura minima (`put_dict` no toca el bloque si `old == new`).
- **Traits.** `impl Display for BruFile` es lo que hace que `file.to_string()` exista.

Ejercicio: agrega a `Block` un metodo `is_disabled_everything()` que diga si todas las entradas
de un diccionario estan deshabilitadas, con su prueba.
