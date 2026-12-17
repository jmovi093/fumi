# Guia para agentes: configurar una coleccion sin abrir la interfaz

Todo es texto. Despues de escribir, **siempre** correr `firu check <dir>` y, si hay API arriba,
`firu run -C <dir> --env <entorno>`.

## Minimo
```
mi-api/
  bruno.json          {"version":"1","name":"Mi API","type":"collection"}
  environments/local.bru
  Listar.bru
```

`environments/local.bru`
```
vars {
  baseUrl: http://localhost:3000
}
vars:secret [
  apiKey
]
```

`Listar.bru`
```
meta {
  name: Listar
  type: http
  seq: 1
}

get {
  url: {{baseUrl}}/items?limite=10
  body: none
  auth: inherit
}

params:query {
  limite: 10
}

assert {
  res.status: eq 200
}
```

## Reglas que suelen fallar
- El `}` de cierre de cada bloque va en la columna 0; el contenido, indentado 2 espacios.
- Los parametros de consulta van **en la url**; `params:query` solo los refleja.
- `:id` en la ruta se llena con `params:path`.
- Metodo = nombre del bloque (`get`, `post`, `put`, `patch`, `delete`).
- `body:` en el bloque del metodo elige cual `body:*` se envia: `json`, `text`, `xml`,
  `formUrlEncoded`, `multipartForm`, `graphql`, `none`.
- Auth comun en `collection.bru` (`auth { mode: bearer }` + `auth:bearer { token: {{token}} }`)
  y `auth: inherit` en las peticiones.
- Secretos: `.env` (`{{process.env.X}}`), nunca en el `.bru`.
- Encadenar: `vars:post-response { token: res.body.token }`.

Ver `examples/demo` como referencia completa.
