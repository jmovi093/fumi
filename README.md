# Firu

Cliente de API escrito en Rust, compatible con las colecciones `.bru` de [Bruno](https://www.usebruno.com).
Las peticiones, variables y entornos son archivos de texto en una carpeta: se versionan con git y
un agente puede configurarlos sin tocar la interfaz.

![Editor de peticiones con la respuesta al lado](docs/img/peticion.png)

## Qué hace

- Lee y escribe `.bru` sin pérdidas: lo que Firu no entiende se conserva tal cual.
- Variables con la precedencia de Bruno, entornos, `.env`, secretos fuera del repo y variables dinámicas.
- Parámetros de ruta y consulta, headers heredados, auth (Bearer, Basic, API key), JSON, texto, XML,
  GraphQL, formularios y multipart.
- Scripts y pruebas en un QuickJS aislado: `req`, `res`, `bru`, `test`, `expect`, `assert`.
- Interfaz web incrustada en el binario, con recarga en vivo cuando un archivo cambia en disco.
- CLI para correr una colección completa y usarla en CI.

![Ejecución de una colección completa](docs/img/ejecucion.png)

## Empezar

Requiere Rust (edición 2024) y Node 22 o posterior.

```bash
(cd ui && npm ci && npm run build)
cargo build --release
./target/release/firu demo &                 # API de prueba en 127.0.0.1:4477
./target/release/firu serve examples/demo    # imprime la URL con el token
```

Desde la terminal:

```bash
firu ls examples/demo
firu run -C examples/demo --env local # código de salida distinto de 0 si algo falla
firu check examples/demo              # revisa la colección sin enviar nada
firu new mi-coleccion
```

### Windows

Se compila desde Linux con MinGW:

```bash
rustup target add x86_64-pc-windows-gnu
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
  cargo build --release --target x86_64-pc-windows-gnu -p firu-cli
```

## Más herramientas

- **Generar código**: botón `</>` en la petición (o `firu code <petición> --lang python`). cURL, PowerShell, HTTPie, fetch, axios, Python, Rust, Go, PHP, C# y Java.
- **Historial de respuestas**: pestaña Historial junto a la respuesta; guarda las últimas 20 y compara con la actual.
- **Iteraciones**: ejecuta una carpeta una vez por fila de un archivo `datos/*.json` (lista de objetos). Se edita como tabla en la interfaz. `firu run --data usuarios`.
- **Servidor MCP**: `firu mcp <carpeta>`; ver [docs/MCP.md](docs/MCP.md).

## Escritorio

`desktop/` convierte la interfaz en una aplicación con instalador. Ver [desktop/README.md](desktop/README.md).

## Estructura

| Ruta | Contenido |
|---|---|
| `crates/firu-lang` | Parser y escritor `.bru` |
| `crates/firu-core` | Colecciones, variables, HTTP, scripts y ejecución |
| `crates/firu-server` | API local y la interfaz incrustada |
| `crates/firu-cli` | El binario `firu` |
| `ui` | React, TypeScript y CodeMirror |
| `desktop` | Envoltorio Tauri |
| `examples/demo` | Colección de ejemplo |

Más detalle en [arquitectura](docs/ARCHITECTURE.md), [seguridad](docs/SECURITY.md),
[cómo configurar colecciones con un agente](docs/agents/configurar-colecciones.md),
[notas de aprendizaje](docs/learning), [comparación con Bruno](docs/bench) y [roadmap](ROADMAP.md).

## Seguridad

Firu ejecuta peticiones y scripts en la máquina donde corre. Escucha solo en `127.0.0.1`, exige un
token y valida el header `Host`. No lo exponga a internet.

Proyecto independiente, sin relación con Bruno.
