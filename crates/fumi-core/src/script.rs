//! JavaScript en QuickJS, sin acceso a disco, red ni procesos.
//!
//! El puente es deliberadamente simple: entra un JSON con el estado, sale un JSON
//! con lo que cambio. El API de Bruno (`bru`, `req`, `res`, `test`, `expect`)
//! esta escrito en JavaScript en `prelude.js`.

use std::time::{Duration, Instant};

use rquickjs::{CatchResultExt, Context, Runtime};
use serde::Deserialize;
use serde_json::Value;

const PRELUDE: &str = include_str!("prelude.js");
const TIME_LIMIT: Duration = Duration::from_secs(5);
const MEMORY_LIMIT: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, serde::Serialize, Deserialize, PartialEq, Eq)]
pub struct Check {
    pub name: String,
    pub passed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, Deserialize)]
pub struct Log {
    pub level: String,
    pub text: String,
}

#[derive(Debug, Deserialize)]
pub struct Outcome {
    pub env: serde_json::Map<String, Value>,
    pub runtime: serde_json::Map<String, Value>,
    pub collection: serde_json::Map<String, Value>,
    pub req: ScriptRequest,
    pub tests: Vec<Check>,
    pub assertions: Vec<Check>,
    pub logs: Vec<Log>,
    #[serde(default)]
    pub next_request: Option<Value>,
    #[serde(default)]
    pub skip: bool,
    #[serde(default)]
    pub stop: bool,
    /// Excepcion no capturada. Lo anterior a ella se conserva.
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ScriptRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

/// `state` es el estado inicial (ver `prelude.js`); `code` es lo que corre encima.
pub fn execute(state: &Value, code: &str) -> Result<Outcome, String> {
    let runtime = Runtime::new().map_err(|e| e.to_string())?;
    runtime.set_memory_limit(MEMORY_LIMIT);
    runtime.set_max_stack_size(512 * 1024);
    let started = Instant::now();
    runtime.set_interrupt_handler(Some(Box::new(move || started.elapsed() > TIME_LIMIT)));
    let context = Context::full(&runtime).map_err(|e| e.to_string())?;

    let program = format!(
        "globalThis.__state = {state};\n{PRELUDE}\n\
         (async () => {{\n{code}\n}})().catch(__fail);"
    );
    let json = context.with(|ctx| {
        ctx.eval::<(), _>(program)
            .catch(&ctx)
            .map_err(|e| e.to_string())?;
        // Las promesas (`await test(...)`) avanzan solo si se ejecutan sus tareas.
        // Se detiene en cada tarea que lanza, por eso se insiste hasta vaciar la cola.
        while ctx.drain_jobs().is_err() {
            ctx.catch();
        }
        ctx.eval::<String, _>("__finish()")
            .catch(&ctx)
            .map_err(|e| e.to_string())
    })?;
    let mut outcome: Outcome = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    if started.elapsed() > TIME_LIMIT {
        outcome.error = Some("el script supero el limite de 5 segundos".into());
    }
    Ok(outcome)
}
