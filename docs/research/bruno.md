# Investigacion: que es Bruno y que importa replicar

Fuente principal: paquetes oficiales en npm (`@usebruno/lang`, `cli`, `js`, `common`, licencia MIT),
leidos en `/mnt/data/dev/research`.

## Lo que lo hace util
- La coleccion es una carpeta de texto plano: se versiona en git y la puede editar una persona o un agente.
- Sin cuenta ni nube.
- Entornos, variables, scripts en JS, pruebas, ejecucion por CLI.

## Estructura de una coleccion
```
mi-api/
  bruno.json            { "version": "1", "name": "...", "type": "collection" }
  collection.bru        headers, auth, vars, scripts comunes
  .env                  secretos locales -> {{process.env.X}}
  environments/dev.bru  vars { }  y  vars:secret [ ]
  usuarios/
    folder.bru          meta, headers, auth, scripts de la carpeta
    crear.bru
```

## Semantica de ejecucion (verificada en el codigo del CLI)

Precedencia de variables, de menor a mayor:
global < coleccion < entorno < carpeta < peticion < runtime. `process.env.*` va aparte.
`vars:pre-request` de coleccion/carpeta/peticion alimentan esos tres niveles.

Interpolacion: `{{nombre}}` y rutas `{{a.b}}`, recursiva, con proteccion de ciclos.
Lo no resuelto se deja tal cual. Dentro de cuerpos JSON los valores se escapan como cadena JSON.

Herencia:
- headers: coleccion -> carpetas -> peticion, gana el mas cercano.
- auth: `inherit` toma la de la carpeta mas cercana con auth propia; si no, la de la coleccion.
- pre-request: coleccion, carpetas, peticion.
- post-response y tests: orden inverso (flujo "sandwich", por defecto). `scripts.flow: sequential` en bruno.json lo cambia.

Orden de una ejecucion:
pre-request -> interpolar -> HTTP -> vars:post-response -> script:post-response -> assert -> tests.

Aserciones: `expresion: operador valor`. Sin operador es `eq`.
Operadores: eq neq gt gte lt lte in notIn contains notContains length matches notMatches
startsWith endsWith between isEmpty isNotEmpty isNull isUndefined isDefined isTruthy isFalsy
isJson isNumber isString isBoolean isArray.

Orden en el arbol: `meta.seq` y luego nombre.

## Que entra en el MVP
Todo lo de arriba para HTTP. Fuera por ahora: OAuth2, gRPC, WebSocket, importadores, OpenCollection YAML.
