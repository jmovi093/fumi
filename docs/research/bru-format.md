# Formato `.bru`

Un archivo es una secuencia de bloques. Cada bloque abre con `nombre {` (o `nombre [`) y
cierra con `}` (o `]`) en la **columna 0**. Todo lo de adentro va indentado, por eso un `}`
indentado no cierra nada. Esa regla permite separar bloques sin entender su contenido.

## Tipos de bloque
| Tipo | Bloques | Contenido |
|---|---|---|
| Diccionario | meta, verbo HTTP, headers, params:*, auth:*, vars:*, assert, body:form-urlencoded, body:multipart-form | `clave: valor` |
| Texto | body, body:json/text/xml/graphql, script:*, tests, docs, example | indentado 2 espacios |
| Lista | vars:secret | elementos separados por coma |

## Detalles de diccionario
- `~clave` esta deshabilitada.
- Claves con `:`, comillas, llaves o espacios van entre comillas (menos en `assert`).
- Valor multilinea entre `'''`, indentado 4 espacios.
- Anotaciones en la linea anterior: `@description('...')`, `@number`.
- Multipart: `campo: @file(ruta)` y sufijo `@contentType(tipo)`.

## Como lo trata Fumi
Cada bloque guarda su texto original. Al guardar, solo se regenera el bloque cuyo contenido
cambio; lo demas (incluidos bloques desconocidos) sale byte por byte igual.
