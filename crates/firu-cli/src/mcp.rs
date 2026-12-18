//! Servidor MCP (Model Context Protocol) por stdin/stdout: un mensaje JSON por linea.
//!
//! Deja que un agente liste colecciones, lea y escriba peticiones, las ejecute y genere codigo,
//! con las mismas reglas que la interfaz. Todo queda dentro de la carpeta indicada.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use firu_core::codegen::{LANGUAGES, generate};
use firu_core::http::HttpOptions;
use firu_core::{Collection, Node, RunOptions, RunResult, Session, run_iterations, run_many};
use firu_lang::model::Request;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

const PROTOCOL: &str = "2025-06-18";

struct Server {
    root: PathBuf,
    sessions: HashMap<PathBuf, Session>,
}

pub async fn serve(dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut server = Server {
        root: dunce::canonicalize(dir)?,
        sessions: HashMap::new(),
    };
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut out = tokio::io::stdout();
    while let Some(line) = lines.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(message) => server.handle(message).await,
            Err(e) => Some(error(Value::Null, -32700, &format!("JSON invalido: {e}"))),
        };
        if let Some(reply) = reply {
            out.write_all(format!("{reply}\n").as_bytes()).await?;
            out.flush().await?;
        }
    }
    Ok(())
}

fn error(id: Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn text(text: impl Into<String>, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text.into() }], "isError": is_error })
}

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": { "type": "object", "properties": properties, "required": required },
    })
}

fn tools() -> Value {
    let collection = json!({ "type": "string", "description": "Ruta de la coleccion dentro de la carpeta abierta (ver list_collections)" });
    let id = json!({ "type": "string", "description": "Id de la peticion, ej. \"Productos/Listar productos.bru\"" });
    let env = json!({ "type": "string", "description": "Nombre del entorno (opcional)" });
    json!([
        tool(
            "list_collections",
            "Lista las colecciones de la carpeta abierta.",
            json!({}),
            &[]
        ),
        tool(
            "list_requests",
            "Arbol de una coleccion: carpetas, peticiones (id, metodo) y entornos.",
            json!({ "collection": collection }),
            &["collection"]
        ),
        tool(
            "get_request",
            "Lee una peticion como JSON (url, metodo, headers, cuerpo, scripts, pruebas).",
            json!({ "collection": collection, "id": id }),
            &["collection", "id"]
        ),
        tool(
            "create_request",
            "Crea una peticion nueva y devuelve su id.",
            json!({ "collection": collection, "folder": { "type": "string", "description": "Carpeta destino; vacio para la raiz" }, "name": { "type": "string" }, "url": { "type": "string" } }),
            &["collection", "name", "url"]
        ),
        tool(
            "save_request",
            "Guarda una peticion completa (el mismo JSON que devuelve get_request).",
            json!({ "collection": collection, "id": id, "request": { "type": "object" } }),
            &["collection", "id", "request"]
        ),
        tool(
            "run_request",
            "Ejecuta una peticion y devuelve estado, tiempos, cuerpo y resultado de pruebas.",
            json!({ "collection": collection, "id": id, "environment": env }),
            &["collection", "id"]
        ),
        tool(
            "run_folder",
            "Ejecuta una carpeta (o toda la coleccion). Con data_file repite una vez por fila de datos/<data_file>.json.",
            json!({ "collection": collection, "folder": { "type": "string" }, "environment": env, "data_file": { "type": "string" } }),
            &["collection"]
        ),
        tool(
            "generate_code",
            "Codigo equivalente de una peticion en otro lenguaje.",
            json!({ "collection": collection, "id": id, "environment": env, "language": { "type": "string", "enum": LANGUAGES.iter().map(|(k, _)| k).collect::<Vec<_>>() } }),
            &["collection", "id", "language"]
        ),
        tool(
            "list_data_files",
            "Archivos de datos para iteraciones (datos/*.json).",
            json!({ "collection": collection }),
            &["collection"]
        ),
        tool(
            "save_data_file",
            "Crea o reemplaza un archivo de datos: lista de objetos, una fila por iteracion.",
            json!({ "collection": collection, "name": { "type": "string" }, "rows": { "type": "array", "items": { "type": "object" } } }),
            &["collection", "name", "rows"]
        ),
    ])
}

fn arg<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or("")
}

fn summary(r: &RunResult) -> Value {
    let body = r.response.as_ref().map(|res| {
        let text = String::from_utf8_lossy(&res.body);
        // Un agente no necesita megas: se recorta.
        let mut shown: String = text.chars().take(20_000).collect();
        if shown.len() < text.len() {
            shown.push_str("\n...(recortado)");
        }
        shown
    });
    json!({
        "id": r.id,
        "name": r.name,
        "iteration": r.iteration,
        "passed": r.passed(),
        "request": r.request,
        "status": r.response.as_ref().map(|x| x.status),
        "time_ms": r.response.as_ref().map(|x| x.total_ms),
        "body": body,
        "error": r.error,
        "script_errors": r.script_errors,
        "assertions": r.assertions,
        "tests": r.tests,
        "missing_variables": r.missing,
    })
}

impl Server {
    fn collection(&self, relative: &str) -> Result<Collection, String> {
        let plain = Path::new(relative)
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
        if !plain {
            return Err("ruta de coleccion no permitida".into());
        }
        let collection = Collection::open(self.root.join(relative)).map_err(|e| e.to_string())?;
        if !collection.root().starts_with(&self.root) {
            return Err("la coleccion esta fuera de la carpeta abierta".into());
        }
        Ok(collection)
    }

    fn options(args: &Value) -> RunOptions {
        RunOptions {
            environment: Some(arg(args, "environment").to_string()).filter(|e| !e.is_empty()),
            http: HttpOptions {
                timeout: Duration::from_secs(60),
                ..HttpOptions::default()
            },
            ..RunOptions::default()
        }
    }

    async fn handle(&mut self, message: Value) -> Option<Value> {
        let id = message.get("id").cloned()?; // sin id: notificacion, no se responde
        let method = message.get("method").and_then(Value::as_str).unwrap_or("");
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        let result = match method {
            "initialize" => json!({
                "protocolVersion": PROTOCOL,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "firu", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Firu maneja colecciones de peticiones HTTP en formato .bru. Empieza con list_collections.",
            }),
            "ping" => json!({}),
            "tools/list" => json!({ "tools": tools() }),
            "tools/call" => {
                let name = arg(&params, "name").to_string();
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                match self.call(&name, &args).await {
                    Ok(value) => text(
                        serde_json::to_string_pretty(&value).unwrap_or_default(),
                        false,
                    ),
                    Err(message) => text(message, true),
                }
            }
            other => return Some(error(id, -32601, &format!("metodo desconocido: {other}"))),
        };
        Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
    }

    async fn call(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        let e = |e: firu_core::Error| e.to_string();
        match name {
            "list_collections" => {
                let mut found = Vec::new();
                discover(&self.root, "", 3, &mut found);
                Ok(json!(found))
            }
            "list_requests" => {
                let c = self.collection(arg(args, "collection"))?;
                Ok(json!({
                    "name": c.name(),
                    "tree": brief(&c.tree().map_err(e)?),
                    "environments": c.environments().map_err(e)?,
                }))
            }
            "get_request" => {
                let c = self.collection(arg(args, "collection"))?;
                Ok(
                    serde_json::to_value(c.request(arg(args, "id")).map_err(e)?)
                        .unwrap_or_default(),
                )
            }
            "create_request" => {
                let c = self.collection(arg(args, "collection"))?;
                let id = c
                    .create_request(arg(args, "folder"), arg(args, "name"), arg(args, "url"))
                    .map_err(e)?;
                Ok(json!({ "id": id }))
            }
            "save_request" => {
                let c = self.collection(arg(args, "collection"))?;
                let request: Request =
                    serde_json::from_value(args.get("request").cloned().unwrap_or_default())
                        .map_err(|x| format!("request invalido: {x}"))?;
                c.save_request(arg(args, "id"), &request).map_err(e)?;
                Ok(json!({ "saved": arg(args, "id") }))
            }
            "run_request" => {
                let c = self.collection(arg(args, "collection"))?;
                let session = self.sessions.entry(c.root().to_path_buf()).or_default();
                let result = firu_core::run_request(
                    &c,
                    arg(args, "id"),
                    None,
                    session,
                    &Self::options(args),
                )
                .await
                .map_err(e)?;
                Ok(summary(&result))
            }
            "run_folder" => {
                let c = self.collection(arg(args, "collection"))?;
                let folder = arg(args, "folder");
                let tree = c.tree().map_err(e)?;
                let mut all = Vec::new();
                tree.iter().for_each(|n| n.requests(&mut all));
                let prefix = format!("{folder}/");
                let ids: Vec<(String, String)> = all
                    .into_iter()
                    .filter(|n| folder.is_empty() || n.id.starts_with(&prefix))
                    .map(|n| (n.id.clone(), n.name.clone()))
                    .collect();
                let options = Self::options(args);
                let session = self.sessions.entry(c.root().to_path_buf()).or_default();
                let results = match arg(args, "data_file") {
                    "" => run_many(&c, &ids, session, &options, |_| {}).await,
                    data => {
                        let rows = c.read_data(data).map_err(e)?;
                        run_iterations(&c, &ids, &rows, session, &options, |_| {}).await
                    }
                }
                .map_err(e)?;
                let passed = results.iter().filter(|r| r.passed()).count();
                Ok(json!({
                    "total": results.len(),
                    "passed": passed,
                    "results": results.iter().map(summary).collect::<Vec<_>>(),
                }))
            }
            "generate_code" => {
                let c = self.collection(arg(args, "collection"))?;
                let session = self.sessions.entry(c.root().to_path_buf()).or_default();
                let (prepared, missing) = firu_core::prepare_only(
                    &c,
                    arg(args, "id"),
                    None,
                    session,
                    &Self::options(args),
                )
                .map_err(e)?;
                Ok(
                    json!({ "code": generate(arg(args, "language"), &prepared)?, "missing_variables": missing }),
                )
            }
            "list_data_files" => Ok(json!(
                self.collection(arg(args, "collection"))?
                    .data_files()
                    .map_err(e)?
            )),
            "save_data_file" => {
                let c = self.collection(arg(args, "collection"))?;
                let rows = firu_core::parse_rows(
                    &args.get("rows").cloned().unwrap_or_default().to_string(),
                )?;
                c.save_data(arg(args, "name"), &rows).map_err(e)?;
                Ok(json!({ "saved": arg(args, "name"), "rows": rows.len() }))
            }
            other => Err(format!("herramienta desconocida: {other}")),
        }
    }
}

fn brief(nodes: &[Node]) -> Value {
    nodes
        .iter()
        .map(|n| match n.kind {
            firu_core::NodeKind::Folder => {
                json!({ "folder": n.name, "children": brief(&n.children) })
            }
            firu_core::NodeKind::Request => {
                json!({ "id": n.id, "name": n.name, "method": n.method })
            }
        })
        .collect()
}

fn discover(root: &Path, relative: &str, depth: u8, found: &mut Vec<Value>) {
    let dir = root.join(relative);
    if let Ok(collection) = Collection::open(&dir) {
        found.push(json!({ "path": relative, "name": collection.name() }));
        return;
    }
    if depth == 0 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten().take(500) {
        let name = entry.file_name().to_string_lossy().into_owned();
        let skip = name.starts_with('.') || name == "node_modules" || name == "target";
        if !skip && entry.file_type().is_ok_and(|t| t.is_dir()) {
            let child = if relative.is_empty() {
                name
            } else {
                format!("{relative}/{name}")
            };
            discover(root, &child, depth - 1, found);
        }
    }
}
