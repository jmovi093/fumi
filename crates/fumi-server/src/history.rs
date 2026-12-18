//! Historial de respuestas: las ultimas de cada peticion, fuera de la coleccion
//! (en la carpeta de configuracion) para no ensuciar git ni compartir secretos.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Cuantas respuestas se guardan por peticion.
const KEEP: usize = 20;
/// Cuerpos mas grandes se guardan recortados.
const MAX_BODY: usize = 512 * 1024;
const SENSITIVE: [&str; 4] = [
    "authorization",
    "cookie",
    "x-api-key",
    "proxy-authorization",
];

#[derive(Serialize, Deserialize, Clone)]
pub struct Entry {
    /// Milisegundos desde 1970; sirve de identificador.
    pub at: u64,
    pub environment: String,
    pub method: String,
    pub url: String,
    pub request_headers: Vec<(String, String)>,
    pub status: u16,
    pub status_text: String,
    pub total_ms: u64,
    pub size: usize,
    pub headers: Vec<(String, String)>,
    /// `None` si el cuerpo era binario.
    pub body: Option<String>,
    pub truncated: bool,
}

#[derive(Serialize)]
pub struct Meta {
    pub at: u64,
    pub environment: String,
    pub method: String,
    pub url: String,
    pub status: u16,
    pub total_ms: u64,
    pub size: usize,
}

fn fnv(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn file(collection: &Path, id: &str) -> PathBuf {
    fumi_core::secrets::config_dir()
        .join("history")
        .join(fnv(&collection.to_string_lossy()))
        .join(format!("{}.json", fnv(id)))
}

fn load(path: &Path) -> Vec<Entry> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn list(collection: &Path, id: &str) -> Vec<Meta> {
    load(&file(collection, id))
        .into_iter()
        .rev()
        .map(|e| Meta {
            at: e.at,
            environment: e.environment,
            method: e.method,
            url: e.url,
            status: e.status,
            total_ms: e.total_ms,
            size: e.size,
        })
        .collect()
}

pub fn get(collection: &Path, id: &str, at: u64) -> Option<Entry> {
    load(&file(collection, id)).into_iter().find(|e| e.at == at)
}

pub fn clear(collection: &Path, id: &str) {
    let _ = std::fs::remove_file(file(collection, id));
}

/// Anota una respuesta. Un fallo al escribir nunca debe romper la peticion.
pub fn record(collection: &Path, id: &str, environment: &str, run: &Value) {
    let Some(response) = run.get("response").filter(|r| !r.is_null()) else {
        return;
    };
    let Some(request) = run.get("request").filter(|r| !r.is_null()) else {
        return;
    };
    let pairs = |value: Option<&Value>, hide: bool| -> Vec<(String, String)> {
        value
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|pair| {
                let name = pair.get(0)?.as_str()?.to_string();
                let mut value = pair.get(1)?.as_str()?.to_string();
                if hide && SENSITIVE.contains(&name.to_lowercase().as_str()) {
                    value = "***".into();
                }
                Some((name, value))
            })
            .collect()
    };
    let text = |v: Option<&Value>| v.and_then(Value::as_str).unwrap_or_default().to_string();
    let mut body = run.get("body").and_then(Value::as_str).map(str::to_string);
    let binary = run
        .get("body_base64")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut truncated = run
        .get("truncated")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if binary {
        body = None;
    }
    if let Some(text) = &mut body
        && text.len() > MAX_BODY
    {
        let mut end = MAX_BODY;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
        truncated = true;
    }
    let number = |key: &str| response.get(key).and_then(Value::as_u64).unwrap_or(0);
    let entry = Entry {
        at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64),
        environment: environment.into(),
        method: text(request.get("method")),
        url: text(request.get("url")),
        request_headers: pairs(request.get("headers"), true),
        status: number("status") as u16,
        status_text: text(response.get("status_text")),
        total_ms: number("total_ms"),
        size: number("size") as usize,
        headers: pairs(response.get("headers"), false),
        body,
        truncated,
    };
    let path = file(collection, id);
    let mut entries = load(&path);
    entries.push(entry);
    let extra = entries.len().saturating_sub(KEEP);
    entries.drain(..extra);
    if let Some(dir) = path.parent()
        && std::fs::create_dir_all(dir).is_ok()
        && let Ok(json) = serde_json::to_string(&entries)
    {
        let _ = std::fs::write(&path, json);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
    }
}
