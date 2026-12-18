//! Envio por red.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use reqwest::cookie::Jar;
use reqwest::multipart::{Form, Part as FormPart};
use serde::Serialize;

use crate::prepare::{Body, PartValue, Prepared, get_header};

/// Mas que esto no se guarda en memoria.
const MAX_BODY: usize = 50 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HttpOptions {
    pub timeout: Duration,
    pub max_redirects: usize,
    pub insecure: bool,
}

impl Default for HttpOptions {
    fn default() -> Self {
        HttpOptions {
            timeout: Duration::from_secs(60),
            max_redirects: 5,
            insecure: false,
        }
    }
}

/// Crear un cliente cuesta varios milisegundos (carga los certificados del
/// sistema) y cada uno tiene su propio grupo de conexiones: se reutilizan.
#[derive(Debug, Clone, Default)]
pub struct Clients(Arc<Mutex<HashMap<HttpOptions, reqwest::Client>>>);

impl Clients {
    /// Todas las llamadas de una misma sesion deben pasar el mismo `jar`.
    fn get(&self, options: HttpOptions, jar: Arc<Jar>) -> Result<reqwest::Client, String> {
        // Si otro hilo entro en panico, el mapa sigue siendo valido.
        let mut clients = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(client) = clients.get(&options) {
            return Ok(client.clone());
        }
        let client = reqwest::Client::builder()
            .timeout(options.timeout)
            .redirect(reqwest::redirect::Policy::limited(options.max_redirects))
            .tls_danger_accept_invalid_certs(options.insecure)
            .cookie_provider(jar)
            .user_agent(concat!("fumi/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| format!("no se pudo crear el cliente HTTP: {e}"))?;
        clients.insert(options, client.clone());
        Ok(client)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Response {
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    #[serde(skip)]
    pub body: Vec<u8>,
    pub url: String,
    /// Hasta recibir los headers.
    pub wait_ms: u64,
    pub total_ms: u64,
    pub size: usize,
}

impl Response {
    /// JSON si se puede interpretar; si no, texto.
    pub fn body_value(&self) -> serde_json::Value {
        serde_json::from_slice(&self.body)
            .unwrap_or_else(|_| String::from_utf8_lossy(&self.body).into_owned().into())
    }
}

/// reqwest no explica el motivo en el mensaje principal: esta en la cadena de causas.
fn explain(error: &reqwest::Error) -> String {
    if error.is_timeout() {
        return "se agoto el tiempo de espera".into();
    }
    if error.is_redirect() {
        return "demasiadas redirecciones".into();
    }
    let mut cause: &dyn std::error::Error = error;
    while let Some(next) = cause.source() {
        cause = next;
    }
    let what = if error.is_connect() {
        "no se pudo conectar"
    } else {
        "la peticion fallo"
    };
    format!("{what}: {cause}")
}

pub async fn send(
    prepared: &Prepared,
    options: HttpOptions,
    clients: &Clients,
    jar: Arc<Jar>,
    base_dir: &Path,
) -> Result<Response, String> {
    let client = clients.get(options, jar)?;

    let method = reqwest::Method::from_bytes(prepared.method.as_bytes())
        .map_err(|_| format!("metodo no valido: {}", prepared.method))?;
    let url = reqwest::Url::parse(&prepared.url)
        .map_err(|e| format!("URL no valida ({}): {e}", prepared.url))?;
    let mut request = client.request(method, url);

    for (name, value) in &prepared.headers {
        // reqwest pone su propio boundary en multipart.
        if matches!(prepared.body, Body::Multipart(_)) && name.eq_ignore_ascii_case("content-type")
        {
            continue;
        }
        let name = reqwest::header::HeaderName::from_bytes(name.trim().as_bytes())
            .map_err(|_| format!("nombre de header no valido: {name:?}"))?;
        let value = reqwest::header::HeaderValue::from_str(value)
            .map_err(|_| format!("valor no valido en el header {name}"))?;
        request = request.header(name, value);
    }

    request = match &prepared.body {
        Body::None => request,
        Body::Text(text) => request.body(text.clone()),
        Body::Form(pairs) => {
            let encoded = url::form_urlencoded::Serializer::new(String::new())
                .extend_pairs(pairs)
                .finish();
            if get_header(&prepared.headers, "content-type").is_none() {
                request = request.header("content-type", "application/x-www-form-urlencoded");
            }
            request.body(encoded)
        }
        Body::Multipart(parts) => {
            let mut form = Form::new();
            for part in parts {
                let mut field = match &part.value {
                    PartValue::Text(text) => FormPart::text(text.clone()),
                    PartValue::File(path) => {
                        let full = base_dir.join(path);
                        let bytes = tokio::fs::read(&full)
                            .await
                            .map_err(|e| format!("no se pudo leer {}: {e}", full.display()))?;
                        let file_name = full
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        FormPart::bytes(bytes).file_name(file_name)
                    }
                };
                if let Some(content_type) = &part.content_type {
                    field = field
                        .mime_str(content_type)
                        .map_err(|_| format!("content type no valido: {content_type}"))?;
                }
                form = form.part(part.name.clone(), field);
            }
            request.multipart(form)
        }
    };

    let started = Instant::now();
    let mut response = request.send().await.map_err(|e| explain(&e))?;
    let wait_ms = started.elapsed().as_millis() as u64;
    let status = response.status();
    let headers = response
        .headers()
        .iter()
        .map(|(k, v)| {
            (
                k.to_string(),
                String::from_utf8_lossy(v.as_bytes()).into_owned(),
            )
        })
        .collect();
    let url = response.url().to_string();

    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| explain(&e))? {
        if body.len() + chunk.len() > MAX_BODY {
            return Err("la respuesta supera los 50 MB".into());
        }
        body.extend_from_slice(&chunk);
    }

    Ok(Response {
        status: status.as_u16(),
        status_text: status.canonical_reason().unwrap_or("").into(),
        headers,
        size: body.len(),
        body,
        url,
        wait_ms,
        total_ms: started.elapsed().as_millis() as u64,
    })
}
