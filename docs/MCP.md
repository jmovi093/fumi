# Firu como servidor MCP

`firu mcp [carpeta]` deja que un agente de IA (Claude Code, Claude Desktop, otro cliente MCP) maneje Firu:
listar colecciones, leer y escribir peticiones, ejecutarlas, generar codigo y preparar datos para iteraciones.
Usa las mismas reglas que la interfaz y la CLI. Todo queda dentro de la carpeta indicada.

## Conectarlo

Claude Code:

```bash
claude mcp add firu -- firu mcp ~/Firu
```

Cualquier cliente con archivo de configuracion:

```json
{ "mcpServers": { "firu": { "command": "firu", "args": ["mcp", "/ruta/a/tus/colecciones"] } } }
```

## Herramientas

| Herramienta | Para que |
|---|---|
| `list_collections` | Colecciones de la carpeta |
| `list_requests` | Arbol, ids de peticiones y entornos de una coleccion |
| `get_request` / `save_request` | Leer o reemplazar una peticion completa (JSON) |
| `create_request` | Crear una peticion nueva |
| `run_request` | Ejecutar una peticion: estado, tiempo, cuerpo, pruebas |
| `run_folder` | Ejecutar una carpeta o toda la coleccion; con `data_file` repite por cada fila |
| `generate_code` | Codigo equivalente en otro lenguaje |
| `list_data_files` / `save_data_file` | Archivos `datos/*.json` para iteraciones |

Las variables que cambian los scripts se conservan entre llamadas mientras el servidor siga corriendo.
Los cuerpos de respuesta se recortan a 20 000 caracteres.

## Formato de datos para iteraciones

`datos/usuarios.json` dentro de la coleccion:

```json
[
  { "usuario": "ana", "clave": "abc123" },
  { "usuario": "luis", "clave": "xyz" }
]
```

Cada objeto es una iteracion; `{{usuario}}`, `{{clave}}` e `{{iteracion}}` quedan disponibles en toda la peticion.
En la CLI: `firu run --env publico --data usuarios Autenticacion`.
